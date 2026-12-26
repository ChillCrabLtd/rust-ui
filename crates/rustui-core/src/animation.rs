//! Timing curves and transitions.

use crate::geometry::{Edge, UnitPoint};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Curve {
    Linear,
    Bezier(f64, f64, f64, f64),
    Spring { response: f64, damping: f64 },
}

/// How a change plays out over time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animation {
    curve: Curve,
    duration: f64,
    delay: f64,
    /// Before each repetition.
    pause: f64,
    /// How many times it plays; `None` for ever.
    count: Option<u32>,
    /// Whether every other time goes backwards.
    autoreverses: bool,
}

impl Animation {
    /// SwiftUI's default: a smooth spring without overshoot.
    pub const DEFAULT: Animation = Animation::spring_with(0.5, 1.0);
    pub const LINEAR: Animation = Animation::linear(0.35);
    pub const EASE_IN: Animation = Animation::ease_in(0.35);
    pub const EASE_OUT: Animation = Animation::ease_out(0.35);
    pub const EASE_IN_OUT: Animation = Animation::ease_in_out(0.35);
    pub const SPRING: Animation = Animation::spring_with(0.5, 1.0);
    pub const BOUNCY: Animation = Animation::spring_with(0.5, 0.7);
    pub const SNAPPY: Animation = Animation::spring_with(0.5, 0.85);
    pub const SMOOTH: Animation = Animation::spring_with(0.5, 1.0);
    /// Follows a finger closely.
    pub const INTERACTIVE_SPRING: Animation = Animation::spring_with(0.15, 0.85);

    const fn new(curve: Curve, duration: f64) -> Self {
        Animation { curve, duration, delay: 0.0, pause: 0.0, count: Some(1), autoreverses: false }
    }
    const fn bezier(a: f64, b: f64, c: f64, d: f64, duration: f64) -> Self {
        Self::new(Curve::Bezier(a, b, c, d), duration)
    }
    /// At the same speed all the time, in seconds: `.linear(duration: 0.3)`.
    pub const fn linear(duration: f64) -> Self {
        Self::new(Curve::Linear, duration)
    }
    /// Starts slowly.
    pub const fn ease_in(duration: f64) -> Self {
        Self::bezier(0.42, 0.0, 1.0, 1.0, duration)
    }
    /// Ends slowly.
    pub const fn ease_out(duration: f64) -> Self {
        Self::bezier(0.0, 0.0, 0.58, 1.0, duration)
    }
    /// Starts and ends slowly.
    pub const fn ease_in_out(duration: f64) -> Self {
        Self::bezier(0.42, 0.0, 0.58, 1.0, duration)
    }
    /// Along a cubic Bézier curve from (0, 0) to (1, 1) with these two control points.
    pub const fn timing_curve(x1: f64, y1: f64, x2: f64, y2: f64, duration: f64) -> Self {
        Self::bezier(x1, y1, x2, y2, duration)
    }
    const fn spring_with(response: f64, damping: f64) -> Self {
        // Long enough for the envelope exp(-damping * omega * t) to fall under 0.1%.
        let floor = if damping < 0.2 { 0.2 } else { damping };
        let settle = 9.2 * response / (std::f64::consts::TAU * floor);
        Self::new(Curve::Spring { response, damping }, settle)
    }
    /// A spring given its period in seconds and damping fraction, where 1 does
    /// not overshoot.
    pub const fn spring(response: f64, damping_fraction: f64) -> Self {
        Self::spring_with(response, damping_fraction)
    }
    /// A spring that seems to be done after `duration`. A `bounce` of 0 does not
    /// overshoot, and 1 never stops.
    pub const fn spring_bounce(duration: f64, bounce: f64) -> Self {
        Self::spring_with(duration, 1.0 - bounce)
    }
    /// [`Animation::SMOOTH`] with a duration of your own.
    pub const fn smooth(duration: f64) -> Self {
        Self::spring_with(duration, 1.0)
    }
    /// [`Animation::SNAPPY`] with a duration of your own.
    pub const fn snappy(duration: f64) -> Self {
        Self::spring_with(duration, 0.85)
    }
    /// [`Animation::BOUNCY`] with a duration of your own.
    pub const fn bouncy(duration: f64) -> Self {
        Self::spring_with(duration, 0.7)
    }
    /// Waits before it starts: before every repetition if it comes before
    /// `repeat_..`, and once if it comes after.
    pub const fn delay(mut self, seconds: f64) -> Self {
        self.delay += seconds;
        self
    }
    /// Runs this many times as fast.
    pub const fn speed(mut self, factor: f64) -> Self {
        self.duration /= factor;
        self.delay /= factor;
        self.pause /= factor;
        if let Curve::Spring { response, damping } = self.curve {
            self.curve = Curve::Spring { response: response / factor, damping };
        }
        self
    }
    /// Plays `count` times, there and back in turns if `autoreverses`.
    pub const fn repeat_count(mut self, count: u32, autoreverses: bool) -> Self {
        (self.pause, self.delay) = (self.delay, 0.0);
        (self.count, self.autoreverses) = (Some(if count == 0 { 1 } else { count }), autoreverses);
        self
    }
    /// Plays until the view changes with another animation, or goes away.
    pub const fn repeat_forever(mut self, autoreverses: bool) -> Self {
        (self.pause, self.delay) = (self.delay, 0.0);
        (self.count, self.autoreverses) = (None, autoreverses);
        self
    }

