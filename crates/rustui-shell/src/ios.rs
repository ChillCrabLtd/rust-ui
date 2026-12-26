//! What winit does not cover on iOS.
//!
//! Apps built with the iOS 27 SDK must adopt the scene life cycle or they are
//! terminated at launch. winit 0.30 predates that, so this module provides the
//! scene delegate named in `Info.plist` and moves winit's window into the scene.

pub mod accessibility;
pub mod input;
pub mod keys;
pub mod native;
pub mod storage;

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Imp, NSObject, Sel};
use objc2::{ClassType, DefinedClass, class, define_class, msg_send, sel};
use objc2_core_foundation::CGRect;
use rustui_core::geometry::Insets;
use rustui_core::host::Host;
use rustui_core::platform::{ImpactWeight, SensoryFeedback};
use rustui_core::style::ColorScheme;
use rustui_core::{ScenePhase, SizeClasses, UserInterfaceSizeClass};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

thread_local! {
    /// Where the keyboard is on the screen.
    static KEYBOARD: Cell<CGRect> = const { Cell::new(CGRect::ZERO) };
}

/// Height that the on-screen keyboard covers of the window, in points. That is
/// less than its own when the window does not reach the bottom of the screen, and
/// nothing when it floats.
pub fn keyboard_height(window: &Window) -> f64 {
    let keyboard = KEYBOARD.get();
    if keyboard.size.height <= 0.0 {
        return 0.0;
    }
    let ui_window = ui_window(window);
    if ui_window.is_null() {
        return 0.0;
    }
    // SAFETY: called on the main thread with a live window.
    let (frame, bounds, screen): (CGRect, CGRect, CGRect) = unsafe {
        let screen: *mut AnyObject = msg_send![class!(UIScreen), mainScreen];
        let space: *mut AnyObject = msg_send![screen, coordinateSpace];
        (msg_send![ui_window, convertRect: keyboard, fromCoordinateSpace: space], msg_send![ui_window, bounds], msg_send![screen, bounds])
    };
    let docked = keyboard.origin.y + keyboard.size.height >= screen.size.height - 1.0 && keyboard.size.width >= screen.size.width - 1.0;
    if docked { (bounds.size.height - frame.origin.y).clamp(0.0, bounds.size.height) } else { 0.0 }
}

/// `UIEdgeInsets`.
#[repr(C)]
struct EdgeInsets {
    top: f64,
    left: f64,
    bottom: f64,
    right: f64,
}
// SAFETY: four `CGFloat`s, as UIKit declares it.
unsafe impl objc2::Encode for EdgeInsets {
    const ENCODING: objc2::Encoding = objc2::Encoding::Struct("UIEdgeInsets", &[f64::ENCODING, f64::ENCODING, f64::ENCODING, f64::ENCODING]);
}
/// What the system covers at the edges of the window. winit turns it to the
/// coordinates of the screen, which lie on their side on a folding iPhone.
pub fn safe_area(window: &Window) -> Insets {
    let ui_window = ui_window(window);
    if ui_window.is_null() {
        return Insets::ZERO;
    }
    // SAFETY: called on the main thread with a live window.
    let i: EdgeInsets = unsafe { msg_send![ui_window, safeAreaInsets] };
    Insets::new(i.left, i.top, i.right, i.bottom)
}

/// How much room the system says the window has, and whether this is an iPad.
pub fn size_classes(window: &Window) -> (SizeClasses, bool) {
    let ui_window = ui_window(window);
    if ui_window.is_null() {
        return (SizeClasses { horizontal: UserInterfaceSizeClass::Compact, vertical: UserInterfaceSizeClass::Regular }, false);
    }
    // SAFETY: called on the main thread with a live window, which always has traits.
    let (across, down, idiom): (isize, isize, isize) = unsafe {
        let traits: *mut AnyObject = msg_send![ui_window, traitCollection];
        (msg_send![traits, horizontalSizeClass], msg_send![traits, verticalSizeClass], msg_send![traits, userInterfaceIdiom])
    };
    // UIUserInterfaceSizeClass: compact is 1, regular is 2.
    let class = |c: isize| if c == 1 { UserInterfaceSizeClass::Compact } else { UserInterfaceSizeClass::Regular };
    (SizeClasses { horizontal: if across == 0 { UserInterfaceSizeClass::Compact } else { class(across) }, vertical: class(down) }, idiom == 1)
}

