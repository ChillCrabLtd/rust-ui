//! Gestures: what fingers do, turned into values, as in SwiftUI.
//!
//! A gesture is a description. When a finger lands on a view with one, it makes
//! a [`Recognizer`], which follows the fingers until the gesture has ended or
//! cannot happen any more. The host decides which of several recognizers gets
//! its way.

use crate::animation::Animation;
use crate::geometry::*;
use crate::state::{Binding, State, with_animation};
use std::cell::Cell;
use std::rc::Rc;

/// A finger on a view.
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Touch {
    pub(crate) id: u64,
    pub(crate) since: f64,
    pub(crate) start: Point,
    pub(crate) at: Point,
    /// The same in the window.
    pub(crate) global: (Point, Point),
    /// Points per second, in the view and in the window.
    pub(crate) velocity: (Vec2, Vec2),
    /// False for the one that is just being lifted.
    pub(crate) down: bool,
}

/// How far a gesture is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub enum Phase {
    /// It may still happen, and leaves the fingers to others until then.
    Possible,
    /// It is happening, and others are out.
    Active,
    Ended,
    Failed,
}

/// Something to run once a gesture has got its way.
#[doc(hidden)]
pub type Call = Box<dyn FnOnce()>;

/// What a recognizer learns when a finger or the time moves.
#[doc(hidden)]
pub struct Event<'a> {
    pub(crate) touches: &'a [Touch],
    pub(crate) time: f64,
    /// Of the view.
    pub(crate) size: Size,
    pub(crate) calls: &'a mut Vec<Call>,
}
impl Event<'_> {
    fn down(&self) -> impl Iterator<Item = &Touch> {
        self.touches.iter().filter(|t| t.down)
    }
}

#[doc(hidden)]
pub trait Recognizer<V> {
    fn update(&mut self, e: &mut Event) -> Phase;
    /// What there is to tell so far.
    fn value(&self) -> Option<V>;
    /// When it wants to be asked again although nothing moves.
    fn wake(&self) -> Option<f64> {
        None
    }
    /// It waits for another touch, and those behind it wait for that.
    fn pending(&self) -> bool {
        false
    }
    /// Another gesture was chosen.
    fn cancel(&mut self, _calls: &mut Vec<Call>) {}
}
/// A recognizer whose value nobody asks for.
pub(crate) trait Machine {
    fn update(&mut self, e: &mut Event) -> Phase;
    fn wake(&self) -> Option<f64>;
    fn pending(&self) -> bool;
    fn cancel(&mut self, calls: &mut Vec<Call>);
}
struct Untold<V>(Box<dyn Recognizer<V>>);
impl<V> Machine for Untold<V> {
    fn update(&mut self, e: &mut Event) -> Phase {
        self.0.update(e)
    }
    fn wake(&self) -> Option<f64> {
        self.0.wake()
    }
    fn pending(&self) -> bool {
        self.0.pending()
    }
    fn cancel(&mut self, calls: &mut Vec<Call>) {
        self.0.cancel(calls);
    }
}

/// How a gesture stands to those of the views inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Priority {
    /// They go first.
    Normal,
    /// It goes first.
    High,
    /// Both can happen.
    Simultaneous,
}
/// A gesture on a view.
#[derive(Clone)]
pub(crate) struct Attached {
    pub priority: Priority,
    pub make: Rc<dyn Fn() -> Box<dyn Machine>>,
}
impl Attached {
    pub fn new(gesture: impl Gesture, priority: Priority) -> Self {
        Attached { priority, make: Rc::new(move || Box::new(Untold(gesture.recognizer()))) }
    }
}

/// Something that fingers can do, for `.gesture(..)`.
///
/// ```ignore
/// .gesture(
///     MagnifyGesture()
///         .onChanged { |v| self.zoom = v.magnification }
///         .onEnded { |v| withAnimation(.bouncy) { self.zoom = 1.0 } }
/// )
/// ```
pub trait Gesture: Clone + 'static {
    /// What the gesture tells its actions.
    type Value: Clone + PartialEq + 'static;
    #[doc(hidden)]
    fn recognizer(&self) -> Box<dyn Recognizer<Self::Value>>;

    /// Calls `action` whenever the value of the gesture has changed.
    fn on_changed(self, action: impl Fn(Self::Value) + 'static) -> ChangedGesture<Self> {
        ChangedGesture { gesture: self, action: Rc::new(action) }
    }
    /// Calls `action` with the last value when the gesture ends. It does not if
    /// something else takes the fingers away.
    fn on_ended(self, action: impl Fn(Self::Value) + 'static) -> EndedGesture<Self> {
        EndedGesture { gesture: self, action: Rc::new(action) }
    }
    /// Keeps a `#[gesture_state]` up to date while the gesture happens, which
    /// goes back to its first value afterwards, however the gesture ends:
    /// `.updating($zoom) { |value, zoom, _| *zoom = value.magnification }`.
    fn updating<T: Clone + 'static>(
        self,
        state: GestureState<T>,
        update: impl Fn(Self::Value, &mut T, &mut Transaction) + 'static,
    ) -> UpdatingGesture<Self, T> {
        UpdatingGesture { gesture: self, state, update: Rc::new(update) }
    }
    /// Turns the value into another one.
    fn map<U: Clone + PartialEq + 'static>(self, f: impl Fn(Self::Value) -> U + 'static) -> MapGesture<Self, U> {
        MapGesture { gesture: self, map: Rc::new(f) }
    }
    /// Lets both happen at the same time.
    fn simultaneously<G: Gesture>(self, with: G) -> SimultaneousGesture<Self, G> {
        SimultaneousGesture(self, with)
    }
    /// Waits for this one to end before the other can begin.
    fn sequenced<G: Gesture>(self, before: G) -> SequenceGesture<Self, G> {
        SequenceGesture(self, before)
    }
    /// Lets only one happen, and prefers this one.
    fn exclusively<G: Gesture>(self, before: G) -> ExclusiveGesture<Self, G> {
        ExclusiveGesture(self, before)
    }
}

