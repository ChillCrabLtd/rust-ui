//! The element tree: what views turn into, and how it is measured, painted and
//! hit tested.
//!
//! Views are throwaway descriptions. Building one produces [`Node`]s whose
//! [`Id`] is a hash of their structural position, so anything that must outlive
//! a rebuild (state, scroll offsets, running animations) is stored by id.

use crate::accessibility::AccessCx;
pub(crate) use crate::animation::Tween;
use crate::animation::{Animation, Hidden, Motion, Transition};
use crate::component::{Component, Message, Removed};
use crate::editing::Editor;
use crate::env::Env;
use crate::geometry::*;
pub use crate::gesture::DragValue;
use crate::keys::KeyboardShortcut;
use crate::scene::{DrawOp, Effect, Scene};
use crate::state::{self, Mark, Scope, SlotId};
use crate::text::TextSystem;
use crate::type_metrics::Lines;
use crate::views::text::{Change, Wording};
use peniko::Brush;
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, DefaultHasher, Hash, Hasher};
use std::rc::{Rc, Weak};

/// Structural identity.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Id(pub(crate) u64);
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

/// In-flight animation of one node's frame and visual attributes, in this order.
struct Presentation {
    motion: Motion,
    /// Set while the node is being inserted.
    entrance: Option<Entrance>,
}
/// A view that is appearing or disappearing.
#[derive(Clone, Copy)]
struct Entrance {
    /// How much of it there is, from 0 to 1.
    shown: Tween,
    hidden: Hidden,
}

impl Entrance {
    fn on_screen(mut self, rtl: bool) -> Self {
        self.hidden = self.hidden.on_screen(rtl);
        self
    }
}

struct Target {
    frame: Rect,
    data: Vec<f64>,
    words: Option<Rc<Wording>>,
}

pub(crate) struct Ghost {
    node: Node,
    transform: Affine,
    exit: Entrance,
    /// The container that draws its glass.
    container: Option<Id>,
}

/// A view that takes over the place of another one, or follows it, for
/// `.matched_geometry_effect(..)`. Rectangles are in the window.
struct Flight {
    motion: Motion,
    to: Rect,
}
fn numbers(r: Rect) -> [f64; 4] {
    [r.x0, r.y0, r.x1, r.y1]
}
fn rect(v: &[f64]) -> Rect {
    Rect::new(v[0], v[1], v[2], v[3])
}

/// What a view does with an address, once it said so.
pub(crate) type UrlAction = RefCell<Option<Rc<dyn Fn(String)>>>;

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
    /// An empty map with room for as many, for the next update.
    spare_targets: IdMap<Target>,
    pub ghosts: Vec<Ghost>,
    text_changes: IdMap<Change>,
    flights: HashMap<MatchKey, Flight>,
    /// The views that others can match, as of the last update.
    matched: HashMap<MatchKey, (Id, Rect)>,
    /// The animation for what is being built.
    pub animation: Option<Animation>,
    /// Counts the animations that updates started.
    pub started: u64,
    /// Components to build again at a time, for what changes by itself.
    pub ticks: RefCell<Vec<(f64, Scope)>>,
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
    /// What views do with addresses that open the app, as long as they exist.
    pub open_url: Vec<Weak<UrlAction>>,
    /// The same, found while painting.
    pub noticed: RefCell<Vec<Rc<dyn Fn()>>>,
    pub released: Vec<SlotId>,
    /// Appearances that views ask for. The last one counts.
    pub schemes: Vec<(Id, Option<crate::style::ColorScheme>)>,
    #[cfg(debug_assertions)]
    pub moved: crate::hot::Moved,
}

impl Store {
    pub fn new(host: u32) -> Self {
        Store { host, ..Store::default() }
    }
    /// Drops what is only there while the tree is updated.
    pub fn recover(&mut self) {
        (self.running, self.overlays, self.presented, self.stale) = Default::default();
        (self.loose, self.removed, self.callbacks) = Default::default();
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
        let mut diff = Diff { previous: std::mem::replace(&mut self.targets, std::mem::take(&mut self.spare_targets)), ..Diff::default() };
        self.targets.reserve(diff.previous.len());
        diff.finds_hidden = !self.removed.is_empty();
        for r in std::mem::take(&mut self.removed) {
            match r.at {
                Some((space, fades)) => diff.gone.push((r.from, space, fades, r.nodes)),
                None => diff.gone_from.entry(r.from).or_default().extend(r.nodes),
            }
        }
        self.diff_node(tree, (Affine::IDENTITY, Affine::IDENTITY), animation, &mut diff, true, None);
        if animation.is_some() || !diff.transactions.is_empty() {
            let before = self.ghosts.len();
            for (from, space, fades, nodes) in diff.gone {
                // Nobody saw them, as on a page behind another one.
                if diff.hidden.contains(&from) {
                    continue;
                }
                let container = diff.containers.get(&from).copied();
                for n in nodes {
                    if fades || self.targets.contains_key(&n.id) {
                        self.collect_ghosts(n, space, animation, &diff.transactions, container);
                    }
                }
            }
            // In the same order, whichever way they were found.
            self.ghosts[before..].sort_by_key(|g| g.node.id.0);
            self.started += (self.ghosts.len() - before) as u64;
        }
        diff.previous.clear();
        self.spare_targets = diff.previous;
        self.match_geometry(diff.matched);
        let live = &self.targets;
        self.presentations.retain(|id, _| live.contains_key(id));
        self.text_changes.retain(|id, c| c.goes_on() && live.contains_key(id));
    }
    /// The text that this one is taking the place of.
    pub fn text_change(&self, id: Id) -> Option<&Change> {
        self.text_changes.get(&id)
    }