/// Two of UIKit's protocols, which the delegate has to have by name.
// A class may say that it has one if its methods have the right signatures.
#[allow(clippy::missing_safety_doc)]
mod protocols {
    objc2::extern_protocol!(
        #[name = "UISceneDelegate"]
        pub unsafe trait UISceneDelegate {}
    );
    objc2::extern_protocol!(
        #[name = "UIWindowSceneDelegate"]
        pub unsafe trait UIWindowSceneDelegate: UISceneDelegate {}
    );
}
use protocols::{UISceneDelegate, UIWindowSceneDelegate};

struct Ivars {
    window: RefCell<Option<Retained<AnyObject>>>,
}

thread_local! {
    /// Shown between the launch screen and winit's window, which comes later.
    /// The screen would be black meanwhile.
    static PLACEHOLDER: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and UIKit only uses
    // the delegate on the main thread.
    #[unsafe(super(NSObject))]
    #[name = "RustUISceneDelegate"]
    #[ivars = Ivars]
    struct SceneDelegate;

    impl SceneDelegate {
        #[unsafe(method_id(init))]
        fn init(this: Allocated<Self>) -> Option<Retained<Self>> {
            let this = this.set_ivars(Ivars { window: RefCell::new(None) });
            // SAFETY: NSObject's plain initializer.
            let this: Option<Retained<Self>> = unsafe { msg_send![super(this), init] };
            if let Some(this) = &this {
                // SAFETY: a constant of UIKit.
                this.observe("keyboardWillChangeFrame", unsafe { UIKeyboardWillChangeFrameNotification });
            }
            this
        }

        #[unsafe(method(keyboardWillChangeFrame:))]
        fn keyboard_will_change_frame(&self, notification: &AnyObject) {
            // SAFETY: this notification's userInfo holds an NSValue with the
            // keyboard's CGRect in screen coordinates.
            unsafe {
                let info: *mut AnyObject = msg_send![notification, userInfo];
                let value: *mut AnyObject = msg_send![info, objectForKey: UIKeyboardFrameEndUserInfoKey];
                if value.is_null() {
                    return;
                }
                KEYBOARD.set(msg_send![value, CGRectValue]);
            }
        }
    }

    // The life of the app's only scene.
    impl SceneDelegate {
        #[unsafe(method(sceneDidBecomeActive:))]
        fn did_become_active(&self, _: &AnyObject) {
            // Settings may have been changed in the system's app for them.
            rustui_core::storage::reload();
            enter(ScenePhase::Active);
        }
        #[unsafe(method(sceneWillResignActive:))]
        fn will_resign_active(&self, _: &AnyObject) {
            enter(ScenePhase::Inactive);
        }
        #[unsafe(method(sceneWillEnterForeground:))]
        fn will_enter_foreground(&self, _: &AnyObject) {
            enter(ScenePhase::Inactive);
        }
        #[unsafe(method(sceneDidEnterBackground:))]
        fn did_enter_background(&self, _: &AnyObject) {
            enter(ScenePhase::Background);
        }
        #[unsafe(method_id(stateRestorationActivityForScene:))]
        fn state_restoration(&self, _: &AnyObject) -> Option<Retained<AnyObject>> {
            storage::scene_activity()
        }
    }

    // Links that open the app while it runs: of its own scheme, and universal ones.
    impl SceneDelegate {
        #[unsafe(method(scene:openURLContexts:))]
        fn open_urls(&self, _: &AnyObject, contexts: *mut AnyObject) {
            // SAFETY: UIKit passes a set of UIOpenURLContext.
            unsafe { open_contexts(contexts) }
        }
        #[unsafe(method(scene:continueUserActivity:))]
        fn continue_activity(&self, _: &AnyObject, activity: *mut AnyObject) {
            // SAFETY: UIKit passes an NSUserActivity.
            unsafe { open_activity(activity) }
        }
    }

    unsafe impl UISceneDelegate for SceneDelegate {}
    unsafe impl UIWindowSceneDelegate for SceneDelegate {}

    impl SceneDelegate {
        #[unsafe(method(scene:willConnectToSession:options:))]
        fn will_connect(&self, scene: &AnyObject, _: &AnyObject, options: &AnyObject) {
            // Links that started the app.
            // SAFETY: UIKit passes the connection options of the scene.
            unsafe {
                open_contexts(msg_send![options, URLContexts]);
                let activities: *mut AnyObject = msg_send![options, userActivities];
                each(activities, |a| open_activity(a));
                LAUNCH_NOTIFICATION.set(msg_send![options, notificationResponse]);
            }
            // SAFETY: called on the main thread with the app's window scene.
            let window = unsafe {
                let window: Allocated<AnyObject> = msg_send![class!(UIWindow), alloc];
                let window: Retained<AnyObject> = msg_send![window, initWithWindowScene: scene];
                let color: *mut AnyObject = msg_send![class!(UIColor), systemBackgroundColor];
                let _: () = msg_send![&*window, setBackgroundColor: color];
                let _: () = msg_send![&*window, setHidden: false];
                window
            };
            PLACEHOLDER.set(Some(window));
        }
        #[unsafe(method_id(window))]
        fn window(&self) -> Option<Retained<AnyObject>> {
            self.ivars().window.borrow().clone()
        }
        #[unsafe(method(setWindow:))]
        fn set_window(&self, window: Option<&AnyObject>) {
            // SAFETY: retaining a live object UIKit passed in.
            *self.ivars().window.borrow_mut() = window.and_then(|w| unsafe { Retained::retain(std::ptr::from_ref(w).cast_mut()) });
        }
    }
);

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    static UIKeyboardWillChangeFrameNotification: *const AnyObject;
    static UIKeyboardFrameEndUserInfoKey: *const AnyObject;
}