/// How the changes made with it are animated.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transaction {
    /// For what the gesture changes.
    pub animation: Option<Animation>,
}
impl Transaction {
    pub(crate) fn run(self, change: impl FnOnce()) {
        match self.animation {
            Some(a) => with_animation(a, change),
            None => change(),
        }
    }
}

/// The value of a `#[gesture_state]` field, which only lasts as long as the
/// gesture that [updates](Gesture::updating) it.
pub struct GestureState<T: 'static> {
    pub(crate) value: State<T>,
    initial: Rc<T>,
    reset: Option<Animation>,
}
impl<T> Clone for GestureState<T> {
    fn clone(&self) -> Self {
        GestureState { value: self.value, initial: self.initial.clone(), reset: self.reset }
    }
}
impl<T: Clone + 'static> GestureState<T> {
    /// Starts with this value, and goes back to it when the gesture ends.
    pub fn new(initial: T) -> Self {
        GestureState { value: State::new(initial.clone()), initial: Rc::new(initial), reset: None }
    }
    /// Goes back to the first value with this animation.
    pub fn reset(mut self, animation: Animation) -> Self {
        self.reset = Some(animation);
        self
    }
    /// The value now. A view that reads it runs again when it changes.
    pub fn get(&self) -> T {
        self.value.get()
    }
    /// So that `$zoom` works in `ui!`.
    pub fn binding(&self) -> Self {
        self.clone()
    }
    fn go_back(&self) {
        Transaction { animation: self.reset }.run(|| self.value.set((*self.initial).clone()));
    }
}
impl<T: std::fmt::Display + 'static> std::fmt::Display for GestureState<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.value.fmt(f)
    }
}
impl<T: PartialEq + 'static> PartialEq<T> for GestureState<T> {
    fn eq(&self, other: &T) -> bool {
        self.value == *other
    }
}
/// It can be read like any other state.
impl<T: Clone + 'static> From<GestureState<T>> for Binding<T> {
    fn from(state: GestureState<T>) -> Self {
        Binding::new(move || state.get(), |_| {})
    }
}

/// Where the points of a gesture are measured from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CoordinateSpace {
    /// The view that has the gesture, where it was when the finger landed.
    #[default]
    Local,
    /// The window.
    Global,
}
impl CoordinateSpace {
    pub const LOCAL: Self = Self::Local;
    pub const GLOBAL: Self = Self::Global;
}

// Taps

/// How far a finger may wander before a touch stops being a tap.
pub(crate) const TAP_SLOP: f64 = 10.0;
/// How long to wait for another tap, and how far away it can be.
const NEXT_TAP: f64 = 0.35;
const TAPS_APART: f64 = 45.0;

/// One or more taps.
#[derive(Clone, Copy, Debug)]
pub struct TapGesture {
    count: u32,
}
/// A tap, or several: `TapGesture(count: 2).onEnded { |_| .. }`.
#[allow(non_snake_case)]
pub fn TapGesture() -> TapGesture {
    TapGesture { count: 1 }
}
impl TapGesture {
    /// How many taps it takes.
    pub fn count(mut self, count: u32) -> Self {
        self.count = count.max(1);
        self
    }
}
impl Gesture for TapGesture {
    type Value = ();
    fn recognizer(&self) -> Box<dyn Recognizer<()>> {
        Box::new(Tap { count: self.count, done: 0, last: None, space: CoordinateSpace::Local, at: Point::ZERO, touching: false })
    }
}

/// Taps, with the place of the last one.
#[derive(Clone, Copy, Debug)]
pub struct SpatialTapGesture {
    count: u32,
    space: CoordinateSpace,
}
/// A tap that tells where it was.
#[allow(non_snake_case)]
pub fn SpatialTapGesture() -> SpatialTapGesture {
    SpatialTapGesture { count: 1, space: CoordinateSpace::Local }
}
impl SpatialTapGesture {
    /// How many taps in quick succession.
    pub fn count(mut self, count: u32) -> Self {
        self.count = count.max(1);
        self
    }
    /// What places are measured from: the view, or with `.global` the window.
    pub fn coordinate_space(mut self, space: CoordinateSpace) -> Self {
        self.space = space;
        self
    }
}
/// Where a tap was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpatialTapValue {
    /// Where the finger is.
    pub location: Point,
}
impl Gesture for SpatialTapGesture {
    type Value = SpatialTapValue;
    fn recognizer(&self) -> Box<dyn Recognizer<SpatialTapValue>> {
        Box::new(Tap { count: self.count, done: 0, last: None, space: self.space, at: Point::ZERO, touching: false })
    }
}

