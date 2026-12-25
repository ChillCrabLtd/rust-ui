//! The element tree: what views turn into, and how it is measured, painted and
//! hit tested.
//!
//! Views are throwaway descriptions. Building one produces [`Node`]s whose
//! [`Id`] is a hash of their structural position, so anything that must outlive
//! a rebuild (state, scroll offsets, running animations) is stored by id.

use crate::animation::{Animation, Transition};
use crate::env::Env;
use crate::geometry::*;
use crate::scene::{DrawOp, Scene};
use crate::state::{self, SlotId};
use crate::text::TextSystem;
use peniko::Brush;
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::Duration;

/// Structural identity.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Id(u64);
impl Id {
    pub(crate) const ROOT: Id = Id(0x9E37_79B9_7F4A_7C15);
    pub(crate) fn child(self, key: impl Hash) -> Id {
        let mut h = DefaultHasher::new();
        self.0.hash(&mut h);
        key.hash(&mut h);
        Id(h.finish())
    }
}

thread_local! {
    static NOW: Cell<f64> = const { Cell::new(0.0) };
    static FOCUS: Cell<Option<Id>> = const { Cell::new(None) };
}
/// Seconds since the host started, as of the current frame or event.
pub(crate) fn now() -> f64 {
    NOW.get()
}
pub(crate) fn set_now(t: f64) {
    NOW.set(t);
}
pub(crate) fn focus() -> Option<Id> {
    FOCUS.get()
}
pub(crate) fn set_focus(id: Option<Id>) {
    if FOCUS.replace(id) != id {
        state::invalidate();
    }
}

/// A scalar that moves to its target over time.
#[derive(Clone, Copy, Default)]
pub(crate) struct Tween {
    from: f64,
    pub to: f64,
    start: f64,
    animation: Option<Animation>,
}
impl Tween {
    pub fn at(value: f64) -> Self {
        Tween { from: value, to: value, start: 0.0, animation: None }
    }
    pub fn retarget(&mut self, to: f64, animation: Animation) {
        *self = Tween { from: self.value().0, to, start: now(), animation: Some(animation) };
    }
    /// The current value and whether it is still moving.
    pub fn value(&self) -> (f64, bool) {
        let Some(a) = self.animation else { return (self.to, false) };
        let (p, done) = a.progress(Duration::from_secs_f64((now() - self.start).max(0.0)));
        if done { (self.to, false) } else { (self.from + (self.to - self.from) * p, true) }
    }
}

#[derive(Default)]
struct Entry {
    epoch: u64,
    states: Vec<SlotId>,
    locals: Vec<(TypeId, Rc<dyn Any>)>,
    on_disappear: Option<Rc<dyn Fn()>>,
}

/// In-flight animation of one node's frame and visual attributes.
struct Presentation {
    from: Rect,
    from_data: Vec<f64>,
    start: f64,
    animation: Animation,
    /// Set while the node is being inserted.
    transition: Option<Transition>,
}

struct Target {
    frame: Rect,
    data: Vec<f64>,
}

struct Ghost {
    node: Node,
    transform: Affine,
    start: f64,
    animation: Animation,
    transition: Transition,
}

pub type TextHandler = Rc<dyn Fn(TextEvent)>;

/// Keyboard input for the focused text field.
#[derive(Clone, Debug, PartialEq)]
pub enum TextEvent {
    Insert(String),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Submit,
}

/// Everything that persists between rebuilds, keyed by identity.
#[derive(Default)]
pub(crate) struct Store {
    entries: HashMap<Id, Entry>,
    epoch: u64,
    presentations: HashMap<Id, Presentation>,
    targets: HashMap<Id, Target>,
    ghosts: Vec<Ghost>,
    pub overlays: Vec<Node>,
    pub text_handlers: HashMap<Id, TextHandler>,
    pub callbacks: Vec<Rc<dyn Fn()>>,
    pub preferred_scheme: Option<crate::style::ColorScheme>,
}

