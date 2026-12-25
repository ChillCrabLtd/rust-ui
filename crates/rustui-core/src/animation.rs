//! Timing curves and transitions.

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
}

impl Animation {
    /// SwiftUI's default: a smooth spring without overshoot.
    pub const DEFAULT: Animation = Animation::spring_with(0.55, 1.0);
    pub const LINEAR: Animation = Animation::linear(0.35);
    pub const EASE_IN: Animation = Animation::ease_in(0.35);
    pub const EASE_OUT: Animation = Animation::ease_out(0.35);
    pub const EASE_IN_OUT: Animation = Animation::ease_in_out(0.35);
    pub const SPRING: Animation = Animation::spring_with(0.5, 0.825);
    pub const BOUNCY: Animation = Animation::spring_with(0.5, 0.7);
    pub const SNAPPY: Animation = Animation::spring_with(0.35, 0.85);
    pub const SMOOTH: Animation = Animation::spring_with(0.5, 1.0);

    const fn bezier(a: f64, b: f64, c: f64, d: f64, duration: f64) -> Self {
        Animation { curve: Curve::Bezier(a, b, c, d), duration, delay: 0.0 }
    }
    pub const fn linear(duration: f64) -> Self {
        Animation { curve: Curve::Linear, duration, delay: 0.0 }
    }
    pub const fn ease_in(duration: f64) -> Self {
        Self::bezier(0.42, 0.0, 1.0, 1.0, duration)
    }
    pub const fn ease_out(duration: f64) -> Self {
        Self::bezier(0.0, 0.0, 0.58, 1.0, duration)
    }
    pub const fn ease_in_out(duration: f64) -> Self {
        Self::bezier(0.42, 0.0, 0.58, 1.0, duration)
    }
    pub const fn timing_curve(x1: f64, y1: f64, x2: f64, y2: f64, duration: f64) -> Self {
        Self::bezier(x1, y1, x2, y2, duration)
    }
    const fn spring_with(response: f64, damping: f64) -> Self {
        // Long enough for the envelope exp(-damping * omega * t) to fall under 0.1%.
        let floor = if damping < 0.2 { 0.2 } else { damping };
        let settle = 9.2 * response / (std::f64::consts::TAU * floor);
        Animation { curve: Curve::Spring { response, damping }, duration: settle, delay: 0.0 }
    }
    /// A spring given its period in seconds and damping fraction, where 1 does
    /// not overshoot.
    pub const fn spring(response: f64, damping_fraction: f64) -> Self {
        Self::spring_with(response, damping_fraction)
    }
    pub const fn delay(mut self, seconds: f64) -> Self {
        self.delay = seconds;
        self
    }
    pub const fn speed(mut self, factor: f64) -> Self {
        self.duration /= factor;
        if let Curve::Spring { response, damping } = self.curve {
            self.curve = Curve::Spring { response: response / factor, damping };
        }
        self
    }

    /// Progress after `elapsed`, and whether the animation has finished.
    /// Springs may pass 1 on the way.
    pub fn progress(&self, elapsed: Duration) -> (f64, bool) {
        let t = elapsed.as_secs_f64() - self.delay;
        if t <= 0.0 {
            return (0.0, false);
        }
        if t >= self.duration {
            return (1.0, true);
        }
        let value = match self.curve {
            Curve::Linear => t / self.duration,
            Curve::Bezier(x1, y1, x2, y2) => cubic_bezier(x1, y1, x2, y2, t / self.duration),
            Curve::Spring { response, damping } => spring(response, damping, t),
        };
        (value, false)
    }
}
impl Default for Animation {
    fn default() -> Self {
        Self::DEFAULT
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

fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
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
    pub(crate) opacity: f64,
    pub(crate) scale: f64,
    /// Offset at the hidden end, as a fraction of the view's own size.
    pub(crate) shift: (f64, f64),
}
impl Transition {
    /// Horizontal movement the other way, where the leading edge is on the right.
    pub(crate) fn on_screen(mut self, rtl: bool) -> Self {
        self.shift.0 *= if rtl { -1.0 } else { 1.0 };
        self
    }
    pub const OPACITY: Transition = Transition { opacity: 0.0, scale: 1.0, shift: (0.0, 0.0) };
    pub const IDENTITY: Transition = Transition { opacity: 1.0, scale: 1.0, shift: (0.0, 0.0) };
    pub const SCALE: Transition = Transition { opacity: 0.0, scale: 0.01, shift: (0.0, 0.0) };
    /// Moves in from the leading edge.
    pub const SLIDE: Transition = Self::from_edge(-1.0, 0.0);
    pub const MOVE_LEADING: Transition = Self::from_edge(-1.0, 0.0);
    pub const MOVE_TRAILING: Transition = Self::from_edge(1.0, 0.0);
    pub const MOVE_TOP: Transition = Self::from_edge(0.0, -1.0);
    pub const MOVE_BOTTOM: Transition = Self::from_edge(0.0, 1.0);
    const fn from_edge(x: f64, y: f64) -> Self {
        Transition { opacity: 1.0, scale: 1.0, shift: (x, y) }
    }
    /// Applies both transitions at once.
    pub fn combined(self, other: Transition) -> Transition {
        Transition {
            opacity: self.opacity.min(other.opacity),
            scale: self.scale * other.scale,
            shift: (self.shift.0 + other.shift.0, self.shift.1 + other.shift.1),
        }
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
}
