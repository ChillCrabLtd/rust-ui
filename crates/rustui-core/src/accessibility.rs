//! What is on screen, in words: the tree that VoiceOver reads, that UI tests
//! search, and that the audit checks.
//!
//! Nothing here runs until something asks [`Host::accessibility`]. Elements
//! then describe themselves the way they paint themselves, from the front
//! screen only, and with everything where it is once animations have ended.

use crate::editing::Editor;
use crate::element::*;
use crate::geometry::*;
use crate::host::Host;
use crate::resource::LocalizedStringResource;
use crate::scene::DrawOp;
use crate::state;
use crate::style::{Axis, DynamicTypeSize};
use crate::views::Scroller;
use std::cell::RefCell;
use std::rc::Rc;

pub use crate::element::Id;

/// What an element is and does, for [`accessibility_add_traits`].
///
/// [`accessibility_add_traits`]: crate::views::AccessibilityExt::accessibility_add_traits
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct AccessibilityTraits(u32);
macro_rules! traits {
    ($($(#[$doc:meta])* $name:ident = $bit:literal),* $(,)?) => {
        impl AccessibilityTraits { $($(#[$doc])* pub const $name: Self = Self(1 << $bit);)* }
        impl std::fmt::Debug for AccessibilityTraits {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                let names = [$((stringify!($name), Self::$name)),*];
                let own: Vec<&str> = names.iter().filter(|n| self.contains(n.1)).map(|n| n.0).collect();
                write!(f, "[{}]", own.join(" "))
            }
        }
    };
}
traits! {
    IS_BUTTON = 0, IS_HEADER = 1, IS_SELECTED = 2, IS_LINK = 3, IS_SEARCH_FIELD = 4, IS_IMAGE = 5, PLAYS_SOUND = 6, IS_KEYBOARD_KEY = 7,
    IS_STATIC_TEXT = 8, IS_SUMMARY_ELEMENT = 9, UPDATES_FREQUENTLY = 10, STARTS_MEDIA_SESSION = 11, ALLOWS_DIRECT_INTERACTION = 12,
    CAUSES_PAGE_TURN = 13, IS_MODAL = 14, IS_TOGGLE = 15, IS_TAB_BAR = 16,
    /// Cannot be used now, as with `.disabled(true)`.
    IS_DISABLED = 17,
}
impl AccessibilityTraits {
    /// Whether all of the other traits are among these.
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
    /// Adds traits.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }
    /// One bit for each, in the order of the constants.
    #[doc(hidden)]
    pub fn bits(self) -> u32 {
        self.0
    }
    /// Takes traits away.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}
impl std::ops::BitOr for AccessibilityTraits {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}
impl<const N: usize> From<[AccessibilityTraits; N]> for AccessibilityTraits {
    fn from(all: [AccessibilityTraits; N]) -> Self {
        all.into_iter().fold(Self::default(), |a, b| a | b)
    }
}

/// Which way an adjustable element is changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessibilityAdjustmentDirection {
    Increment,
    Decrement,
}

/// What a container is to someone who cannot see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContainerKind {
    /// Views that belong together.
    #[default]
    Group,
    /// Something that scrolls.
    Scroll,
    /// A screen, sheet or menu that hides what is behind it.
    Modal,
}

/// Something VoiceOver can stop at, or a container of such elements.
#[derive(Clone)]
pub struct AccessibilityNode {
    /// The same for as long as the view exists.
    pub id: Id,
    /// `None` for an element, which has no children.
    pub container: Option<ContainerKind>,
    /// In the window, wherever it is scrolled to.
    pub frame: Rect,
    /// Where to touch it, when that is not in the middle.
    pub point: Option<Point>,
    /// What VoiceOver says first.
    pub label: String,
    /// Such as what a field contains, or how far a slider is.
    pub value: String,
    /// What happens when it is used.
    pub hint: String,
    /// What tests call it; nobody hears it.
    pub identifier: String,
    /// What it is: a button, a header, chosen.
    pub traits: AccessibilityTraits,
    /// Whether what it opens and closes is open. The system says so itself.
    pub expanded: Option<bool>,
    /// What is in it, if it is a container.
    pub children: Vec<AccessibilityNode>,
    /// The text field that this is.
    pub field: Option<Rc<Editor>>,
    /// The view of the system that this is, which knows more.
    pub native: Option<u64>,
    pub(crate) activate: Option<Rc<dyn Fn()>>,
    pub(crate) adjust: Option<Rc<dyn Fn(AccessibilityAdjustmentDirection)>>,
    pub(crate) escape: Option<Rc<dyn Fn()>>,
    pub(crate) magic_tap: Option<Rc<dyn Fn()>>,
    pub(crate) actions: Vec<(String, Rc<dyn Fn()>)>,
    /// Told when VoiceOver comes and goes, and whether it is wanted here.
    pub(crate) focus: Vec<crate::editing::FocusLink>,
    /// The scroll views around it, outermost first, or the one that it is.
    pub(crate) scrollers: Vec<Scroller>,
    pub(crate) priority: f64,
}
impl AccessibilityNode {
    fn new(id: Id, frame: Rect) -> Self {
        AccessibilityNode {
            id,
            container: None,
            frame,
            point: None,
            label: String::new(),
            value: String::new(),
            hint: String::new(),
            identifier: String::new(),
            traits: AccessibilityTraits::default(),
            expanded: None,
            children: Vec::new(),
            field: None,
            native: None,
            activate: None,
            adjust: None,
            escape: None,
            magic_tap: None,
            actions: Vec::new(),
            focus: Vec::new(),
            scrollers: Vec::new(),
            priority: 0.0,
        }
    }
    /// Whether VoiceOver stops at it, and not only at what is in it.
    pub fn is_element(&self) -> bool {
        self.container.is_none()
    }
    /// Whether swiping up and down changes its value.
    pub fn is_adjustable(&self) -> bool {
        self.adjust.is_some()
    }
    /// Whether activating it does something without a touch.
    pub fn is_activatable(&self) -> bool {
        self.activate.is_some()
    }
    /// The part that is not scrolled out of sight.
    pub fn visible_frame(&self) -> Rect {
        self.scrollers.iter().fold(self.frame, |r, s| r.intersect(s.window()))
    }
    /// How far a scroll view is scrolled in points, and how far it can be.
    pub fn scroll_progress(&self) -> Option<(f64, f64)> {
        self.scrollers.last().filter(|_| self.container == Some(ContainerKind::Scroll)).map(Scroller::progress)
    }
    /// The names of its custom actions.
    pub fn actions(&self) -> impl Iterator<Item = &str> {
        self.actions.iter().map(|a| &a.0[..])
    }
    /// This and everything in it, in reading order.
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a AccessibilityNode)) {
        f(self);
        self.children.iter().for_each(|c| c.walk(f));
    }
    /// Calls `f` for every element in it, or for itself.
    pub(crate) fn each(&mut self, f: &mut dyn FnMut(&mut AccessibilityNode)) {
        if self.is_element() { f(self) } else { self.children.iter_mut().for_each(|c| c.each(f)) }
    }
    /// What differs when VoiceOver has to look at the screen again.
    fn same_place(&self, other: &Self) -> bool {
        (self.id, &self.label, self.traits, self.container) == (other.id, &other.label, other.traits, other.container)
            && (self.frame.origin().distance(other.frame.origin()) < 0.5 && (self.frame.size() - other.frame.size()).to_vec2().hypot() < 0.5)
            && self.children.len() == other.children.len()
            && self.children.iter().zip(&other.children).all(|(a, b)| a.same_place(b))
    }
}

/// Everything on screen as of one frame.
#[derive(Clone)]
pub struct AccessibilityTree {
    /// The outermost ones, in the order in which they are read.
    pub nodes: Vec<AccessibilityNode>,
    /// Which screen this is. It changes with the tab, the page and what is
    /// presented, and not with what happens on them.
    pub screen: Id,
}
impl AccessibilityTree {
    /// Visits every node, containers before what is in them.
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a AccessibilityNode)) {
        self.nodes.iter().for_each(|n| n.walk(f));
    }
    /// The elements in reading order, without the containers.
    pub fn elements(&self) -> Vec<&AccessibilityNode> {
        let mut out = Vec::new();
        self.walk(&mut |n| out.extend(n.is_element().then_some(n)));
        out
    }
    /// The node of a view, by its identity.
    pub fn node(&self, id: Id) -> Option<&AccessibilityNode> {
        self.find(|n| n.id == id)
    }
    /// The element with this identifier or, if there is none, this label. A
    /// button with several texts is also found by the first of them.
    pub fn element(&self, name: &str) -> Option<&AccessibilityNode> {
        let begins = |n: &AccessibilityNode| n.label.strip_prefix(name).is_some_and(|rest| rest.starts_with(", "));
        self.find(|n| n.identifier == name).or_else(|| self.find(|n| n.is_element() && n.label == name)).or_else(|| self.find(|n| n.is_element() && begins(n)))
    }
    fn find(&self, matches: impl Fn(&AccessibilityNode) -> bool) -> Option<&AccessibilityNode> {
        let mut found = None;
        self.walk(&mut |n| {
            if found.is_none() && matches(n) {
                found = Some(n);
            }
        });
        found
    }
    /// The container of a node, `None` at the top.
    pub fn parent(&self, id: Id) -> Option<Id> {
        self.find(|n| n.children.iter().any(|c| c.id == id)).map(|n| n.id)
    }
    /// Whether a screen reader can go on with what it knows from `other`.
    pub fn same_layout(&self, other: &Self) -> bool {
        self.nodes.len() == other.nodes.len() && self.nodes.iter().zip(&other.nodes).all(|(a, b)| a.same_place(b))
    }
    /// The element that an app wants VoiceOver to go to, and has not reached.
    pub fn wanted_focus(&self, focused: Option<Id>) -> Option<Id> {
        self.find(|n| Some(n.id) != focused && n.focus.iter().any(|l| (l.is_on)())).map(|n| n.id)
    }
}
/// One line for each node, indented like the tree.
/// One line, without what is inside a container.
impl std::fmt::Debug for AccessibilityNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.container {
            Some(kind) => write!(f, "{kind:?} {:?}", self.label)?,
            None => write!(f, "{:?} {:?}", self.label, self.traits)?,
        }
        for (name, text) in [("value", &self.value), ("hint", &self.hint), ("id", &self.identifier)] {
            if !text.is_empty() {
                write!(f, " {name}={text:?}")?;
            }
        }
        for a in self.actions() {
            write!(f, " action={a:?}")?;
        }
        let r = self.frame;
        write!(f, " ({:.0},{:.0} {:.0}x{:.0})", r.x0, r.y0, r.width(), r.height())
    }
}
/// A line for each element, those of a container further to the right.
impl std::fmt::Debug for AccessibilityTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fn line(n: &AccessibilityNode, depth: usize, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            writeln!(f, "{:depth$}{n:?}", "", depth = depth * 2)?;
            n.children.iter().try_for_each(|c| line(c, depth + 1, f))
        }
        self.nodes.iter().try_for_each(|n| line(n, 0, f))
    }
}