impl Store {
    pub fn begin(&mut self) {
        self.epoch += 1;
        self.overlays.clear();
        self.text_handlers.clear();
        self.preferred_scheme = None;
    }
    /// Drops state whose identity was not seen since [`Store::begin`].
    pub fn sweep(&mut self) {
        let epoch = self.epoch;
        let mut released = Vec::new();
        let callbacks = &mut self.callbacks;
        self.entries.retain(|_, e| {
            if e.epoch == epoch {
                return true;
            }
            callbacks.extend(e.on_disappear.take());
            released.append(&mut e.states);
            false
        });
        released.into_iter().for_each(state::release);
        if focus().is_some_and(|f| !self.text_handlers.contains_key(&f)) {
            set_focus(None);
        }
    }
    fn entry(&mut self, id: Id) -> &mut Entry {
        let epoch = self.epoch;
        let e = self.entries.entry(id).or_default();
        e.epoch = epoch;
        e
    }
    fn local<T: 'static>(&mut self, id: Id, init: impl FnOnce() -> T) -> Rc<T> {
        let e = self.entry(id);
        let key = TypeId::of::<T>();
        if let Some((_, v)) = e.locals.iter().find(|(k, _)| *k == key) {
            return v.clone().downcast().expect("locals are keyed by type");
        }
        let v = Rc::new(init());
        e.locals.push((key, v.clone()));
        v
    }

    /// Compares the new tree with the last one, and starts animations for what
    /// moved, changed, appeared or disappeared.
    pub fn diff(&mut self, old: Option<Node>, new: &Node, animation: Option<Animation>) {
        let previous = std::mem::take(&mut self.targets);
        self.diff_node(new, animation, &previous, true);
        let Some(old) = old else { return };
        if animation.is_some() {
            self.collect_ghosts(old, Affine::IDENTITY, animation);
        }
        let live = &self.targets;
        self.presentations.retain(|id, _| live.contains_key(id));
    }

    fn diff_node(&mut self, n: &Node, animation: Option<Animation>, previous: &HashMap<Id, Target>, parent_existed: bool) {
        let animation = n.el.transaction().or(animation);
        let mut data = Vec::new();
        n.el.animatable(&mut data);
        let before = previous.get(&n.id);
        match (before, animation) {
            (Some(b), _) if b.frame == n.frame && b.data == data => {}
            (Some(b), Some(animation)) => {
                let (from, from_data, ..) = self.present(n.id, b.frame, &b.data);
                let p = Presentation { from, from_data, start: now(), animation, transition: None };
                self.presentations.insert(n.id, p);
            }
            (Some(_), None) => {
                self.presentations.remove(&n.id);
            }
            (None, Some(animation)) if parent_existed => {
                let transition = Some(n.transition().unwrap_or(Transition::OPACITY));
                let p = Presentation { from: n.frame, from_data: data.clone(), start: now(), animation, transition };
                self.presentations.insert(n.id, p);
            }
            (None, _) => {}
        }
        let existed = before.is_some() && n.el.allows_transition();
        self.targets.insert(n.id, Target { frame: n.frame, data });
        for c in &n.children {
            self.diff_node(c, animation, previous, existed);
        }
    }

    fn collect_ghosts(&mut self, old: Node, parent: Affine, animation: Option<Animation>) {
        let animation = old.el.transaction().or(animation);
        if !old.el.allows_transition() {
            return;
        }
        let transform = parent * Affine::translate(old.frame.origin().to_vec2());
        if self.targets.contains_key(&old.id) {
            let inner = transform * old.el.child_transform(&old, old.frame.size(), &[]);
            for c in old.children {
                self.collect_ghosts(c, inner, animation);
            }
        } else if let Some(animation) = animation {
            let transition = old.transition().unwrap_or(Transition::OPACITY);
            self.ghosts.push(Ghost { node: old, transform: parent, start: now(), animation, transition });
        }
    }

    /// The frame and attributes to show right now, plus a pending transition.
    fn present(&self, id: Id, frame: Rect, data: &[f64]) -> (Rect, Vec<f64>, Option<(Transition, f64)>, bool) {
        let Some(p) = self.presentations.get(&id) else { return (frame, data.to_vec(), None, true) };
        let (t, done) = p.animation.progress(Duration::from_secs_f64((now() - p.start).max(0.0)));
        if done {
            return (frame, data.to_vec(), None, true);
        }
        let mix = |a: f64, b: f64| a + (b - a) * t;
        let shown = Rect::new(mix(p.from.x0, frame.x0), mix(p.from.y0, frame.y0), mix(p.from.x1, frame.x1), mix(p.from.y1, frame.y1));
        let data = if p.from_data.len() == data.len() { p.from_data.iter().zip(data).map(|(a, b)| mix(*a, *b)).collect() } else { data.to_vec() };
        (shown, data, p.transition.map(|k| (k, t)), false)
    }
}

