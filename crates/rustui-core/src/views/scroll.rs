//! Scrolling with iOS physics.

use super::modifiers::ElementExt;
use super::presentation::SheetState;
use crate::accessibility::{AccessCx, ContainerKind};
use crate::animation::Animation;
use crate::element::*;
use crate::geometry::*;
use crate::state::{Binding, request_repaint};
use crate::style::Axis;
use crate::task::{LocalFuture, Task, Tied};
use crate::view::{View, component, primitive};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};

/// A scrollable region. Content continues under bars at the screen's edges.
#[derive(Clone)]
pub struct ScrollView<C> {
    axis: Axis,
    /// Scrolls sideways as well.
    both: bool,
    content: C,
    indicators: bool,
}
/// In `ui!`: `ScrollView { .. }`, `ScrollView(.horizontal, showsIndicators: false) { ..
/// }`.
#[allow(non_snake_case)]
pub fn ScrollView<C: View>(content: C) -> ScrollView<C> {
    ScrollView { axis: Axis::Vertical, both: false, content, indicators: true }
}
impl<C> ScrollView<C> {
    /// One axis, or `[Axis::Horizontal, Axis::Vertical]` for both. In `ui!`:
    /// `ScrollView([.horizontal, .vertical])`.
    pub fn axis(mut self, axes: impl IntoIterator<Item = Axis>) -> Self {
        let (mut across, mut down) = (false, false);
        axes.into_iter().for_each(|a| if a == Axis::Horizontal { across = true } else { down = true });
        self.axis = if across && !down { Axis::Horizontal } else { Axis::Vertical };
        self.both = across && down;
        self
    }
    /// Whether to show how far it has scrolled.
    pub fn shows_indicators(mut self, shows: bool) -> Self {
        self.indicators = shows;
        self
    }
}
/// When scrolling puts the keyboard away, for `.scrollDismissesKeyboard(..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollDismissesKeyboardMode {
    /// Never, except in a `TextEditor`, which does it interactively.
    #[default]
    Automatic,
    /// As soon as a finger scrolls.
    Immediately,
    /// When the finger reaches the keyboard on its way down.
    Interactively,
    Never,
}
impl ScrollDismissesKeyboardMode {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const IMMEDIATELY: Self = Self::Immediately;
    pub const INTERACTIVELY: Self = Self::Interactively;
    pub const NEVER: Self = Self::Never;
}

primitive!([C: View] ScrollView<C>, |this, cx| {
    let state = cx.local(ScrollState::default);
    // Scrolling content behaves like a stack along the other axis.
    let scroll = (this.axis, state.clone());
    let vertical = this.axis == Axis::Vertical;
    let margins = cx.env.content_margins;
    state.margins.set(if vertical { (margins.y0, margins.y1) } else { (margins.x0, margins.x1) });
    if let Some(reader) = &cx.env.scroll_reader {
        reader.add(&state);
    }
    let sideways = this.both.then(|| cx.scope("sideways", |cx| cx.local(ScrollState::default)));
    let extras = Extras {
        goal: cx.env.scroll_goal.clone(),
        margins,
        behavior: cx.env.scroll_targets,
        anchor: cx.env.scroll_anchor,
        position: cx.env.scroll_position.clone(),
        refresh: cx.env.refresh.clone().filter(|_| vertical),
        spinner: crate::style::Color::GRAY.resolve(cx.env.look()),
        sheet: cx.env.sheet.clone().filter(|_| vertical),
        tab: cx.env.tab_top.clone().filter(|_| vertical),
        edges: cx.env.scroll_edges,
        disabled: cx.env.scroll_disabled,
        unclipped: cx.env.scroll_clip_disabled,
        observers: cx.env.scroll_observers.clone(),
    };
    let inside = |e: &mut crate::env::Env| {
        (e.stack, e.scroll) = (Some(this.axis), Some(scroll));
        // These are for this scroll view, not for those inside it.
        (e.content_margins, e.scroll_targets, e.scroll_position, e.scroll_goal) = (Insets::ZERO, None, None, None);
        (e.scroll_anchor, e.scroll_clip_disabled) = (None, false);
        e.scroll_observers.clear();
        if vertical {
            e.refresh = None;
        }
    };
    let kids = cx.with_env(inside, |cx| cx.collect("s", |cx| super::VStack(this.content).build(cx)));
    let bar = cx.env.nav.as_ref().filter(|_| this.axis == Axis::Vertical).map(|n| n.info.clone());
    let folding = cx.env.folding.clone().filter(|_| this.axis == Axis::Vertical);
    let dark = cx.env.scheme == crate::style::ColorScheme::Dark;
    let backdrop = cx.env.backdrop.resolve(cx.env.look());
    let dismisses = cx.env.scroll_dismisses;
    let indicators = this.indicators && !cx.env.indicators_hidden;
    cx.push(ScrollEl { axis: this.axis, state, sideways, indicators, bar, folding, dark, backdrop, dismisses, passive: false, extras, laid: Cell::default() }, kids);
});

/// Position and momentum along one axis, in points.
#[derive(Default)]
pub(crate) struct ScrollState {
    /// 0 is the resting position at the top; the content moves up as it grows.
    pub offset: Cell<f64>,
    velocity: Cell<f64>,
    /// Offset when the finger went down.
    grabbed: Cell<Option<f64>>,
    last_step: Cell<f64>,
    last_active: Cell<f64>,
    pub max: Cell<f64>,
    /// Offset at the last frame, and how far it has gone down without turning
    /// back, for tab bars that fold.
    seen: Cell<Option<f64>>,
    down: Cell<f64>,
    pub viewport: Cell<f64>,
    /// How far the view extends past its frame, under bars.
    insets: Cell<(f64, f64)>,
    /// How far what scrolls down can go on beside the frame, at its leading and its
    /// trailing side.
    pub beside: Cell<(f64, f64)>,
    /// Scrolling never comes to rest between the top and here, so that a large
    /// title is either whole or gone.
    snap: Cell<f64>,
    /// Where it is heading instead.
    snapping: Cell<Option<f64>>,
    /// A wheel may still be turning until this time.
    hold: Cell<f64>,
    /// Where it rests at the top: below 0 while the content is refreshed.
    rest: Cell<f64>,
    /// Since when the content is refreshed.
    refreshing: Cell<Option<f64>>,
    refresh: RefCell<Option<Tied>>,
    /// The way to somewhere that code asked for.
    heading: Cell<Option<Tween>>,
    seeking: Cell<Option<Seek>>,
    /// Space around the content along the axis.
    margins: Cell<(f64, f64)>,
    /// A finger let go, and where to stop is still to be decided.
    landing: Cell<bool>,
    /// What the scroll position binding was last known to be.
    position: Cell<Option<u64>>,
    /// The last [`ScrollPosition`] that it went to, by number.
    goal: Cell<u64>,
    pub painted: Cell<bool>,
    /// It was where `.defaultScrollAnchor(..)` wants it when it was last painted.
    at_anchor: Cell<bool>,
}

/// Where a scroll view may come to rest, for `.scrollTargetBehavior(..)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollTargetBehavior {
    /// At multiples of its own size.
    Paging,
    /// Where one of the views in the `.scrollTargetLayout()` starts.
    ViewAligned,
}
impl ScrollTargetBehavior {
    pub const PAGING: Self = Self::Paging;
    pub const VIEW_ALIGNED: Self = Self::ViewAligned;
}