struct Tap {
    count: u32,
    done: u32,
    /// When and where the last of several taps was.
    last: Option<(f64, Point)>,
    space: CoordinateSpace,
    at: Point,
    touching: bool,
}
impl Tap {
    fn step(&mut self, e: &Event) -> Phase {
        self.touching = e.down().next().is_some();
        let [t] = e.touches else {
            let late = self.last.is_none_or(|l| e.time >= l.0 + NEXT_TAP);
            return if e.touches.is_empty() && !late { Phase::Possible } else { Phase::Failed };
        };
        let astray = self.last.is_some_and(|l| (t.global.0 - l.1).hypot() > TAPS_APART || t.since > l.0 + NEXT_TAP);
        if astray || (t.global.1 - t.global.0).hypot() > TAP_SLOP {
            return Phase::Failed;
        }
        self.at = if self.space == CoordinateSpace::Local { t.at } else { t.global.1 };
        if t.down {
            return Phase::Possible;
        }
        self.done += 1;
        self.last = Some((e.time, t.global.1));
        if self.done == self.count { Phase::Ended } else { Phase::Possible }
    }
}
impl Recognizer<()> for Tap {
    fn update(&mut self, e: &mut Event) -> Phase {
        self.step(e)
    }
    fn value(&self) -> Option<()> {
        (self.done == self.count).then_some(())
    }
    fn wake(&self) -> Option<f64> {
        self.last.filter(|_| !self.touching && self.done < self.count).map(|l| l.0 + NEXT_TAP)
    }
    fn pending(&self) -> bool {
        self.done > 0 && self.done < self.count
    }
}
impl Recognizer<SpatialTapValue> for Tap {
    fn update(&mut self, e: &mut Event) -> Phase {
        self.step(e)
    }
    fn value(&self) -> Option<SpatialTapValue> {
        (self.done == self.count).then_some(SpatialTapValue { location: self.at })
    }
    fn wake(&self) -> Option<f64> {
        Recognizer::<()>::wake(self)
    }
    fn pending(&self) -> bool {
        Recognizer::<()>::pending(self)
    }
}

// Long press

/// A finger that rests on the view. Its value is true from the start, and the
/// gesture ends once the finger has rested long enough.
#[derive(Clone)]
pub struct LongPressGesture {
    minimum_duration: f64,
    maximum_distance: f64,
    pressing: Option<Rc<dyn Fn(bool)>>,
}
/// A finger that rests for a while.
#[allow(non_snake_case)]
pub fn LongPressGesture() -> LongPressGesture {
    LongPressGesture { minimum_duration: 0.5, maximum_distance: 10.0, pressing: None }
}
impl LongPressGesture {
    /// How long the finger has to rest, 0.5 seconds if left out.
    pub fn minimum_duration(mut self, seconds: impl Into<f64>) -> Self {
        self.minimum_duration = seconds.into();
        self
    }
    /// How far the finger may wander meanwhile.
    pub fn maximum_distance(mut self, distance: impl Into<f64>) -> Self {
        self.maximum_distance = distance.into();
        self
    }
    /// Told when a finger lands, and when it lifts or is taken away.
    pub(crate) fn pressing(mut self, action: impl Fn(bool) + 'static) -> Self {
        self.pressing = Some(Rc::new(action));
        self
    }
}
impl Gesture for LongPressGesture {
    type Value = bool;
    fn recognizer(&self) -> Box<dyn Recognizer<bool>> {
        Box::new(LongPress { gesture: self.clone(), since: None, told: false, done: false })
    }
}
struct LongPress {
    gesture: LongPressGesture,
    since: Option<f64>,
    told: bool,
    done: bool,
}
impl LongPress {
    fn tell(&mut self, on: bool, calls: &mut Vec<Call>) {
        if let Some(f) = self.gesture.pressing.clone()
            && std::mem::replace(&mut self.told, on) != on
        {
            calls.push(Box::new(move || f(on)));
        }
    }
}
impl Recognizer<bool> for LongPress {
    fn update(&mut self, e: &mut Event) -> Phase {
        let touch = e.down().next().copied();
        self.tell(touch.is_some(), e.calls);
        if self.done {
            return Phase::Ended;
        }
        let Some(t) = touch.filter(|t| (t.global.1 - t.global.0).hypot() <= self.gesture.maximum_distance && e.touches.len() == 1) else {
            self.tell(false, e.calls);
            return Phase::Failed;
        };
        self.since = Some(t.since);
        self.done = e.time - t.since >= self.gesture.minimum_duration - 1e-6;
        if self.done { Phase::Ended } else { Phase::Possible }
    }
    fn value(&self) -> Option<bool> {
        self.since.map(|_| true)
    }
    fn wake(&self) -> Option<f64> {
        self.since.filter(|_| !self.done).map(|t| t + self.gesture.minimum_duration)
    }
    fn cancel(&mut self, calls: &mut Vec<Call>) {
        self.tell(false, calls);
    }
}

