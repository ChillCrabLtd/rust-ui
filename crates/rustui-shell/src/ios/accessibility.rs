//! Lets VoiceOver, Switch Control and UI tests find and use what is on screen.
//!
//! An invisible view over winit's holds an element for each node of
//! [`AccessibilityTree`]. Elements store nothing but an id: UIKit asks when it
//! wants to know something, and only then is the tree built. Once it has asked,
//! it is told after a frame that something is different.

use super::input;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::*;
use rustui_core::accessibility::{
    AccessibilityAction, AccessibilityAdjustmentDirection, AccessibilityNode, AccessibilityNotification, AccessibilitySettings, AccessibilityTraits,
    AccessibilityTree, ContainerKind, Id,
};
use rustui_core::geometry::{Point, Rect};
use rustui_core::host::Host;
use rustui_core::style::{Axis, DynamicTypeSize};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::rc::Rc;
use std::time::{Duration, Instant};
use winit::window::Window;

thread_local! {
    static VIEW: OnceCell<Retained<AccessibilityView>> = const { OnceCell::new() };
}
fn view() -> Option<Retained<AccessibilityView>> {
    VIEW.with(|v| v.get().cloned())
}

/// Puts the view into the window. `origin` is when the host's clock started.
pub fn attach(window: &Window, host: Rc<RefCell<Host>>, origin: Instant) {
    VIEW.with(|v| {
        v.get_or_init(|| AccessibilityView::attached_to(window, host, origin));
    });
    rustui_core::platform::set_color_name(color_name);
}

/// The CGColor of Core Graphics.
#[repr(C)]
pub struct CgColor([u8; 0]);
// SAFETY: the name of the struct that the type stands for in C.
unsafe impl objc2::RefEncode for CgColor {
    const ENCODING_REF: objc2::Encoding = objc2::Encoding::Pointer(&objc2::Encoding::Struct("CGColor", &[]));
}
#[link(name = "Accessibility", kind = "framework")]
unsafe extern "C" {
    fn AXNameFromColor(color: *const CgColor) -> *mut NSString;
}
/// Such as "dark blue", in the language of the system.
fn color_name(color: [f32; 4]) -> String {
    let [r, g, b, a] = color.map(f64::from);
    // SAFETY: the colour lives until the end, and the function returns an
    // autoreleased string or null.
    unsafe {
        let color: Retained<AnyObject> = msg_send![class!(UIColor), colorWithRed: r, green: g, blue: b, alpha: a];
        let name = AXNameFromColor(msg_send![&*color, CGColor]);
        Retained::retain(name).map_or_else(String::new, |n| n.to_string())
    }
}
/// The view that covers the window, which also holds the keyboard's.
pub fn overlay() -> Option<Retained<UIView>> {
    view().map(Retained::into_super)
}
/// What the user has chosen in Settings.
pub fn settings() -> AccessibilitySettings {
    // SAFETY: called on the main thread; the app and its size always exist.
    let size: Retained<NSString> = unsafe {
        let app: Retained<NSObject> = msg_send![class!(UIApplication), sharedApplication];
        msg_send![&*app, preferredContentSizeCategory]
    };
    // SAFETY: constants of UIKit.
    let sizes = unsafe {
        [
            UIContentSizeCategoryExtraSmall,
            UIContentSizeCategorySmall,
            UIContentSizeCategoryMedium,
            UIContentSizeCategoryLarge,
            UIContentSizeCategoryExtraLarge,
            UIContentSizeCategoryExtraExtraLarge,
            UIContentSizeCategoryExtraExtraExtraLarge,
            UIContentSizeCategoryAccessibilityMedium,
            UIContentSizeCategoryAccessibilityLarge,
            UIContentSizeCategoryAccessibilityExtraLarge,
            UIContentSizeCategoryAccessibilityExtraExtraLarge,
            UIContentSizeCategoryAccessibilityExtraExtraExtraLarge,
        ]
    };
    let size = sizes.iter().position(|s| **s == *size).map_or(DynamicTypeSize::Large, |i| DynamicTypeSize::ALL[i]);
    AccessibilitySettings {
        dynamic_type_size: size,
        reduce_motion: UIAccessibilityIsReduceMotionEnabled(),
        reduce_transparency: UIAccessibilityIsReduceTransparencyEnabled(),
        increase_contrast: UIAccessibilityDarkerSystemColorsEnabled(),
        bold_text: UIAccessibilityIsBoldTextEnabled(),
        voice_over: is_read_aloud(),
    }
}
/// Whether something goes from element to element.
fn is_read_aloud() -> bool {
    UIAccessibilityIsVoiceOverRunning() || UIAccessibilityIsSwitchControlRunning()
}
/// Tells the system what has changed. Call after each frame, with whether
/// everything is where it is going to stay for now.
pub fn sync(resting: bool) {
    if let Some(v) = view() {
        v.report(resting);
    }
}