/// What a scroll view is to show.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    /// A view, by the hash of its id.
    View(u64),
    Edge(Edge),
    /// Distances from the start of the content.
    At(Option<f64>, Option<f64>),
}
/// On the way there.
#[derive(Clone, Copy)]
struct Seek {
    to: Goal,
    anchor: Option<UnitPoint>,
    animation: Option<Animation>,
    started: bool,
}
/// Numbers hash alike whatever their type is, as a literal in a call is an
/// `i32` where the items may be `usize`.
#[derive(Default)]
struct ValueHasher(std::hash::DefaultHasher);
macro_rules! by_value {
    ($($method:ident: $ty:ty),*) => {$(fn $method(&mut self, value: $ty) {
        self.0.write_i128(value as i128);
    })*};
}
impl Hasher for ValueHasher {
    fn finish(&self) -> u64 {
        self.0.finish()
    }
    fn write(&mut self, bytes: &[u8]) {
        self.0.write(bytes);
    }
    by_value!(write_u8: u8, write_u16: u16, write_u32: u32, write_u64: u64, write_u128: u128, write_usize: usize);
    by_value!(write_i8: i8, write_i16: i16, write_i32: i32, write_i64: i64, write_i128: i128, write_isize: isize);
}
pub(crate) fn hash_of(value: &impl Hash) -> u64 {
    let mut h = ValueHasher::default();
    value.hash(&mut h);
    h.finish()
}

/// What `.refreshable { .. }` runs.
pub(crate) struct Refresh(RefCell<Rc<dyn Fn() -> LocalFuture>>);
/// How far content is pulled down before it is refreshed, and how far it stays
/// down meanwhile.
const PULL: f64 = 190.0;
const REFRESHING: f64 = 60.0;

/// UIScrollView's normal deceleration rate, per millisecond.
const DECELERATION: f64 = 0.998;
const RUBBER_BAND: f64 = 0.55;

pub(crate) fn rubber_band(distance: f64, dimension: f64) -> f64 {
    if dimension <= 0.0 { 0.0 } else { (1.0 - 1.0 / (distance * RUBBER_BAND / dimension + 1.0)) * dimension }
}

impl ScrollState {
    pub fn drag(&self, translation: f64) {
        let start = self.grabbed.get().unwrap_or_else(|| {
            self.grabbed.set(Some(self.offset.get()));
            self.stop();
            self.offset.get()
        });
        let (raw, max, d) = (start - translation, self.max.get(), self.viewport.get());
        self.offset.set(if raw < 0.0 {
            -rubber_band(-raw, d)
        } else if raw > max {
            max + rubber_band(raw - max, d)
        } else {
            raw
        });
        self.velocity.set(0.0);
        self.last_active.set(now());
        request_repaint();
    }
    pub fn release(&self, velocity: f64) {
        self.grabbed.set(None);
        self.landing.set(true);
        self.velocity.set(-velocity);
        self.last_step.set(now());
        request_repaint();
    }
    pub fn wheel(&self, delta: f64) {
        self.offset.set((self.offset.get() - delta).clamp(0.0, self.max.get()));
        self.stop();
        self.last_active.set(now());
        self.hold.set(now() + 0.15);
        request_repaint();
    }
    /// Follows content that moved because something before it changed.
    pub fn shift(&self, by: f64) {
        self.offset.set(self.offset.get() + by);
        self.grabbed.set(self.grabbed.get().map(|g| g + by));
        self.snapping.set(self.snapping.get().map(|s| s + by));
    }
    /// Scrolls just far enough to show what is between `start` and `end`, in
    /// the coordinates of the content.
    fn show(&self, start: f64, end: f64) {
        if self.grabbed.get().is_some() {
            return;
        }
        let from = self.snapping.get().unwrap_or(self.offset.get());
        let to = from.min(start).max(end - self.viewport.get()).clamp(0.0, self.max.get());
        if to != from {
            self.velocity.set(0.0);
            self.last_step.set(now());
            self.snapping.set(Some(to));
            request_repaint();
        }
    }
    /// Scrolls as far as fits on screen. Returns the number of the page it goes
    /// to and how many there are, or nothing at the end.
    fn turn_page(&self, forward: bool) -> Option<(usize, usize)> {
        let (view, max) = (self.viewport.get().max(1.0), self.max.get());
        let from = self.snapping.get().unwrap_or(self.offset.get());
        let to = if forward { from + view } else { from - view }.clamp(0.0, max);
        if to == from {
            return None;
        }
        self.velocity.set(0.0);
        self.last_step.set(now());
        self.snapping.set(Some(to));
        request_repaint();
        let page = |offset: f64| (offset / view - 0.01).ceil() as usize + 1;
        Some((page(to), page(max)))
    }
    fn stop(&self) {
        self.velocity.set(0.0);
        self.snapping.set(None);
        self.heading.set(None);
        self.seeking.set(None);
    }
    /// The nearest offset where the content may rest.
    fn clamped(&self, x: f64) -> f64 {
        x.clamp(self.rest.get(), self.max.get().max(self.rest.get()))
    }
    pub fn scroll_to_top(&self) {
        self.stop();
        self.head_for(0.0, Some(Animation::spring(0.5, 1.0)));
    }
    fn head_for(&self, offset: f64, animation: Option<Animation>) {
        let to = self.clamped(offset);
        self.velocity.set(0.0);
        match animation {
            Some(a) => {
                let mut t = Tween::at(self.offset.get());
                t.retarget(to, a);
                self.heading.set(Some(t));
            }
            None => self.offset.set(to),
        }
        self.last_active.set(now());
        request_repaint();
    }
    fn seek(&self, to: Goal, anchor: Option<UnitPoint>, animation: Option<Animation>) {
        self.stop();
        self.seeking.set(Some(Seek { to, anchor, animation, started: false }));
        request_repaint();
    }
    /// Whether it is, or will be, at a share of the way to the end.
    fn is_at(&self, share: f64) -> bool {
        let to = self.heading.get().map_or(self.offset.get(), |h| h.to);
        (to - self.max.get() * share).abs() < 1.0
    }
    /// Goes to a share of the way to the end, after what is there has changed.
    fn stay_at(&self, share: f64, animation: Option<Animation>) {
        let to = self.max.get() * share;
        match self.heading.get() {
            _ if self.is_held() || self.velocity.get() != 0.0 || self.is_at(share) => {}
            // On its way already.
            Some(mut t) if animation.is_none() => {
                t.to = to;
                self.heading.set(Some(t));
            }
            _ => self.head_for(to, animation),
        }
    }

    /// Scrolls by a little, as when something is dragged along the edge.
    pub fn nudge(&self, by: f64) {
        self.offset.set(self.clamped(self.offset.get() + by));
        request_repaint();
    }
    pub fn glide_to(&self, offset: f64) {
        self.stop();
        self.head_for(offset, Some(Animation::spring(0.4, 1.0)));
    }
    /// Stops where it is, and then goes to the nearest multiple of `step` as if
    /// a finger had let go. Returns whether it was moving.
    pub fn halt(&self) -> bool {
        let moving = self.velocity.get() != 0.0 || self.snapping.get().is_some() || self.heading.get().is_some();
        self.stop();
        self.landing.set(moving);
        moving
    }
    /// Has scrolling end at this page or one next to it.
    pub fn land_on_next(&self, page: f64) {
        let x = self.offset.get();
        if self.grabbed.get().is_none() && self.landing.take() && x >= 0.0 && x <= self.max.get() {
            let end = ((x + self.velocity.get() * 0.5) / page).round().clamp((x / page).floor(), (x / page).ceil());
            self.snapping.set(Some((end * page).clamp(0.0, self.max.get())));
            self.last_step.set(now());
        }
    }
    /// Has scrolling end at a multiple of `step`.
    pub fn land_on_multiples(&self, step: f64) {
        let x = self.offset.get();
        if self.grabbed.get().is_none() && self.landing.take() && x >= 0.0 && x <= self.max.get() {
            let end = x + self.velocity.get() * 0.5;
            self.snapping.set(Some(((end / step).round() * step).clamp(0.0, self.max.get())));
            self.last_step.set(now());
        }
    }
    pub fn is_held(&self) -> bool {
        self.grabbed.get().is_some()
    }
    /// Whether it goes on by itself, or comes back from past an edge.
    fn is_moving(&self) -> bool {
        let x = self.offset.get();
        self.velocity.get() != 0.0 || self.snapping.get().is_some() || self.clamped(x) != x
    }
    /// How far a large title has been scrolled away.
    pub fn collapsed(&self) -> f64 {
        self.offset.get().clamp(0.0, self.snap.get())
    }
    /// How far the view extends above its frame.
    pub fn inset(&self) -> f64 {
        self.insets.get().0
    }
    /// The same below its frame.
    pub fn inset_below(&self) -> f64 {
        self.insets.get().1
    }

