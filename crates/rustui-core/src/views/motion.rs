//! Views that move by themselves, or together with others.

use super::modifiers::{ElementExt, TransactionEl};
use super::reader::VisualEffect;
use super::shapes::{Animatable, AnimatableValue};
use super::{ViewExt, hash_of};
use crate::animation::{Animation, Motion};
use crate::element::*;
use crate::geometry::*;
use crate::style::Axis;
use crate::task::sleep;
use crate::view::{AnyView, View, component};
use std::cell::{Cell, RefCell};
use std::hash::Hash;
use std::rc::Rc;
use std::time::Duration;

// Phases

type Counter = Rc<Cell<u64>>;
/// Counts how often a trigger has changed, so that its type does not matter.
#[derive(Clone)]
pub(crate) struct Trigger(pub Rc<dyn Fn(&mut BuildCx) -> u64>);
impl Trigger {
    pub fn new<T: PartialEq + Clone + 'static>(value: T) -> Self {
        Trigger(Rc::new(move |cx| {
            let last = cx.scope("trigger", |cx| cx.local(|| (RefCell::new(None::<T>), Counter::default())));
            if last.0.borrow().as_ref().is_some_and(|l| *l != value) {
                last.1.set(last.1.get() + 1);
            }
            last.0.replace(Some(value.clone()));
            last.1.get()
        }))
    }
}

/// Shows its content in one phase after the other, with an animation between
/// them: for ever, or once whenever `trigger` changes.
///
/// ```ignore
/// PhaseAnimator([1.0, 1.3], trigger: self.likes.get()) { |scale|
///     Image(systemName: "heart.fill").scaleEffect(scale)
/// } animation: { |_| Animation::BOUNCY }
/// ```
pub struct PhaseAnimator<P> {
    phases: Rc<Vec<P>>,
    trigger: Option<Trigger>,
    content: Rc<dyn Fn(P) -> AnyView>,
    animation: Rc<dyn Fn(P) -> Animation>,
}
impl<P> Clone for PhaseAnimator<P> {
    fn clone(&self) -> Self {
        PhaseAnimator { phases: self.phases.clone(), trigger: self.trigger.clone(), content: self.content.clone(), animation: self.animation.clone() }
    }
}
/// See [`struct@PhaseAnimator`].
#[allow(non_snake_case)]
pub fn PhaseAnimator<P: Clone + 'static, V: View>(phases: impl IntoIterator<Item = P>, content: impl Fn(P) -> V + 'static) -> PhaseAnimator<P> {
    let phases: Rc<Vec<P>> = Rc::new(phases.into_iter().collect());
    PhaseAnimator { phases, trigger: None, content: Rc::new(move |p| AnyView::new(content(p))), animation: Rc::new(|_| Animation::DEFAULT) }
}
impl<P> PhaseAnimator<P> {
    /// Runs once whenever this value changes, and not for ever.
    pub fn trigger<T: PartialEq + Clone + 'static>(mut self, value: T) -> Self {
        self.trigger = Some(Trigger::new(value));
        self
    }
    /// The animation into each phase.
    pub fn animation(mut self, animation: impl Fn(P) -> Animation + 'static) -> Self {
        self.animation = Rc::new(animation);
        self
    }
}
component!([P: Clone + 'static] PhaseAnimator<P>, |this, cx| {
    let count = this.phases.len();
    if count == 0 {
        return;
    }
    let at = cx.state(0usize);
    let now = at.get();
    let round = this.trigger.as_ref().map(|t| (t.0)(cx));
    let changed = cx.shown(now).is_some_and(|before| before != now);
    let phase = this.phases[now % count].clone();
    let animation = changed.then(|| (this.animation)(phase.clone()));
    let content = (this.content)(phase).element(TransactionEl::new(animation));
    let (phases, animate) = (this.phases, this.animation);
    // The first round of a trigger is its first value, which moves nothing.
    let rounds = if round.is_some() { u64::from(round != Some(0)) } else { u64::MAX };
    let content = content.task_id(round, move || {
        let (phases, animate) = (phases.clone(), animate.clone());
        async move {
            let mut left = rounds;
            while left > 0 && phases.len() > 1 {
                for i in (1..phases.len()).chain([0]) {
                    at.set(i);
                    sleep(Duration::from_secs_f64(animate(phases[i].clone()).seeming_duration().clamp(0.01, 1e6))).await;
                }
                left -= 1;
            }
        }
    });
    cx.animated(animation, |cx| content.build(cx));
});
impl BuildCx<'_> {
    /// Builds views whose changes play out with an animation of their own.
    pub(crate) fn animated(&mut self, animation: Option<Animation>, build: impl FnOnce(&mut Self)) {
        let outer = self.store.animation;
        if animation.is_some() {
            self.store.animation = animation;
        }
        build(self);
        self.store.animation = outer;
    }
}