// Drag

/// State of a drag, in the coordinates of the view that receives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragValue {
    /// Where the finger went down.
    pub start_location: Point,
    /// Where the finger is.
    pub location: Point,
    /// How far the finger has moved.
    pub translation: Vec2,
    /// Points per second.
    pub velocity: Vec2,
}
impl DragValue {
    /// Where the finger would come to rest if it were let go now.
    pub fn predicted_end_translation(&self) -> Vec2 {
        self.translation + self.velocity * 0.25
    }
    /// Where it would come to rest if it were thrown.
    pub fn predicted_end_location(&self) -> Point {
        self.start_location + self.predicted_end_translation()
    }
}

/// A finger that moves.
#[derive(Clone, Copy, Debug)]
pub struct DragGesture {
    minimum_distance: f64,
    space: CoordinateSpace,
}
/// A finger that moves: `DragGesture().onChanged { |drag| self.at = drag.translation }`.
#[allow(non_snake_case)]
pub fn DragGesture() -> DragGesture {
    DragGesture { minimum_distance: 10.0, space: CoordinateSpace::Local }
}
impl DragGesture {
    /// How far the finger has to move first. With 0, the gesture begins as soon
    /// as it lands.
    pub fn minimum_distance(mut self, distance: impl Into<f64>) -> Self {
        self.minimum_distance = distance.into();
        self
    }
    /// What places are measured from: the view, or with `.global` the window.
    pub fn coordinate_space(mut self, space: CoordinateSpace) -> Self {
        self.space = space;
        self
    }
}
impl Gesture for DragGesture {
    type Value = DragValue;
    fn recognizer(&self) -> Box<dyn Recognizer<DragValue>> {
        Box::new(Dragging { gesture: *self, fingers: Vec::new(), shift: Vec2::ZERO, value: None, active: false })
    }
}
struct Dragging {
    gesture: DragGesture,
    fingers: Vec<u64>,
    /// Keeps the translation as it is when a finger joins or leaves.
    shift: Vec2,
    value: Option<DragValue>,
    active: bool,
}
impl Recognizer<DragValue> for Dragging {
    fn update(&mut self, e: &mut Event) -> Phase {
        let local = self.gesture.space == CoordinateSpace::Local;
        let place = |t: &Touch| if local { (t.start, t.at, t.velocity.0) } else { (t.global.0, t.global.1, t.velocity.1) };
        let still = e.down().count();
        // The last finger counts as it is lifted.
        let touches: Vec<Touch> = e.touches.iter().filter(|t| t.down || still == 0).copied().collect();
        let Some(first) = touches.first() else { return if self.active { Phase::Ended } else { Phase::Failed } };
        let n = touches.len() as f64;
        let middle = touches.iter().map(|t| place(t).1.to_vec2()).fold(Vec2::ZERO, |a, b| a + b) / n;
        let velocity = touches.iter().map(|t| place(t).2).fold(Vec2::ZERO, |a, b| a + b) / n;
        let start = self.value.map_or(place(first).0, |v| v.start_location);
        let fingers: Vec<u64> = touches.iter().map(|t| t.id).collect();
        if fingers != self.fingers {
            let before = self.value.map_or(place(first).1.to_vec2(), |v| v.location.to_vec2());
            self.shift = before - middle;
            self.fingers = fingers;
        }
        let location = (middle + self.shift).to_point();
        self.value = Some(DragValue { start_location: start, location, translation: location - start, velocity });
        let moved = touches.iter().map(|t| (t.global.1 - t.global.0).hypot()).fold(0.0, f64::max);
        self.active |= moved >= self.gesture.minimum_distance;
        match (self.active, still) {
            (true, 0) => Phase::Ended,
            (true, _) => Phase::Active,
            (false, 0) => Phase::Failed,
            (false, _) => Phase::Possible,
        }
    }
    fn value(&self) -> Option<DragValue> {
        self.value.filter(|_| self.active)
    }
}

// Two fingers

/// Two fingers that move apart or together.
#[derive(Clone, Copy, Debug)]
pub struct MagnifyGesture {
    minimum_scale_delta: f64,
}
/// Two fingers that move apart or together.
#[allow(non_snake_case)]
pub fn MagnifyGesture() -> MagnifyGesture {
    MagnifyGesture { minimum_scale_delta: 0.01 }
}
impl MagnifyGesture {
    /// How much the distance has to change first, as a fraction of itself.
    pub fn minimum_scale_delta(mut self, delta: impl Into<f64>) -> Self {
        self.minimum_scale_delta = delta.into();
        self
    }
}
/// How far two fingers have been moved apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MagnifyValue {
    /// How many times further apart the fingers are than at the start.
    pub magnification: f64,
    /// Change of `magnification` per second.
    pub velocity: f64,
    /// Between the fingers when they landed, as a fraction of the view.
    pub start_anchor: UnitPoint,
    /// The same as a point.
    pub start_location: Point,
}
impl Gesture for MagnifyGesture {
    type Value = MagnifyValue;
    fn recognizer(&self) -> Box<dyn Recognizer<MagnifyValue>> {
        Box::new(Magnify { least: self.minimum_scale_delta, pair: Pair::default(), value: None, active: false })
    }
}

