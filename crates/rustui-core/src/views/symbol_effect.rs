//! Icons that move for a moment, or as long as something goes on.

use super::motion::Trigger;
use crate::animation::cubic_bezier;
use crate::element::*;
use crate::geometry::*;
use crate::state::request_repaint;
use crate::view::{View, primitive};
use std::cell::Cell;
use std::rc::Rc;

/// What an icon does with [`ViewExt::symbol_effect`](super::ViewExt::symbol_effect).
/// All of the icon moves at once, also where iOS moves its layers one by one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SymbolEffect(Kind);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Bounce { down: bool },
    Pulse,
    Rotate { back: bool },
}
impl SymbolEffect {
    /// Grows for a moment. This needs a value: `.symbolEffect(.bounce, value: n)`.
    pub const BOUNCE: Self = SymbolEffect(Kind::Bounce { down: false });
    /// Fades and comes back.
    pub const PULSE: Self = SymbolEffect(Kind::Pulse);
    /// Turns around its middle, clockwise.
    pub const ROTATE: Self = SymbolEffect(Kind::Rotate { back: false });

    /// Bounces towards the user: `.bounce.up`, which is the same as `.bounce`.
    pub fn up(self) -> Self {
        if let Kind::Bounce { .. } = self.0 { Self::BOUNCE } else { self }
    }
    /// Bounces away from the user: `.bounce.down`.
    pub fn down(self) -> Self {
        if let Kind::Bounce { .. } = self.0 { SymbolEffect(Kind::Bounce { down: true }) } else { self }
    }
    /// `.rotate.clockwise`, which is the same as `.rotate`.
    pub fn clockwise(self) -> Self {
        if let Kind::Rotate { .. } = self.0 { Self::ROTATE } else { self }
    }
    /// Turns the other way: `.rotate.counterClockwise`.
    pub fn counter_clockwise(self) -> Self {
        if let Kind::Rotate { .. } = self.0 { SymbolEffect(Kind::Rotate { back: true }) } else { self }
    }

    /// How long it takes once.
    fn duration(self) -> f64 {
        if let Kind::Bounce { .. } = self.0 { BOUNCE.len() as f64 * BOUNCE_STEP } else { TURN }
    }
    /// How it looks this long after its start.
    fn once(self, t: f64) -> Shown {
        let part = (t / self.duration()).clamp(0.0, 1.0);
        match self.0 {
            Kind::Bounce { down } => {
                let e = bounce(t);
                // On the way back from below it goes a little further.
                let scale = if down { 1.0 - 0.25 * if e < 0.0 { 1.21 * e } else { e } } else { 1.0 + 0.25 * e };
                Shown { scale, ..Shown::REST }
            }
            Kind::Pulse => Shown { opacity: pulse(t), ..Shown::REST },
            Kind::Rotate { back } => Shown { turns: signed(cubic_bezier(0.25, 0.25, 0.25, 1.0, part), back), ..Shown::REST },
        }
    }
    /// The same when it goes on until `stop`, where a cycle ends. Nothing is
    /// left when it is over.
    fn on_and_on(self, t: f64, stop: Option<f64>) -> Option<Shown> {
        match self.0 {
            Kind::Bounce { .. } => None,
            Kind::Pulse => stop.is_none_or(|s| t < s).then(|| Shown { opacity: pulse(t), ..Shown::REST }),
            Kind::Rotate { back } => {
                // One turn to gain speed, and one to lose it.
                let gain = |t: f64| cubic_bezier(0.34, 0.01, 0.88, 0.83, (t / SLOW_TURN).clamp(0.0, 1.0));
                let turns = match stop {
                    Some(s) if t >= s + SLOW_TURN => return None,
                    Some(s) if t >= s => 1.0 - gain(s + SLOW_TURN - t),
                    _ if t < SLOW_TURN => gain(t),
                    _ => (t - SLOW_TURN) / TURN,
                };
                Some(Shown { turns: signed(turns, back), ..Shown::REST })
            }
        }
    }
    /// The end of the cycle that it is in.
    fn end_of_cycle(self, t: f64) -> f64 {
        let first = if let Kind::Rotate { .. } = self.0 { SLOW_TURN } else { TURN };
        first + ((t - first) / TURN).ceil().max(0.0) * TURN
    }
}
fn signed(turns: f64, back: bool) -> f64 {
    if back { -turns } else { turns }
}