    /// `outer` and `was` place the space of the parent in the window, now and before.
    fn diff_node(
        &mut self,
        n: &Node,
        (outer, was): (Affine, Affine),
        animation: Option<Animation>,
        diff: &mut Diff,
        parent_existed: bool,
        container: Option<Id>,
    ) {
        let own = n.el.take_transaction();
        if let Some(own) = own {
            diff.transactions.insert(n.id, own);
        }
        let animation = own.or(animation);
        let mut data = std::mem::take(&mut diff.data);
        data.clear();
        n.el.animatable(&mut data);
        let before = diff.previous.remove(&n.id);
        if let (Some(old), Some(new), Some(animation)) = (before.as_ref().and_then(|b| b.words.as_ref()), n.el.words(), animation)
            && let Some(change) = Change::new(old, new, animation)
        {
            self.text_changes.insert(n.id, change);
            self.started += 1;
        }
        let same = before.as_ref().is_some_and(|b| b.frame == n.frame && b.data == data);
        match (&before, animation) {
            _ if same => {}
            (Some(b), animation) => {
                let to = [&numbers(n.frame)[..], &data].concat();
                let p = self.presentations.entry(n.id).or_insert(Presentation { motion: Motion::default(), entrance: None });
                if p.motion.len() != to.len() || p.motion.value(now()).1 {
                    p.motion = Motion::new(&[&numbers(b.frame)[..], &b.data].concat());
                }
                match animation.filter(|_| p.motion.len() == to.len()) {
                    Some(animation) => {
                        p.motion.retarget(&to, now(), animation);
                        self.started += 1;
                    }
                    None if p.motion.len() == to.len() => p.motion.snap(&to),
                    // There is no way from one to the other.
                    None => p.motion = Motion::new(&to),
                }
            }
            (None, Some(animation)) if parent_existed && !n.scrolled_in => {
                let t = n.transition().unwrap_or(Transition::OPACITY);
                // One that is still on its way out turns around.
                let gone = self.ghosts.iter().position(|g| g.node.id == n.id).map(|i| self.ghosts.remove(i));
                let mut shown = gone.map_or(Tween::at(0.0), |g| g.exit.shown);
                shown.retarget(1.0, t.animation.unwrap_or(animation));
                let entrance = Some(Entrance { shown, hidden: t.insertion });
                self.presentations.insert(n.id, Presentation { motion: Motion::new(&[&numbers(n.frame)[..], &data].concat()), entrance });
                self.started += 1;
            }
            (None, _) => {}
        }
        let place = outer.transform_rect_bbox(n.frame);
        n.el.updated(n, place, &mut self.callbacks);
        if let Some(m) = n.el.matched() {
            diff.matched.push((m, n.id, place, before.is_some(), animation));
        }
        let existed = before.is_some() && n.el.allows_transition();
        let space = outer * Affine::translate(n.frame.origin().to_vec2()) * n.el.child_transform(n, n.frame.size(), &data);
        // What is gone fades out where it was.
        let was = match &before {
            Some(_) if same && outer == was => space,
            Some(b) => was * Affine::translate(b.frame.origin().to_vec2()) * n.el.child_transform(n, b.frame.size(), &b.data),
            None => space,
        };
        let target = match before {
            // Most views stay as they are, and keep their numbers.
            Some(mut b) if same => {
                b.words = n.el.words().cloned();
                diff.data = data;
                b
            }
            _ => Target { frame: n.frame, data, words: n.el.words().cloned() },
        };
        let twin = self.targets.insert(n.id, target);
        debug_assert!(twin.is_none(), "two nodes have the same identity");
        let container = if n.el.gathers_glass() { Some(n.id) } else { container };
        if let Some(container) = container {
            diff.containers.insert(n.id, container);
        }
        if let Some(nodes) = diff.gone_from.remove(&n.id) {
            diff.gone.push((n.id, was, n.el.allows_transition(), nodes));
        }
        let was_hidden = diff.is_hidden;
        if was_hidden && diff.finds_hidden {
            diff.hidden.insert(n.id);
        }
        for (i, c) in n.children.iter().enumerate() {
            diff.is_hidden = was_hidden || diff.finds_hidden && !n.el.child_visible(n, i);
            self.diff_node(c, (space, was), animation, diff, existed, container);
        }
        diff.is_hidden = was_hidden;
    }

    fn collect_ghosts(&mut self, old: Node, parent: Affine, animation: Option<Animation>, transactions: &IdMap<Animation>, container: Option<Id>) {
        let animation = transactions.get(&old.id).copied().or(animation);
        let fades = old.el.allows_transition();
        if self.targets.contains_key(&old.id) {
            let transform = parent * Affine::translate(old.frame.origin().to_vec2());
            let inner = transform * old.el.child_transform(&old, old.frame.size(), &[]);
            let container = if old.el.gathers_glass() { Some(old.id) } else { container };
            // What is gone from a container with effects of its own is its
            // affair, but not what is gone from the views that stay in it.
            for c in old.children {
                if fades || self.targets.contains_key(&c.id) {
                    self.collect_ghosts(c, inner, animation, transactions, container);
                }
            }
        } else if let Some(animation) = animation.filter(|_| fades) {
            let t = old.transition().unwrap_or(Transition::OPACITY);
            // It may still have been on its way in.
            let mut shown = self.presentations.get(&old.id).and_then(|p| p.entrance).map_or(Tween::at(1.0), |e| e.shown);
            shown.retarget(0.0, t.animation.unwrap_or(animation));
            self.ghosts.push(Ghost { node: old, transform: parent, exit: Entrance { shown, hidden: t.removal }, container });
        }
    }

    /// The frame and attributes to show right now, and whether they stay.
    fn present(&self, id: Id, frame: Rect, data: Vec<f64>) -> (Rect, Vec<f64>, bool) {
        let Some(p) = self.presentations.get(&id).filter(|p| p.motion.len() == data.len() + 4) else { return (frame, data, true) };
        let (all, done) = p.motion.value(now());
        if done { (frame, data, true) } else { (rect(&all), all[4..].to_vec(), false) }
    }

    // Matched geometry