/// What the user has chosen in the system's settings, for [`Host`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessibilitySettings {
    /// The text size.
    pub dynamic_type_size: DynamicTypeSize,
    /// Fades instead of movement.
    pub reduce_motion: bool,
    /// Glass and materials let nothing through.
    pub reduce_transparency: bool,
    /// Stronger colours and lines around controls.
    pub increase_contrast: bool,
    /// All text is a little bolder.
    pub bold_text: bool,
    /// Whether VoiceOver, or something else that goes from element to element,
    /// is running.
    pub voice_over: bool,
}

/// Something a screen reader asks an element to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessibilityAction {
    Activate,
    Adjust(AccessibilityAdjustmentDirection),
    /// The two-finger scrub, which goes back or closes something.
    Escape,
    /// The two-finger double tap, for the most important thing there is to do.
    MagicTap,
    /// One of [`AccessibilityNode::actions`].
    Custom(usize),
    /// Scrolls by a page, `true` for forward, along either axis if none is given.
    ScrollPage(Option<Axis>, bool),
    /// Scrolls until the element is on screen.
    ScrollToVisible,
    /// VoiceOver has come to the element, or left it.
    Focus(bool),
}

/// Something to tell VoiceOver about.
#[derive(Clone, Debug, PartialEq)]
pub enum AccessibilityNotification {
    #[doc(hidden)]
    Says(LocalizedStringResource),
    /// Part of the screen is different now.
    LayoutChanged,
    /// A new screen has appeared.
    ScreenChanged,
}
thread_local! {
    static POSTED: RefCell<Vec<AccessibilityNotification>> = const { RefCell::new(Vec::new()) };
}
impl AccessibilityNotification {
    pub const LAYOUT_CHANGED: Self = Self::LayoutChanged;
    pub const SCREEN_CHANGED: Self = Self::ScreenChanged;
    /// Has VoiceOver say something that is not on screen:
    /// `AccessibilityNotification::Announcement("Saved").post()`.
    #[allow(non_snake_case)]
    pub fn Announcement(text: impl Into<LocalizedStringResource>) -> Self {
        Self::Says(text.into())
    }
    /// Says it now, if VoiceOver is running.
    pub fn post(self) {
        POSTED.with_borrow_mut(|p| p.push(self));
        state::request_repaint();
    }
}