// Keyframes

/// A value to reach, and how, for a [`struct@KeyframeTrack`].
#[derive(Clone, Copy, Debug)]
pub struct Keyframe<T> {
    to: T,
    duration: f64,
    way: Way,
}
#[derive(Clone, Copy, Debug)]
enum Way {
    Jump,
    Straight,
    Curved,
    Spring(Animation),
}
/// Moves at the same speed all the way.
#[allow(non_snake_case)]
pub fn LinearKeyframe<T>(to: T, duration: impl Into<f64>) -> Keyframe<T> {
    Keyframe { to, duration: duration.into(), way: Way::Straight }
}
/// Passes smoothly through the values before and after.
#[allow(non_snake_case)]
pub fn CubicKeyframe<T>(to: T, duration: impl Into<f64>) -> Keyframe<T> {
    Keyframe { to, duration: duration.into(), way: Way::Curved }
}
/// Springs to the value, which it may not have reached when its time is up.
#[allow(non_snake_case)]
pub fn SpringKeyframe<T>(to: T, duration: impl Into<f64>) -> Keyframe<T> {
    Keyframe { to, duration: duration.into(), way: Way::Spring(Animation::SMOOTH) }
}
/// Is there at once.
#[allow(non_snake_case)]
pub fn MoveKeyframe<T>(to: T) -> Keyframe<T> {
    Keyframe { to, duration: 0.0, way: Way::Jump }
}
impl<T> Keyframe<T> {
    /// The spring of a [`SpringKeyframe`], such as `.bouncy`.
    pub fn spring(mut self, spring: Animation) -> Self {
        self.way = Way::Spring(spring);
        self
    }
}

/// Changes a value to what it is after a time, given its first one.
type Apply<V> = dyn Fn(&V, &mut V, f64);
/// What one number or point of a value does over time.
pub struct KeyframeTrack<V> {
    duration: f64,
    apply: Rc<Apply<V>>,
}
impl<V> Clone for KeyframeTrack<V> {
    fn clone(&self) -> Self {
        KeyframeTrack { duration: self.duration, apply: self.apply.clone() }
    }
}
/// `field` leads to the part of the value that the frames are for. In `ui!`:
/// `KeyframeTrack(.scale) { LinearKeyframe(1.2, duration: 0.2) SpringKeyframe(1.0, duration: 0.5) }`.
#[allow(non_snake_case)]
pub fn KeyframeTrack<V: Clone + 'static, T: AnimatableValue + 'static>(
    field: fn(&mut V) -> &mut T,
    frames: impl IntoIterator<Item = Keyframe<T>>,
) -> KeyframeTrack<V> {
    let numbers = |v: &T| {
        let mut out = Vec::new();
        v.write(&mut out);
        out
    };
    let frames: Vec<(Vec<f64>, f64, Way)> = frames.into_iter().map(|k| (numbers(&k.to), k.duration.max(0.0), k.way)).collect();
    let duration = frames.iter().map(|f| f.1).sum();
    let apply = move |first: &V, value: &mut V, time: f64| {
        let start = numbers(field(&mut first.clone()));
        let target = field(value);
        *target = target.read(&mut &along(start, &frames, time)[..]);
    };
    KeyframeTrack { duration, apply: Rc::new(apply) }
}
/// Where numbers are after `time` on their way through the frames.
fn along(start: Vec<f64>, frames: &[(Vec<f64>, f64, Way)], time: f64) -> Vec<f64> {
    let mut here = start;
    let mut begins = 0.0;
    for (i, (to, duration, way)) in frames.iter().enumerate() {
        let t = (time - begins).min(*duration);
        // How fast it goes through the frame before a curve and at its end.
        let through = |k: Option<usize>, before: &[f64]| -> Vec<f64> {
            let ends = k.and_then(|k| Some((frames.get(k)?, frames.get(k + 1)?)));
            match ends {
                Some((a, b)) if matches!((a.2, b.2), (Way::Curved, Way::Curved)) && a.1 + b.1 > 0.0 => {
                    b.0.iter().zip(before).map(|(b, a)| (b - a) / (frames[k.unwrap_or(0)].1 + frames[k.unwrap_or(0) + 1].1)).collect()
                }
                _ => vec![0.0; to.len()],
            }
        };
        let share = if *duration > 0.0 { t / duration } else { 1.0 };
        let now: Vec<f64> = match way {
            Way::Jump => to.clone(),
            Way::Straight => here.iter().zip(to).map(|(a, b)| a + (b - a) * share).collect(),
            Way::Curved => {
                let before = if i >= 2 { frames[i - 2].0.clone() } else { here.clone() };
                let (enter, leave) = (if i == 0 { vec![0.0; to.len()] } else { through(Some(i - 1), &before) }, through(Some(i), &here));
                let (s, s2, s3) = (share, share * share, share * share * share);
                (0..to.len())
                    .map(|n| {
                        (2.0 * s3 - 3.0 * s2 + 1.0) * here[n]
                            + (s3 - 2.0 * s2 + s) * enter[n] * duration
                            + (3.0 * s2 - 2.0 * s3) * to[n]
                            + (s3 - s2) * leave[n] * duration
                    })
                    .collect()
            }
            Way::Spring(spring) => {
                let mut m = Motion::new(&here);
                m.retarget(to, 0.0, *spring);
                m.value(t).0
            }
        };
        begins += duration;
        if time < begins {
            return now;
        }
        here = now;
    }
    here
}