/// How long to go on telling about changes after something has asked.
const INTEREST: Duration = Duration::from_secs(10);
/// How often to do so while something keeps moving.
const PATIENCE: Duration = Duration::from_millis(500);

pub struct Ivars {
    host: Rc<RefCell<Host>>,
    origin: Instant,
    /// As last seen, for when the host is busy.
    tree: RefCell<Option<Rc<AccessibilityTree>>>,
    elements: RefCell<HashMap<Id, Retained<Element>>>,
    asked: Cell<Option<Instant>>,
    /// The element VoiceOver is on.
    focused: Cell<Option<Id>>,
    /// The last one it was on, for each screen.
    visited: RefCell<HashMap<Id, Id>>,
    told: RefCell<Told>,
}
/// What the system knows.
#[derive(Default)]
struct Told {
    tree: Option<Rc<AccessibilityTree>>,
    at: Option<Instant>,
    /// Where the app last wanted VoiceOver to go.
    wanted: Option<Id>,
    /// The text field in use.
    field: Option<Id>,
}

define_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUIAccessibilityView"]
    #[ivars = Ivars]
    pub struct AccessibilityView;

    unsafe impl NSObjectProtocol for AccessibilityView {}

    impl AccessibilityView {
        /// Touches go to the view below.
        #[unsafe(method(pointInside:withEvent:))]
        fn point_inside(&self, _: CGPoint, _: Option<&UIEvent>) -> bool {
            false
        }
        #[unsafe(method(isAccessibilityElement))]
        fn is_element(&self) -> bool {
            false
        }
        /// Behind a sheet of the system, such as the one for sharing.
        #[unsafe(method(accessibilityElementsHidden))]
        fn is_covered(&self) -> bool {
            self.window().and_then(|w| w.rootViewController()?.presentedViewController()).is_some_and(|c| !c.isBeingDismissed())
        }
        #[unsafe(method_id(accessibilityElements))]
        fn elements(&self) -> Option<Retained<NSArray>> {
            self.tree().map(|t| self.objects(&t.nodes))
        }
        /// Finds what is under a finger, or under a tap of a UI test.
        #[unsafe(method_id(accessibilityHitTest:withEvent:))]
        fn hit_test(&self, at: CGPoint, _: Option<&UIEvent>) -> Option<Retained<AnyObject>> {
            self.tree().and_then(|t| self.element_at(Point::new(at.x, at.y), &t))
        }
    }
);