    pub(crate) const fn is_spring(&self) -> bool {
        matches!(self.curve, Curve::Spring { .. })
    }
    pub(crate) const fn is_endless(&self) -> bool {
        self.count.is_none()
    }
    /// When it seems to be done, although a spring still settles.
    pub(crate) fn seeming_duration(&self) -> f64 {
        let once = match self.curve {
            Curve::Spring { response, .. } if self.count == Some(1) => response,
            _ => self.duration,
        };
        self.delay + self.count.map_or(f64::INFINITY, f64::from) * (self.pause + once)
    }

    /// Progress after `elapsed`, and whether the animation has finished.
    /// Springs may pass 1 on the way.
    pub fn progress(&self, elapsed: Duration) -> (f64, bool) {
        self.at(elapsed.as_secs_f64())
    }
    pub(crate) fn at(&self, elapsed: f64) -> (f64, bool) {
        let mut t = elapsed - self.delay;
        if t <= 0.0 {
            return (0.0, false);
        }
        if self.count != Some(1) {
            let period = (self.pause + self.duration).max(1e-3);
            let round = (t / period).floor();
            if self.count.is_some_and(|n| round >= f64::from(n)) {
                return (1.0, true);
            }
            t -= round * period;
            if self.autoreverses && round % 2.0 == 1.0 {
                t = period - t;
            }
        }
        t -= self.pause;
        if t <= 0.0 {
            return (0.0, false);
        }
        if t >= self.duration {
            return (1.0, self.count == Some(1));
        }
        let value = match self.curve {
            Curve::Linear => t / self.duration,
            Curve::Bezier(x1, y1, x2, y2) => cubic_bezier(x1, y1, x2, y2, t / self.duration),
            Curve::Spring { response, damping } => spring(response, damping, t),
        };
        (value, false)
    }
    /// How far something is off course after `elapsed` because it moved at one
    /// unit per second when the animation began.
    fn momentum(&self, elapsed: f64) -> f64 {
        let Curve::Spring { response, damping } = self.curve else { return 0.0 };
        let t = elapsed.max(0.0);
        let omega = std::f64::consts::TAU / response;
        if damping < 1.0 {
            let damped = omega * (1.0 - damping * damping).sqrt();
            (-damping * omega * t).exp() * (damped * t).sin() / damped
        } else {
            t * (-omega * t).exp()
        }
    }
}
impl Default for Animation {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Numbers on their way to where they belong. As in SwiftUI, a spring takes
/// over from what it interrupts, with its speed, while other animations start
/// from something that is still moving.
#[derive(Default)]
pub(crate) struct Motion {
    from: Vec<f64>,
    parts: Vec<Part>,
}
struct Part {
    to: Vec<f64>,
    speed: Vec<f64>,
    start: f64,
    animation: Animation,
}
impl Motion {
    pub fn new(from: &[f64]) -> Self {
        Motion { from: from.to_vec(), parts: Vec::new() }
    }
    pub fn len(&self) -> usize {
        self.from.len()
    }
    pub fn retarget(&mut self, to: &[f64], now: f64, animation: Animation) {
        let mut speed = vec![0.0; to.len()];
        let endless = self.is_endless();
        if animation.is_spring() || endless {
            let here = self.value(now).0;
            if !endless {
                let before = self.value(now - 1e-3).0;
                speed.iter_mut().zip(here.iter().zip(before)).for_each(|(s, (a, b))| *s = (a - b) * 1e3);
            }
            (self.from, self.parts) = (here, Vec::new());
        }
        self.parts.push(Part { to: to.to_vec(), speed, start: now, animation });
    }
    /// Puts the numbers that differ from their target at `to` at once.
    pub fn snap(&mut self, to: &[f64]) {
        let Some(last) = self.parts.last() else { return };
        let changed: Vec<usize> = (0..to.len()).filter(|i| last.to[*i] != to[*i]).collect();
        for i in changed {
            self.from[i] = to[i];
            self.parts.iter_mut().for_each(|p| (p.to[i], p.speed[i]) = (to[i], 0.0));
        }
    }
    /// The numbers at a time, and whether that is where they stay.
    pub fn value(&self, now: f64) -> (Vec<f64>, bool) {
        let mut all = self.from.clone();
        let mut done = true;
        for p in &self.parts {
            let elapsed = now - p.start;
            let (progress, ended) = p.animation.at(elapsed);
            let momentum = p.animation.momentum(elapsed);
            for (v, (to, speed)) in all.iter_mut().zip(p.to.iter().zip(&p.speed)) {
                *v = if ended { *to } else { to + (*v - to) * (1.0 - progress) + speed * momentum };
            }
            done = ended;
        }
        (all, done)
    }
    /// Whether it goes on for ever.
    pub fn is_endless(&self) -> bool {
        self.parts.last().is_some_and(|p| p.animation.is_endless())
    }
}

/// A scalar that moves to its target over time.
#[derive(Clone, Copy, Default)]
pub(crate) struct Tween {
    from: f64,
    pub to: f64,
    speed: f64,
    start: f64,
    animation: Option<Animation>,
}
impl Tween {
    pub fn at(value: f64) -> Self {
        Tween { from: value, to: value, ..Tween::default() }
    }
    pub fn retarget(&mut self, to: f64, animation: Animation) {
        let now = crate::element::now();
        let (from, before) = (self.value_at(now).0, self.value_at(now - 1e-3).0);
        let speed = if self.animation.is_some() { (from - before) * 1e3 } else { 0.0 };
        *self = Tween { from, to, speed, start: now, animation: Some(animation) };
    }
    /// The same, starting at this many units per second.
    pub fn throw(&mut self, to: f64, speed: f64, animation: Animation) {
        *self = Tween { from: self.value().0, to, speed, start: crate::element::now(), animation: Some(animation) };
    }
    fn value_at(&self, now: f64) -> (f64, bool) {
        let Some(a) = self.animation else { return (self.to, false) };
        let (p, done) = a.at((now - self.start).max(0.0));
        if done { (self.to, false) } else { (self.from + (self.to - self.from) * p + self.speed * a.momentum(now - self.start), true) }
    }
    /// The current value and whether it is still moving.
    pub fn value(&self) -> (f64, bool) {
        self.value_at(crate::element::now())
    }
}

fn spring(response: f64, damping: f64, t: f64) -> f64 {
    let omega = std::f64::consts::TAU / response;
    if damping < 1.0 {
        let damped = omega * (1.0 - damping * damping).sqrt();
        let envelope = (-damping * omega * t).exp();
        1.0 - envelope * ((damped * t).cos() + damping * omega / damped * (damped * t).sin())
    } else {
        1.0 - (-omega * t).exp() * (1.0 + omega * t)
    }
}

pub(crate) fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    let at = |a: f64, b: f64, t: f64| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if at(x1, x2, mid) < x { lo = mid } else { hi = mid }
    }
    at(y1, y2, (lo + hi) / 2.0)
}