/// Shows its content for a value that moves along tracks: for ever, or once
/// whenever `trigger` changes. The content is built anew for every frame.
///
/// ```ignore
/// KeyframeAnimator(initialValue: Pose::default(), trigger: self.jumps.get()) { |pose|
///     Ball().offset(x: 0, y: pose.height).scaleEffect(pose.scale)
/// } keyframes: { |_|
///     KeyframeTrack(.height) { CubicKeyframe(-80.0, duration: 0.3) SpringKeyframe(0.0, duration: 0.6) }
///     KeyframeTrack(.scale) { LinearKeyframe(1.2, duration: 0.2) LinearKeyframe(1.0, duration: 0.2) }
/// }
/// ```
pub struct KeyframeAnimator<V> {
    initial: V,
    trigger: Option<Trigger>,
    repeating: bool,
    content: Rc<dyn Fn(V) -> AnyView>,
    tracks: Rc<dyn Fn(V) -> Vec<KeyframeTrack<V>>>,
}
impl<V: Clone> Clone for KeyframeAnimator<V> {
    fn clone(&self) -> Self {
        let (initial, trigger, content, tracks) = (self.initial.clone(), self.trigger.clone(), self.content.clone(), self.tracks.clone());
        KeyframeAnimator { initial, trigger, repeating: self.repeating, content, tracks }
    }
}
/// See [`struct@KeyframeAnimator`].
#[allow(non_snake_case)]
pub fn KeyframeAnimator<V: Clone + 'static, W: View>(initial_value: V, content: impl Fn(V) -> W + 'static) -> KeyframeAnimator<V> {
    KeyframeAnimator {
        initial: initial_value,
        trigger: None,
        repeating: true,
        content: Rc::new(move |v| AnyView::new(content(v))),
        tracks: Rc::new(|_| vec![]),
    }
}
impl<V> KeyframeAnimator<V> {
    /// Runs once whenever this value changes, and not for ever.
    pub fn trigger<T: PartialEq + Clone + 'static>(mut self, value: T) -> Self {
        self.trigger = Some(Trigger::new(value));
        self
    }
    /// Without a trigger: whether to start over at the end.
    pub fn repeating(mut self, repeats: bool) -> Self {
        self.repeating = repeats;
        self
    }
    /// What each part of the value does, given the value it starts from.
    pub fn keyframes(mut self, tracks: impl Fn(V) -> Vec<KeyframeTrack<V>> + 'static) -> Self {
        self.tracks = Rc::new(tracks);
        self
    }
}
component!([V: Clone + 'static] KeyframeAnimator<V>, |this, cx| {
    /// Since when it runs, for which change of the trigger, and from where.
    struct Run<V>(RefCell<Option<(f64, u64, V)>>, RefCell<V>);
    let run = cx.local(|| Run(RefCell::new(None), RefCell::new(this.initial.clone())));
    let round = this.trigger.as_ref().map_or(1, |t| (t.0)(cx));
    if round > 0 && run.0.borrow().as_ref().is_none_or(|r| r.1 != round) {
        let from = run.1.borrow().clone();
        run.0.replace(Some((now(), round, from)));
    }
    if let Some((since, _, from)) = &*run.0.borrow() {
        let tracks = (this.tracks)(from.clone());
        let whole = tracks.iter().map(|t| t.duration).fold(0.0, f64::max);
        let endless = this.trigger.is_none() && this.repeating && whole > 0.0;
        let time = if endless { (now() - since) % whole } else { now() - since };
        let mut value = from.clone();
        tracks.iter().for_each(|t| (t.apply)(from, &mut value, time));
        run.1.replace(value);
        if endless || time < whole {
            cx.tick_at(now());
        }
    }
    let value = run.1.borrow().clone();
    (this.content)(value).build(cx);
});