define_class!(
    /// One node of the tree, which it asks for everything.
    #[unsafe(super(UIAccessibilityElement, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUIAccessibilityElement"]
    #[ivars = Id]
    struct Element;

    unsafe impl NSObjectProtocol for Element {}

    impl Element {
        #[unsafe(method(isAccessibilityElement))]
        fn is_element(&self) -> bool {
            self.ask(false, |_, n| n.is_element())
        }
        #[unsafe(method_id(accessibilityElements))]
        fn elements(&self) -> Option<Retained<NSArray>> {
            self.ask(None, |v, n| (!n.is_element()).then(|| v.objects(&n.children)))
        }
        #[unsafe(method_id(accessibilityContainer))]
        fn container(&self) -> Option<Retained<AnyObject>> {
            container(*self.ivars())
        }
        /// The one from the initializer is not the real one.
        #[unsafe(method(setAccessibilityContainer:))]
        fn set_container(&self, _: Option<&AnyObject>) {}
        #[unsafe(method_id(accessibilityLabel))]
        fn label(&self) -> Option<Retained<NSString>> {
            self.ask(None, |_, n| text(&n.label))
        }
        #[unsafe(method_id(accessibilityValue))]
        fn value(&self) -> Option<Retained<NSString>> {
            self.ask(None, |_, n| text(&n.value))
        }
        #[unsafe(method_id(accessibilityHint))]
        fn hint(&self) -> Option<Retained<NSString>> {
            self.ask(None, |_, n| text(&n.hint))
        }
        #[unsafe(method_id(accessibilityIdentifier))]
        fn identifier(&self) -> Option<Retained<NSString>> {
            self.ask(None, |_, n| text(&n.identifier))
        }
        #[unsafe(method(accessibilityTraits))]
        fn traits(&self) -> UIAccessibilityTraits {
            self.ask(0, |_, n| traits(n) | n.field.as_ref().map_or(0, |f| input::resting_traits(f.traits().secure)))
        }
        /// `UIAccessibilityExpandedStatus`, which VoiceOver puts into words.
        #[unsafe(method(accessibilityExpandedStatus))]
        fn expanded_status(&self) -> isize {
            self.ask(0, |_, n| n.expanded.map_or(0, |open| if open { 1 } else { 2 }))
        }
        #[unsafe(method(accessibilityFrame))]
        fn frame(&self) -> CGRect {
            self.ask(CGRect::ZERO, |v, n| to_screen(n.frame, v))
        }
        #[unsafe(method(accessibilityActivationPoint))]
        fn activation_point(&self) -> CGPoint {
            let at = self.ask(None, |v, n| {
                // Something half under a bar is touched where it shows.
                let shown = v.shown_part(n);
                let point = n.point.unwrap_or(if shown.is_zero_area() { n.frame } else { shown }.center());
                Some(to_screen(Rect::from_origin_size(point, (0.0, 0.0)), v).origin)
            });
            at.unwrap_or(CGPoint::ZERO)
        }
        #[unsafe(method(accessibilityContainerType))]
        fn container_type(&self) -> UIAccessibilityContainerType {
            let groups = |n: &AccessibilityNode| n.container == Some(ContainerKind::Group) && !n.traits.contains(AccessibilityTraits::IS_TAB_BAR);
            self.ask(UIAccessibilityContainerType::None, |_, n| {
                if groups(n) { UIAccessibilityContainerType::SemanticGroup } else { UIAccessibilityContainerType::None }
            })
        }
        #[unsafe(method(accessibilityViewIsModal))]
        fn is_modal(&self) -> bool {
            self.ask(false, |_, n| n.container == Some(ContainerKind::Modal) || n.traits.contains(AccessibilityTraits::IS_MODAL))
        }

        /// Where this says no, VoiceOver touches the element instead.
        #[unsafe(method(accessibilityActivate))]
        fn activate(&self) -> bool {
            self.perform(AccessibilityAction::Activate).is_some()
        }
        #[unsafe(method(accessibilityIncrement))]
        fn increment(&self) {
            self.perform(AccessibilityAction::Adjust(AccessibilityAdjustmentDirection::Increment));
        }
        #[unsafe(method(accessibilityDecrement))]
        fn decrement(&self) {
            self.perform(AccessibilityAction::Adjust(AccessibilityAdjustmentDirection::Decrement));
        }
        #[unsafe(method(accessibilityPerformEscape))]
        fn escape(&self) -> bool {
            escape(*self.ivars())
        }
        #[unsafe(method(accessibilityPerformMagicTap))]
        fn magic_tap(&self) -> bool {
            self.perform(AccessibilityAction::MagicTap).is_some()
        }
        #[unsafe(method(accessibilityScroll:))]
        fn scroll(&self, direction: UIAccessibilityScrollDirection) -> bool {
            scroll(*self.ivars(), direction)
        }
        /// Asked for elements that are not on screen.
        #[unsafe(method(accessibilityScrollToVisible))]
        fn scroll_to_visible(&self) -> bool {
            self.perform(AccessibilityAction::ScrollToVisible).is_some()
        }
        #[unsafe(method_id(accessibilityCustomActions))]
        fn custom_actions(&self) -> Option<Retained<NSArray<UIAccessibilityCustomAction>>> {
            custom_actions(*self.ivars(), self)
        }
        #[unsafe(method(runCustomAction:))]
        fn run_custom_action(&self, action: &UIAccessibilityCustomAction) -> bool {
            run_custom_action(*self.ivars(), action)
        }
        #[unsafe(method(accessibilityElementDidBecomeFocused))]
        fn did_become_focused(&self) {
            focused(*self.ivars(), true);
        }
        #[unsafe(method(accessibilityElementDidLoseFocus))]
        fn did_lose_focus(&self) {
            focused(*self.ivars(), false);
        }
    }
);