/// How the views in an element become one, for `.accessibilityElement(children:)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccessibilityChildBehavior {
    /// The element says nothing about them.
    #[default]
    Ignore,
    /// They stay elements of their own, in a container.
    Contain,
    /// Their labels and actions are joined.
    Combine,
}
impl AccessibilityChildBehavior {
    pub const IGNORE: Self = Self::Ignore;
    pub const CONTAIN: Self = Self::Contain;
    pub const COMBINE: Self = Self::Combine;
}

/// Gathers what elements say about themselves.
pub(crate) struct AccessCx {
    transform: Affine,
    /// The size of the node being asked.
    pub size: Size,
    out: Vec<AccessibilityNode>,
    scrollers: Vec<Scroller>,
    screen: Id,
}
impl AccessCx {
    /// An element that takes the place of `n`, still without a label.
    pub fn element(&self, n: &Node) -> AccessibilityNode {
        self.element_at(n.id, Rect::from_origin_size(Point::ZERO, self.size))
    }
    /// An element in a part of the node being asked.
    pub fn element_at(&self, id: Id, area: Rect) -> AccessibilityNode {
        let mut e = AccessibilityNode::new(id, self.transform.transform_rect_bbox(area));
        e.scrollers.clone_from(&self.scrollers);
        e
    }
    pub fn push(&mut self, node: AccessibilityNode) {
        self.out.push(node);
    }
    /// Gathers the elements that `f` finds into a list of their own.
    pub fn collect(&mut self, f: impl FnOnce(&mut Self)) -> Vec<AccessibilityNode> {
        let outer = std::mem::take(&mut self.out);
        f(self);
        std::mem::replace(&mut self.out, outer)
    }
    /// Puts what `f` finds into a container.
    pub fn container(&mut self, n: &Node, kind: ContainerKind, f: impl FnOnce(&mut Self)) {
        let mut group = self.element(n);
        group.container = Some(kind);
        group.children = sorted(self.collect(f));
        self.out.push(group);
    }
    pub fn with_transform(&mut self, t: Affine, f: impl FnOnce(&mut Self)) {
        let outer = self.transform;
        self.transform *= t;
        f(self);
        self.transform = outer;
    }
    /// Remembers how to scroll to what `f` finds.
    pub fn with_scrollers<I: Iterator<Item = Scroller>>(&mut self, make: impl FnOnce(Affine) -> I, f: impl FnOnce(&mut Self)) {
        let around = self.scrollers.len();
        self.scrollers.extend(make(self.transform));
        f(self);
        self.scrollers.truncate(around);
    }
    /// Says that this is another screen than one with another `key`.
    pub fn screen(&mut self, key: impl std::hash::Hash) {
        self.screen = self.screen.child(key);
    }
}
/// Those with a higher priority come first; the rest stay as they are.
fn sorted(mut nodes: Vec<AccessibilityNode>) -> Vec<AccessibilityNode> {
    nodes.sort_by(|a, b| b.priority.total_cmp(&a.priority));
    nodes
}