thread_local! {
    /// The UNNotificationResponse that started the app.
    static LAUNCH_NOTIFICATION: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}
/// What the user did with a notification while the app was not running, once.
pub fn take_launch_notification() -> Option<Retained<AnyObject>> {
    LAUNCH_NOTIFICATION.take()
}

thread_local! {
    static HOST: RefCell<Weak<RefCell<Host>>> = const { RefCell::new(Weak::new()) };
}
/// Tells the host about the life of the app's scene.
pub fn watch_scene(host: &Rc<RefCell<Host>>) {
    HOST.set(Rc::downgrade(host));
}
/// # Safety
/// With an NSSet or null.
unsafe fn each(set: *mut AnyObject, f: impl Fn(*mut AnyObject)) {
    // SAFETY: as the caller says.
    unsafe {
        let Some(set) = set.as_ref() else { return };
        let all: Retained<AnyObject> = msg_send![set, allObjects];
        let count: usize = msg_send![&*all, count];
        (0..count).for_each(|i| f(msg_send![&*all, objectAtIndex: i]));
    }
}
/// # Safety
/// With an NSSet of UIOpenURLContext, or null.
unsafe fn open_contexts(contexts: *mut AnyObject) {
    // SAFETY: as the caller says.
    unsafe { each(contexts, |c| open(msg_send![c, URL])) }
}
/// # Safety
/// With an NSUserActivity.
unsafe fn open_activity(activity: *mut AnyObject) {
    // SAFETY: as the caller says. Only visits to web pages have an address.
    unsafe { open(msg_send![activity, webpageURL]) }
}
/// Hands an NSURL to the app, or does nothing with null.
///
/// # Safety
/// With an NSURL or null.
unsafe fn open(url: *mut AnyObject) {
    // SAFETY: as the caller says.
    let url = unsafe { url.as_ref().and_then(|u| crate::pasteboard::text(msg_send![u, absoluteString])) };
    let host = HOST.with_borrow(Weak::upgrade);
    if let (Some(url), Some(mut host)) = (url, host.as_ref().and_then(|h| h.try_borrow_mut().ok())) {
        host.open_url(url);
    }
}
fn enter(phase: ScenePhase) {
    let host = HOST.with_borrow(Weak::upgrade);
    // UIKit calls this between events, when nothing else uses the host.
    if let Some(mut host) = host.as_ref().and_then(|h| h.try_borrow_mut().ok()) {
        host.set_scene_phase(phase);
    }
}

impl SceneDelegate {
    /// Has a method with this name called for a notification.
    fn observe(&self, method: &str, name: *const AnyObject) {
        let method = std::ffi::CString::new(format!("{method}:")).expect("names have no zeros");
        // SAFETY: the callers name methods of this class that take a notification,
        // and the delegate lives as long as the app's only scene.
        unsafe {
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let _: () = msg_send![
                center,
                addObserver: self,
                selector: Sel::register(&method),
                name: name,
                object: std::ptr::null::<AnyObject>()
            ];
        }
    }
}