    fn start_refresh(self: &Rc<Self>, refresh: &Refresh) {
        crate::platform::feedback(crate::platform::SensoryFeedback::IMPACT);
        self.refreshing.set(Some(now()));
        self.rest.set(-REFRESHING);
        let (work, state) = (refresh.0.borrow().clone(), Rc::downgrade(self));
        let task = Task::new(async move {
            work().await;
            if let Some(s) = state.upgrade() {
                s.refreshing.set(None);
                s.rest.set(0.0);
                s.last_step.set(now());
                request_repaint();
            }
        });
        self.refresh.replace(Some(Tied(task)));
    }

    /// Advances momentum and bounce; returns whether it is still moving.
    pub fn step(&self) -> bool {
        let t = now();
        let dt = (t - self.last_step.replace(t)).clamp(0.0, 0.1);
        if self.grabbed.get().is_some() {
            return false;
        }
        if let Some(heading) = self.heading.get() {
            let (x, moving) = heading.value();
            self.offset.set(x);
            self.last_active.set(t);
            if !moving {
                self.heading.set(None);
            }
            return true;
        }
        let rest = self.rest.get();
        let max = self.max.get().max(rest);
        // Small fixed steps keep the motion independent of the frame rate.
        let steps = (dt * 1000.0).round() as usize;
        let (mut x, mut v, mut snapping) = (self.offset.get(), self.velocity.get(), self.snapping.get());
        let snap = self.snap.get().min(max).max(0.0);
        let between = |x: f64| x > 0.0 && x < snap;
        let held = t < self.hold.get();
        for _ in 0..steps {
            if snapping.is_none() && between(x) && v.abs() < 150.0 && !held {
                snapping = Some(if x + v * 0.2 > snap / 2.0 { snap } else { 0.0 });
            }
            let target = snapping.unwrap_or(x).clamp(rest, max);
            if x == target {
                v *= DECELERATION;
            } else {
                // Critically damped spring back to the edge.
                const OMEGA: f64 = 12.0;
                v += (-OMEGA * OMEGA * (x - target) - 2.0 * OMEGA * v) * 0.001;
            }
            let next = x + v * 0.001;
            if x != target && (next - target) * (x - target) <= 0.0 {
                (x, v, snapping) = (target, 0.0, None);
                break;
            }
            x = next;
        }
        let target = snapping.unwrap_or(x).clamp(rest, max);
        if x == target && v.abs() < 6.0 {
            v = 0.0;
        } else if x != target && v.abs() < 2.0 && (x - target).abs() < 0.2 {
            (x, v, snapping) = (target, 0.0, None);
        }
        self.snapping.set(snapping);
        self.offset.set(x);
        self.velocity.set(v);
        let moving = v != 0.0 || x != target || between(x);
        if moving {
            self.last_active.set(t);
        }
        moving
    }
}

/// A scroll view that is being painted.
#[derive(Clone)]
pub(crate) struct Scroller {
    state: Rc<ScrollState>,
    axis: Axis,
    /// From the content's coordinates to the window's.
    to_window: Affine,
    /// Whether it scrolls from the right to the left.
    rtl: bool,
}
impl Scroller {
    /// Length of the visible part once animations have ended.
    pub fn viewport(&self) -> f64 {
        self.state.viewport.get()
    }
    pub fn turn_page(&self, axis: Option<Axis>, forward: bool) -> Option<(usize, usize)> {
        // Fingers move the other way there, but "next" is always forwards.
        let forward = forward != (self.rtl && axis == Some(Axis::Horizontal));
        axis.is_none_or(|a| a == self.axis).then(|| self.state.turn_page(forward)).flatten()
    }
    /// The part of the window that it scrolls in, without what is under bars.
    pub fn window(&self) -> Rect {
        let (from, to) = (self.state.offset.get(), self.state.offset.get() + self.state.viewport.get());
        // Whatever is beside it is not its business.
        let far = 1e6;
        let area = match self.axis {
            Axis::Horizontal if self.rtl => Rect::new(-from, -far, self.viewport() - from, far),
            Axis::Horizontal => Rect::new(from, -far, to, far),
            Axis::Vertical => Rect::new(-far, from, far, to),
        };
        self.to_window.transform_rect_bbox(area)
    }
    /// How much of an area of the window is out of sight, from 0 to 1, negative
    /// at the start. `None` for the other axis.
    pub fn beyond(&self, area: Rect, axis: Option<Axis>) -> Option<f64> {
        if axis.is_some_and(|a| a != self.axis) {
            return None;
        }
        let r = self.to_window.inverse().transform_rect_bbox(area);
        let (start, end) = if self.axis == Axis::Horizontal { (r.x0, r.x1) } else { (r.y0, r.y1) };
        let (from, length) = (self.state.offset.get(), (end - start).max(1.0));
        let (before, after) = (from - start, end - from - self.state.viewport.get());
        Some(if before > 0.0 { -(before / length).min(1.0) } else { (after / length).clamp(0.0, 1.0) })
    }
    /// Whether there is more than fits.
    pub fn is_longer(&self) -> bool {
        self.state.max.get() > 0.0
    }
    /// Goes to the end at once.
    pub fn show_end(&self) {
        self.state.offset.set(self.state.max.get());
    }
    /// Scrolls an area of the window into view.
    pub fn show(&self, area: Rect) {
        let r = self.to_window.inverse().transform_rect_bbox(area);
        match self.axis {
            Axis::Horizontal if self.rtl => self.state.show(self.viewport() - r.x1, self.viewport() - r.x0),
            Axis::Horizontal => self.state.show(r.x0, r.x1),
            Axis::Vertical => self.state.show(r.y0, r.y1),
        }
    }
}