// Time

/// When a [`struct@TimelineView`] builds its content again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TimelineSchedule {
    /// For every frame, but not more often than so many seconds apart. Not at
    /// all while it is paused.
    Animation {
        /// In seconds.
        minimum_interval: f64,
        /// Stands still while this is true.
        paused: bool,
    },
    /// So many seconds apart.
    Periodic(f64),
    /// At the start of every minute of the clock.
    EveryMinute,
}
impl TimelineSchedule {
    pub const ANIMATION: Self = Self::Animation { minimum_interval: 0.0, paused: false };
    pub const EVERY_MINUTE: Self = Self::EveryMinute;
    /// `.animation(minimumInterval: 0.1, paused: false)`.
    pub fn animation(minimum_interval: impl Into<f64>, paused: bool) -> Self {
        Self::Animation { minimum_interval: minimum_interval.into(), paused }
    }
    /// `.periodic(by: 1)`: once in so many seconds.
    pub fn periodic(by: impl Into<f64>) -> Self {
        Self::Periodic(by.into())
    }
}
/// What a [`struct@TimelineView`] tells its content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimelineContext {
    /// Seconds since the app started.
    pub time: f64,
    /// Date and time of the clock.
    pub date: crate::date::Date,
}
/// Builds its content again as time goes by:
/// `TimelineView(.animation) { |context| Dial(angle: context.time * 30.0) }`.
#[derive(Clone)]
pub struct TimelineView {
    schedule: TimelineSchedule,
    content: Rc<dyn Fn(TimelineContext) -> AnyView>,
}
/// See [`struct@TimelineView`].
#[allow(non_snake_case)]
pub fn TimelineView<V: View>(schedule: TimelineSchedule, content: impl Fn(TimelineContext) -> V + 'static) -> TimelineView {
    TimelineView { schedule, content: Rc::new(move |c| AnyView::new(content(c))) }
}
component!([] TimelineView, |this, cx| {
    let time = now();
    let next = match this.schedule {
        TimelineSchedule::Animation { paused: true, .. } => None,
        TimelineSchedule::Animation { minimum_interval, .. } => Some(time + minimum_interval),
        TimelineSchedule::Periodic(by) => Some(((time / by.max(0.001)).floor() + 1.0) * by.max(0.001)),
        TimelineSchedule::EveryMinute => {
            let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
            Some(time + 60.0 - clock % 60.0)
        }
    };
    next.into_iter().for_each(|t| cx.tick_at(t));
    (this.content)(TimelineContext { time, date: crate::date::Date::now() }).build(cx);
});

// Views made with `#[animatable]`

impl BindCx<'_, '_> {
    /// What an animatable view looks like now, on its way to what it is given.
    pub fn animated<T: Animatable>(&mut self, view: &T) -> T {
        let to = view.animatable_data();
        let (motion, animation) = self.motion(&to);
        if let Some(a) = animation {
            motion.borrow_mut().retarget(&to, now(), a);
        } else {
            motion.borrow_mut().snap(&to);
        }
        let (numbers, done) = motion.borrow().value(now());
        if done {
            return view.clone();
        }
        self.tick();
        view.with_animatable_data(&numbers)
    }
}

// The same view in two places

/// Tells apart the ids of different groups of matched views. A `#[namespace]`
/// field of a view has one of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Namespace(pub(crate) u64);