/// One element placed in the tree.
pub struct Node {
    pub(crate) id: Id,
    pub(crate) el: Rc<dyn Element>,
    pub(crate) children: Vec<Node>,
    /// Relative to the parent.
    pub(crate) frame: Rect,
    sizes: RefCell<Vec<(Proposal, Size)>>,
}

impl Node {
    pub(crate) fn new(id: Id, el: impl Element, children: Vec<Node>) -> Self {
        Self::shared(id, Rc::new(el), children)
    }
    pub(crate) fn shared(id: Id, el: Rc<dyn Element>, children: Vec<Node>) -> Self {
        Node { id, el, children, frame: Rect::ZERO, sizes: RefCell::default() }
    }

    pub fn measure(&self, p: Proposal, cx: &mut LayoutCx) -> Size {
        if let Some((_, s)) = self.sizes.borrow().iter().find(|(q, _)| *q == p) {
            return *s;
        }
        let size = self.el.measure(self, p, cx);
        debug_assert!(!size.width.is_nan() && !size.height.is_nan(), "layout produced NaN");
        self.sizes.borrow_mut().push((p, size));
        size
    }

    /// Gives the node its final position; its size is its answer to `p`.
    pub fn place(&mut self, at: Point, p: Proposal, cx: &mut LayoutCx) {
        let size = self.measure(p, cx);
        self.frame = Rect::from_origin_size(at, size);
        let origin = cx.origin;
        cx.origin += at.to_vec2();
        self.el.clone().place(self, size, p, cx);
        cx.origin = origin;
    }

    pub(crate) fn priority(&self) -> f64 {
        self.el.priority().unwrap_or_else(|| match &self.children[..] {
            [only] if self.el.is_modifier() => only.priority(),
            _ => 0.0,
        })
    }

    pub(crate) fn first_baseline(&self, size: Size, cx: &mut LayoutCx) -> f64 {
        self.el.first_baseline(self, size, cx)
    }

    pub(crate) fn bar_slot(&self) -> Option<crate::views::Slot> {
        self.el.bar_slot()
    }
    pub(crate) fn wears_glass(&self) -> bool {
        self.el.wears_glass() || matches!(&self.children[..], [first, ..] if self.el.is_modifier() && first.wears_glass())
    }

    fn transition(&self) -> Option<Transition> {
        self.el.transition().or_else(|| match &self.children[..] {
            [first, ..] if self.el.is_modifier() => first.transition(),
            _ => None,
        })
    }

    pub(crate) fn paint(&self, cx: &mut PaintCx) {
        let mut data = Vec::new();
        self.el.animatable(&mut data);
        let (frame, data, transition, settled) = cx.store.present(self.id, self.frame, &data);
        cx.animating |= !settled;
        let saved = cx.transform;
        cx.transform *= Affine::translate(frame.origin().to_vec2());
        let visible = cx.is_visible(Rect::from_origin_size(Point::ZERO, frame.size()));
        if visible {
            let layers = match transition {
                Some((t, progress)) => cx.push_transition(t, progress, frame.size()),
                None => 0,
            };
            let outer = (std::mem::replace(&mut cx.size, frame.size()), std::mem::replace(&mut cx.data, data));
            self.el.clone().paint(self, cx);
            (cx.size, cx.data) = outer;
            (0..layers).for_each(|_| cx.pop());
        }
        cx.transform = saved;
    }

    pub(crate) fn paint_children(&self, cx: &mut PaintCx) {
        for (i, c) in self.children.iter().enumerate() {
            if self.el.child_visible(self, i) {
                c.paint(cx);
            }
        }
    }