    /// Sends views that appeared to their place from that of the view they
    /// replace, and followers to the view they follow.
    fn match_geometry(&mut self, nodes: Vec<(Matched, Id, Rect, bool, Option<Animation>)>) {
        if nodes.is_empty() && self.matched.is_empty() {
            return;
        }
        let before = std::mem::take(&mut self.matched);
        for (m, id, place, ..) in nodes.iter().filter(|n| n.0.is_source) {
            self.matched.entry(m.key).or_insert((*id, *place));
        }
        for (m, id, place, existed, animation) in &nodes {
            let started = match (m.is_source, before.get(&m.key)) {
                (true, Some((old, from))) if old != id && !existed && !self.targets.contains_key(old) => animation.map(|a| (m.key, *from, *place, a)),
                (true, _) => None,
                (false, _) => {
                    let to = self.matched.get(&m.key).map_or(*place, |s| s.1);
                    let key = MatchKey::follower(*id);
                    let from = self.flights.get(&key).map(|f| f.to);
                    match (from, animation) {
                        (Some(from), Some(a)) if from != to => Some((key, from, to, *a)),
                        (Some(from), _) if from == to => None,
                        _ => {
                            self.flights.insert(key, Flight { motion: Motion::new(&numbers(to)), to });
                            None
                        }
                    }
                }
            };
            if let Some((key, from, to, animation)) = started {
                let f = self.flights.entry(key).or_insert_with(|| Flight { motion: Motion::new(&numbers(from)), to: from });
                f.motion.retarget(&numbers(to), now(), animation);
                f.to = to;
                self.started += 1;
            }
        }
        let live: HashSet<MatchKey> = nodes.iter().map(|(m, id, ..)| if m.is_source { m.key } else { MatchKey::follower(*id) }).collect();
        self.flights.retain(|k, _| live.contains(k));
    }
    /// Whether views have to be put where their flight has taken them.
    pub fn is_flying(&self) -> bool {
        !self.flights.is_empty()
    }
    /// Where a view is on its flight, in the window, and whether it has landed.
    fn flight(&self, m: &Matched, id: Id) -> Option<(Rect, bool)> {
        let key = if m.is_source { m.key } else { MatchKey::follower(id) };
        self.flights.get(&key).map(|f| f.motion.value(now())).map(|(v, done)| (rect(&v), done))
    }
    /// Forgets the flights that have ended. Returns whether others go on.
    pub fn land(&mut self) -> bool {
        self.flights.retain(|k, f| k.is_follower() || !f.motion.value(now()).1);
        self.flights.values().any(|f| !f.motion.value(now()).1)
    }
}
impl Ghost {
    pub fn fly(&mut self, cx: &mut LayoutCx) {
        self.node.fly(self.transform, false, cx);
    }
}

/// Says that views are the same thing: a namespace and an id in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct MatchKey(pub u64, pub u64);
impl MatchKey {
    fn follower(id: Id) -> Self {
        MatchKey(0, id.0)
    }
    fn is_follower(self) -> bool {
        self.0 == 0
    }
}
/// How a view takes part in matched geometry.
#[derive(Clone, Copy)]
pub(crate) struct Matched {
    pub key: MatchKey,
    pub position: bool,
    pub size: bool,
    pub anchor: Alignment,
    pub is_source: bool,
}
impl Node {
    /// Lays out what is flying for where it is now, or, if `home`, for where it
    /// belongs. `outer` is the placement of the parent's space.
    pub(crate) fn fly(&mut self, outer: Affine, home: bool, cx: &mut LayoutCx) {
        let origin = outer * Affine::translate(self.frame.origin().to_vec2());
        if let Some(m) = self.el.matched()
            && let [child] = &mut self.children[..]
        {
            let own = Rect::from_origin_size(Point::ZERO, self.frame.size());
            let place = match cx.store.flight(&m, self.id).filter(|_| !home) {
                Some((r, done)) if !(done && m.is_source) => {
                    let r = origin.inverse().transform_rect_bbox(r);
                    let size = if m.size { r.size() } else { own.size() };
                    let at = if m.position { r } else { own };
                    // The anchors come to lie on each other.
                    Rect::from_origin_size(at.origin() + (m.anchor.point(at.size()) - m.anchor.point(size)), size)
                }
                _ => own,
            };
            if child.builds_in_layout() {
                // Layout would run views that belong to an update.
                let scale = |to: f64, from: f64| if from > 0.0 { to / from } else { 1.0 };
                let (x, y) = (scale(place.width(), own.width()), scale(place.height(), own.height()));
                self.el.carry(Affine::translate(place.origin().to_vec2()) * Affine::scale_non_uniform(x, y));
            } else {
                // Places are those on screen already.
                cx.rtl = self.rtl;
                child.place(place.origin(), Proposal::exact(place.size()), cx);
                child.turned = true;
                self.placed = None;
            }
        }
        let inner = origin * self.el.child_transform(self, self.frame.size(), &[]);
        self.children.iter_mut().for_each(|c| c.fly(inner, home, cx));
    }
    fn builds_in_layout(&self) -> bool {
        self.el.keeps_children() || self.children.iter().any(Node::builds_in_layout)
    }
}