pub(crate) struct ScrollEl {
    axis: Axis,
    state: Rc<ScrollState>,
    /// The other way, if it scrolls along both axes.
    sideways: Option<Rc<ScrollState>>,
    indicators: bool,
    /// The navigation bar that reacts to this view's position.
    bar: Option<Rc<super::NavInfo>>,
    /// The tab bar that folds as this view scrolls down.
    folding: Option<Rc<super::Folding>>,
    dark: bool,
    /// The page's background.
    backdrop: [f32; 4],
    dismisses: ScrollDismissesKeyboardMode,
    /// Leaves drags to the views around it while everything fits.
    passive: bool,
    extras: Extras,
    /// The size of the content without the space around it, that of the frame, and
    /// what is in the way at its edges.
    laid: Cell<(Size, Size, Insets)>,
}
/// What the modifiers of a scroll view ask for.
#[derive(Default)]
struct Extras {
    /// Space around the content.
    margins: Insets,
    behavior: Option<ScrollTargetBehavior>,
    /// Which part of the content to show first, and to keep in sight.
    anchor: Option<UnitPoint>,
    position: Option<Rc<dyn Position>>,
    goal: Option<Binding<ScrollPosition>>,
    refresh: Option<Rc<Refresh>>,
    spinner: [f32; 4],
    /// The sheet that a drag may move instead of the content.
    sheet: Option<Rc<SheetState>>,
    /// Told that this is what a tap on the current tab scrolls.
    tab: Option<Rc<super::TabTop>>,
    edges: (super::ScrollEdgeEffectStyle, super::ScrollEdgeEffectStyle),
    /// Only code scrolls it.
    disabled: bool,
    /// What sticks out is seen.
    unclipped: bool,
    observers: Vec<Rc<ScrollObserver>>,
}
impl ScrollEl {
    fn pick(&self, p: Point) -> f64 {
        if self.axis == Axis::Horizontal { p.x } else { p.y }
    }
    /// Where a view with this id is in the content.
    fn find(&self, n: &Node, id: u64) -> Option<Rect> {
        fn find(n: &Node, id: u64, outer: Vec2) -> Option<Rect> {
            let frame = n.frame + outer;
            if n.el.identity().is_some_and(|i| i.0 == id) {
                return Some(frame);
            }
            if let Some(r) = n.el.locate(n, id) {
                return Some(r + frame.origin().to_vec2());
            }
            let inner = frame.origin().to_vec2() + n.el.child_transform(n, n.frame.size(), &[]).translation();
            n.children.iter().find_map(|c| find(c, id, inner))
        }
        find(&n.children[0], id, Vec2::ZERO)
    }
    /// The start of the target nearest to `at`, for views that align.
    fn target(&self, n: &Node, at: f64) -> Option<(f64, Option<Target>)> {
        /// The stack that is marked as having the targets.
        fn marked(n: &Node, outer: Vec2) -> Option<(&Node, Vec2)> {
            let origin = outer + n.frame.origin().to_vec2();
            if n.el.is_target_layout() {
                return Some((n, origin));
            }
            n.children.iter().find_map(|c| marked(c, origin))
        }
        let (mut container, mut origin) = marked(&n.children[0], Vec2::ZERO).unwrap_or((&n.children[0], n.children[0].frame.origin().to_vec2()));
        while container.el.target_near(container, 0.0).is_none()
            && let [only] = &container.children[..]
        {
            origin += only.frame.origin().to_vec2();
            container = only;
        }
        let base = self.pick(origin.to_point());
        if let Some((start, target)) = container.el.target_near(container, at - base) {
            return Some((start + base, target));
        }
        let start = |c: &Node| base + self.pick(c.frame.origin());
        let nearest = container.children.iter().min_by(|a, b| (start(a) - at).abs().total_cmp(&(start(b) - at).abs()))?;
        Some((start(nearest), target_of(nearest)))
    }
    /// Decides where scrolling ends once the finger is gone.
    fn land(&self, n: &Node) {
        let s = &self.state;
        let Some(behavior) = self.extras.behavior else { return };
        let (x, v, max) = (s.offset.get(), s.velocity.get(), s.max.get());
        if x <= 0.0 || x >= max {
            return;
        }
        // Where it would come to rest by itself.
        let end = x + v * 0.5;
        let stop = match behavior {
            ScrollTargetBehavior::Paging => {
                let page = s.viewport.get().max(1.0);
                // One page at a time, however hard the push.
                (end / page).round().clamp((x / page).floor(), (x / page).ceil()) * page
            }
            ScrollTargetBehavior::ViewAligned => match self.target(n, end + s.margins.get().0) {
                Some((start, _)) => start - s.margins.get().0,
                None => return,
            },
        };
        s.snapping.set(Some(stop.clamp(0.0, max)));
    }
    /// Goes to the view that code asked for, which may turn out to be elsewhere
    /// as rows on the way are measured.
    fn follow_seek(&self, n: &Node) {
        let s = &self.state;
        let Some(mut seek) = s.seeking.get() else { return };
        let (view, (before, after), x) = (s.viewport.get(), s.margins.get(), s.offset.get());
        let id = match seek.to {
            Goal::View(id) => Some(id),
            _ => None,
        };
        let found = id.map(|id| self.find(n, id));
        if let Some(None) = found {
            return s.seeking.set(None);
        }
        let area = found.flatten().unwrap_or_default();
        let (start, end) = (self.pick(area.origin()), self.pick(Point::new(area.x1, area.y1)));
        let across = self.axis == Axis::Horizontal;
        if let Some(other) = self.sideways.as_ref().filter(|_| !seek.started) {
            let to = match (seek.to, seek.anchor) {
                (Goal::View(_), a) => Some(area.x0 + (area.width() - other.viewport.get()) * a.unwrap_or(Alignment::CENTER).0),
                (Goal::At(x, _), _) => x,
                (Goal::Edge(Edge::LEADING), _) => Some(0.0),
                (Goal::Edge(Edge::TRAILING), _) => Some(other.max.get()),
                _ => None,
            };
            if let Some(to) = to {
                other.stop();
                other.head_for(to, seek.animation);
            }
        }
        let to = match seek.anchor {
            _ if id.is_none() => match seek.to {
                Goal::At(x, y) => if across { x } else { y }.unwrap_or(s.offset.get()),
                Goal::Edge(e) if e == if across { Edge::LEADING } else { Edge::TOP } => 0.0,
                Goal::Edge(e) if e == if across { Edge::TRAILING } else { Edge::BOTTOM } => s.max.get(),
                _ => s.offset.get(),
            },
            Some(a) => start - before + (end - start - (view - before - after)) * self.pick(Point::new(a.0, a.1)),
            // Just far enough to be seen.
            None if start - before < x => start - before,
            None if end + after > x + view => end + after - view,
            None => x,
        };
        let to = s.clamped(to);
        match s.heading.get() {
            _ if !seek.started => s.head_for(to, seek.animation),
            Some(mut t) => {
                t.to = to;
                s.heading.set(Some(t));
            }
            None if (to - x).abs() < 0.5 => return s.seeking.set(None),
            None => s.head_for(to, None),
        }
        seek.started = true;
        s.seeking.set(Some(seek));
    }
    /// Follows a [`ScrollPosition`], which is nowhere once a finger scrolls.
    fn follow_goal(&self, store: &Store) {
        let Some(binding) = &self.extras.goal else { return };
        let (s, position) = (&self.state, binding.get());
        if position.number != s.goal.get() {
            s.goal.set(position.number);
            if let Some(goal) = position.goal {
                s.seek(goal, position.anchor, position.animation.filter(|_| s.painted.get()));
            }
        } else if !position.by_user && (s.is_held() || self.sideways.as_ref().is_some_and(|s| s.is_held())) {
            let binding = binding.clone();
            let moved = ScrollPosition { goal: None, id: None, by_user: true, ..position };
            store.noticed.borrow_mut().push(Rc::new(move || binding.set(moved.clone())));
        }
    }
    /// Follows the binding, and writes to it what is at the top.
    fn follow_position(&self, n: &Node, store: &Store) {
        let Some(position) = &self.extras.position else { return };
        let s = &self.state;
        let wanted = position.get();
        if wanted != s.position.get() {
            s.position.set(wanted);
            if let Some(id) = wanted {
                s.seek(Goal::View(id), Some(position.anchor()), s.painted.get().then_some(Animation::DEFAULT));
            }
        } else if s.seeking.get().is_none() && s.heading.get().is_none() {
            let anchor = self.pick(Point::new(position.anchor().0, position.anchor().1));
            let at = s.offset.get() + s.margins.get().0 + s.viewport.get() * anchor;
            if let Some((_, Some((id, value)))) = self.target(n, at)
                && Some(id) != wanted
            {
                s.position.set(Some(id));
                let position = position.clone();
                store.noticed.borrow_mut().push(Rc::new(move || position.set(&*value)));
            }
        }
    }
    /// Tells what `.onScrollGeometryChange` and `.onScrollPhaseChange` ask for.
    fn tell_observers(&self, cx: &mut PaintCx) {
        if self.extras.observers.is_empty() {
            return;
        }
        let (s, (content, frame, o), m) = (&self.state, self.laid.get(), self.extras.margins);
        // Only along the way that it scrolls.
        let o = if self.axis == Axis::Vertical && self.sideways.is_none() { Insets { x0: 0.0, x1: 0.0, ..o } } else { o };
        let insets = Insets::new(o.x0 + m.x0, o.y0 + m.y0, o.x1 + m.x1, o.y1 + m.y1);
        let across = self.sideways.as_ref().map_or(0.0, |s| s.offset.get());
        let (x, y) = if self.axis == Axis::Horizontal { (s.offset.get(), 0.0) } else { (across, s.offset.get()) };
        let geometry = ScrollGeometry {
            content_offset: Point::new(x - insets.x0, y - insets.y0),
            content_size: content,
            content_insets: insets,
            container_size: (frame.to_vec2() - m.size().to_vec2()).to_size(),
        };
        let both = || std::iter::once(s).chain(&self.sideways);
        // Nothing says that a wheel has stopped but the time that goes by.
        both().map(|s| s.hold.get()).filter(|t| *t > now()).for_each(|t| cx.wake_at(t));
        let phase = if both().any(|s| s.is_held() || now() < s.hold.get()) {
            ScrollPhase::Interacting
        } else if both().any(|s| s.heading.get().is_some() || s.seeking.get().is_some()) {
            ScrollPhase::Animating
        } else if both().any(|s| s.is_moving()) {
            ScrollPhase::Decelerating
        } else {
            ScrollPhase::Idle
        };
        let speed = |s: &ScrollState| s.velocity.get() / 1000.0;
        let velocity = match self.axis {
            Axis::Horizontal => Vec2::new(speed(s), 0.0),
            Axis::Vertical => Vec2::new(self.sideways.as_ref().map_or(0.0, |s| speed(s)), speed(s)),
        };
        let news = ScrollNews { geometry, phase, velocity };
        cx.store.noticed.borrow_mut().extend(self.extras.observers.iter().filter_map(|o| (o.0.borrow().clone())(&news)));
    }
    fn paint_refresh(&self, cx: &mut PaintCx) {
        let (s, color) = (&self.state, self.extras.spinner);
        let pull = -s.offset.get();
        if self.extras.refresh.is_none() || pull <= 0.5 {
            return;
        }
        let c = Point::new(cx.size.width / 2.0, REFRESHING / 2.0 - s.snap.get());
        match s.refreshing.get() {
            // Pops when it starts.
            Some(since) => super::controls::spinner(cx, c, 14.5 * (1.2 - (now() - since).min(0.2)), color),
            None => {
                let progress = (pull - 26.0) / (PULL - 26.0);
                super::controls::blades(cx, c, 14.5, color, |i| (progress * 8.0 - i as f64).clamp(0.0, 1.0));
            }
        }
    }
}
impl ScrollEl {
    /// The scrolling part of a text field.
    pub fn for_text(state: Rc<ScrollState>, scheme: crate::style::ColorScheme) -> Self {
        ScrollEl {
            axis: Axis::Vertical,
            state,
            sideways: None,
            indicators: true,
            bar: None,
            folding: None,
            dark: scheme == crate::style::ColorScheme::Dark,
            backdrop: [0.0; 4],
            dismisses: ScrollDismissesKeyboardMode::Interactively,
            passive: true,
            extras: Extras::default(),
            laid: Cell::default(),
        }
    }
    /// Where its content is seen: also under what is in the way at the edges.
    fn area(&self, size: Size, rtl: bool) -> Rect {
        let o = self.laid.get().2;
        let (left, right) = if rtl { (o.x1, o.x0) } else { (o.x0, o.x1) };
        Rect::new(-left, -o.y0, size.width + right, size.height + o.y1)
    }
    fn along(&self, v: f64, rtl: bool) -> Vec2 {
        match self.axis {
            Axis::Horizontal => Vec2::new(if rtl { -v } else { v }, 0.0),
            Axis::Vertical => Vec2::new(0.0, v),
        }
    }
    /// How far the content has moved.
    fn scrolled(&self, rtl: bool) -> Vec2 {
        let across = self.sideways.as_ref().map_or(0.0, |s| s.offset.get());
        self.along(self.state.offset.get(), rtl) + Vec2::new(if rtl { -across } else { across }, 0.0)
    }
    /// Both ways that it scrolls.
    fn scrollers(&self, rtl: bool, to_window: Affine) -> impl Iterator<Item = Scroller> {
        let one = move |state: &Rc<ScrollState>, axis| Scroller { state: state.clone(), axis, rtl, to_window };
        [Some(one(&self.state, self.axis)), self.sideways.as_ref().map(|s| one(s, Axis::Horizontal))].into_iter().flatten()
    }
    fn child_proposal(&self, p: Proposal) -> Proposal {
        match self.axis {
            _ if self.sideways.is_some() => Proposal { width: None, height: None },
            Axis::Horizontal => Proposal { width: None, ..p },
            Axis::Vertical => Proposal { height: None, ..p },
        }
    }
}
impl Element for ScrollEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let container = cx.contain(p);
        let content = n.children[0].measure(self.child_proposal(p.inset(self.extras.margins)), cx) + self.extras.margins.size();
        cx.container = container;
        match self.axis {
            _ if self.sideways.is_some() => Size::new(p.width.unwrap_or(content.width), p.height.unwrap_or(content.height)),
            Axis::Horizontal => Size::new(p.width.unwrap_or(content.width), content.height),
            Axis::Vertical => {
                Size::new(p.width.map_or(content.width, |w| if w.is_finite() { w.max(content.width) } else { w }), p.height.unwrap_or(content.height))
            }
        }
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let margins = self.extras.margins;
        let q = self.child_proposal(p.inset(margins));
        let container = cx.contain(Proposal::exact(size));
        let content = n.children[0].measure(q, cx) + margins.size();
        let (length, extent, at) = match self.axis {
            Axis::Horizontal => (size.width, content.width, Point::ZERO),
            // As in SwiftUI, small content stays in the corner.
            Axis::Vertical if self.sideways.is_some() => (size.height, content.height, Point::ZERO),
            Axis::Vertical => (size.height, content.height, Point::new((size.width - content.width) / 2.0, 0.0)),
        };
        let share = self.extras.anchor.map(|a| self.pick(Point::new(a.0, a.1)));
        // Content that is smaller goes to the same side.
        let at = at + share.map_or(Vec2::ZERO, |a| self.along((length - extent).max(0.0) * a, false));
        let o = match self.axis {
            _ if self.sideways.is_some() => cx.overflow(size, Edge::ALL),
            Axis::Horizontal => cx.overflow(size, Edge::HORIZONTAL),
            Axis::Vertical => cx.overflow(size, Edge::ALL),
        };
        self.state.beside.set((o.x0, o.x1));
        self.laid.set((content - margins.size(), size, o));
        let s = &self.state;
        s.insets.set(if self.axis == Axis::Horizontal { (o.x0, o.x1) } else { (o.y0, o.y1) });
        s.viewport.set(length);
        s.snap.set(self.bar.as_ref().map_or(0.0, |b| b.large.get()));
        // Content that scrolls at all can scroll the large title away.
        let max = if extent > length { (extent - length).max(s.snap.get()) } else { 0.0 };
        // Otherwise it may be on its way back from past the edge.
        if s.max.replace(max) != max && s.grabbed.get().is_none() && s.velocity.get() == 0.0 {
            match share {
                Some(share) if !s.painted.get() => s.offset.set(max * share),
                Some(share) if s.at_anchor.get() => s.stay_at(share, cx.store.animation),
                _ => s.offset.set(s.clamped(s.offset.get())),
            }
        }
        if let Some(s) = &self.sideways {
            s.viewport.set(size.width);
            let max = (content.width - size.width).max(0.0);
            if s.max.replace(max) != max && !s.is_held() && s.velocity.get() == 0.0 {
                s.offset.set(s.clamped(s.offset.get()));
            }
        }
        // What moves touches the edges of the screen in no fixed way.
        let safe = if self.axis == Axis::Vertical && self.sideways.is_none() { nowhere_down(cx.safe) } else { NOWHERE };
        cx.with_safe(safe, |cx| n.children[0].place(at + Vec2::new(margins.x0, margins.y0), q, cx));
        cx.container = container;
    }
    fn child_transform(&self, n: &Node, _: Size, _: &[f64]) -> Affine {
        Affine::translate(-self.scrolled(n.rtl))
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        if self.passive {
            return n.access_children(cx);
        }
        let scrollers = |to_window: Affine| self.scrollers(n.rtl, to_window * self.child_transform(n, Size::ZERO, &[]));
        cx.with_scrollers(scrollers, |cx| cx.container(n, ContainerKind::Scroll, |cx| n.access_children(cx)));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        if self.state.landing.take() {
            self.land(n);
        }
        self.follow_goal(cx.store);
        self.follow_position(n, cx.store);
        self.follow_seek(n);
        self.state.painted.set(true);
        cx.animating |= self.state.step() | self.state.seeking.get().is_some();
        self.state.at_anchor.set(self.extras.anchor.is_some_and(|a| self.state.is_at(self.pick(Point::new(a.0, a.1)))));
        if let Some(s) = &self.sideways {
            s.landing.set(false);
            cx.animating |= s.step();
        }
        let offset = self.state.offset.get();
        // The first one is the outermost.
        if let Some(tab) = self.extras.tab.as_ref().filter(|t| t.scroll.borrow().upgrade().is_none()) {
            tab.scroll.replace(Rc::downgrade(&self.state));
        }
        if let Some(bar) = &self.bar {
            bar.scroll.set(offset);
            bar.backdrop.set(self.backdrop);
            bar.edge_styles.set(self.extras.edges);
            bar.below.set(self.state.max.get() - offset);
        }
        if let Some(f) = &self.folding {
            // Bouncing at either end is not scrolling.
            let now = offset.clamp(0.0, self.state.max.get());
            let before = self.state.seen.replace(Some(now)).unwrap_or(now);
            if now != before {
                f.scrolled(before, now, &self.state.down);
            }
        }
        self.tell_observers(cx);
        if !self.extras.unclipped {
            cx.push_clip(self.area(cx.size, n.rtl).to_path(0.1));
        }
        self.paint_refresh(cx);
        cx.with_transform(Affine::translate(-self.scrolled(n.rtl)), |cx| {
            let around = cx.scrollers.len();
            cx.scrollers.extend(self.scrollers(n.rtl, cx.transform));
            n.paint_children(cx);
            cx.scrollers.truncate(around);
        });
        if !self.extras.unclipped {
            cx.pop();
        }
        self.paint_indicator(&self.state, self.axis, n.rtl, cx);
        if let Some(s) = &self.sideways {
            self.paint_indicator(s, Axis::Horizontal, n.rtl, cx);
        }
    }
    fn clips_hits(&self) -> bool {
        true
    }
    /// What has scrolled out of the frame can be touched as long as it is seen.
    fn reaches(&self, n: &Node, at: Point) -> bool {
        self.area(n.frame.size(), n.rtl).contains(at)
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        if self.extras.disabled || self.passive && self.state.max.get() <= 0.0 {
            return None;
        }
        let (axis, dismisses) = (self.axis, self.dismisses);
        let side = if n.rtl { -1.0 } else { 1.0 };
        let pick = move |v: Vec2| if axis == Axis::Horizontal { v.x * side } else { v.y };
        let (a, b, c, d) = (self.state.clone(), self.state.clone(), self.state.clone(), self.state.clone());
        let (refresh, sheet) = (self.extras.refresh.clone(), self.extras.sheet.clone());
        // Pulling down a page that can be closed that way is not for its content.
        let closes = self.bar.as_ref().is_some_and(|b| b.closes_downwards()) && refresh.is_none();
        let start = self.state.clone();
        let closing = closes.then(|| Rc::new(move |by: Vec2| by.y < 0.0 || start.offset.get() > 0.0) as Rc<dyn Fn(Vec2) -> bool>);
        // Whether this drag moves the sheet around the content.
        let lifts = Rc::new(Cell::new(None));
        let (sheet_too, lifted) = (sheet.clone(), lifts.clone());
        let across = self.sideways.clone().filter(|s| s.max.get() > 0.0);
        let [across_drag, across_end, across_wheel, across_down] = std::array::from_fn(|_| across.clone());
        Some(Gesture {
            drag: Some(Drag {
                axis: self.sideways.is_none().then_some(axis),
                min_distance: SLACK,
                leading_edge: None,
                accepts: closing,
                in_window: false,
                changed: Rc::new(move |v| {
                    let dismiss = match dismisses {
                        _ if axis == Axis::Horizontal => false,
                        ScrollDismissesKeyboardMode::Automatic | ScrollDismissesKeyboardMode::Never => false,
                        ScrollDismissesKeyboardMode::Interactively => v.location.y > a.viewport.get(),
                        ScrollDismissesKeyboardMode::Immediately => a.grabbed.get().is_none(),
                    };
                    if dismiss {
                        set_focus(None);
                    }
                    // As on iOS, what the finger does until this is a drag is lost.
                    let by = pick(v.translation);
                    let by = by - by.clamp(-SLACK, SLACK);
                    if lifts.get().is_none() {
                        lifts.set(Some(a.offset.get() <= 0.0 && sheet.as_ref().is_some_and(|s| s.takes(by))));
                    }
                    if let Some(s) = sheet.as_ref().filter(|_| lifts.get() == Some(true)) {
                        return s.drag(by);
                    }
                    a.drag(by);
                    let by = v.translation.x * side;
                    across_drag.iter().for_each(|s| s.drag(by - by.clamp(-SLACK, SLACK)));
                    if let Some(refresh) = &refresh
                        && a.refreshing.get().is_none()
                        && a.offset.get() <= -PULL
                    {
                        a.start_refresh(refresh);
                    }
                }),
                ended: Rc::new(move |v| match &sheet_too {
                    Some(s) if lifted.get() == Some(true) => s.release(pick(v.velocity)),
                    _ => {
                        b.release(pick(v.velocity));
                        across_end.iter().for_each(|s| s.release(v.velocity.x * side));
                    }
                }),
            }),
            wheel: Some(Rc::new(move |v| {
                c.wheel(if axis == Axis::Horizontal && v.x == 0.0 { 0.0 } else { pick(v) });
                across_wheel.iter().for_each(|s| s.wheel(v.x * side));
            })),
            touch_down: Some(Rc::new(move || {
                d.stop();
                across_down.iter().for_each(|s| s.stop());
            })),
            ..Gesture::default()
        })
    }
}
/// How far a finger moves before something scrolls.
const SLACK: f64 = 10.0;
/// The part of the edge of the screen that its round corner takes.
const SCREEN_CORNER: f64 = 62.0;
const DUO_CORNER: f64 = 59.0;
impl ScrollEl {
    fn paint_indicator(&self, s: &ScrollState, axis: Axis, rtl: bool, cx: &mut PaintCx) {
        let (max, view, offset) = (s.max.get(), s.viewport.get(), s.offset.get());
        let idle = now() - s.last_active.get();
        if !self.indicators || max <= 0.0 || s.last_active.get() == 0.0 || idle > 1.0 {
            return;
        }
        if idle < 0.7 {
            cx.wake_at(s.last_active.get() + 0.7);
        } else {
            cx.animating = true;
        }
        let alpha = (if s.grabbed.get().is_some() { 1.0 } else { ((1.0 - idle) / 0.3).min(1.0) }) as f32 * 0.35;
        let past = (-offset).max(offset - max).max(0.0);
        // As measured, it is at the edge of the screen, whose round corner it leaves
        // out, and also what is behind the bars counts as seen.
        let o = self.laid.get().2;
        let (before, after) = s.insets.get();
        let corner = match () {
            _ if after < 20.0 => 0.0,
            // The iPhone Duo has the same space beside the page.
            _ if o.x1 >= 60.0 => DUO_CORNER,
            _ => SCREEN_CORNER,
        };
        // A large title scrolls away, so it is not in the way.
        let title = s.snap.get();
        let track = view + title - 6.0 - (corner - after).max(0.0);
        let (seen, all) = (view + before + after, view + max + before + after);
        let length = (track * seen / all - past).max(if past > 0.0 { 8.0 } else { 36.0 });
        let at = 3.0 - title + (track - length) * (offset / max).clamp(0.0, 1.0);
        let r = match axis {
            Axis::Vertical => {
                let edge = cx.size.width + o.x1;
                Rect::new(edge - 6.0, at, edge - 3.0, at + length)
            }
            Axis::Horizontal => Rect::new(at, cx.size.height - 6.0, at + length, cx.size.height - 3.0),
        };
        let r = if rtl { Rect::new(cx.size.width - r.x1, r.y0, cx.size.width - r.x0, r.y1) } else { r };
        let c = if self.dark { 1.0 } else { 0.0 };
        cx.fill(r.to_rounded_rect(1.5).to_path(0.1), super::shapes::solid([c, c, c, alpha]));
    }
}