/// Makes one element out of several, the way SwiftUI does for buttons and
/// `.accessibilityElement(children: .combine)`.
pub(crate) fn combine(mut into: AccessibilityNode, parts: Vec<AccessibilityNode>) -> AccessibilityNode {
    let mut all = Vec::new();
    for mut p in sorted(parts) {
        p.each(&mut |e| all.push(e.clone()));
    }
    let pictures = all.iter().filter(|e| e.traits.contains(AccessibilityTraits::IS_IMAGE)).count();
    if pictures < all.len() {
        all.retain(|e| !e.traits.contains(AccessibilityTraits::IS_IMAGE));
    }
    let several = all.len() > 1;
    let mut buttons = 0;
    for e in all {
        if e.activate.is_some() {
            into.actions.extend(e.activate.clone().filter(|_| several).map(|f| (e.label.clone(), f)));
            buttons += 1;
        }
        if buttons <= 1 || e.activate.is_none() {
            for (text, part) in [(&mut into.label, &e.label), (&mut into.value, &e.value), (&mut into.hint, &e.hint)] {
                if !text.is_empty() && !part.is_empty() {
                    text.push_str(", ");
                }
                text.push_str(part);
            }
            into.point = into.point.or(e.activate.as_ref().map(|_| e.point.unwrap_or(e.frame.center())));
        }
        if into.identifier.is_empty() {
            into.identifier = e.identifier;
        }
        into.traits.insert(e.traits);
        into.actions.extend(e.actions);
        into.focus.extend(e.focus);
        into.activate = into.activate.or(e.activate);
        into.adjust = into.adjust.or(e.adjust);
        into.escape = into.escape.or(e.escape);
        into.magic_tap = into.magic_tap.or(e.magic_tap);
        into.field = into.field.or(e.field);
    }
    if into.traits.contains(AccessibilityTraits::IS_BUTTON) {
        into.traits.remove(AccessibilityTraits::IS_STATIC_TEXT | AccessibilityTraits::IS_IMAGE);
    }
    into
}