/// A turn, and a pulse, in seconds. The first turn and the last of many are slower.
const TURN: f64 = 2.0;
const SLOW_TURN: f64 = 2.5;
/// How far a bounce is, of a quarter of the size, in steps of a 30th of a second.
const BOUNCE: [f64; 21] =
    [0.0, 0.102, 0.261, 0.508, 0.784, 0.963, 0.995, 0.903, 0.703, 0.378, 0.051, -0.226, -0.36, -0.345, -0.293, -0.223, -0.151, -0.092, -0.044, -0.013, 0.0];
const BOUNCE_STEP: f64 = 1.0 / 30.0;
fn bounce(t: f64) -> f64 {
    let at = (t / BOUNCE_STEP).max(0.0);
    let knot = |i: usize| BOUNCE.get(i).copied().unwrap_or(0.0);
    let (i, part) = (at as usize, at.fract());
    knot(i) + (knot(i + 1) - knot(i)) * part
}
fn pulse(t: f64) -> f64 {
    0.65 + 0.35 * (std::f64::consts::TAU * t / TURN).cos()
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    scale: f64,
    opacity: f64,
    turns: f64,
}
impl Shown {
    const REST: Self = Shown { scale: 1.0, opacity: 1.0, turns: 0.0 };
}

/// When it should move.
#[derive(Clone)]
pub(crate) enum When {
    Changes(Trigger),
    Is(bool),
}
/// A view whose icons move. They find that in the environment, as they can be
/// anywhere in it.
#[derive(Clone)]
pub(crate) struct Effected<V> {
    pub content: V,
    pub effect: SymbolEffect,
    pub when: When,
}
primitive!([V: View] Effected<V>, |this, cx| {
    let state = (*cx.scope("symbol effect", |cx| cx.local(|| Rc::new(EffectState::default())))).clone();
    match this.when {
        When::Changes(trigger) => state.ask((trigger.0)(cx)),
        When::Is(on) => state.go_on(on, this.effect),
    }
    let moves = Moves { effect: this.effect, state };
    cx.with_env(|e| e.symbol_effects.push(moves), |cx| this.content.build(cx));
});

/// What an icon does, and how far it is with it.
#[derive(Clone)]
pub(crate) struct Moves {
    effect: SymbolEffect,
    state: Rc<EffectState>,
}
impl PartialEq for Moves {
    fn eq(&self, other: &Self) -> bool {
        self.effect == other.effect && Rc::ptr_eq(&self.state, &other.state)
    }
}
/// Lets an icon do all that the views around it say.
pub(crate) fn moving(icon: Node, cx: &BuildCx) -> Node {
    let still = cx.env.look().reduce_motion;
    let all = cx.env.symbol_effects.iter().rev().enumerate();
    all.fold(icon, |icon, (i, m)| {
        let id = icon.id.child(("symbol effect", i));
        Node::new(id, EffectEl { effect: m.effect, state: m.state.clone(), still }, vec![icon])
    })
}