pub fn text(s: &str) -> Option<Retained<NSString>> {
    (!s.is_empty()).then(|| NSString::from_str(s))
}
fn to_screen(r: Rect, view: &UIView) -> CGRect {
    let r = CGRect::new(CGPoint::new(r.x0, r.y0), CGSize::new(r.width(), r.height()));
    UIAccessibilityConvertFrameToScreenCoordinates(r, view)
}

/// The system's traits for ours.
pub fn traits(n: &AccessibilityNode) -> UIAccessibilityTraits {
    // SAFETY: constants of UIKit.
    let known = unsafe {
        [
            (AccessibilityTraits::IS_BUTTON, UIAccessibilityTraitButton),
            (AccessibilityTraits::IS_HEADER, UIAccessibilityTraitHeader),
            (AccessibilityTraits::IS_SELECTED, UIAccessibilityTraitSelected),
            (AccessibilityTraits::IS_LINK, UIAccessibilityTraitLink),
            (AccessibilityTraits::IS_SEARCH_FIELD, UIAccessibilityTraitSearchField),
            (AccessibilityTraits::IS_IMAGE, UIAccessibilityTraitImage),
            (AccessibilityTraits::PLAYS_SOUND, UIAccessibilityTraitPlaysSound),
            (AccessibilityTraits::IS_KEYBOARD_KEY, UIAccessibilityTraitKeyboardKey),
            (AccessibilityTraits::IS_STATIC_TEXT, UIAccessibilityTraitStaticText),
            (AccessibilityTraits::IS_SUMMARY_ELEMENT, UIAccessibilityTraitSummaryElement),
            (AccessibilityTraits::UPDATES_FREQUENTLY, UIAccessibilityTraitUpdatesFrequently),
            (AccessibilityTraits::STARTS_MEDIA_SESSION, UIAccessibilityTraitStartsMediaSession),
            (AccessibilityTraits::ALLOWS_DIRECT_INTERACTION, UIAccessibilityTraitAllowsDirectInteraction),
            (AccessibilityTraits::CAUSES_PAGE_TURN, UIAccessibilityTraitCausesPageTurn),
            (AccessibilityTraits::IS_TAB_BAR, UIAccessibilityTraitTabBar),
            (AccessibilityTraits::IS_TOGGLE, toggle_trait()),
            (AccessibilityTraits::IS_DISABLED, UIAccessibilityTraitNotEnabled),
        ]
    };
    let own = known.into_iter().filter(|(ours, _)| n.traits.contains(*ours)).fold(0, |all, (_, theirs)| all | theirs);
    // SAFETY: as above.
    if n.is_adjustable() { own | unsafe { UIAccessibilityTraitAdjustable } } else { own }
}
/// Looked up, because iOS has it since version 17 only.
fn toggle_trait() -> UIAccessibilityTraits {
    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *const c_void;
    }
    const RTLD_DEFAULT: *mut c_void = -2_isize as *mut c_void;
    // SAFETY: the symbol is a constant of this type if it exists.
    unsafe { dlsym(RTLD_DEFAULT, c"UIAccessibilityTraitToggleButton".as_ptr()).cast::<UIAccessibilityTraits>().as_ref() }.copied().unwrap_or(0)
}