/// What [`ViewExt::matched_geometry_effect`] copies from the view it matches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MatchedGeometryProperties {
    #[default]
    Frame,
    Position,
    Size,
}
impl MatchedGeometryProperties {
    pub const FRAME: Self = Self::Frame;
    pub const POSITION: Self = Self::Position;
    pub const SIZE: Self = Self::Size;
}
pub(crate) struct MatchedEl(pub Matched, Cell<Affine>);
impl MatchedEl {
    pub fn new(id: &impl Hash, within: Namespace, properties: MatchedGeometryProperties, anchor: UnitPoint, is_source: bool) -> Self {
        let (position, size) = (properties != MatchedGeometryProperties::Size, properties != MatchedGeometryProperties::Position);
        MatchedEl(Matched { key: MatchKey(within.0, hash_of(id)), position, size, anchor, is_source }, Cell::default())
    }
}
impl Element for MatchedEl {
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        n.children[0].place(Point::ZERO, Proposal::exact(size), cx);
    }
    fn child_transform(&self, _: &Node, _: Size, _: &[f64]) -> Affine {
        self.1.get()
    }
    fn carry(&self, by: Affine) {
        self.1.set(by);
    }
    fn matched(&self) -> Option<Matched> {
        Some(self.0)
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

// Scrolling

/// Where a view is on its way through a scroll view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollTransitionPhase {
    /// About to come in at the top or the leading edge.
    TopLeading,
    /// In sight.
    Identity,
    BottomTrailing,
}
impl ScrollTransitionPhase {
    /// Whether the view is completely in sight.
    pub fn is_identity(self) -> bool {
        self == Self::Identity
    }
    /// -1, 0 or 1.
    pub fn value(self) -> f64 {
        match self {
            Self::TopLeading => -1.0,
            Self::Identity => 0.0,
            Self::BottomTrailing => 1.0,
        }
    }
}
type ScrollEffect = Rc<dyn Fn(VisualEffect, ScrollTransitionPhase) -> VisualEffect>;
/// An effect that depends on how far a view has come into sight.
pub(crate) struct ScrollTransitionEl {
    pub effect: ScrollEffect,
    pub axis: Option<Axis>,
    pub now: Cell<VisualEffect>,
}
impl Element for ScrollTransitionEl {
    fn child_transform(&self, n: &Node, size: Size, _: &[f64]) -> Affine {
        self.now.get().transform(size, n.rtl)
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let out = cx.scrollers.iter().rev().find_map(|s| s.beyond(cx.transform.transform_rect_bbox(cx.bounds()), self.axis)).unwrap_or(0.0);
        let phase = if out < 0.0 { ScrollTransitionPhase::TopLeading } else { ScrollTransitionPhase::BottomTrailing };
        let still = (self.effect)(VisualEffect::NONE, ScrollTransitionPhase::Identity);
        // It follows the part that can be seen, slowly at both ends.
        let seen = Animation::ease_in_out(1.0).at(1.0 - out.abs()).0;
        let e = if out == 0.0 { still } else { still.mix((self.effect)(VisualEffect::NONE, phase), 1.0 - seen) };
        self.now.set(e);
        e.paint(n.rtl, cx, |cx| n.paint_children(cx));
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

// Changing text

/// What happens to text when it changes with an animation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ContentTransition {
    /// The new text is there at once.
    Identity,
    /// The old text fades into the new one.
    #[default]
    Opacity,
    /// Digits that differ roll by. A number that grows rolls upwards.
    NumericText(NumericDirection),
}
/// Which way digits roll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumericDirection {
    Up,
    Down,
    /// Depends on how this value changes.
    Value(f64),
}
impl From<bool> for NumericDirection {
    fn from(counts_down: bool) -> Self {
        if counts_down { Self::Down } else { Self::Up }
    }
}
macro_rules! numeric_values {
    ($($ty:ty),*) => {$(impl From<$ty> for NumericDirection {
        fn from(value: $ty) -> Self {
            Self::Value(value as f64)
        }
    })*};
}
numeric_values!(f32, f64, i32, i64, u32, u64, usize);
impl ContentTransition {
    pub const IDENTITY: Self = Self::Identity;
    pub const OPACITY: Self = Self::Opacity;
    pub const INTERPOLATE: Self = Self::Opacity;
    pub const NUMERIC_TEXT: Self = Self::NumericText(NumericDirection::Up);
    /// `.numericText(countsDown: true)`, or `.numericText(value: self.count.get())`.
    pub fn numeric_text(direction: impl Into<NumericDirection>) -> Self {
        Self::NumericText(direction.into())
    }
}