/// A view that a scroll view can stop at or go to: a hash of its id, and the id.
pub(crate) type Target = (u64, Rc<dyn Any>);
fn target_of(n: &Node) -> Option<Target> {
    n.el.identity().or_else(|| match &n.children[..] {
        [only] if n.el.is_modifier() => target_of(only),
        _ => None,
    })
}

/// Marks a view with what `.id(..)` or `ForEach` calls it.
pub(crate) struct IdentifiedEl(pub Target);
impl Element for IdentifiedEl {
    fn identity(&self) -> Option<Target> {
        Some(self.0.clone())
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
pub(crate) struct TargetLayoutEl;
impl Element for TargetLayoutEl {
    fn is_target_layout(&self) -> bool {
        true
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// What there is to scroll and how far that has gone, for
/// `.onScrollGeometryChange`. Distances are from the leading edge and the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollGeometry {
    /// Which point of the content is at the corner of the scroll view. Below zero
    /// at rest where bars or margins keep space free.
    pub content_offset: Point,
    /// The size of all of the content.
    pub content_size: Size,
    /// The space that bars, the edges of the screen and margins take.
    pub content_insets: Insets,
    /// The size of the scroll view without that space.
    pub container_size: Size,
}
impl ScrollGeometry {
    /// The part of the content that is seen, also under bars.
    pub fn visible_rect(&self) -> Rect {
        Rect::from_origin_size(self.content_offset, self.container_size + self.content_insets.size())
    }
    /// The container, where it is in the content.
    pub fn bounds(&self) -> Rect {
        Rect::from_origin_size(self.content_offset, self.container_size)
    }
}
/// What makes a scroll view move, for `.onScrollPhaseChange`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollPhase {
    /// Nothing.
    #[default]
    Idle,
    /// A finger.
    Interacting,
    /// It goes on by itself after a finger has let go.
    Decelerating,
    /// Code, in an animation.
    Animating,
}
impl ScrollPhase {
    pub const IDLE: Self = Self::Idle;
    pub const INTERACTING: Self = Self::Interacting;
    pub const DECELERATING: Self = Self::Decelerating;
    pub const ANIMATING: Self = Self::Animating;
    /// Whether it moves, or may do so at any time.
    pub fn is_scrolling(self) -> bool {
        self != Self::Idle
    }
}
/// How things are when the phase changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollPhaseChangeContext {
    /// Where the scroll view is.
    pub geometry: ScrollGeometry,
    /// Points per millisecond.
    pub velocity: Vec2,
}
struct ScrollNews {
    geometry: ScrollGeometry,
    phase: ScrollPhase,
    velocity: Vec2,
}
/// Looks at every frame, and returns what there is to do about it. It stays the
/// same one for as long as the modifier exists, as what is inside depends on it.
pub(crate) struct ScrollObserver(RefCell<Watch>);
type Watch = Rc<dyn Fn(&ScrollNews) -> Option<Rc<dyn Fn()>>>;
fn observed(content: impl View, watch: impl Fn(&ScrollNews) -> Option<Rc<dyn Fn()>> + 'static, cx: &mut BuildCx) {
    let watch: Watch = Rc::new(watch);
    let observer = (*cx.scope("observer", |cx| cx.local(|| Rc::new(ScrollObserver(RefCell::new(watch.clone())))))).clone();
    observer.0.replace(watch);
    // A scope of its own, so that several on the same view do not share storage.
    cx.scope("observed", |cx| cx.with_env(|e| e.scroll_observers.push(observer), |cx| content.build(cx)));
}
pub(crate) struct GeometryWatch<V, T> {
    pub content: V,
    pub of: Rc<dyn Fn(ScrollGeometry) -> T>,
    pub action: Rc<dyn Fn(T, T)>,
}
impl<V: Clone, T> Clone for GeometryWatch<V, T> {
    fn clone(&self) -> Self {
        GeometryWatch { content: self.content.clone(), of: self.of.clone(), action: self.action.clone() }
    }
}
primitive!([V: View, T: PartialEq + Clone + 'static] GeometryWatch<V, T>, |this, cx| {
    let last = cx.local(|| RefCell::new(None::<T>));
    let (of, action) = (this.of, this.action);
    let watch = move |news: &ScrollNews| {
        let new = of(news.geometry);
        if last.borrow().as_ref() == Some(&new) {
            return None;
        }
        // Told once at the start, like other changes of the geometry.
        let old = last.borrow_mut().replace(new.clone()).unwrap_or_else(|| new.clone());
        let action = action.clone();
        Some(Rc::new(move || action(old.clone(), new.clone())) as Rc<dyn Fn()>)
    };
    observed(this.content, watch, cx);
});
type PhaseAction = Rc<dyn Fn(ScrollPhase, ScrollPhase, ScrollPhaseChangeContext)>;
#[derive(Clone)]
pub(crate) struct PhaseWatch<V>(pub V, pub PhaseAction);
primitive!([V: View] PhaseWatch<V>, |this, cx| {
    let last = cx.local(|| Cell::new(ScrollPhase::Idle));
    let action = this.1;
    let watch = move |news: &ScrollNews| {
        let (old, new) = (last.replace(news.phase), news.phase);
        let context = ScrollPhaseChangeContext { geometry: news.geometry, velocity: news.velocity };
        let action = action.clone();
        (old != new).then(|| Rc::new(move || action(old, new, context)) as Rc<dyn Fn()>)
    };
    observed(this.0, watch, cx);
});

/// The binding given to `.scrollPosition(id: ..)`, whatever its type.
pub(crate) trait Position {
    fn get(&self) -> Option<u64>;
    fn set(&self, value: &dyn Any);
    fn anchor(&self) -> UnitPoint;
}
struct Positioned<T: 'static>(Binding<Option<T>>, UnitPoint);
impl<T: Hash + Clone + 'static> Position for Positioned<T> {
    fn get(&self) -> Option<u64> {
        self.0.get().map(|v| hash_of(&v))
    }
    fn set(&self, value: &dyn Any) {
        if let Some(v) = value.downcast_ref::<T>() {
            self.0.set(Some(v.clone()));
        }
    }
    fn anchor(&self) -> UnitPoint {
        self.1
    }
}
pub(crate) struct WithPosition<V, T: 'static> {
    pub content: V,
    pub binding: Binding<Option<T>>,
    pub anchor: UnitPoint,
}
impl<V: Clone, T> Clone for WithPosition<V, T> {
    fn clone(&self) -> Self {
        WithPosition { content: self.content.clone(), binding: self.binding.clone(), anchor: self.anchor }
    }
}
component!([V: View, T: Hash + Clone + 'static] WithPosition<V, T>, |this, cx| {
    // Runs again when the binding changes, so that a frame is drawn.
    this.binding.get();
    let position: Rc<dyn Position> = Rc::new(Positioned(this.binding, this.anchor));
    cx.with_env(|e| (e.scroll_position, e.scroll_ids) = (Some(position), true), |cx| this.content.build(cx));
});