impl Node {
    pub(crate) fn access(&self, cx: &mut AccessCx) {
        let outer = std::mem::replace(&mut cx.size, self.frame.size());
        cx.with_transform(Affine::translate(self.frame.origin().to_vec2()), |cx| self.el.access(self, cx));
        cx.size = outer;
    }
    pub(crate) fn access_children(&self, cx: &mut AccessCx) {
        let children = (0..self.children.len()).filter(|i| self.el.child_visible(self, *i));
        self.access_some(children, cx);
    }
    pub(crate) fn access_some(&self, children: impl IntoIterator<Item = usize>, cx: &mut AccessCx) {
        let mut data = Vec::new();
        self.el.animatable(&mut data);
        let inner = self.el.child_transform(self, self.frame.size(), &data);
        cx.with_transform(inner, |cx| children.into_iter().for_each(|i| self.children[i].access(cx)));
    }
}

impl Host {
    /// What is on screen as of the last frame. Asked for again before the next
    /// one, it is the same tree.
    pub fn accessibility(&mut self) -> Rc<AccessibilityTree> {
        if let Some(tree) = &self.accessibility {
            return tree.clone();
        }
        let mut cx = AccessCx { transform: Affine::IDENTITY, size: self.window, out: Vec::new(), scrollers: Vec::new(), screen: Id::ROOT };
        if let Some(root) = &self.tree {
            root.access(&mut cx);
        }
        let tree = Rc::new(AccessibilityTree { nodes: sorted(cx.out), screen: cx.screen });
        self.accessibility = Some(tree.clone());
        tree
    }

    /// Draws a line around an element, over the last frame, for systems whose
    /// screen reader has the app show where it is. Call it after each frame.
    pub fn outline(&mut self, id: Id, color: [f32; 4], width: f64) {
        const RADIUS: f64 = 2.0;
        let Some(area) = self.accessibility().node(id).map(AccessibilityNode::visible_frame).filter(|r| !r.is_zero_area()) else { return };
        self.draw_over(DrawOp::Stroke {
            path: area.inset(-width / 2.0).to_rounded_rect(RADIUS).to_path(0.1),
            style: kurbo::Stroke::new(width),
            brush: peniko::Color::new(color).into(),
            transform: Affine::IDENTITY,
        });
    }