/// How a view appears and disappears when a state change is animated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub(crate) insertion: Hidden,
    pub(crate) removal: Hidden,
    pub(crate) animation: Option<Animation>,
}
/// What a view looks like at the hidden end of a transition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hidden {
    pub opacity: f64,
    pub scale: f64,
    pub anchor: UnitPoint,
    /// Offset as a fraction of the view's own size, and in points.
    pub shift: (f64, f64),
    pub offset: (f64, f64),
    pub blur: f64,
}
impl Hidden {
    const NOT: Hidden = Hidden { opacity: 1.0, scale: 1.0, anchor: UnitPoint::CENTER, shift: (0.0, 0.0), offset: (0.0, 0.0), blur: 0.0 };
    /// Horizontal movement the other way, where the leading edge is on the right.
    pub fn on_screen(mut self, rtl: bool) -> Self {
        if rtl {
            (self.shift.0, self.offset.0, self.anchor.0) = (-self.shift.0, -self.offset.0, 1.0 - self.anchor.0);
        }
        self
    }
    const fn beyond(x: f64, y: f64) -> Self {
        Hidden { shift: (x, y), ..Hidden::NOT }
    }
    fn and(self, other: Hidden) -> Hidden {
        Hidden {
            opacity: self.opacity.min(other.opacity),
            scale: self.scale * other.scale,
            anchor: if self.scale == 1.0 { other.anchor } else { self.anchor },
            shift: (self.shift.0 + other.shift.0, self.shift.1 + other.shift.1),
            offset: (self.offset.0 + other.offset.0, self.offset.1 + other.offset.1),
            blur: self.blur.max(other.blur),
        }
    }
}
impl Transition {
    pub const OPACITY: Transition = Self::both(Hidden { opacity: 0.0, ..Hidden::NOT });
    pub const IDENTITY: Transition = Self::both(Hidden::NOT);
    /// Grows out of its middle, without fading.
    pub const SCALE: Transition = Self::both(Hidden { scale: 0.0, ..Hidden::NOT });
    /// Comes in from the leading edge and leaves by the trailing one.
    pub const SLIDE: Transition = Transition { insertion: Hidden::beyond(-1.0, 0.0), removal: Hidden::beyond(1.0, 0.0), animation: None };
    /// Fades in and out of a blur.
    pub const BLUR_REPLACE: Transition = Self::both(Hidden { opacity: 0.0, scale: 0.9, blur: 8.0, ..Hidden::NOT });