    /// Collects the gestures under `p`, innermost first. `p` and `to_window`
    /// are in the parent's space.
    pub(crate) fn hit(&self, p: Point, to_window: Affine, out: &mut Vec<Hit>) -> bool {
        if self.el.ignores_hits() {
            return false;
        }
        let to_window = to_window * Affine::translate(self.frame.origin().to_vec2());
        let local = p - self.frame.origin().to_vec2();
        let bounds = Rect::from_origin_size(Point::ZERO, self.frame.size());
        let inside = bounds.contains(local);
        if self.el.clips_hits() && !inside {
            return false;
        }
        let mut data = Vec::new();
        self.el.animatable(&mut data);
        let inner = self.el.child_transform(self, self.frame.size(), &data);
        let inner_point = inner.inverse() * local;
        let count = self.children.len();
        // Front to back.
        let child = (0..count)
            .map(|i| if self.el.first_child_in_front() { i } else { count - 1 - i })
            .filter(|i| self.el.child_visible(self, *i))
            .any(|i| self.children[i].hit(inner_point, to_window * inner, out));
        if !child && inside && self.el.forwards_hits() {
            // A tap beside the content of a list row still activates the row.
            self.first_gesture(to_window * Affine::translate(-self.frame.origin().to_vec2()), out);
        }
        let gesture = self.el.gesture(self);
        if !child && !(inside && (gesture.is_some() || self.el.is_opaque())) {
            return !out.is_empty() && inside;
        }
        if let Some(gesture) = gesture {
            out.push(Hit { id: self.id, gesture, to_local: to_window.inverse() });
        }
        true
    }

    /// The back action of the frontmost, innermost view that has one.
    pub(crate) fn back(&self) -> Option<Rc<dyn Fn()>> {
        let visible = (0..self.children.len()).rev().filter(|i| self.el.child_visible(self, *i));
        visible.map(|i| &self.children[i]).find_map(Node::back).or_else(|| self.el.back())
    }

    fn first_gesture(&self, to_window: Affine, out: &mut Vec<Hit>) -> bool {
        if self.el.ignores_hits() {
            return false;
        }
        let to_window = to_window * Affine::translate(self.frame.origin().to_vec2());
        if let Some(gesture) = self.el.gesture(self).filter(|g| g.fills_row) {
            out.push(Hit { id: self.id, gesture, to_local: to_window.inverse() });
            return true;
        }
        self.children.iter().any(|c| c.first_gesture(to_window, out))
    }

    #[cfg(test)]
    pub(crate) fn walk(&self, origin: Vec2, f: &mut dyn FnMut(&Node, Rect)) {
        let frame = self.frame + origin;
        f(self, frame);
        let inner = self.el.child_transform(self, self.frame.size(), &[]).translation();
        for (i, c) in self.children.iter().enumerate() {
            if self.el.child_visible(self, i) {
                c.walk(frame.origin().to_vec2() + inner, f);
            }
        }
    }
}

pub(crate) struct Hit {
    pub id: Id,
    pub gesture: Gesture,
    pub to_local: Affine,
}

/// State of a drag, in the coordinates of the view that receives it.
#[derive(Clone, Copy, Debug)]
pub struct DragValue {
    pub start_location: Point,
    pub location: Point,
    pub translation: Vec2,
    /// Points per second.
    pub velocity: Vec2,
}

#[derive(Clone)]
pub(crate) struct Drag {
    /// `None` accepts movement in any direction.
    pub axis: Option<crate::style::Axis>,
    pub min_distance: f64,
    /// Only starts within this distance of the leading edge.
    pub leading_edge: Option<f64>,
    pub changed: Rc<dyn Fn(DragValue)>,
    pub ended: Rc<dyn Fn(DragValue)>,
}

#[derive(Clone, Default)]
pub(crate) struct Gesture {
    pub tap: Option<Rc<dyn Fn(Point)>>,
    pub tap_count: u32,
    pub long_press: Option<(f64, Rc<dyn Fn()>)>,
    /// Told when the pointer goes down on and leaves or releases the view.
    pub press: Option<Rc<dyn Fn(bool)>>,
    /// Told about any touch in the view, whatever gesture ends up winning.
    pub touch_down: Option<Rc<dyn Fn()>>,
    /// Follows the pointer from when it goes down until it lifts (`None`),
    /// whatever gesture ends up winning.
    pub track: Option<Rc<dyn Fn(Option<Point>)>>,
    pub drag: Option<Drag>,
    pub wheel: Option<Rc<dyn Fn(Vec2)>>,
    pub fills_row: bool,
    /// Taps here keep the keyboard open.
    pub keeps_focus: bool,
}