/// Two fingers twisting.
#[derive(Clone, Copy, Debug)]
pub struct RotateGesture {
    minimum_angle_delta: f64,
}
/// Two fingers that turn.
#[allow(non_snake_case)]
pub fn RotateGesture() -> RotateGesture {
    RotateGesture { minimum_angle_delta: 1.0 }
}
impl RotateGesture {
    /// How far they have to turn first, in degrees.
    pub fn minimum_angle_delta(mut self, degrees: impl Into<f64>) -> Self {
        self.minimum_angle_delta = degrees.into();
        self
    }
}
/// How far two fingers have been turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotateValue {
    /// Clockwise since the start, in degrees, for `.rotationEffect(..)`.
    pub rotation: f64,
    /// Degrees per second.
    pub velocity: f64,
    /// Between the fingers when they landed, as a fraction of the view.
    pub start_anchor: UnitPoint,
    /// The same as a point.
    pub start_location: Point,
}
impl Gesture for RotateGesture {
    type Value = RotateValue;
    fn recognizer(&self) -> Box<dyn Recognizer<RotateValue>> {
        Box::new(Rotate { least: self.minimum_angle_delta, pair: Pair::default(), value: None, active: false })
    }
}

/// The first two fingers on a view.
#[derive(Default)]
pub(crate) struct Pair {
    ids: Option<(u64, u64)>,
    /// From one to the other at the start.
    span: Vec2,
    pub middle: Point,
    pub anchor: UnitPoint,
    last_angle: f64,
    /// Numbers with their times, to tell how fast they change.
    trail: Vec<(f64, f64)>,
}
/// How a pair has moved.
pub(crate) struct Moved {
    pub scale: f64,
    pub degrees: f64,
    pub middle: Point,
}
impl Pair {
    /// Follows the pair. `None` when there is none any more.
    pub fn follow(&mut self, e: &Event) -> Option<Moved> {
        let find = |id: u64| e.down().find(|t| t.id == id);
        let (a, b) = match self.ids {
            Some((a, b)) => (find(a)?, find(b)?),
            None => {
                let mut down = e.down();
                let (a, b) = (down.next()?, down.next()?);
                self.ids = Some((a.id, b.id));
                self.span = b.at - a.at;
                self.middle = a.at.midpoint(b.at);
                self.anchor = Alignment(self.middle.x / e.size.width.max(1.0), self.middle.y / e.size.height.max(1.0));
                (a, b)
            }
        };
        let span = b.at - a.at;
        // Goes on past half a turn.
        let turned = (span.atan2() - self.span.atan2()).to_degrees();
        self.last_angle += (turned - self.last_angle + 180.0).rem_euclid(360.0) - 180.0;
        Some(Moved { scale: span.hypot() / self.span.hypot().max(1.0), degrees: self.last_angle, middle: a.at.midpoint(b.at) })
    }
    /// Change per second of a number that is now `value`.
    pub fn speed(&mut self, value: f64, time: f64) -> f64 {
        self.trail.push((time, value));
        while self.trail.len() > 2 && time - self.trail[0].0 > 0.1 {
            self.trail.remove(0);
        }
        let first = self.trail[0];
        if time - first.0 > 1e-3 { (value - first.1) / (time - first.0) } else { 0.0 }
    }
}
struct Magnify {
    least: f64,
    pair: Pair,
    value: Option<MagnifyValue>,
    active: bool,
}
impl Recognizer<MagnifyValue> for Magnify {
    fn update(&mut self, e: &mut Event) -> Phase {
        let Some(m) = self.pair.follow(e) else { return without_pair(self.active, self.pair.ids.is_some(), e) };
        let velocity = self.pair.speed(m.scale, e.time);
        self.value = Some(MagnifyValue { magnification: m.scale, velocity, start_anchor: self.pair.anchor, start_location: self.pair.middle });
        self.active |= (m.scale - 1.0).abs() >= self.least;
        if self.active { Phase::Active } else { Phase::Possible }
    }
    fn value(&self) -> Option<MagnifyValue> {
        self.value.filter(|_| self.active)
    }
}
struct Rotate {
    least: f64,
    pair: Pair,
    value: Option<RotateValue>,
    active: bool,
}
impl Recognizer<RotateValue> for Rotate {
    fn update(&mut self, e: &mut Event) -> Phase {
        let Some(m) = self.pair.follow(e) else { return without_pair(self.active, self.pair.ids.is_some(), e) };
        let velocity = self.pair.speed(m.degrees, e.time);
        self.value = Some(RotateValue { rotation: m.degrees, velocity, start_anchor: self.pair.anchor, start_location: self.pair.middle });
        self.active |= m.degrees.abs() >= self.least;
        if self.active { Phase::Active } else { Phase::Possible }
    }
    fn value(&self) -> Option<RotateValue> {
        self.value.filter(|_| self.active)
    }
}
fn without_pair(active: bool, had_one: bool, e: &Event) -> Phase {
    match (active, had_one || e.down().next().is_none()) {
        (true, _) => Phase::Ended,
        (_, true) => Phase::Failed,
        _ => Phase::Possible,
    }
}