// What elements and the keyboard's view, which stands for the field in use,
// have in common.

/// Asks the node with this id, if it is still there.
pub fn ask<R>(id: Id, otherwise: R, f: impl FnOnce(&AccessibilityView, &AccessibilityNode) -> R) -> R {
    let Some(v) = view() else { return otherwise };
    let Some(tree) = v.tree() else { return otherwise };
    tree.node(id).map(|n| f(&v, n)).unwrap_or(otherwise)
}
/// Has the app do something, and returns what to say about it.
fn perform(id: Id, action: AccessibilityAction) -> Option<String> {
    let v = view()?;
    let ivars = v.ivars();
    let time = ivars.origin.elapsed().as_secs_f64();
    let mut host = ivars.host.try_borrow_mut().ok()?;
    crate::guard(|| host.perform(id, action, time)).flatten()
}
pub fn escape(id: Id) -> bool {
    perform(id, AccessibilityAction::Escape).is_some()
}
pub fn container(id: Id) -> Option<Retained<AnyObject>> {
    let v = view()?;
    let tree = v.tree()?;
    match tree.parent(id).and_then(|p| tree.node(p)) {
        Some(n) => Some(v.object(n)),
        None => Some(v.into_super().into_super().into_super().into_super()),
    }
}
pub fn scroll(id: Id, direction: UIAccessibilityScrollDirection) -> bool {
    let (axis, forward) = match direction {
        // Fingers move to the left to see what is on the right, but down and up
        // are where the page goes.
        UIAccessibilityScrollDirection::Left => (Some(Axis::Horizontal), true),
        UIAccessibilityScrollDirection::Right => (Some(Axis::Horizontal), false),
        UIAccessibilityScrollDirection::Down => (Some(Axis::Vertical), true),
        UIAccessibilityScrollDirection::Up => (Some(Axis::Vertical), false),
        UIAccessibilityScrollDirection::Next => (None, true),
        UIAccessibilityScrollDirection::Previous => (None, false),
        _ => return false,
    };
    let Some(page) = perform(id, AccessibilityAction::ScrollPage(axis, forward)) else { return false };
    // SAFETY: a constant of UIKit.
    post(unsafe { UIAccessibilityPageScrolledNotification }, Some(&NSString::from_str(&page)));
    true
}
pub fn custom_actions(id: Id, target: &AnyObject) -> Option<Retained<NSArray<UIAccessibilityCustomAction>>> {
    let names: Vec<_> = ask(id, Vec::new(), |_, n| n.actions().map(NSString::from_str).collect());
    let mtm = MainThreadMarker::new()?;
    let make = |name: &Retained<NSString>| {
        // SAFETY: the target has this method, with this signature.
        unsafe {
            UIAccessibilityCustomAction::initWithName_target_selector(UIAccessibilityCustomAction::alloc(mtm), name, Some(target), sel!(runCustomAction:))
        }
    };
    (!names.is_empty()).then(|| NSArray::from_retained_slice(&names.iter().map(make).collect::<Vec<_>>()))
}
pub fn run_custom_action(id: Id, action: &UIAccessibilityCustomAction) -> bool {
    let name = action.name().to_string();
    let index = ask(id, None, |_, n| n.actions().position(|a| a == name));
    index.is_some_and(|i| perform(id, AccessibilityAction::Custom(i)).is_some())
}
/// VoiceOver has come to an element, or left it.
pub fn focused(id: Id, on: bool) {
    let Some(v) = view() else { return };
    v.ivars().focused.set(on.then_some(id));
    if let Some(tree) = v.look().filter(|_| on) {
        v.ivars().visited.borrow_mut().insert(tree.screen, id);
    }
    perform(id, AccessibilityAction::Focus(on));
    // What is out of sight comes into view when VoiceOver goes there.
    if on {
        bring_into_view(id);
    }
}
fn bring_into_view(id: Id) {
    if ask(id, false, |v, n| v.shown_part(n).size() != n.frame.size()) {
        perform(id, AccessibilityAction::ScrollToVisible);
    }
}
fn post(what: UIAccessibilityNotifications, argument: Option<&AnyObject>) {
    // SAFETY: called on the main thread, with a string or an element.
    unsafe { UIAccessibilityPostNotification(what, argument) }
}