/// Behaviour of a node. Every method has the default a wrapper around a single
/// child wants.
#[allow(unused_variables)]
pub(crate) trait Element: 'static {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        n.children.iter().map(|c| c.measure(p, cx)).fold(Size::ZERO, |a, b| Size::new(a.width.max(b.width), a.height.max(b.height)))
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        for c in &mut n.children {
            c.place(Point::ZERO, p, cx);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let inner = self.child_transform(n, cx.size, &cx.data);
        cx.with_transform(inner, |cx| n.paint_children(cx));
    }
    /// Maps child space to this node's space, for painting and hit testing.
    fn child_transform(&self, n: &Node, size: Size, data: &[f64]) -> Affine {
        Affine::IDENTITY
    }
    fn child_visible(&self, n: &Node, index: usize) -> bool {
        true
    }
    fn first_baseline(&self, n: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        match n.children.first() {
            Some(c) => {
                let s = c.measure(Proposal::exact(size), cx);
                c.first_baseline(s, cx)
            }
            None => size.height,
        }
    }
    /// Appends the attributes that animate when they change.
    fn animatable(&self, out: &mut Vec<f64>) {}
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        None
    }
    /// Blocks touches from reaching what is behind.
    fn is_opaque(&self) -> bool {
        false
    }
    /// Whether children are painted in reverse, so touches reach the first one first.
    fn first_child_in_front(&self) -> bool {
        false
    }
    fn ignores_hits(&self) -> bool {
        false
    }
    fn clips_hits(&self) -> bool {
        false
    }
    fn forwards_hits(&self) -> bool {
        false
    }
    /// Wraps exactly one child and forwards its layout traits.
    fn is_modifier(&self) -> bool {
        false
    }
    fn priority(&self) -> Option<f64> {
        None
    }
    /// What the system's back button does while this is on screen.
    fn back(&self) -> Option<Rc<dyn Fn()>> {
        None
    }
    /// Whether the view is a piece of glass of its own, which bars leave alone.
    fn wears_glass(&self) -> bool {
        false
    }
    /// Where a toolbar puts the view.
    fn bar_slot(&self) -> Option<crate::views::Slot> {
        None
    }
    fn is_spacer(&self) -> bool {
        false
    }
    /// Whether a group of list rows has a header and a footer.
    fn section(&self) -> Option<(bool, bool)> {
        None
    }
    fn transition(&self) -> Option<Transition> {
        None
    }
    fn transaction(&self) -> Option<Animation> {
        None
    }
    /// False for containers that run their own insertion and removal effects.
    fn allows_transition(&self) -> bool {
        true
    }
}

/// Context for building views into nodes.
pub struct BuildCx<'a> {
    pub(crate) store: &'a mut Store,
    pub(crate) id: Id,
    pub(crate) env: Rc<Env>,
    pub(crate) out: Vec<Node>,
}

impl BuildCx<'_> {
    pub(crate) fn push(&mut self, el: impl Element, children: Vec<Node>) {
        let id = self.id;
        self.out.push(Node::new(id, el, children));
    }

    /// Runs `f` under the identity `key` below the current one.
    pub(crate) fn scope<R>(&mut self, key: impl Hash, f: impl FnOnce(&mut Self) -> R) -> R {
        let inner = self.id.child(key);
        let id = std::mem::replace(&mut self.id, inner);
        let result = f(self);
        self.id = id;
        result
    }

    /// Builds into a separate list, in a child scope.
    pub(crate) fn collect(&mut self, key: impl Hash, f: impl FnOnce(&mut Self)) -> Vec<Node> {
        let outer = std::mem::take(&mut self.out);
        self.scope(key, f);
        std::mem::replace(&mut self.out, outer)
    }

    pub(crate) fn with_env<R>(&mut self, change: impl FnOnce(&mut Env), f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = self.env.clone();
        change(Rc::make_mut(&mut self.env));
        let result = f(self);
        self.env = outer;
        result
    }

    /// A value that persists for as long as the current identity.
    pub(crate) fn local<T: 'static>(&mut self, init: impl FnOnce() -> T) -> Rc<T> {
        self.store.local(self.id, init)
    }

    /// State owned by a built-in view, stored like that of `#[state]` fields.
    pub(crate) fn state<T: 'static>(&mut self, initial: T) -> state::State<T> {
        self.scope("own state", |cx| {
            let mut s = state::State::new(initial);
            let id = cx.id;
            s.connect(&mut cx.store.entry(id).states, 0);
            s
        })
    }

    /// True the first time the current identity is seen.
    pub(crate) fn first_appearance(&mut self) -> bool {
        struct Seen(Cell<bool>);
        !self.local(|| Seen(Cell::new(false))).0.replace(true)
    }

    pub(crate) fn on_disappear(&mut self, f: Rc<dyn Fn()>) {
        let id = self.id;
        self.store.entry(id).on_disappear = Some(f);
    }
}