// What gestures do

macro_rules! wrapper {
    ($name:ident { $($field:ident: $ty:ty),* } $(, $extra:ident)?) => {
        #[doc(hidden)]
        pub struct $name<G: Gesture $(, $extra: 'static)?> {
            gesture: G,
            $($field: $ty),*
        }
        impl<G: Gesture $(, $extra: Clone)?> Clone for $name<G $(, $extra)?> {
            fn clone(&self) -> Self {
                $name { gesture: self.gesture.clone(), $($field: self.$field.clone()),* }
            }
        }
    };
}
/// Passes on what a wrapper does not change.
macro_rules! pass_on {
    () => {
        fn value(&self) -> Option<V> {
            self.inner.value()
        }
        pass_on!(rest);
    };
    (rest) => {
        fn wake(&self) -> Option<f64> {
            self.inner.wake()
        }
        fn pending(&self) -> bool {
            self.inner.pending()
        }
    };
}

wrapper!(ChangedGesture { action: Rc<dyn Fn(G::Value)> });
impl<G: Gesture> Gesture for ChangedGesture<G> {
    type Value = G::Value;
    fn recognizer(&self) -> Box<dyn Recognizer<G::Value>> {
        Box::new(Changed { inner: self.gesture.recognizer(), action: self.action.clone(), last: None })
    }
}
struct Changed<V> {
    inner: Box<dyn Recognizer<V>>,
    action: Rc<dyn Fn(V)>,
    last: Option<V>,
}
impl<V: Clone + PartialEq + 'static> Recognizer<V> for Changed<V> {
    fn update(&mut self, e: &mut Event) -> Phase {
        let phase = self.inner.update(e);
        if matches!(phase, Phase::Possible | Phase::Active)
            && let Some(v) = self.inner.value()
            && self.last.as_ref() != Some(&v)
        {
            self.last = Some(v.clone());
            let action = self.action.clone();
            e.calls.push(Box::new(move || action(v)));
        }
        phase
    }
    fn cancel(&mut self, calls: &mut Vec<Call>) {
        self.inner.cancel(calls);
    }
    pass_on!();
}

wrapper!(EndedGesture { action: Rc<dyn Fn(G::Value)> });
impl<G: Gesture> Gesture for EndedGesture<G> {
    type Value = G::Value;
    fn recognizer(&self) -> Box<dyn Recognizer<G::Value>> {
        Box::new(Finished { inner: self.gesture.recognizer(), action: self.action.clone(), done: false })
    }
}
struct Finished<V> {
    inner: Box<dyn Recognizer<V>>,
    action: Rc<dyn Fn(V)>,
    done: bool,
}
impl<V: Clone + 'static> Recognizer<V> for Finished<V> {
    fn update(&mut self, e: &mut Event) -> Phase {
        let phase = self.inner.update(e);
        if phase == Phase::Ended
            && !std::mem::replace(&mut self.done, true)
            && let Some(v) = self.inner.value()
        {
            let action = self.action.clone();
            e.calls.push(Box::new(move || action(v)));
        }
        phase
    }
    fn cancel(&mut self, calls: &mut Vec<Call>) {
        self.inner.cancel(calls);
    }
    pass_on!();
}

type Update<V, T> = Rc<dyn Fn(V, &mut T, &mut Transaction)>;
wrapper!(UpdatingGesture { state: GestureState<T>, update: Update<G::Value, T> }, T);
impl<G: Gesture, T: Clone + 'static> Gesture for UpdatingGesture<G, T> {
    type Value = G::Value;
    fn recognizer(&self) -> Box<dyn Recognizer<G::Value>> {
        let changed = Rc::new(Cell::new(false));
        Box::new(Updating { inner: self.gesture.recognizer(), state: self.state.clone(), update: self.update.clone(), last: None, changed })
    }
}
struct Updating<V, T: 'static> {
    inner: Box<dyn Recognizer<V>>,
    state: GestureState<T>,
    update: Update<V, T>,
    last: Option<V>,
    /// Whether the state has to go back.
    changed: Rc<Cell<bool>>,
}
impl<V: Clone + PartialEq + 'static, T: Clone + 'static> Updating<V, T> {
    fn go_back(&self, calls: &mut Vec<Call>) {
        let (state, changed) = (self.state.clone(), self.changed.clone());
        calls.push(Box::new(move || {
            if changed.replace(false) {
                state.go_back();
            }
        }));
    }
}
impl<V: Clone + PartialEq + 'static, T: Clone + 'static> Recognizer<V> for Updating<V, T> {
    fn update(&mut self, e: &mut Event) -> Phase {
        let phase = self.inner.update(e);
        if matches!(phase, Phase::Ended | Phase::Failed) {
            self.go_back(e.calls);
        } else if let Some(v) = self.inner.value()
            && self.last.as_ref() != Some(&v)
        {
            self.last = Some(v.clone());
            let (state, update, changed) = (self.state.clone(), self.update.clone(), self.changed.clone());
            e.calls.push(Box::new(move || {
                changed.set(true);
                let (mut value, mut transaction) = (state.get(), Transaction::default());
                update(v, &mut value, &mut transaction);
                transaction.run(|| state.value.set(value));
            }));
        }
        phase
    }
    fn cancel(&mut self, calls: &mut Vec<Call>) {
        self.go_back(calls);
        self.inner.cancel(calls);
    }
    pass_on!();
}

