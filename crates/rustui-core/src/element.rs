//! The element tree: what views turn into, and how it is measured, painted and
//! hit tested.
//!
//! Views are throwaway descriptions. Building one produces [`Node`]s whose
//! [`Id`] is a hash of their structural position, so anything that must outlive
//! a rebuild (state, scroll offsets, running animations) is stored by id.

use crate::accessibility::AccessCx;
use crate::animation::{Animation, Transition};
use crate::component::{Component, Message, Removed};
use crate::editing::Editor;
use crate::env::Env;
use crate::geometry::*;
use crate::scene::{DrawOp, Scene};
use crate::state::{self, Mark, Scope, SlotId};
use crate::text::TextSystem;
use peniko::Brush;
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, DefaultHasher, Hash, Hasher};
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
/// An [`Id`] is a hash already.
#[derive(Default)]
pub(crate) struct IdHasher(u64);
impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!("only used for ids");
    }
    fn write_u64(&mut self, id: u64) {
        self.0 = id;
    }
}
pub(crate) type IdMap<T> = HashMap<Id, T, BuildHasherDefault<IdHasher>>;
pub(crate) type IdSet = HashSet<Id, BuildHasherDefault<IdHasher>>;

thread_local! {
    static NOW: Cell<f64> = const { Cell::new(0.0) };
    static FOCUS: Cell<Option<Scope>> = const { Cell::new(None) };
}
/// Seconds since the host started, as of the current frame or event.
pub(crate) fn now() -> f64 {
    NOW.get()
}
pub(crate) fn set_now(t: f64) {
    NOW.set(t);
}
/// The text field that receives what is typed.
pub(crate) fn focus() -> Option<Scope> {
    FOCUS.get()
}
pub(crate) fn set_focus(field: Option<Scope>) {
    let last = FOCUS.replace(field);
    if last != field {
        last.into_iter().chain(field).for_each(|s| s.mark(Mark::Build));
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

/// What an identity owns, apart from views.
#[derive(Default)]
pub(crate) struct Entry {
    /// The run of its component that used it last.
    pub run: u64,
    pub states: Vec<SlotId>,
    pub locals: Vec<(TypeId, Rc<dyn Any>)>,
    pub on_disappear: Option<Rc<dyn Fn()>>,
    /// The last message to a container, and the component that made it.
    pub said: Option<u64>,
    pub told: Option<Id>,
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

/// Everything that persists between rebuilds, keyed by identity.
#[derive(Default)]
pub(crate) struct Store {
    /// Tells apart the hosts of a thread, whose identities are the same.
    pub host: u32,
    pub components: IdMap<Component>,
    pub entries: IdMap<Entry>,
    pub runs: u64,
    /// The components being built, outermost first.
    pub running: Vec<Id>,
    /// Counts how often the host brought its tree up to date.
    pub updates: u64,
    /// Skips nothing.
    pub everything: bool,
    /// The components that contain a marked one, as of `marks_seen`.
    pub above_marked: IdSet,
    pub marks_seen: u64,
    presentations: IdMap<Presentation>,
    targets: IdMap<Target>,
    ghosts: Vec<Ghost>,
    pub removed: Vec<Removed>,
    /// New nodes of components whose parent has to run before they fit.
    pub loose: IdMap<Vec<Node>>,
    /// What the component being built shows over the window.
    pub overlays: Vec<Node>,
    /// The same of all components, back to front.
    pub presented: Vec<Node>,
    /// Former overlays of components that are being built.
    pub stale: Vec<Node>,
    /// The text fields that can be typed in.
    pub fields: IdMap<Rc<Editor>>,
    pub callbacks: Vec<Rc<dyn Fn()>>,
    /// The same, found while painting.
    pub noticed: RefCell<Vec<Rc<dyn Fn()>>>,
    pub released: Vec<SlotId>,
    /// Appearances that views ask for. The last one counts.
    pub schemes: Vec<(Id, Option<crate::style::ColorScheme>)>,
}

impl Store {
    pub fn new(host: u32) -> Self {
        Store { host, ..Store::default() }
    }
    pub fn focused_field(&self) -> Option<&Rc<Editor>> {
        focus().filter(|f| f.host == self.host).and_then(|f| self.fields.get(&f.id))
    }

    /// Whether a node is in the tree, as of the last update.
    pub fn shows(&self, id: Id) -> bool {
        self.targets.contains_key(&id)
    }

    /// Compares the tree with the last one, and starts animations for what
    /// moved, changed, appeared or disappeared.
    pub fn diff(&mut self, tree: &Node, animation: Option<Animation>) {
        let mut diff = Diff { previous: std::mem::take(&mut self.targets), ..Diff::default() };
        for r in std::mem::take(&mut self.removed) {
            match r.at {
                Some((space, fades)) => diff.gone.push((space, fades, r.nodes)),
                None => diff.gone_from.entry(r.from).or_default().extend(r.nodes),
            }
        }
        self.diff_node(tree, (Affine::IDENTITY, Affine::IDENTITY), animation, &mut diff, true);
        if animation.is_some() || !diff.transactions.is_empty() {
            let before = self.ghosts.len();
            for (space, fades, nodes) in diff.gone {
                for n in nodes {
                    if fades || self.targets.contains_key(&n.id) {
                        self.collect_ghosts(n, space, animation, &diff.transactions);
                    }
                }
            }
            // In the same order, whichever way they were found.
            self.ghosts[before..].sort_by_key(|g| g.node.id.0);
        }
        let live = &self.targets;
        self.presentations.retain(|id, _| live.contains_key(id));
    }

    /// `outer` and `was` place the space of the parent in the window, now and before.
    fn diff_node(&mut self, n: &Node, (outer, was): (Affine, Affine), animation: Option<Animation>, diff: &mut Diff, parent_existed: bool) {
        let own = n.el.take_transaction();
        if let Some(own) = own {
            diff.transactions.insert(n.id, own);
        }
        let animation = own.or(animation);
        let mut data = Vec::new();
        n.el.animatable(&mut data);
        let before = diff.previous.get(&n.id);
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
            (None, Some(animation)) if parent_existed && !n.scrolled_in => {
                let transition = Some(n.transition().unwrap_or(Transition::OPACITY));
                let p = Presentation { from: n.frame, from_data: data.clone(), start: now(), animation, transition };
                self.presentations.insert(n.id, p);
            }
            (None, _) => {}
        }
        n.el.updated(n, outer.transform_rect_bbox(n.frame), &mut self.callbacks);
        let existed = before.is_some() && n.el.allows_transition();
        let space = outer * Affine::translate(n.frame.origin().to_vec2()) * n.el.child_transform(n, n.frame.size(), &data);
        // What is gone fades out where it was.
        let was = match before {
            Some(b) => was * Affine::translate(b.frame.origin().to_vec2()) * n.el.child_transform(n, b.frame.size(), &b.data),
            None => space,
        };
        let twin = self.targets.insert(n.id, Target { frame: n.frame, data });
        debug_assert!(twin.is_none(), "two nodes have the same identity");
        if let Some(nodes) = diff.gone_from.remove(&n.id) {
            diff.gone.push((was, n.el.allows_transition(), nodes));
        }
        for c in &n.children {
            self.diff_node(c, (space, was), animation, diff, existed);
        }
    }

    fn collect_ghosts(&mut self, old: Node, parent: Affine, animation: Option<Animation>, transactions: &IdMap<Animation>) {
        let animation = transactions.get(&old.id).copied().or(animation);
        let fades = old.el.allows_transition();
        if self.targets.contains_key(&old.id) {
            let transform = parent * Affine::translate(old.frame.origin().to_vec2());
            let inner = transform * old.el.child_transform(&old, old.frame.size(), &[]);
            // What is gone from a container with effects of its own is its
            // affair, but not what is gone from the views that stay in it.
            for c in old.children {
                if fades || self.targets.contains_key(&c.id) {
                    self.collect_ghosts(c, inner, animation, transactions);
                }
            }
        } else if let Some(animation) = animation.filter(|_| fades) {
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

/// What a comparison of two trees keeps track of.
#[derive(Default)]
struct Diff {
    previous: IdMap<Target>,
    /// Animations that only apply below a node.
    transactions: IdMap<Animation>,
    /// Nodes that are gone, with the placement of the space they were in, and
    /// whether they fade out there.
    gone: Vec<(Affine, bool, Vec<Node>)>,
    /// The same by the parent they had, until that is reached.
    gone_from: IdMap<Vec<Node>>,
}

/// One element placed in the tree.
pub struct Node {
    pub(crate) id: Id,
    pub(crate) el: Rc<dyn Element>,
    pub(crate) children: Vec<Node>,
    /// Relative to the parent.
    pub(crate) frame: Rect,
    /// Answers to proposals, and the size of the container if they depend on it.
    sizes: RefCell<Vec<(Proposal, Option<Size>, Size)>>,
    /// What it was placed for, where, and the frame it got, which some elements
    /// change.
    placed: Option<(Placed, Point, Rect)>,
    /// The components whose outermost nodes include this one, innermost first.
    pub(crate) owners: Vec<Id>,
    /// Stands for this node of a component that was skipped.
    pub(crate) placeholder: Option<(Id, usize)>,
    /// An overlay that may still contain placeholders.
    pub(crate) fresh: bool,
    /// Came into view by scrolling, which is not an insertion.
    pub(crate) scrolled_in: bool,
    /// Whether what is in it starts from the right.
    pub(crate) rtl: bool,
    /// Whether its frame is where it is on screen, and not yet as if
    /// everything started from the left.
    turned: bool,
}

/// Everything the layout of a node depends on, apart from the node itself.
#[derive(PartialEq)]
struct Placed {
    proposal: Proposal,
    origin: Point,
    safe: Rect,
    full: Rect,
    keyboard: f64,
    /// If something in it depends on that.
    container: Option<Size>,
    rtl: bool,
}
/// The safe area of content that scrolls: it touches the screen's edges
/// nowhere in a fixed way, so its layout does not depend on where it is.
pub(crate) const NOWHERE: Rect = Rect::new(-1e9, -1e9, -1e9, -1e9);
/// How many answers to different proposals a node remembers.
const SIZES: usize = 16;

impl Node {
    pub(crate) fn new(id: Id, el: impl Element, children: Vec<Node>) -> Self {
        Self::shared(id, Rc::new(el), children)
    }
    pub(crate) fn shared(id: Id, el: Rc<dyn Element>, children: Vec<Node>) -> Self {
        Node {
            id,
            el,
            children,
            frame: Rect::ZERO,
            sizes: RefCell::default(),
            placed: None,
            owners: Vec::new(),
            placeholder: None,
            fresh: false,
            scrolled_in: false,
            rtl: false,
            turned: false,
        }
    }
    /// Makes the next layout visit this node.
    pub(crate) fn forget_layout(&mut self) {
        self.sizes.get_mut().clear();
        self.placed = None;
    }

    pub fn measure(&self, p: Proposal, cx: &mut LayoutCx) -> Size {
        let known = |s: &&(Proposal, Option<Size>, Size)| s.0 == p && s.1.is_none_or(|c| c == cx.container);
        if let Some((_, container, s)) = self.sizes.borrow().iter().find(known) {
            cx.container_matters |= container.is_some();
            return *s;
        }
        let outer = std::mem::replace(&mut cx.container_matters, false);
        let size = self.el.measure(self, p, cx);
        let container = cx.container_matters.then_some(cx.container);
        cx.container_matters |= outer;
        debug_assert!(!size.width.is_nan() && !size.height.is_nan(), "layout produced NaN");
        let mut sizes = self.sizes.borrow_mut();
        if sizes.len() == SIZES {
            sizes.remove(0);
        }
        sizes.push((p, container, size));
        size
    }

    /// Gives the node its final position; its size is its answer to `p`.
    pub fn place(&mut self, at: Point, p: Proposal, cx: &mut LayoutCx) {
        let outer = cx.origin;
        let inner = outer + at.to_vec2();
        let origin = if cx.safe == NOWHERE { Point::ZERO } else { inner };
        let mut input = Placed { proposal: p, origin, safe: cx.safe, full: cx.full, keyboard: cx.keyboard, rtl: cx.rtl, container: None };
        if let Some((last, ..)) = &self.placed {
            input.container = last.container.map(|_| cx.container);
        }
        (self.rtl, self.turned) = (cx.rtl, false);
        if let Some((last, last_at, frame)) = &mut self.placed
            && *last == input
        {
            cx.container_matters |= last.container.is_some();
            // Exactly the same unless it moved, or it would seem to have changed.
            if *last_at != at {
                (*frame, *last_at) = (*frame + (at - *last_at), at);
            }
            self.frame = *frame;
            return;
        }
        let size = self.measure(p, cx);
        self.frame = Rect::from_origin_size(at, size);
        cx.origin = inner;
        let mattered = std::mem::replace(&mut cx.container_matters, false);
        self.el.clone().place(self, size, p, cx);
        // Placing asks children that were measured before, which know.
        input.container = cx.container_matters.then_some(cx.container);
        cx.container_matters |= mattered;
        // Containers lay out as if everything started from the left. Here is
        // the one place that turns the result around.
        if cx.rtl && self.el.mirrors() {
            for c in self.children.iter_mut().filter(|c| !c.turned) {
                (c.frame.x0, c.frame.x1) = (size.width - c.frame.x1, size.width - c.frame.x0);
                c.turned = true;
            }
        }
        cx.origin = outer;
        self.placed = Some((input, at, self.frame));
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

    pub(crate) fn last_baseline(&self, size: Size, cx: &mut LayoutCx) -> f64 {
        self.el.last_baseline(self, size, cx)
    }
    /// Where the view says its guide for an alignment is.
    pub(crate) fn guide(&self, horizontal: Option<HorizontalAlignment>, vertical: Option<VerticalAlignment>, size: Size) -> Option<f64> {
        self.el.guide(horizontal, vertical, size).or_else(|| match &self.children[..] {
            [only] if self.el.is_modifier() => only.guide(horizontal, vertical, size),
            _ => None,
        })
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
                Some((t, progress)) => cx.push_transition(t.on_screen(self.rtl), progress, frame.size()),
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
            .filter(|i| self.el.child_visible(self, *i) && self.el.child_takes_hits(self, *i))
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

    /// What a tap beside its content does, if that counts as one on it.
    pub(crate) fn row_gesture(&self) -> Option<Gesture> {
        let mut hits = Vec::new();
        self.first_gesture(Affine::IDENTITY, &mut hits);
        hits.pop().map(|h| h.gesture)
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
        self.children.iter().enumerate().any(|(i, c)| self.el.child_takes_hits(self, i) && c.first_gesture(to_window, out))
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

impl DragValue {
    /// The same drag in a view of this width, measured from its right edge.
    pub(crate) fn mirrored(self, width: f64) -> Self {
        let turn = |p: Point| Point::new(width - p.x, p.y);
        let back = |v: Vec2| Vec2::new(-v.x, v.y);
        DragValue {
            start_location: turn(self.start_location),
            location: turn(self.location),
            translation: back(self.translation),
            velocity: back(self.velocity),
        }
    }
}

#[derive(Clone)]
pub(crate) struct Drag {
    /// `None` accepts movement in any direction.
    pub axis: Option<crate::style::Axis>,
    pub min_distance: f64,
    /// Only starts within this distance of the leading edge. Where that is on
    /// the right it is the distance from the left, below zero.
    pub leading_edge: Option<f64>,
    pub changed: Rc<dyn Fn(DragValue)>,
    pub ended: Rc<dyn Fn(DragValue)>,
}

#[derive(Clone, Default)]
pub(crate) struct Gesture {
    pub tap: Option<Rc<dyn Fn(Point)>>,
    pub tap_count: u32,
    pub long_press: Option<(f64, Rc<dyn Fn()>)>,
    /// A drag that starts once a finger has rested this long.
    pub hold: Option<(f64, Drag)>,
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
    /// Whether children are placed from the leading edge, and so from the right
    /// in some languages. False for what is placed where something else is.
    fn mirrors(&self) -> bool {
        true
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let inner = self.child_transform(n, cx.size, &cx.data);
        cx.with_transform(inner, |cx| n.paint_children(cx));
    }
    /// Says what the view is to those who cannot see it.
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        n.access_children(cx);
    }
    /// Maps child space to this node's space, for painting and hit testing.
    fn child_transform(&self, n: &Node, size: Size, data: &[f64]) -> Affine {
        Affine::IDENTITY
    }
    fn child_visible(&self, n: &Node, index: usize) -> bool {
        true
    }
    /// Whether touches reach a child that is visible.
    fn child_takes_hits(&self, n: &Node, index: usize) -> bool {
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
    fn last_baseline(&self, n: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        match n.children.last() {
            Some(c) => {
                let s = c.measure(Proposal::exact(size), cx);
                c.last_baseline(s, cx)
            }
            None => size.height,
        }
    }
    fn guide(&self, horizontal: Option<HorizontalAlignment>, vertical: Option<VerticalAlignment>, size: Size) -> Option<f64> {
        None
    }
    /// Whether it is a row of a [`Grid`](crate::views::Grid), and how its cells
    /// are aligned if it says so itself.
    fn grid_row(&self) -> Option<Option<f64>> {
        None
    }
    fn put_cells(&self, cells: Vec<(Point, Proposal)>) {}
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
    /// Tells a row of a list whether it is the first and the last of its group.
    /// Returns whether it hides the line above it.
    fn set_row_ends(&self, ends: (bool, bool)) -> bool {
        false
    }
    fn is_spacer(&self) -> bool {
        false
    }
    /// The header of a section that stays in sight while its rows scroll.
    fn header(&self) -> Option<&crate::views::HeaderState> {
        None
    }
    /// How far a swipe action reaches beyond its frame, for the row to set.
    fn stretch(&self) -> Option<&Cell<f64>> {
        None
    }
    fn is_swipe_label(&self) -> bool {
        false
    }
    /// Whether it draws text, whose start the lines of a list line up with.
    fn is_text(&self) -> bool {
        false
    }
    /// How far this has taken over from what is behind it, from 0 to 1.
    fn presence(&self) -> f64 {
        0.0
    }
    /// What `.id(..)` or `ForEach` calls the view.
    fn identity(&self) -> Option<crate::views::Target> {
        None
    }
    /// Where the view with this id is, for containers that do not build all.
    fn locate(&self, n: &Node, id: u64) -> Option<Rect> {
        None
    }
    /// A line between groups of a menu, which is not shown at its ends.
    fn is_menu_gap(&self) -> bool {
        false
    }
    fn is_target_layout(&self) -> bool {
        false
    }
    /// The start of the child nearest to `at`, for the same containers.
    fn target_near(&self, n: &Node, at: f64) -> Option<(f64, Option<crate::views::Target>)> {
        None
    }
    /// Whether a group of list rows has a header and a footer.
    fn section(&self) -> Option<(bool, bool)> {
        None
    }
    fn transition(&self) -> Option<Transition> {
        None
    }
    /// The animation for changes below this node, once.
    fn take_transaction(&self) -> Option<Animation> {
        None
    }
    /// What the view tells those above it for a preference key.
    fn preference(&self, key: TypeId) -> Option<Rc<dyn Any>> {
        None
    }
    /// Called after every update with the view's place in the window, to notice
    /// changes that others want to know of.
    fn updated(&self, n: &Node, frame: Rect, notify: &mut Vec<Rc<dyn Fn()>>) {}
    /// Whether children can come and go without building this element again.
    fn takes_any_number(&self) -> bool {
        false
    }
    /// Whether it builds its children during layout, and can reuse old ones.
    fn keeps_children(&self) -> bool {
        false
    }
    /// Whether it has to be laid out again although nothing was built.
    fn wants_layout(&self) -> bool {
        false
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
    /// The component being built, and the number of this run.
    pub(crate) owner: Id,
    pub(crate) run: u64,
    /// What the component contains.
    pub(crate) entries: Vec<Id>,
    pub(crate) children: Vec<Id>,
    pub(crate) messages: Vec<(Id, Message)>,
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

    pub(crate) fn entry(&mut self) -> &mut Entry {
        let e = self.store.entries.entry(self.id).or_default();
        if e.run != self.run {
            e.run = self.run;
            self.entries.push(self.id);
        }
        e
    }

    /// A value that persists for as long as the current identity.
    pub(crate) fn local<T: 'static>(&mut self, init: impl FnOnce() -> T) -> Rc<T> {
        let e = self.entry();
        let key = TypeId::of::<T>();
        if let Some((_, v)) = e.locals.iter().find(|(k, _)| *k == key) {
            return v.clone().downcast().expect("locals are keyed by type");
        }
        let v = Rc::new(init());
        e.locals.push((key, v.clone()));
        v
    }

    /// State owned by a built-in view, stored like that of `#[state]` fields.
    pub(crate) fn state<T: 'static>(&mut self, initial: T) -> state::State<T> {
        self.scope("own state", |cx| {
            let mut s = state::State::new(initial);
            s.connect(&mut cx.entry().states, 0);
            s
        })
    }

    /// True the first time the current identity is seen.
    pub(crate) fn first_appearance(&mut self) -> bool {
        struct Seen(Cell<bool>);
        !self.local(|| Seen(Cell::new(false))).0.replace(true)
    }

    /// Remembers `value`, and returns the one that is on screen now. That can be
    /// several builds ago, as an update may build a view more than once.
    pub(crate) fn shown<T: Clone + 'static>(&mut self, value: T) -> Option<T> {
        struct Shown<T> {
            update: Cell<u64>,
            values: RefCell<(Option<T>, Option<T>)>,
        }
        let update = self.store.updates;
        let shown = self.local(|| Shown { update: Cell::new(update), values: RefCell::new((None, None)) });
        let mut values = shown.values.borrow_mut();
        if shown.update.replace(update) != update {
            values.0 = values.1.take();
        }
        values.1 = Some(value);
        values.0.clone()
    }

    pub(crate) fn on_disappear(&mut self, f: Rc<dyn Fn()>) {
        self.entry().on_disappear = Some(f);
    }
}

/// Connects the property wrappers of a view to their storage. Used by the code
/// `#[view]` generates.
pub struct BindCx<'a, 'b> {
    cx: &'a mut BuildCx<'b>,
    next: usize,
    objects: usize,
}
impl<'a, 'b> BindCx<'a, 'b> {
    pub(crate) fn new(cx: &'a mut BuildCx<'b>) -> Self {
        BindCx { cx, next: 0, objects: 0 }
    }
    pub fn state<T: 'static>(&mut self, state: &mut crate::state::State<T>) {
        state.connect(&mut self.cx.entry().states, self.next);
        self.next += 1;
    }
    pub fn state_object<T: 'static>(&mut self, object: &mut crate::state::StateObject<T>) {
        // Counted apart from states, whose numbers are places in a list.
        let key = ("object", self.objects);
        self.objects += 1;
        object.connect(|make| self.cx.scope(key, |cx| cx.local(make)));
    }
    pub fn environment_key<K: crate::EnvironmentKey>(&mut self, _: K, value: &mut crate::state::Environment<K::Value>) {
        let given = self.cx.env.custom::<crate::env::Keyed<K>>().map(|v| v.0.clone());
        value.value = Some(Rc::new(given.unwrap_or_else(K::default_value)));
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
    /// The size of the window or the scroll view around the node.
    pub(crate) container: Size,
    /// Something that was measured or placed depends on it.
    pub(crate) container_matters: bool,
    /// Whether the leading edge is on the right. All positions here are then
    /// measured from there, and grow to the left.
    pub(crate) rtl: bool,
    /// Turns such a position into one in the window: a factor, and what to add.
    pub(crate) to_window: (f64, f64),
}

impl LayoutCx<'_> {
    /// Lays out content of this size with the leading edge on either side.
    pub(crate) fn with_direction<R>(&mut self, size: Size, rtl: bool, f: impl FnOnce(&mut Self) -> R) -> R {
        if rtl == self.rtl {
            return f(self);
        }
        let ends = 2.0 * self.origin.x + size.width;
        let turn = |r: Rect| if r == NOWHERE { r } else { Rect::new(ends - r.x1, r.y0, ends - r.x0, r.y1) };
        let outer = (self.safe, self.full, self.to_window);
        let (factor, start) = self.to_window;
        (self.safe, self.full, self.to_window, self.rtl) = (turn(outer.0), turn(outer.1), (-factor, start + factor * ends), rtl);
        let result = f(self);
        (self.safe, self.full, self.to_window, self.rtl) = (outer.0, outer.1, outer.2, !rtl);
        result
    }
    /// The frame in the window of the node being placed.
    pub(crate) fn frame_in_window(&self, size: Size) -> Rect {
        let (factor, start) = self.to_window;
        let (a, b) = (start + factor * self.origin.x, start + factor * (self.origin.x + size.width));
        Rect::new(a.min(b), self.origin.y, a.max(b), self.origin.y + size.height)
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

    /// Makes a scroll view of this size the container of what is in it, and
    /// returns the last one.
    pub(crate) fn contain(&mut self, offer: Proposal) -> Size {
        let outer = self.container;
        let finite = |v: Option<f64>, or: f64| v.filter(|v| v.is_finite()).unwrap_or(or);
        self.container = Size::new(finite(offer.width, outer.width), finite(offer.height, outer.height));
        outer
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
    /// The scroll views around the node, outermost first.
    pub(crate) scrollers: Vec<crate::views::Scroller>,
    /// The size being shown, which differs from the layout size mid-animation.
    pub(crate) size: Size,
    /// Current values of [`Element::animatable`].
    pub(crate) data: Vec<f64>,
    pub(crate) animating: bool,
    /// Something visible has not been built yet.
    pub(crate) incomplete: bool,
    /// Earliest time something changes by itself, for blinking and the like.
    pub(crate) wake: Option<f64>,
    /// How far something in front has taken over, from 0 to 1.
    pub(crate) behind: f64,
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
            scrollers: Vec::new(),
            size: window,
            data: Vec::new(),
            animating: false,
            incomplete: false,
            wake: None,
            behind: 0.0,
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
        let noticed = store.noticed.borrow().len();
        for g in &store.ghosts {
            let (t, done) = g.animation.progress(Duration::from_secs_f64((now() - g.start).max(0.0)));
            if done {
                continue;
            }
            self.animating = true;
            self.with_transform(g.transform * Affine::translate(g.node.frame.origin().to_vec2()), |cx| {
                let layers = cx.push_transition(g.transition.on_screen(g.node.rtl), 1.0 - t, g.node.frame.size());
                cx.with_transform(Affine::translate(-g.node.frame.origin().to_vec2()), |cx| g.node.paint(cx));
                (0..layers).for_each(|_| cx.pop());
            });
        }
        // Their state is gone, and what happens to them is nobody's concern.
        store.noticed.borrow_mut().truncate(noticed);
    }
}
impl Store {
    pub(crate) fn drop_finished_ghosts(&mut self) {
        self.ghosts.retain(|g| !g.animation.progress(Duration::from_secs_f64((now() - g.start).max(0.0))).1);
    }
}