/// Connects the property wrappers of a view to their storage. Used by the code
/// `#[view]` generates.
pub struct BindCx<'a, 'b> {
    cx: &'a mut BuildCx<'b>,
    next: usize,
}
impl<'a, 'b> BindCx<'a, 'b> {
    pub(crate) fn new(cx: &'a mut BuildCx<'b>) -> Self {
        BindCx { cx, next: 0 }
    }
    pub fn state<T: 'static>(&mut self, state: &mut crate::state::State<T>) {
        let id = self.cx.id;
        state.connect(&mut self.cx.store.entry(id).states, self.next);
        self.next += 1;
    }
    pub fn environment<T: 'static>(&mut self, value: &mut crate::state::Environment<T>) {
        value.value = self.cx.env.custom::<T>();
    }
}

/// Context for measuring and placing nodes.
pub struct LayoutCx<'a> {
    pub(crate) store: &'a mut Store,
    pub(crate) text: &'a mut TextSystem,
    /// Window position of the node being placed.
    pub(crate) origin: Point,
    /// Window area free of system UI and bars.
    pub(crate) safe: Rect,
    /// Window area `ignores_safe_area` may extend into.
    pub(crate) full: Rect,
    /// How far the on-screen keyboard has raised the bottom of `safe`.
    pub(crate) keyboard: f64,
}

impl LayoutCx<'_> {
    /// Builds a view during layout, for containers whose content depends on size.
    pub(crate) fn build(&mut self, id: Id, env: &Rc<Env>, f: impl FnOnce(&mut BuildCx)) -> Vec<Node> {
        let mut cx = BuildCx { store: self.store, id, env: env.clone(), out: Vec::new() };
        f(&mut cx);
        cx.out
    }

    /// How far a frame that touches the safe area's edges may extend past them.
    pub(crate) fn overflow(&self, size: Size, edges: Edge) -> Insets {
        let f = Rect::from_origin_size(self.origin, size);
        let near = |a: f64, b: f64| (a - b).abs() < 0.5;
        let grow = |edge, touches: bool, by: f64| if edges.contains(edge) && touches { by.max(0.0) } else { 0.0 };
        Insets::new(
            grow(Edge::LEADING, near(f.x0, self.safe.x0), self.safe.x0 - self.full.x0),
            grow(Edge::TOP, near(f.y0, self.safe.y0), self.safe.y0 - self.full.y0),
            grow(Edge::TRAILING, near(f.x1, self.safe.x1), self.full.x1 - self.safe.x1),
            grow(Edge::BOTTOM, near(f.y1, self.safe.y1), self.full.y1 - self.safe.y1),
        )
    }

    pub(crate) fn with_safe<R>(&mut self, safe: Rect, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = std::mem::replace(&mut self.safe, safe);
        let result = f(self);
        self.safe = outer;
        result
    }
}

/// Context for painting nodes into a [`Scene`].
pub struct PaintCx<'a> {
    pub(crate) store: &'a Store,
    pub(crate) text: &'a mut TextSystem,
    pub(crate) scene: &'a mut Scene,
    pub(crate) transform: Affine,
    /// Visible window area.
    pub(crate) clip: Rect,
    /// The clip and opacity to return to as layers end.
    layers: Vec<(Rect, f64)>,
    /// Product of the opacity layers around the node.
    pub(crate) alpha: f64,
    pub(crate) gathering: crate::views::Gathering,
    /// The size being shown, which differs from the layout size mid-animation.
    pub(crate) size: Size,
    /// Current values of [`Element::animatable`].
    pub(crate) data: Vec<f64>,
    pub(crate) animating: bool,
    /// Earliest time something changes by itself, for blinking and the like.
    pub(crate) wake: Option<f64>,
}