/// What a comparison of two trees keeps track of.
#[derive(Default)]
struct Diff {
    /// Without those that have been compared.
    previous: IdMap<Target>,
    /// Room for the numbers of the view being compared.
    data: Vec<f64>,
    /// Animations that only apply below a node.
    transactions: IdMap<Animation>,
    /// Nodes that are gone, with their parent, the placement of the space they were in, and
    /// whether they fade out there.
    gone: Vec<(Id, Affine, bool, Vec<Node>)>,
    /// The same by the parent they had, until that is reached.
    gone_from: IdMap<Vec<Node>>,
    /// The nodes that are not shown, if anything is gone, and whether the one
    /// being compared is among them.
    hidden: IdSet,
    finds_hidden: bool,
    is_hidden: bool,
    /// The glass container around a node.
    containers: IdMap<Id>,
    /// With where they are in the window, whether they were there before, and
    /// their animation.
    matched: Vec<(Matched, Id, Rect, bool, Option<Animation>)>,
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
    /// How far in front of the views next to it it is, and whether its children
    /// differ in that. Known once it has been placed.
    depth: f64,
    layered: bool,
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
/// The same for what scrolls up and down, whose sides stay where they are.
pub(crate) fn nowhere_down(safe: Rect) -> Rect {
    Rect { y0: NOWHERE.y0, y1: NOWHERE.y1, ..safe }
}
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
            depth: 0.0,
            layered: false,
        }
    }
    /// Makes the next layout visit this node.
    pub(crate) fn forget_layout(&mut self) {
        self.sizes.get_mut().clear();
        self.placed = None;
    }

    /// The same for all that is in it.
    pub(crate) fn forget_layout_below(&mut self) {
        self.forget_layout();
        self.children.iter_mut().for_each(Node::forget_layout_below);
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
        // It only matters where there is an edge of the screen.
        let origin = Point::new(if cx.safe.x0 == NOWHERE.x0 { 0.0 } else { inner.x }, if cx.safe.y0 == NOWHERE.y0 { 0.0 } else { inner.y });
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
        self.layered = self.children.iter().any(|c| c.depth != 0.0);
        self.depth = self.el.depth().unwrap_or(match &self.children[..] {
            [first, ..] if self.el.is_modifier() => first.depth,
            _ => 0.0,
        });
    }
    /// The children from back to front.
    pub(crate) fn in_order(&self) -> impl DoubleEndedIterator<Item = usize> + use<> {
        let mut order = Vec::new();
        if self.layered {
            order.extend(0..self.children.len());
            // Those that are as far in front stay in the order they were written.
            order.sort_by(|a: &usize, b| self.children[*a].depth.total_cmp(&self.children[*b].depth));
        }
        let plain = if self.layered { 0..0 } else { 0..self.children.len() };
        plain.chain(order)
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

    /// The same for an alignment of the app's own, which views deeper inside can
    /// have a guide for.
    pub(crate) fn deep_guide(&self, a: HorizontalAlignment, size: Size, p: Proposal, cx: &mut LayoutCx) -> Option<f64> {
        self.el.guide(Some(a), None, size).or_else(|| self.el.deep_guide(self, a, size, p, cx))
    }

    pub(crate) fn dialog_part(&self) -> DialogPart {
        match (self.el.dialog_part(), &self.children[..]) {
            (DialogPart::Other, [first, ..]) if self.el.is_modifier() => first.dialog_part(),
            (part, _) => part,
        }
    }
    pub(crate) fn rim(&self, top: bool) -> Rim {
        self.el.rim(self, top)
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
        let p = cx.store.presentations.get(&self.id);
        // Most of what scrolls is out of sight.
        if p.is_none() && !cx.is_visible(self.frame) {
            return;
        }
        let mut data = Vec::new();
        self.el.animatable(&mut data);
        let (frame, data, settled) = cx.store.present(self.id, self.frame, data);
        let saved = (cx.transform, cx.drift);
        let entrance = p.and_then(|p| p.entrance).filter(|e| e.shown.value().1);
        if entrance.is_some() {
            // What is new appears in its place, wherever its containers still are.
            cx.transform = Affine::translate(-std::mem::take(&mut cx.drift)) * cx.transform;
        } else if !settled {
            let off = frame.origin() - self.frame.origin();
            cx.drift += (cx.transform * off.to_point()) - cx.transform * Point::ZERO;
        }
        cx.transform *= Affine::translate(frame.origin().to_vec2());
        let visible = cx.is_visible(Rect::from_origin_size(Point::ZERO, frame.size()));
        // What repeats for ever is only worth it while it can be seen.
        cx.animating |= !settled && (visible || !p.is_some_and(|p| p.motion.is_endless()));
        if visible {
            let paint = |cx: &mut PaintCx| {
                let outer = (std::mem::replace(&mut cx.size, frame.size()), std::mem::replace(&mut cx.data, data));
                self.el.clone().paint(self, cx);
                (cx.size, cx.data) = outer;
            };
            match entrance {
                Some(e) => cx.transition(e.on_screen(self.rtl), frame.size(), paint),
                None => paint(cx),
            }
        }
        (cx.transform, cx.drift) = saved;
    }

    pub(crate) fn paint_children(&self, cx: &mut PaintCx) {
        for i in self.in_order() {
            if self.el.child_visible(self, i) {
                self.children[i].paint(cx);
            }
        }
    }

    /// Collects the gestures under `p`, innermost first. `p` and `to_window`
    /// are in the parent's space.
    pub(crate) fn hit(&self, p: Point, to_window: Affine, seeks: Seeks, out: &mut Vec<Hit>) -> bool {
        if self.el.ignores_hits() {
            return false;
        }
        let to_window = to_window * Affine::translate(self.frame.origin().to_vec2());
        let local = p - self.frame.origin().to_vec2();
        let inside = self.el.reaches(self, local);
        let shaped = if inside { self.touch_shape(local) } else { None };
        if !inside && (self.children.is_empty() || self.el.clips_hits()) || shaped == Some(false) {
            return false;
        }
        let mut child = false;
        if !self.children.is_empty() {
            let mut data = Vec::new();
            self.el.animatable(&mut data);
            let inner = self.el.hit_transform(self, self.frame.size(), &data, local);
            let (inner_point, to_window) = if inner == Affine::IDENTITY { (local, to_window) } else { (inner.inverse() * local, to_window * inner) };
            // Front to back.
            let moved = self.el.moved_children(self);
            child = moved.iter().rev().any(|(i, by)| self.children[*i].hit(by.inverse() * inner_point, to_window * *by, seeks, out));
            let mut any = |i: usize| {
                let reached = self.el.child_visible(self, i) && self.el.child_takes_hits(self, i) && self.el.child_takes_hits_at(self, i, inner_point);
                reached && self.children[i].hit(inner_point, to_window, seeks, out)
            };
            child = child || if self.el.first_child_in_front() { (0..self.children.len()).any(&mut any) } else { self.in_order().rev().any(&mut any) };
        }
        // Most views are somewhere else.
        if !child && !inside {
            return false;
        }
        if !child && inside && self.el.forwards_hits() {
            // A tap beside the content of a list row still activates the row.
            let before = out.len();
            self.first_gesture(to_window * Affine::translate(-self.frame.origin().to_vec2()), out);
            if self.el.keeps_taps() {
                let forwarded = out.split_off(before);
                out.extend(forwarded.into_iter().filter(|h| h.gesture.tap.is_none()));
            }
        }
        let gesture = self.el.gesture(self).filter(|_| self.el.takes_touch_at(local));
        let hovers = seeks == Seeks::Hover && self.el.hover().is_some();
        if !child && !(inside && (gesture.is_some() || hovers || shaped == Some(true) || self.el.is_opaque())) {
            return !out.is_empty() && inside;
        }
        let found = match seeks {
            Seeks::Touches => gesture,
            Seeks::Hover => self.el.hover().map(|f| Gesture { press: Some(f), ..Gesture::default() }),
        };
        if let Some(gesture) = found {
            out.push(Hit { id: self.id, gesture, to_local: to_window.inverse(), size: self.frame.size(), rtl: self.rtl });
        }
        true
    }

    /// The shape that a view has for touches is also that of its gestures, which
    /// are around it.
    fn touch_shape(&self, p: Point) -> Option<bool> {
        self.el.touch_shape(self, p).or_else(|| match &self.children[..] {
            [only] if self.el.is_modifier() => only.touch_shape(p - only.frame.origin().to_vec2()),
            _ => None,
        })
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
        hits.into_iter().map(|h| h.gesture).find(|g| g.tap.is_some())
    }
    fn first_gesture(&self, to_window: Affine, out: &mut Vec<Hit>) -> bool {
        if self.el.ignores_hits() {
            return false;
        }
        let to_window = to_window * Affine::translate(self.frame.origin().to_vec2());
        let own = self.el.gesture(self).filter(|g| g.fills_row);
        // A menu that opens when the row is held leaves taps to what is inside.
        let is_tap = own.as_ref().is_some_and(|g| g.tap.is_some());
        let inside = !is_tap && self.children.iter().enumerate().any(|(i, c)| self.el.child_takes_hits(self, i) && c.first_gesture(to_window, out));
        let found = own.is_some();
        out.extend(own.map(|gesture| Hit { id: self.id, gesture, to_local: to_window.inverse(), size: self.frame.size(), rtl: self.rtl }));
        inside || found
    }

    /// The controls that keys stand for, from the back to the front, with what a tap
    /// on them does. Each has the shortcut of the nearest view around it.
    pub(crate) fn shortcuts(&self, around: Option<KeyboardShortcut>, out: &mut Vec<Shortcut>) {
        if self.el.is_unreachable() {
            return;
        }
        let shortcut = self.el.keyboard_shortcut().copied().or(around);
        if let Some((keys, run)) = shortcut.zip(self.el.gesture(self).filter(|g| g.tap_count == 1).and_then(|g| g.tap)) {
            // Only the first one, should there be several.
            if out.iter().all(|s| s.keys != keys) {
                let middle = (self.frame.size().to_vec2() / 2.0).to_point();
                out.push(Shortcut { keys, control: self.id, run: Rc::new(move || run(middle)) });
            }
            return;
        }
        let modal = self.children.iter().rposition(|c| c.el.is_modal()).unwrap_or(0);
        for (i, c) in self.children.iter().enumerate().skip(modal) {
            if self.el.child_visible(self, i) {
                c.shortcuts(shortcut, out);
            }
        }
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

/// Keys that do what a tap on a control does.
pub(crate) struct Shortcut {
    pub keys: KeyboardShortcut,
    pub control: Id,
    pub run: Rc<dyn Fn()>,
}

/// What is looked for under a point.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seeks {
    Touches,
    /// Views that want to know that a pointer is above them. They are told
    /// through `press` of the gestures that are found.
    Hover,
}

pub(crate) struct Hit {
    pub id: Id,
    pub gesture: Gesture,
    pub to_local: Affine,
    pub size: Size,
    /// The gestures of the app measure from the right.
    pub rtl: bool,
}

#[derive(Clone)]
pub(crate) struct Drag {
    /// `None` accepts movement in any direction.
    pub axis: Option<crate::style::Axis>,
    pub min_distance: f64,
    /// Goes before all others when it starts within this distance of the leading
    /// edge, and after them elsewhere. It only goes away from that edge. Where
    /// that is on the right it is the distance from the left, below zero.
    pub leading_edge: Option<f64>,
    /// Refuses some movements, such as those past the end.
    pub accepts: Option<Rc<dyn Fn(Vec2) -> bool>>,
    /// Whether it is told places in the window rather than in the view.
    pub in_window: bool,
    pub changed: Rc<dyn Fn(DragValue)>,
    pub ended: Rc<dyn Fn(DragValue)>,
}

impl Drag {
    /// Whether a touch here is at the edge that it goes before all others at.
    pub fn starts_at_edge(&self, x: f64) -> Option<bool> {
        self.leading_edge.map(|w| if w < 0.0 { x >= -w } else { x <= w })
    }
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
    /// The view of the system that this is, which gets touches itself.
    pub native: Option<u64>,
    /// Gestures of the app.
    pub attached: Vec<crate::gesture::Attached>,
}

/// What is at the top or the bottom of a view, which decides how far a stack
/// puts its neighbour from it. Several views beside each other have several.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Rim {
    pub text: Option<Lines>,
    /// The size of the font of an icon.
    pub icon: Option<f64>,
    /// Anything else.
    pub plain: bool,
}
impl Rim {
    pub const PLAIN: Self = Rim { text: None, icon: None, plain: true };
    pub fn of_text(fonts: impl Iterator<Item = Lines>) -> Self {
        Rim { text: fonts.reduce(|a, b| if a.above >= b.above { a } else { b }), ..Rim::default() }
    }
    /// Of views that are beside each other.
    pub fn or(self, o: Rim) -> Rim {
        let text = match (self.text, o.text) {
            (Some(a), Some(b)) => Some(if a.above >= b.above { a } else { b }),
            (a, b) => a.or(b),
        };
        Rim { text, icon: if self.icon > o.icon { self.icon } else { o.icon }, plain: self.plain || o.plain }
    }
    /// How far a stack puts a view with the rim `below` from the one with this rim
    /// above it, as measured in SwiftUI.
    pub fn space_to(self, below: Rim) -> f64 {
        let mut most = f64::NEG_INFINITY;
        let mut at_least = |space: f64| most = most.max(space);
        // Texts keep the distance that lines of one text have. Icons have their
        // space inside.
        if let Some(b) = below.text {
            if self.text.is_some() {
                at_least(b.above_text());
            }
            if self.icon.is_some() {
                at_least(0.0);
            }
            if self.plain {
                at_least(b.above);
            }
        }
        if let Some(size) = below.icon {
            if self.text.is_some() || self.icon.is_some() {
                at_least(0.0);
            }
            if self.plain {
                at_least(0.1165 * size);
            }
        }
        if below.plain {
            if let Some(a) = self.text {
                at_least(a.below);
            }
            if let Some(size) = self.icon {
                at_least(1.0 + 0.1165 * size);
            }
            if self.plain {
                at_least(crate::views::DEFAULT_SPACING);
            }
        }
        if most.is_finite() { most } else { crate::views::DEFAULT_SPACING }
    }
}