/// Makes the scene delegate known to the runtime, so `Info.plist` can name it.
pub fn register_classes() {
    let _ = SceneDelegate::class();
}

/// The app's only scene, or null.
fn scene() -> *mut AnyObject {
    // SAFETY: called on the main thread, after the app was made. Its set of scenes
    // may be empty, but is there.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
        let scenes: *mut AnyObject = msg_send![app, connectedScenes];
        msg_send![scenes, anyObject]
    }
}

thread_local! {
    /// What `-[UIWindow initWithFrame:]` does, while that is replaced.
    static INIT: Cell<Option<Imp>> = const { Cell::new(None) };
}
/// Has the window that `create` makes belong to the app's scene from the start.
///
/// winit makes one without a scene. iOS treats that as a window of an old app,
/// wherever it goes later: on an open iPhone Duo its safe area is that of
/// another orientation.
pub fn in_scene<R>(create: impl FnOnce() -> R) -> R {
    extern "C-unwind" fn init(this: *mut AnyObject, _: Sel, frame: CGRect) -> *mut AnyObject {
        // Whatever is called from here gets the real one.
        restore();
        let scene = scene();
        // SAFETY: a UIWindow that has just been allocated is initialised once,
        // on the main thread.
        unsafe {
            if scene.is_null() {
                return msg_send![this, initWithFrame: frame];
            }
            let window: *mut AnyObject = msg_send![this, initWithWindowScene: scene];
            let _: () = msg_send![window, setFrame: frame];
            window
        }
    }
    fn restore() {
        if let (Some(old), Some(method)) = (INIT.take(), class!(UIWindow).instance_method(sel!(initWithFrame:))) {
            // SAFETY: this is the implementation that was there before.
            unsafe { method.set_implementation(old) };
        }
    }
    let find = |class: &'static AnyClass| class.instance_method(sel!(initWithFrame:));
    let own = find(class!(UIWindow)).filter(|m| !find(class!(UIView)).is_some_and(|v| std::ptr::eq(*m, v)));
    if let Some(method) = own {
        let new: extern "C-unwind" fn(*mut AnyObject, Sel, CGRect) -> *mut AnyObject = init;
        // SAFETY: the function has the signature of the method, and only the
        // main thread makes windows.
        INIT.set(Some(unsafe {
            method.set_implementation(std::mem::transmute::<extern "C-unwind" fn(*mut AnyObject, Sel, CGRect) -> *mut AnyObject, Imp>(new))
        }));
    }
    let made = create();
    restore();
    made
}

/// Moves the window winit created into the app's scene, if it is not there yet,
/// without which iOS does not show it.
pub fn attach_to_scene(window: &Window) {
    let ui_window = ui_window(window);
    // SAFETY: called on the main thread; the window is null or live.
    unsafe {
        let scene = scene();
        storage::restore_scene(scene);
        if !ui_window.is_null() && !scene.is_null() {
            let current: *mut AnyObject = msg_send![ui_window, windowScene];
            if current != scene {
                let _: () = msg_send![ui_window, setWindowScene: scene];
            }
        }
    }
}

/// Lets the window be seen once it has something to show. Until the first frame
/// is drawn, that is the colour of the launch screen.
pub fn take_over_from_launch_screen(window: &Window) {
    PLACEHOLDER.take();
    let (view, ui_window) = (ui_view(window), ui_window(window));
    if view.is_null() || ui_window.is_null() {
        return;
    }
    // SAFETY: called on the main thread with a live view and window. A layer has no
    // list of others before there is one.
    unsafe {
        let color: *mut AnyObject = msg_send![class!(UIColor), systemBackgroundColor];
        let _: () = msg_send![ui_window, setBackgroundColor: color];
        let _: () = msg_send![view, setBackgroundColor: color];
        let layer: *mut AnyObject = msg_send![view, layer];
        let layers: *mut AnyObject = msg_send![layer, sublayers];
        let drawn: *mut AnyObject = layers.as_ref().map_or(std::ptr::null_mut(), |l| msg_send![l, firstObject]);
        // The colour of the view, for the appearance the system is in.
        let color: *mut accessibility::CgColor = msg_send![layer, backgroundColor];
        if let Some(drawn) = drawn.as_ref() {
            let _: () = msg_send![drawn, setBackgroundColor: color];
        }
    }
}