impl<'a> PaintCx<'a> {
    pub(crate) fn new(store: &'a Store, text: &'a mut TextSystem, scene: &'a mut Scene, window: Size) -> Self {
        PaintCx {
            store,
            text,
            scene,
            transform: Affine::IDENTITY,
            clip: Rect::from_origin_size(Point::ZERO, window),
            layers: Vec::new(),
            alpha: 1.0,
            gathering: crate::views::Gathering::Off,
            size: window,
            data: Vec::new(),
            animating: false,
            wake: None,
        }
    }
    pub(crate) fn wake_at(&mut self, t: f64) {
        self.wake = Some(self.wake.map_or(t, |w| w.min(t)));
    }
    pub(crate) fn bounds(&self) -> Rect {
        Rect::from_origin_size(Point::ZERO, self.size)
    }
    /// Conservative: leaves room for shadows and other overflow.
    pub(crate) fn is_visible(&self, r: Rect) -> bool {
        let r = self.transform.transform_rect_bbox(r).inflate(64.0, 64.0);
        r.x0 < self.clip.x1 && r.x1 > self.clip.x0 && r.y0 < self.clip.y1 && r.y1 > self.clip.y0
    }
    pub(crate) fn fill(&mut self, path: BezPath, brush: Brush) {
        self.scene.ops.push(DrawOp::Fill { path, brush, transform: self.transform });
    }
    pub(crate) fn fill_rect(&mut self, rect: Rect, color: [f32; 4]) {
        if color[3] > 0.0 {
            self.scene.ops.push(DrawOp::FillRect { rect, color, transform: self.transform });
        }
    }
    pub(crate) fn stroke(&mut self, path: BezPath, width: f64, brush: Brush) {
        self.scene.ops.push(DrawOp::Stroke { path, width, brush, transform: self.transform });
    }
    pub(crate) fn shadow(&mut self, rect: Rect, radius: f64, blur: f64, color: [f32; 4]) {
        self.scene.ops.push(DrawOp::Shadow { rect, radius, blur, color, transform: self.transform });
    }
    pub(crate) fn push_clip(&mut self, path: BezPath) {
        self.layers.push((self.clip, self.alpha));
        let area = self.transform.transform_rect_bbox(path.bounding_box());
        self.clip = self.clip.intersect(area);
        self.scene.ops.push(DrawOp::PushClip { path, transform: self.transform });
    }
    pub(crate) fn push_opacity(&mut self, opacity: f64) {
        self.layers.push((self.clip, self.alpha));
        self.alpha *= opacity.clamp(0.0, 1.0);
        self.scene.ops.push(DrawOp::PushOpacity(opacity.clamp(0.0, 1.0) as f32));
    }
    pub(crate) fn pop(&mut self) {
        if let Some(outer) = self.layers.pop() {
            (self.clip, self.alpha) = outer;
        }
        self.scene.ops.push(DrawOp::Pop);
    }
    pub(crate) fn with_transform<R>(&mut self, t: Affine, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = self.transform;
        self.transform *= t;
        let result = f(self);
        self.transform = saved;
        result
    }
    /// Applies a transition at `progress` (1 is fully shown) and returns how
    /// many layers to pop.
    fn push_transition(&mut self, t: Transition, progress: f64, size: Size) -> usize {
        let hidden = 1.0 - progress;
        self.transform *= Affine::translate((t.shift.0 * size.width * hidden, t.shift.1 * size.height * hidden));
        if t.scale != 1.0 {
            let center = Vec2::new(size.width / 2.0, size.height / 2.0);
            let s = (t.scale + (1.0 - t.scale) * progress).max(0.001);
            self.transform *= Affine::translate(center) * Affine::scale(s) * Affine::translate(-center);
        }
        if t.opacity < 1.0 {
            self.push_opacity(t.opacity + (1.0 - t.opacity) * progress);
            1
        } else {
            0
        }
    }
    /// Paints removed views that are still transitioning out.
    pub(crate) fn paint_ghosts(&mut self) {
        let store = self.store;
        for g in &store.ghosts {
            let (t, done) = g.animation.progress(Duration::from_secs_f64((now() - g.start).max(0.0)));
            if done {
                continue;
            }
            self.animating = true;
            self.with_transform(g.transform * Affine::translate(g.node.frame.origin().to_vec2()), |cx| {
                let layers = cx.push_transition(g.transition, 1.0 - t, g.node.frame.size());
                cx.with_transform(Affine::translate(-g.node.frame.origin().to_vec2()), |cx| g.node.paint(cx));
                (0..layers).for_each(|_| cx.pop());
            });
        }
    }
}
impl Store {
    pub(crate) fn drop_finished_ghosts(&mut self) {
        self.ghosts.retain(|g| !g.animation.progress(Duration::from_secs_f64((now() - g.start).max(0.0))).1);
    }
}