/// What an alert or a confirmation dialog arranges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DialogPart {
    #[default]
    Other,
    /// The button that changes nothing.
    Cancel,
    Field,
}

/// Behaviour of a node. Every method has the default a wrapper around a single
/// child wants.
#[allow(unused_variables)]
pub(crate) trait Element: 'static {
    #[cfg(debug_assertions)]
    fn name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }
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
    /// The same near a point, for effects that are not affine.
    fn hit_transform(&self, n: &Node, size: Size, data: &[f64], at: Point) -> Affine {
        self.child_transform(n, size, data)
    }
    fn child_visible(&self, n: &Node, index: usize) -> bool {
        true
    }
    /// Whether touches reach a child that is visible.
    fn child_takes_hits(&self, n: &Node, index: usize) -> bool {
        true
    }
    /// The same for a touch at one place.
    fn child_takes_hits_at(&self, n: &Node, index: usize, at: Point) -> bool {
        true
    }
    /// Whether a touch at a place is for the view and what is in it.
    fn reaches(&self, n: &Node, at: Point) -> bool {
        n.frame.size().to_rect().contains(at)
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
    fn deep_guide(&self, n: &Node, a: HorizontalAlignment, size: Size, p: Proposal, cx: &mut LayoutCx) -> Option<f64> {
        match &n.children[..] {
            [only] if self.is_modifier() => only.deep_guide(a, size, p, cx),
            _ => None,
        }
    }
    /// What is at its top, or else at its bottom, for the space between views.
    fn rim(&self, n: &Node, top: bool) -> Rim {
        match n.children.first() {
            Some(first) if self.is_modifier() => first.rim(top),
            _ => Rim::PLAIN,
        }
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
    /// Whether its gesture is for a touch at this point of the view.
    fn takes_touch_at(&self, at: Point) -> bool {
        true
    }
    /// Blocks touches from reaching what is behind.
    fn is_opaque(&self) -> bool {
        false
    }
    /// Children that are painted somewhere else, in front of the others.
    fn moved_children(&self, n: &Node) -> Vec<(usize, Affine)> {
        Vec::new()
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
    /// Whether a touch at this point is one of the view, whatever is there.
    fn touch_shape(&self, n: &Node, p: Point) -> Option<bool> {
        None
    }
    fn forwards_hits(&self) -> bool {
        false
    }
    /// Whether taps beside its content are for the view itself all the same.
    fn keeps_taps(&self) -> bool {
        false
    }
    /// Wraps exactly one child and forwards its layout traits.
    fn is_modifier(&self) -> bool {
        false
    }
    fn priority(&self) -> Option<f64> {
        None
    }
    /// How far in front of its siblings it says that it is.
    fn depth(&self) -> Option<f64> {
        None
    }
    /// Told when a pointer comes above the view and when it leaves.
    fn hover(&self) -> Option<Rc<dyn Fn(bool)>> {
        None
    }
    /// The keys that stand for a tap on the first control inside.
    fn keyboard_shortcut(&self) -> Option<&KeyboardShortcut> {
        None
    }
    /// Whether keys do nothing here either, as in what is disabled or hidden.
    fn is_unreachable(&self) -> bool {
        false
    }
    /// Whether it keeps everything behind it from being used while it is open.
    fn is_modal(&self) -> bool {
        false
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
    /// The glass that the items of a bar share, and where it is.
    fn platters(&self, n: &Node) -> Option<(crate::views::Look, Vec<Rect>)> {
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
    /// Whether the line below a row of a list starts where this does, and not at
    /// the text that is in it.
    fn starts_line(&self) -> bool {
        false
    }
    /// Whether it is only there for those who cannot see.
    fn is_unseen(&self) -> bool {
        false
    }
    /// What it is among the views of an alert or a dialog.
    fn dialog_part(&self) -> DialogPart {
        DialogPart::Other
    }
    fn is_swipe_label(&self) -> bool {
        false
    }
    fn words(&self) -> Option<&Rc<Wording>> {
        None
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
    /// Places and scales what is inside, for matched views that cannot be laid
    /// out on their way.
    fn carry(&self, _: Affine) {}
    fn matched(&self) -> Option<Matched> {
        None
    }
    /// Whether the glass inside is drawn as one.
    fn gathers_glass(&self) -> bool {
        false
    }
    /// The rounded rectangle that hides everything behind the view, if it fills
    /// one, with its corner radius.
    fn silhouette(&self, n: &Node, size: Size) -> Option<f64> {
        match &n.children[..] {
            [first, ..] if self.is_modifier() => first.el.silhouette(first, size),
            _ => None,
        }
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

    /// Builds the component again at this time.
    pub(crate) fn tick_at(&mut self, time: f64) {
        let scope = self.store.scope(self.owner);
        self.store.ticks.borrow_mut().push((time, scope));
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
    /// Whether to call [`BindCx::describe`].
    #[cfg(debug_assertions)]
    pub fn is_inspected(&self) -> bool {
        crate::inspect::is_on()
    }
    #[cfg(debug_assertions)]
    pub fn describe(&mut self, name: &'static str, value: impl Fn() -> String + 'static) {
        let owner = self.cx.owner;
        if let Some(c) = self.cx.store.components.get_mut(&owner) {
            c.facts.push((name, Box::new(value)));
        }
    }
    pub fn state_object<T: 'static>(&mut self, object: &mut crate::state::StateObject<T>) {
        // Counted apart from states, whose numbers are places in a list.
        let key = ("object", self.objects);
        self.objects += 1;
        object.connect(|make| self.cx.scope(key, |cx| cx.local(make)));
    }
    pub fn namespace(&mut self, namespace: &mut crate::views::Namespace) {
        thread_local! {
            static NEXT: Cell<u64> = const { Cell::new(1) };
        }
        let key = ("namespace", self.objects);
        self.objects += 1;
        *namespace = *self.cx.scope(key, |cx| cx.local(|| crate::views::Namespace(NEXT.replace(NEXT.get() + 1))));
    }
    pub fn gesture_state<T: 'static>(&mut self, state: &mut crate::gesture::GestureState<T>) {
        self.state(&mut state.value);
    }
    /// How the numbers of an animatable view move, and the animation if they
    /// are to go somewhere else.
    pub(crate) fn motion(&mut self, to: &[f64]) -> (Rc<RefCell<Motion>>, Option<Animation>) {
        let motion = self.cx.scope("animatable", |cx| cx.local(|| (RefCell::new(to.to_vec()), Rc::new(RefCell::new(Motion::new(to))))));
        let changed = motion.0.replace(to.to_vec()) != to;
        if motion.1.borrow().len() != to.len() {
            motion.1.replace(Motion::new(to));
        }
        let animation = self.cx.store.animation.filter(|_| changed);
        self.cx.store.started += u64::from(animation.is_some());
        (motion.1.clone(), animation)
    }
    pub(crate) fn tick(&mut self) {
        self.cx.tick_at(now());
    }
    pub fn scaled_metric(&mut self, value: &mut crate::state::ScaledMetric) {
        let env = &self.cx.env;
        let pixels = value.base * value.style.growth(env.settings.dynamic_type_size) * env.display_scale;
        // To whole pixels, unless it is as it was written.
        value.now = if env.settings.dynamic_type_size == crate::style::DynamicTypeSize::Large { value.base } else { pixels.round() / env.display_scale };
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
        let turn = |r: Rect| if r.x0 == NOWHERE.x0 { r } else { Rect::new(ends - r.x1, r.y0, ends - r.x0, r.y1) };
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

    /// Keeps space free at the edges of a frame of this size: what is in it is
    /// laid out without that, and can go on under it.
    pub(crate) fn reserve<R>(&mut self, size: Size, taken: Insets, f: impl FnOnce(&mut Self) -> R) -> R {
        // Where the safe area ends on one side, and how far it can be left there.
        // Beside something else that is no further than the frame.
        let side = |frame: f64, taken: f64, safe: f64, full: f64, way: f64| match safe == NOWHERE.x0 {
            // A place in what scrolls does not matter by itself.
            true if taken == 0.0 => (safe, full),
            false if (frame - safe) * way <= 0.5 => (((frame + taken * way) * way).max(safe * way) * way, full),
            _ => (frame + taken * way, frame),
        };
        let (frame, outer, full) = (Rect::from_origin_size(self.origin, size), self.safe, self.full);
        let (x0, y0) = (side(frame.x0, taken.x0, outer.x0, full.x0, 1.0), side(frame.y0, taken.y0, outer.y0, full.y0, 1.0));
        let (x1, y1) = (side(frame.x1, taken.x1, outer.x1, full.x1, -1.0), side(frame.y1, taken.y1, outer.y1, full.y1, -1.0));
        self.full = Rect::new(x0.1, y0.1, x1.1, y1.1);
        let result = self.with_safe(Rect::new(x0.0, y0.0, x1.0, y1.0), f);
        self.full = full;
        result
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
    /// Pixels per point of the screen.
    pub(crate) display_scale: f64,
    /// Visible window area.
    pub(crate) clip: Rect,
    /// The clip and opacity to return to as layers end.
    layers: Vec<(Rect, f64)>,
    /// Product of the opacity layers around the node.
    pub(crate) alpha: f64,
    /// How many effects around the node make a picture of it first.
    groups: usize,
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
    /// How far the containers around the node are from where they belong, in the
    /// window.
    drift: Vec2,
    /// What is painted is on its way out.
    pub(crate) leaving: bool,
    /// The view that a page is growing out of, which is not drawn in its place.
    pub(crate) zooming: Option<MatchKey>,
    /// What it draws, and where it is.
    pub(crate) zoomed: Option<Zoomed>,
}
pub(crate) struct Zoomed {
    pub ops: Vec<DrawOp>,
    /// In the window.
    pub place: Rect,
    pub corner: f64,
}

impl<'a> PaintCx<'a> {
    pub(crate) fn new(store: &'a Store, text: &'a mut TextSystem, scene: &'a mut Scene, window: Size) -> Self {
        PaintCx {
            store,
            text,
            scene,
            transform: Affine::IDENTITY,
            display_scale: 1.0,
            clip: Rect::from_origin_size(Point::ZERO, window),
            layers: Vec::new(),
            alpha: 1.0,
            groups: 0,
            gathering: crate::views::Gathering::Off,
            scrollers: Vec::new(),
            size: window,
            data: Vec::new(),
            animating: false,
            incomplete: false,
            wake: None,
            behind: 0.0,
            drift: Vec2::ZERO,
            leaving: false,
            zooming: None,
            zoomed: None,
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
        self.stroke_styled(path, kurbo::Stroke::new(width).with_caps(kurbo::Cap::Butt).with_join(kurbo::Join::Miter), brush);
    }
    pub(crate) fn stroke_styled(&mut self, path: BezPath, style: kurbo::Stroke, brush: Brush) {
        self.scene.ops.push(DrawOp::Stroke { path, style, brush, transform: self.transform });
    }
    /// Applies an effect to everything that `paint` draws, as one picture.
    pub(crate) fn group(&mut self, effect: Effect, paint: impl FnOnce(&mut Self)) {
        let below = std::mem::take(&mut self.scene.ops);
        self.groups += 1;
        paint(self);
        self.groups -= 1;
        let content = std::mem::replace(&mut self.scene.ops, below);
        if content.iter().any(|op| matches!(op, DrawOp::Native { .. })) {
            self.around_natives(effect, content);
        } else if !content.is_empty() {
            self.scene.ops.push(DrawOp::Group { effect, content: Rc::new(content) });
        }
    }
    /// Whether what is painted can blend with everything that is behind it.
    pub(crate) fn sees_behind(&self) -> bool {
        self.groups == 0 && self.alpha == 1.0
    }
    /// Effects do not reach views of the system, which are not in the picture.
    /// They can have a shadow, and the shape of a mask.
    fn around_natives(&mut self, effect: Effect, content: Vec<DrawOp>) {
        match effect {
            Effect::Shadow { .. } => {
                let filled = |op: &DrawOp| match op {
                    DrawOp::Native { size, transform, backdrop, .. } => {
                        DrawOp::FillRect { rect: Rect::from_origin_size(Point::ZERO, *size), color: *backdrop, transform: *transform }
                    }
                    op => op.clone(),
                };
                self.scene.ops.push(DrawOp::Group { effect, content: Rc::new(content.iter().map(filled).collect()) });
                self.scene.ops.extend(content);
            }
            Effect::Mask(mask) => match &mask[..] {
                [DrawOp::Fill { path, transform, .. }] => {
                    self.scene.ops.push(DrawOp::PushClip { path: path.clone(), transform: *transform });
                    self.scene.ops.extend(content);
                    self.scene.ops.push(DrawOp::Pop);
                }
                _ => self.scene.ops.extend(content),
            },
            _ => self.scene.ops.extend(content),
        }
    }
    pub(crate) fn blurred(&mut self, radius: f64, paint: impl FnOnce(&mut Self)) {
        let radius = radius * scale_of(self.transform);
        if radius < 0.05 { paint(self) } else { self.group(Effect::Blur(radius), paint) }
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
    /// Paints a view that is on its way in or out.
    fn transition(&mut self, e: Entrance, size: Size, paint: impl FnOnce(&mut Self)) {
        let (shown, moving) = e.shown.value();
        self.animating |= moving;
        let (h, hidden) = (e.hidden, 1.0 - shown);
        if hidden.abs() < 1e-6 {
            return paint(self);
        }
        let mut t = Affine::translate(((h.shift.0 * size.width + h.offset.0) * hidden, (h.shift.1 * size.height + h.offset.1) * hidden));
        if h.scale != 1.0 {
            let c = h.anchor.point(size).to_vec2();
            t *= Affine::translate(c) * Affine::scale((h.scale + (1.0 - h.scale) * shown).max(0.001)) * Affine::translate(-c);
        }
        let opacity = h.opacity + (1.0 - h.opacity) * shown;
        self.with_transform(t, |cx| {
            let faded = |cx: &mut Self| {
                if opacity < 1.0 {
                    cx.push_opacity(opacity);
                    paint(cx);
                    cx.pop();
                } else {
                    paint(cx);
                }
            };
            cx.blurred(h.blur * hidden.max(0.0), faded);
        });
    }
    /// Paints removed views that are still transitioning out: those whose glass
    /// belongs to `container`, or those without one.
    pub(crate) fn paint_ghosts(&mut self, container: Option<Id>) {
        let store = self.store;
        let noticed = store.noticed.borrow().len();
        for g in store.ghosts.iter().filter(|g| g.container == container) {
            if !g.exit.shown.value().1 {
                continue;
            }
            self.animating = true;
            // Its place is in the window, whatever this is painted in.
            let saved = std::mem::replace(&mut self.transform, g.transform * Affine::translate(g.node.frame.origin().to_vec2()));
            self.transition(g.exit.on_screen(g.node.rtl), g.node.frame.size(), |cx| {
                cx.with_transform(Affine::translate(-g.node.frame.origin().to_vec2()), |cx| g.node.paint(cx));
            });
            self.transform = saved;
        }
        // Their state is gone, and what happens to them is nobody's concern.
        store.noticed.borrow_mut().truncate(noticed);
    }
}
/// How much longer a transform makes things, on average.
pub(crate) fn scale_of(t: Affine) -> f64 {
    t.determinant().abs().sqrt()
}
impl Store {
    pub(crate) fn drop_finished_ghosts(&mut self) {
        self.ghosts.retain(|g| g.exit.shown.value().1);
    }
}