wrapper!(MapGesture { map: Rc<dyn Fn(G::Value) -> U> }, U);
impl<G: Gesture, U: Clone + PartialEq + 'static> Gesture for MapGesture<G, U> {
    type Value = U;
    fn recognizer(&self) -> Box<dyn Recognizer<U>> {
        Box::new(Mapped { inner: self.gesture.recognizer(), map: self.map.clone() })
    }
}
struct Mapped<V, U> {
    inner: Box<dyn Recognizer<V>>,
    map: Rc<dyn Fn(V) -> U>,
}
impl<V, U> Recognizer<U> for Mapped<V, U> {
    fn update(&mut self, e: &mut Event) -> Phase {
        self.inner.update(e)
    }
    fn value(&self) -> Option<U> {
        self.inner.value().map(|v| (self.map)(v))
    }
    fn cancel(&mut self, calls: &mut Vec<Call>) {
        self.inner.cancel(calls);
    }
    pass_on!(rest);
}

// Combinations

/// Two recognizers, and how far each is.
struct Both<A, B> {
    a: Box<dyn Recognizer<A>>,
    b: Box<dyn Recognizer<B>>,
    phases: (Phase, Phase),
}
impl<A, B> Both<A, B> {
    fn new(a: Box<dyn Recognizer<A>>, b: Box<dyn Recognizer<B>>) -> Self {
        Both { a, b, phases: (Phase::Possible, Phase::Possible) }
    }
    fn goes_on(phase: Phase) -> bool {
        matches!(phase, Phase::Possible | Phase::Active)
    }
    fn wake(&self) -> Option<f64> {
        let a = self.a.wake().filter(|_| Self::goes_on(self.phases.0));
        let b = self.b.wake().filter(|_| Self::goes_on(self.phases.1));
        a.into_iter().chain(b).reduce(f64::min)
    }
    fn cancel(&mut self, calls: &mut Vec<Call>) {
        self.a.cancel(calls);
        self.b.cancel(calls);
    }
}

/// Two gestures at the same time, made by `.simultaneously(with:)`.
#[derive(Clone)]
pub struct SimultaneousGesture<A, B>(A, B);
/// What each of two simultaneous gestures has to tell.
#[derive(Clone, Debug, PartialEq)]
pub struct SimultaneousValue<A, B> {
    /// The value of the first gesture, once there is one.
    pub first: Option<A>,
    /// The value of the second gesture, once there is one.
    pub second: Option<B>,
}
impl<A: Gesture, B: Gesture> Gesture for SimultaneousGesture<A, B> {
    type Value = SimultaneousValue<A::Value, B::Value>;
    fn recognizer(&self) -> Box<dyn Recognizer<Self::Value>> {
        Box::new(Simultaneous(Both::new(self.0.recognizer(), self.1.recognizer())))
    }
}
struct Simultaneous<A, B>(Both<A, B>);
impl<A, B> Recognizer<SimultaneousValue<A, B>> for Simultaneous<A, B> {
    fn update(&mut self, e: &mut Event) -> Phase {
        let s = &mut self.0;
        if Both::<A, B>::goes_on(s.phases.0) {
            s.phases.0 = s.a.update(e);
        }
        if Both::<A, B>::goes_on(s.phases.1) {
            s.phases.1 = s.b.update(e);
        }
        match s.phases {
            (Phase::Active, _) | (_, Phase::Active) => Phase::Active,
            (Phase::Ended, Phase::Possible) | (Phase::Possible, Phase::Ended) => Phase::Active,
            (Phase::Possible, _) | (_, Phase::Possible) => Phase::Possible,
            (Phase::Failed, Phase::Failed) => Phase::Failed,
            _ => Phase::Ended,
        }
    }
    fn value(&self) -> Option<SimultaneousValue<A, B>> {
        let (first, second) = (self.0.a.value(), self.0.b.value());
        (first.is_some() || second.is_some()).then_some(SimultaneousValue { first, second })
    }
    fn wake(&self) -> Option<f64> {
        self.0.wake()
    }
    fn pending(&self) -> bool {
        self.0.a.pending() || self.0.b.pending()
    }
    fn cancel(&mut self, calls: &mut Vec<Call>) {
        self.0.cancel(calls);
    }
}