/// Where a scroll view is to go: an edge, a view or a point. Keep it in a state,
/// and give that to `.scrollPosition($position)`:
/// `self.position.update(|p| p.scroll_to_edge(Edge::TOP))`.
///
/// It says what code asked for last, and nothing once a finger has scrolled.
#[derive(Clone, Default)]
pub struct ScrollPosition {
    goal: Option<Goal>,
    id: Option<Rc<dyn Any>>,
    anchor: Option<UnitPoint>,
    animation: Option<Animation>,
    by_user: bool,
    /// Tells apart going to the same place twice.
    number: u64,
}
impl PartialEq for ScrollPosition {
    fn eq(&self, other: &Self) -> bool {
        (self.number, self.by_user) == (other.number, other.by_user)
    }
}
impl ScrollPosition {
    /// Starts at an edge: `#[state(ScrollPosition::at_edge(Edge::BOTTOM))]`.
    pub fn at_edge(edge: Edge) -> Self {
        let mut position = Self::default();
        position.scroll_to_edge(edge);
        position
    }
    /// Starts with a view, at `anchor` of the scroll view.
    pub fn at_view(id: impl Hash + 'static, anchor: impl Into<Option<UnitPoint>>) -> Self {
        let mut position = Self::default();
        position.scroll_to_id(id, anchor);
        position
    }
    /// Starts at a distance from the start of the content.
    pub fn at_point(x: impl Into<f64>, y: impl Into<f64>) -> Self {
        let mut position = Self::default();
        position.scroll_to_point(x, y);
        position
    }
    fn go(&mut self, goal: Goal) {
        thread_local! {
            static NEXT: Cell<u64> = const { Cell::new(1) };
        }
        let animation = crate::state::current_animation();
        *self = ScrollPosition { goal: Some(goal), animation, number: NEXT.replace(NEXT.get() + 1), ..Self::default() };
    }
    /// It animates inside [`with_animation`](crate::state::with_animation).
    pub fn scroll_to_edge(&mut self, edge: Edge) {
        self.go(Goal::Edge(edge));
    }
    /// Goes to the view with this `.id(..)`, or the row that `ForEach` makes for
    /// this item: at `anchor`, or with `None` just far enough to see it.
    pub fn scroll_to_id(&mut self, id: impl Hash + 'static, anchor: impl Into<Option<UnitPoint>>) {
        self.go(Goal::View(hash_of(&id)));
        (self.id, self.anchor) = (Some(Rc::new(id) as Rc<dyn Any>), anchor.into());
    }
    /// Goes to a distance from the leading edge.
    pub fn scroll_to_x(&mut self, x: impl Into<f64>) {
        self.go(Goal::At(Some(x.into()), None));
    }
    /// Goes to a distance from the top.
    pub fn scroll_to_y(&mut self, y: impl Into<f64>) {
        self.go(Goal::At(None, Some(y.into())));
    }
    /// Goes to a distance from both.
    pub fn scroll_to_point(&mut self, x: impl Into<f64>, y: impl Into<f64>) {
        self.go(Goal::At(Some(x.into()), Some(y.into())));
    }
    /// Whether a finger has scrolled since.
    pub fn is_positioned_by_user(&self) -> bool {
        self.by_user
    }
    /// The edge that code asked for.
    pub fn edge(&self) -> Option<Edge> {
        if let Some(Goal::Edge(e)) = self.goal { Some(e) } else { None }
    }
    /// The view that code asked for.
    pub fn view_id<T: Clone + 'static>(&self) -> Option<T> {
        self.id.as_ref()?.downcast_ref().cloned()
    }
}
#[derive(Clone)]
pub(crate) struct WithGoal<V>(pub V, pub Binding<ScrollPosition>);
component!([V: View] WithGoal<V>, |this, cx| {
    // Runs again when it changes, so that a frame is drawn.
    this.1.get();
    cx.with_env(|e| (e.scroll_goal, e.scroll_ids) = (Some(this.1), true), |cx| this.0.build(cx));
});