    const fn both(hidden: Hidden) -> Self {
        Transition { insertion: hidden, removal: hidden, animation: None }
    }
    /// Comes in from an edge and leaves the same way.
    pub fn move_edge(edge: Edge) -> Self {
        let (x, y) = Self::towards(edge);
        Self::both(Hidden::beyond(x, y))
    }
    /// Comes in from an edge and leaves by the opposite one, while fading.
    pub fn push(from: Edge) -> Self {
        let (x, y) = Self::towards(from);
        Self::asymmetric(Self::both(Hidden::beyond(x, y)), Self::both(Hidden::beyond(-x, -y))).combined(Self::OPACITY)
    }
    fn towards(edge: Edge) -> (f64, f64) {
        let on = |e: Edge| f64::from(u8::from(edge.contains(e)));
        (on(Edge::TRAILING) - on(Edge::LEADING), on(Edge::BOTTOM) - on(Edge::TOP))
    }
    /// Grows from this size, 0 for nothing, around a point: `.scale(scale: 0.5, anchor:
    /// .top)`.
    pub fn scale(scale: impl Into<f64>, anchor: UnitPoint) -> Self {
        Self::both(Hidden { scale: scale.into(), anchor, ..Hidden::NOT })
    }
    /// Comes from this far away: `.offset(x: 0, y: 40)`.
    pub fn offset(x: impl Into<f64>, y: impl Into<f64>) -> Self {
        Self::both(Hidden { offset: (x.into(), y.into()), ..Hidden::NOT })
    }
    /// Appears one way and disappears another.
    pub fn asymmetric(insertion: Transition, removal: Transition) -> Self {
        Transition { insertion: insertion.insertion, removal: removal.removal, animation: insertion.animation.or(removal.animation) }
    }
    /// Applies both transitions at once.
    pub fn combined(self, other: Transition) -> Transition {
        Transition { insertion: self.insertion.and(other.insertion), removal: self.removal.and(other.removal), animation: self.animation.or(other.animation) }
    }
    /// Uses this animation, whatever that of the change is.
    pub fn animation(mut self, animation: Animation) -> Self {
        self.animation = Some(animation);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_start_at_zero_and_end_at_one() {
        for a in [Animation::DEFAULT, Animation::LINEAR, Animation::EASE_IN_OUT, Animation::BOUNCY] {
            assert_eq!(a.progress(Duration::ZERO).0, 0.0);
            let near_end = Duration::from_secs_f64(a.duration * 0.999);
            assert!((a.progress(near_end).0 - 1.0).abs() < 0.01, "{a:?} must not jump at the end");
            assert_eq!(a.progress(Duration::from_secs(9)), (1.0, true));
        }
    }

    #[test]
    fn only_underdamped_springs_overshoot() {
        let peak = |a: Animation| (0..100).map(|i| a.progress(Duration::from_millis(i * 10)).0).fold(0.0, f64::max);
        assert!(peak(Animation::BOUNCY) > 1.01);
        assert!(peak(Animation::SMOOTH) <= 1.0);
    }

    /// The values that SwiftUI gave an `Animatable` view on iOS 27.3.
    #[test]
    fn springs_and_curves_match_swiftui() {
        let default = [(0.1, 35.58), (0.168, 62.76), (0.233, 79.38), (0.3, 88.65), (0.5, 98.45)];
        for (t, value) in default {
            assert!((Animation::DEFAULT.at(t).0 * 100.0 - value).abs() < 0.9, "at {t}");
        }
        let smooth = Animation::smooth(0.8);
        let twice = |a: Animation, turn: f64| {
            let mut m = Motion::new(&[0.0]);
            m.retarget(&[100.0], 0.0, a);
            m.retarget(&[0.0], turn, a);
            m
        };
        // It goes on for a moment before it turns.
        let m = twice(smooth, 0.193);
        for (t, value) in [(0.076, 49.49), (0.142, 43.38), (0.276, 25.04), (0.476, 8.2)] {
            assert!((m.value(0.193 + t).0[0] - value).abs() < 1.5, "at {t}: {:?}", m.value(0.193 + t));
        }
        let m = twice(Animation::linear(0.8), 0.4);
        for (t, value) in [(0.6, 56.25), (0.8, 50.0), (1.0, 25.0)] {
            assert!((m.value(t).0[0] - value).abs() < 1e-6, "at {t}: {:?}", m.value(t));
        }
    }

    #[test]
    fn repeating_goes_there_and_back() {
        let a = Animation::linear(0.4).repeat_count(2, true).delay(0.2);
        for (t, value) in [(0.1, 0.0), (0.3, 0.25), (0.6, 1.0), (0.7, 0.75), (0.95, 0.125)] {
            assert!((a.at(t).0 - value).abs() < 1e-9, "at {t}: {}", a.at(t).0);
        }
        assert_eq!(a.at(1.01), (1.0, true));
        assert_eq!(a.seeming_duration(), 1.0);
        let paused = Animation::linear(1.0).delay(1.0).repeat_forever(false);
        assert_eq!((paused.at(1000.5).0, paused.at(1001.5).0), (0.0, 0.5));
    }
}