impl Element {
    fn new(id: Id, view: &AccessibilityView) -> Retained<Self> {
        let this = Self::alloc(view.mtm()).set_ivars(id);
        // SAFETY: the designated initializer, with a view as the container.
        unsafe { msg_send![super(this), initWithAccessibilityContainer: view] }
    }
    fn ask<R>(&self, otherwise: R, f: impl FnOnce(&AccessibilityView, &AccessibilityNode) -> R) -> R {
        ask(*self.ivars(), otherwise, f)
    }
    fn perform(&self, action: AccessibilityAction) -> Option<String> {
        perform(*self.ivars(), action)
    }
}

impl AccessibilityView {
    fn attached_to(window: &Window, host: Rc<RefCell<Host>>, origin: Instant) -> Retained<Self> {
        let parent = super::ui_window(window);
        let mtm = MainThreadMarker::new().expect("windows are made on the main thread");
        let (tree, elements, told) = (RefCell::default(), RefCell::default(), RefCell::default());
        let this = Self::alloc(mtm).set_ivars(Ivars {
            host,
            origin,
            tree,
            elements,
            told,
            asked: Cell::new(None),
            focused: Cell::new(None),
            visited: RefCell::default(),
        });
        // SAFETY: called on the main thread with a live view, which the new one
        // covers so that both have the same coordinates.
        unsafe {
            let bounds: CGRect = msg_send![parent, bounds];
            let this: Retained<Self> = msg_send![super(this), initWithFrame: bounds];
            this.setAutoresizingMask(UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight);
            let _: () = msg_send![parent, addSubview: &*this];
            // Winit's own view takes keys, and so passes for a text field.
            let _: () = msg_send![super::ui_view(window), setAccessibilityElementsHidden: true];
            this
        }
    }

    /// What is on screen; the last known when the host is busy with something
    /// that made the system ask.
    fn tree(&self) -> Option<Rc<AccessibilityTree>> {
        self.ivars().asked.set(Some(Instant::now()));
        self.look()
    }
    fn look(&self) -> Option<Rc<AccessibilityTree>> {
        let ivars = self.ivars();
        if let Ok(mut host) = ivars.host.try_borrow_mut() {
            let tree = host.accessibility();
            let known = ivars.tree.replace(Some(tree.clone()));
            if known.is_none_or(|k| !Rc::ptr_eq(&k, &tree)) {
                ivars.elements.borrow_mut().retain(|id, _| tree.node(*id).is_some());
            }
        }
        ivars.tree.borrow().clone()
    }
    fn objects(&self, nodes: &[AccessibilityNode]) -> Retained<NSArray> {
        NSArray::from_retained_slice(&nodes.iter().map(|n| self.object(n)).collect::<Vec<_>>())
    }
    /// The same object for as long as the node exists, so that VoiceOver stays
    /// on it. The field in use is the view that has the keyboard, which knows
    /// about its caret and selection.
    fn object(&self, n: &AccessibilityNode) -> Retained<AnyObject> {
        if let Some(input) = n.field.as_ref().filter(|f| f.is_focused()).and_then(|f| input::element_for(f, n.id)) {
            return input;
        }
        // It knows best what is in it.
        if let Some(view) = n.native.and_then(super::native::view) {
            return view.into_super().into_super().into_super();
        }
        let mut elements = self.ivars().elements.borrow_mut();
        let element = elements.entry(n.id).or_insert_with(|| Element::new(n.id, self)).clone();
        element.into_super().into_super().into_super().into_super()
    }
    fn element_at(&self, at: Point, tree: &AccessibilityTree) -> Option<Retained<AnyObject>> {
        let mut hit: Option<&AccessibilityNode> = None;
        for n in tree.elements().into_iter().filter(|n| !self.shown_part(n).is_zero_area() && self.on_screen(n).contains(at)) {
            // The later one is in front, unless it only surrounds the other.
            if hit.is_none_or(|h| n.frame.area() <= h.frame.area()) {
                hit = Some(n);
            }
        }
        let hit = hit?;
        if let Some(view) = hit.native.and_then(super::native::view) {
            // SAFETY: a method of all objects, which takes a place on the screen.
            let inside: Option<Retained<AnyObject>> = unsafe { msg_send![&*view, accessibilityHitTest: CGPoint::new(at.x, at.y), withEvent: None::<&UIEvent>] };
            return Some(inside.unwrap_or_else(|| self.object(hit)));
        }
        Some(self.object(hit))
    }
    /// The part of the window that shows an element.
    fn shown_part(&self, n: &AccessibilityNode) -> Rect {
        let b = self.bounds();
        n.visible_frame().intersect(Rect::new(0.0, 0.0, b.size.width, b.size.height))
    }
    fn on_screen(&self, n: &AccessibilityNode) -> Rect {
        let r = to_screen(self.shown_part(n), self);
        Rect::new(r.origin.x, r.origin.y, r.origin.x + r.size.width, r.origin.y + r.size.height)
    }