/// Scrolls the scroll views in a [`struct@ScrollViewReader`].
#[derive(Clone, Default)]
pub struct ScrollViewProxy(Rc<RefCell<Vec<Weak<ScrollState>>>>);
impl ScrollViewProxy {
    fn add(&self, state: &Rc<ScrollState>) {
        let mut all = self.0.borrow_mut();
        all.retain(|s| s.strong_count() > 0);
        if !all.iter().any(|s| std::ptr::eq(s.as_ptr(), Rc::as_ptr(state))) {
            all.push(Rc::downgrade(state));
        }
    }
    /// Scrolls until the view with this `.id(..)`, or the row that a `ForEach`
    /// makes for this item, is visible: at `anchor` of the scroll view, or with
    /// `None` just far enough. It animates inside [`with_animation`](crate::state::with_animation).
    pub fn scroll_to(&self, id: impl Hash, anchor: impl Into<Option<UnitPoint>>) {
        let (id, anchor) = (hash_of(&id), anchor.into());
        for s in self.0.borrow().iter().filter_map(Weak::upgrade) {
            s.seek(Goal::View(id), anchor, crate::state::current_animation());
        }
    }
    pub(crate) fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Gives its content a proxy that scrolls the scroll views inside it.
#[derive(Clone)]
pub struct ScrollViewReader {
    content: Rc<dyn Fn(ScrollViewProxy) -> crate::view::AnyView>,
}
/// See [`struct@ScrollViewReader`].
#[allow(non_snake_case)]
pub fn ScrollViewReader<V: View>(content: impl Fn(ScrollViewProxy) -> V + 'static) -> ScrollViewReader {
    ScrollViewReader { content: Rc::new(move |proxy| crate::view::AnyView::new(content(proxy))) }
}
primitive!([] ScrollViewReader, |this, cx| {
    let proxy = (*cx.local(ScrollViewProxy::default)).clone();
    let content = (this.content)(proxy.clone());
    cx.with_env(|e| (e.scroll_reader, e.scroll_ids) = (Some(proxy), true), |cx| content.build(cx));
});

#[derive(Clone)]
pub(crate) struct Refreshable<V> {
    pub content: V,
    pub action: Rc<dyn Fn() -> LocalFuture>,
}
primitive!([V: View] Refreshable<V>, |this, cx| {
    // One for as long as the view exists, as what is inside depends on it.
    let refresh = cx.scope("refresh", |cx| (*cx.local(|| Rc::new(Refresh(RefCell::new(this.action.clone()))))).clone());
    refresh.0.replace(this.action);
    cx.with_env(|e| e.refresh = Some(refresh), |cx| this.content.build(cx));
});
pub(crate) fn target_layout(content: impl View) -> impl View {
    content.element(TargetLayoutEl)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(s: &ScrollState) -> f64 {
        let mut t = now();
        for _ in 0..1200 {
            t += 1.0 / 60.0;
            set_now(t);
            if !s.step() {
                return s.offset.get();
            }
        }
        panic!("scrolling never came to rest");
    }

    #[test]
    fn momentum_carries_on_and_stops() {
        let s = ScrollState::default();
        s.max.set(10_000.0);
        s.viewport.set(800.0);
        s.release(-1000.0);
        let end = settle(&s);
        // v / (1 - rate) per ms is about half the velocity in points.
        assert!((400.0..520.0).contains(&end), "stopped at {end}");
    }

    #[test]
    fn large_titles_do_not_rest_half_hidden() {
        let s = ScrollState::default();
        s.max.set(500.0);
        s.viewport.set(800.0);
        s.snap.set(52.0);
        for (from, velocity, end) in [(10.0, 0.0, 0.0), (40.0, 0.0, 52.0), (10.0, -140.0, 52.0), (300.0, 0.0, 300.0)] {
            s.offset.set(from);
            s.release(velocity);
            assert_eq!(settle(&s), end, "from {from} at {velocity}");
        }
        // As when the content shrinks under a view at rest.
        s.offset.set(30.0);
        assert_eq!(settle(&s), 52.0);
    }

    #[test]
    fn overscroll_resists_then_returns_to_the_edge() {
        let s = ScrollState::default();
        s.max.set(500.0);
        s.viewport.set(800.0);
        s.drag(200.0);
        assert!(s.offset.get() < 0.0 && s.offset.get() > -120.0, "{}", s.offset.get());
        s.release(0.0);
        assert_eq!(settle(&s), 0.0);
        s.release(-9000.0);
        assert_eq!(settle(&s), 500.0);
    }
}