/// The second gesture if the first does not happen, made by `.exclusively(before:)`.
#[derive(Clone)]
pub struct ExclusiveGesture<A, B>(A, B);
/// Which of two gestures it was.
#[derive(Clone, Debug, PartialEq)]
pub enum ExclusiveValue<A, B> {
    First(A),
    Second(B),
}
impl<A: Gesture, B: Gesture> Gesture for ExclusiveGesture<A, B> {
    type Value = ExclusiveValue<A::Value, B::Value>;
    fn recognizer(&self) -> Box<dyn Recognizer<Self::Value>> {
        Box::new(Exclusive { both: Both::new(self.0.recognizer(), self.1.recognizer()), held: Vec::new() })
    }
}
struct Exclusive<A, B> {
    both: Both<A, B>,
    /// What the second wants to do if the first does not happen.
    held: Vec<Call>,
}
impl<A, B> Recognizer<ExclusiveValue<A, B>> for Exclusive<A, B> {
    fn update(&mut self, e: &mut Event) -> Phase {
        let s = &mut self.both;
        if Both::<A, B>::goes_on(s.phases.0) {
            s.phases.0 = s.a.update(e);
        }
        if matches!(s.phases.0, Phase::Active | Phase::Ended) {
            if s.phases.1 != Phase::Failed {
                s.phases.1 = Phase::Failed;
                self.held.clear();
                s.b.cancel(e.calls);
            }
            return s.phases.0;
        }
        if Both::<A, B>::goes_on(s.phases.1) {
            let mut calls = Vec::new();
            s.phases.1 = s.b.update(&mut Event { touches: e.touches, time: e.time, size: e.size, calls: &mut calls });
            self.held.append(&mut calls);
        }
        if s.phases.0 == Phase::Possible && s.a.pending() && s.phases.1 != Phase::Failed {
            return Phase::Possible;
        }
        e.calls.append(&mut self.held);
        if s.phases == (Phase::Possible, Phase::Failed) { Phase::Possible } else { s.phases.1 }
    }
    fn value(&self) -> Option<ExclusiveValue<A, B>> {
        match self.both.phases.0 {
            Phase::Active | Phase::Ended => self.both.a.value().map(ExclusiveValue::First),
            _ => self.both.b.value().map(ExclusiveValue::Second),
        }
    }
    fn wake(&self) -> Option<f64> {
        self.both.wake()
    }
    fn pending(&self) -> bool {
        self.both.a.pending() || self.both.b.pending()
    }
    fn cancel(&mut self, calls: &mut Vec<Call>) {
        self.held.clear();
        self.both.cancel(calls);
    }
}

/// One gesture after the other, made by `.sequenced(before:)`.
#[derive(Clone)]
pub struct SequenceGesture<A, B>(A, B);
/// How far two gestures in a row are.
#[derive(Clone, Debug, PartialEq)]
pub enum SequenceValue<A, B> {
    /// The first one has not ended yet.
    First(A),
    /// The first one has ended, and the second one may have begun.
    Second(A, Option<B>),
}
impl<A: Gesture, B: Gesture> Gesture for SequenceGesture<A, B> {
    type Value = SequenceValue<A::Value, B::Value>;
    fn recognizer(&self) -> Box<dyn Recognizer<Self::Value>> {
        Box::new(Sequence { both: Both::new(self.0.recognizer(), self.1.recognizer()), lifted: None })
    }
}
struct Sequence<A, B> {
    both: Both<A, B>,
    /// When the finger that ended the first one was lifted.
    lifted: Option<f64>,
}
impl<A, B> Recognizer<SequenceValue<A, B>> for Sequence<A, B> {
    fn update(&mut self, e: &mut Event) -> Phase {
        let s = &mut self.both;
        if s.phases.0 != Phase::Ended {
            s.phases.0 = s.a.update(e);
            if s.phases.0 != Phase::Ended {
                return s.phases.0;
            }
            self.lifted = e.down().next().is_none().then_some(e.time);
        }
        if let Some(lifted) = self.lifted {
            if e.down().next().is_none() {
                return if e.time >= lifted + NEXT_TAP { Phase::Failed } else { Phase::Possible };
            }
            self.lifted = None;
        }
        s.phases.1 = s.b.update(e);
        if s.phases.1 == Phase::Possible { Phase::Active } else { s.phases.1 }
    }
    fn value(&self) -> Option<SequenceValue<A, B>> {
        let first = self.both.a.value()?;
        Some(if self.both.phases.0 == Phase::Ended { SequenceValue::Second(first, self.both.b.value()) } else { SequenceValue::First(first) })
    }
    fn wake(&self) -> Option<f64> {
        self.lifted.map(|t| t + NEXT_TAP).or(self.both.wake())
    }
    fn cancel(&mut self, calls: &mut Vec<Call>) {
        self.both.cancel(calls);
    }
}