    fn report(&self, resting: bool) {
        let ivars = self.ivars();
        let notes = ivars.host.borrow_mut().take_accessibility_notifications();
        // SAFETY: constants of UIKit.
        let (says, layout, screen) =
            unsafe { (UIAccessibilityAnnouncementNotification, UIAccessibilityLayoutChangedNotification, UIAccessibilityScreenChangedNotification) };
        for (note, text) in notes {
            match note {
                AccessibilityNotification::LayoutChanged => post(layout, None),
                AccessibilityNotification::ScreenChanged => post(screen, None),
                AccessibilityNotification::Says(_) => post(says, Some(&NSString::from_str(&text))),
            }
        }
        let listening = is_read_aloud();
        if !listening && ivars.asked.get().is_none_or(|t| t.elapsed() > INTEREST) {
            return;
        }
        if !resting && ivars.told.borrow().at.is_some_and(|t| t.elapsed() < PATIENCE) {
            return;
        }
        let Some(tree) = self.look() else { return };
        let field = |t: &AccessibilityTree| t.elements().into_iter().find(|n| n.field.as_ref().is_some_and(|f| f.is_focused())).map(|n| n.id);
        let now = Told { wanted: tree.wanted_focus(ivars.focused.get()), field: field(&tree), at: Some(Instant::now()), tree: Some(tree.clone()) };
        let before = ivars.told.replace(now);
        let Some(old) = before.tree else { return };
        let (wanted, field) = {
            let told = ivars.told.borrow();
            (told.wanted, told.field)
        };
        // VoiceOver goes where the app wants it, or stays with a text field
        // that is another object now.
        let target = wanted.filter(|w| before.wanted != Some(*w)).or_else(|| {
            let changed = field.or(before.field).filter(|_| field != before.field);
            changed.filter(|f| listening && (ivars.focused.get() == Some(*f) || field.is_some()))
        });
        // On a new screen it starts from the top, unless what it was on is still
        // there, such as a tab. Coming back, it goes on where it was.
        let stays = ivars.focused.get().is_some_and(|f| tree.node(f).is_some());
        let new_screen = old.screen != tree.screen && !stays;
        let visited = ivars.visited.borrow().get(&tree.screen).copied().filter(|_| new_screen);
        let argument = target.or(visited).and_then(|id| tree.node(id)).map(|n| self.object(n));
        // VoiceOver does not go to what it cannot see.
        target.or(visited).into_iter().for_each(bring_into_view);
        if new_screen {
            post(screen, argument.as_deref());
        } else if argument.is_some() || !old.same_layout(&tree) {
            post(layout, argument.as_deref());
        }
    }
}