/// Gives system UI over the app, such as the keyboard, the app's appearance.
pub fn set_window_style(window: &Window, scheme: ColorScheme) {
    // UIUserInterfaceStyle: light is 1, dark is 2.
    let style: isize = if scheme == ColorScheme::Dark { 2 } else { 1 };
    let ui_window = ui_window(window);
    if !ui_window.is_null() {
        // SAFETY: called on the main thread with a live window.
        unsafe { msg_send![ui_window, setOverrideUserInterfaceStyle: style] }
    }
}

/// The view winit created, or null.
fn ui_view(window: &Window) -> *mut AnyObject {
    let Ok(handle) = window.window_handle() else { return std::ptr::null_mut() };
    let RawWindowHandle::UiKit(handle) = handle.as_raw() else { return std::ptr::null_mut() };
    handle.ui_view.as_ptr().cast()
}
/// The UIWindow winit created, or null.
fn ui_window(window: &Window) -> *mut AnyObject {
    thread_local! {
        static LAST: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    }
    // SAFETY: called on the main thread with a view winit keeps alive, or null.
    let now: Option<Retained<AnyObject>> = unsafe { ui_view(window).as_ref().and_then(|v| msg_send![v, window]) };
    // UIKit takes the view out while something covers all of the screen.
    LAST.with_borrow_mut(|last| {
        if now.is_some() {
            *last = now;
        }
        last.as_ref().map_or(std::ptr::null_mut(), |w| Retained::as_ptr(w).cast_mut())
    })
}

/// Whether the clock has twelve hours: what is usual in the region, unless
/// Settings say otherwise.
pub fn twelve_hours() -> bool {
    use crate::pasteboard::{string, text};
    // SAFETY: class methods with the arguments that Foundation declares.
    let pattern = unsafe {
        let locale: *mut AnyObject = msg_send![class!(NSLocale), autoupdatingCurrentLocale];
        text(msg_send![class!(NSDateFormatter), dateFormatFromTemplate: string("j").as_deref(), options: 0usize, locale: locale])
    };
    // Such as "h a" and "HH".
    pattern.is_some_and(|p| p.contains(['a', 'h', 'K']))
}

/// The appearance the user has chosen in Settings.
pub fn color_scheme() -> ColorScheme {
    // SAFETY: called on the main thread; UIScreen always has a trait collection.
    let style: isize = unsafe {
        let screen: *mut AnyObject = msg_send![class!(UIScreen), mainScreen];
        let traits: *mut AnyObject = msg_send![screen, traitCollection];
        msg_send![traits, userInterfaceStyle]
    };
    if style == 2 { ColorScheme::Dark } else { ColorScheme::Light }
}

/// Plays what iPhones can. The others are for watches and trackpads, as in
/// SwiftUI.
pub fn feedback(kind: SensoryFeedback) {
    // UINotificationFeedbackType and UIImpactFeedbackStyle.
    let (notification, impact): (Option<isize>, Option<(isize, f64)>) = match kind {
        SensoryFeedback::Success => (Some(0), None),
        SensoryFeedback::Warning => (Some(1), None),
        SensoryFeedback::Error => (Some(2), None),
        SensoryFeedback::Selection => (None, None),
        SensoryFeedback::Impact(weight, intensity) => {
            let style = match weight {
                ImpactWeight::Light => 0,
                ImpactWeight::Medium => 1,
                ImpactWeight::Heavy => 2,
                ImpactWeight::Soft => 3,
                ImpactWeight::Rigid => 4,
            };
            (None, Some((style, intensity.clamp(0.0, 1.0))))
        }
        _ => return,
    };
    // SAFETY: called on the main thread. The generators are made and released
    // here, and the arguments are of the types that UIKit declares.
    unsafe {
        if let Some(kind) = notification {
            let generator: Retained<AnyObject> = msg_send![class!(UINotificationFeedbackGenerator), new];
            let _: () = msg_send![&*generator, notificationOccurred: kind];
        } else if let Some((style, intensity)) = impact {
            let generator: Allocated<AnyObject> = msg_send![class!(UIImpactFeedbackGenerator), alloc];
            let generator: Retained<AnyObject> = msg_send![generator, initWithStyle: style];
            let _: () = msg_send![&*generator, impactOccurredWithIntensity: intensity];
        } else {
            let generator: Retained<AnyObject> = msg_send![class!(UISelectionFeedbackGenerator), new];
            let _: () = msg_send![&*generator, selectionChanged];
        }
    }
}