#[derive(Default)]
pub(crate) struct EffectState {
    /// How often the value has changed, and how often it has moved for that.
    asked: Cell<u64>,
    done: Cell<u64>,
    /// When this movement began.
    start: Cell<Option<f64>>,
    goes_on: Cell<bool>,
    /// How long after its start it is to end, once it no longer goes on.
    stop: Cell<Option<f64>>,
}
impl EffectState {
    fn ask(&self, count: u64) {
        if self.asked.replace(count) != count {
            request_repaint();
        }
    }
    fn go_on(&self, on: bool, effect: SymbolEffect) {
        if self.goes_on.replace(on) == on {
            return;
        }
        if let Some(start) = self.start.get().filter(|_| !on) {
            self.stop.set(Some(effect.end_of_cycle(now() - start)));
        }
        request_repaint();
    }
    /// How it looks now, if it is moving.
    fn shown(&self, effect: SymbolEffect) -> Option<Shown> {
        let now = now();
        let continues = self.goes_on.get() || self.stop.get().is_some();
        if continues {
            let start = self.start.get().unwrap_or(now);
            self.start.set(Some(start));
            let shown = effect.on_and_on(now - start, self.stop.get());
            if shown.is_none() {
                self.start.set(None);
                self.stop.set(None);
            }
            return shown;
        }
        // Each change waits until the movement for the one before is over.
        while self.done.get() < self.asked.get() {
            let start = self.start.get().unwrap_or(now);
            if now - start < effect.duration() {
                self.start.set(Some(start));
                return Some(effect.once(now - start));
            }
            self.done.set(self.done.get() + 1);
            self.start.set((self.done.get() < self.asked.get()).then_some(start + effect.duration()));
        }
        None
    }
}

struct EffectEl {
    effect: SymbolEffect,
    state: Rc<EffectState>,
    still: bool,
}
impl Element for EffectEl {
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let Some(shown) = self.state.shown(self.effect) else { return n.paint_children(cx) };
        cx.animating = true;
        // Without motion there is still the pulse.
        let shown = if self.still { Shown { opacity: shown.opacity, ..Shown::REST } } else { shown };
        let middle = cx.bounds().center().to_vec2();
        let place = Affine::translate(middle) * Affine::rotate(shown.turns * std::f64::consts::TAU) * Affine::scale(shown.scale) * Affine::translate(-middle);
        if shown.opacity < 1.0 {
            cx.push_opacity(shown.opacity);
        }
        cx.with_transform(place, |cx| n.paint_children(cx));
        if shown.opacity < 1.0 {
            cx.pop();
        }
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read from recordings of iOS 27.3, one every 60th of a second.
    #[test]
    fn effects_move_as_on_ios() {
        let near = |found: f64, expected: f64, by: f64| assert!((found - expected).abs() < by, "found {found}, expected {expected}");
        for (t, scale) in [(0.083, 1.094), (0.19, 1.25), (0.298, 1.099), (0.417, 0.91), (0.55, 0.97), (0.7, 1.0)] {
            near(SymbolEffect::BOUNCE.once(t).scale, scale, 0.012);
        }
        for (t, scale) in [(0.2, 0.75), (0.415, 1.109), (0.7, 1.0)] {
            near(SymbolEffect::BOUNCE.down().once(t).scale, scale, 0.012);
        }
        for (t, opacity) in [(0.257, 0.882), (0.523, 0.62), (0.99, 0.302), (1.525, 0.678), (1.99, 1.0)] {
            near(SymbolEffect::PULSE.once(t).opacity, opacity, 0.015);
        }
        for (t, degrees) in [(0.205, 56.0), (0.505, 174.8), (1.007, 300.9), (1.509, 348.7), (2.0, 360.0)] {
            near(SymbolEffect::ROTATE.once(t).turns * 360.0, degrees, 4.0);
        }
        let turning = |t, stop| SymbolEffect::ROTATE.on_and_on(t, stop).map(|s| s.turns * 360.0);
        for (t, degrees) in [(0.509, 28.1), (1.01, 88.7), (1.51, 168.3), (2.01, 260.9), (2.4, 339.0)] {
            near(turning(t, None).unwrap(), degrees, 2.0);
        }
        near(turning(3.5, None).unwrap(), 180.0, 0.1);
        // It was told to stop in its second turn, and took one more.
        assert_eq!(SymbolEffect::ROTATE.end_of_cycle(3.53), 4.5);
        near(turning(4.5 + 2.5 - 1.01, Some(4.5)).unwrap(), 360.0 - 88.7, 2.0);
        assert_eq!(turning(7.0, Some(4.5)), None);
        assert_eq!(SymbolEffect::PULSE.end_of_cycle(2.3), 4.0);
    }
}