    /// Does what a screen reader asks for. Returns `None` if there is nothing
    /// to do, and otherwise what to say about it, which may be nothing. Values
    /// that change because of it are up to date afterwards.
    pub fn perform(&mut self, id: Id, action: AccessibilityAction, time: f64) -> Option<String> {
        set_now(time);
        let tree = self.accessibility();
        let n = tree.node(id)?;
        let mut say = String::new();
        let run = |f: &Option<Rc<dyn Fn()>>| f.as_ref().map(|f| f());
        match action {
            AccessibilityAction::Activate => run(&n.activate)?,
            AccessibilityAction::Adjust(direction) => n.adjust.as_ref().map(|f| f(direction))?,
            AccessibilityAction::Escape if n.escape.is_none() => self.go_back(time).then_some(())?,
            AccessibilityAction::Escape => run(&n.escape)?,
            AccessibilityAction::MagicTap => run(&n.magic_tap)?,
            AccessibilityAction::Custom(i) => n.actions.get(i).map(|a| (a.1)())?,
            AccessibilityAction::ScrollPage(axis, forward) => {
                let (page, pages) = n.scrollers.iter().rev().find_map(|s| s.turn_page(axis, forward))?;
                say = crate::resource::spoken("Page {0} of {1}", &self.locale, &[&page.to_string(), &pages.to_string()]);
            }
            AccessibilityAction::ScrollToVisible => {
                n.scrollers.iter().rev().for_each(|s| s.show(n.frame));
            }
            AccessibilityAction::Focus(on) => n.focus.iter().filter(|l| (l.is_on)() != on).for_each(|l| (l.set)(on)),
        }
        self.settle();
        state::request_repaint();
        self.accessibility = None;
        Some(say)
    }

    /// Takes what the app wants VoiceOver to be told, with announcements in the
    /// language of the app.
    pub fn take_accessibility_notifications(&mut self) -> Vec<(AccessibilityNotification, String)> {
        let text = |n: &AccessibilityNotification| match n {
            AccessibilityNotification::Says(text) => text.resolve(&self.locale),
            _ => String::new(),
        };
        POSTED.take().into_iter().map(|n| (text(&n), n)).map(|(text, n)| (n, text)).collect()
    }
}

impl AccessibilityTree {
    /// The same for programs: a list of objects with the fields of a node, of
    /// which those without a value are left out.
    pub fn to_json(&self) -> String {
        fn text(s: &str, out: &mut String) {
            out.push('"');
            for c in s.chars() {
                match c {
                    '"' | '\\' => out.extend(['\\', c]),
                    c if (c as u32) < 0x20 => *out += &format!("\\u{:04x}", c as u32),
                    c => out.push(c),
                }
            }
            out.push('"');
        }
        fn list(nodes: &[AccessibilityNode], out: &mut String) {
            out.push('[');
            for (i, n) in nodes.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                let kind = n.container.map_or("element".into(), |k| format!("{k:?}").to_lowercase());
                *out += &format!("{{\"kind\":\"{kind}\"");
                for (name, value) in [("label", &n.label), ("value", &n.value), ("hint", &n.hint), ("identifier", &n.identifier)] {
                    if !value.is_empty() {
                        *out += &format!(",\"{name}\":");
                        text(value, out);
                    }
                }
                let traits = format!("{:?}", n.traits).trim_matches(['[', ']']).to_lowercase();
                for (name, all) in [("traits", traits.split_whitespace().collect::<Vec<_>>()), ("actions", n.actions().collect())] {
                    if !all.is_empty() {
                        *out += &format!(",\"{name}\":[");
                        for (i, one) in all.into_iter().enumerate() {
                            if i > 0 {
                                out.push(',');
                            }
                            text(one, out);
                        }
                        out.push(']');
                    }
                }
                let r = n.frame;
                *out += &format!(",\"frame\":[{:.1},{:.1},{:.1},{:.1}]", r.x0, r.y0, r.width(), r.height());
                if !n.children.is_empty() {
                    *out += ",\"children\":";
                    list(&n.children, out);
                }
                out.push('}');
            }
            out.push(']');
        }
        let mut out = String::new();
        list(&self.nodes, &mut out);
        out
    }
}
