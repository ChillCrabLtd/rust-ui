//! Fingers on the screen, and which of the gestures under them gets its way.
//!
//! Built-in views react through the [`Gesture`]s of their nodes, one finger at a
//! time. Gestures of the app follow any number of fingers with a recognizer.
//! Both compete: the innermost one that recognizes something wins.

use crate::element::*;
use crate::geometry::*;
use crate::gesture::{Attached, Call, Event, Machine, Phase, Priority, TAP_SLOP, Touch};
use crate::platform::{SensoryFeedback, feedback};
use crate::style::Axis;
use std::collections::VecDeque;

/// A finger, and the built-in gestures below it.
struct Pointer {
    finger: u64,
    start: Point,
    last: Point,
    down_at: f64,
    samples: VecDeque<(f64, Point)>,
    /// Innermost first.
    hits: Vec<Hit>,
    /// Index into `hits` of the drag that won.
    drag: Option<usize>,
    /// Index into `hits` of the view shown as pressed.
    pressed: Option<usize>,
    /// The finger moved or a long press fired, so this is no longer a tap.
    tap_cancelled: bool,
    /// A gesture of the app has it.
    taken: bool,
}

/// A gesture of the app that may happen or is happening.
struct Contender {
    node: Id,
    /// Which one of the node's gestures it is.
    slot: usize,
    /// The number of views with gestures around it and itself.
    depth: usize,
    priority: Priority,
    machine: Box<dyn Machine>,
    to_local: Affine,
    size: Size,
    fingers: Vec<u64>,
    /// The nodes with gestures that the first finger hit.
    chain: Vec<Id>,
    phase: Phase,
    won: bool,
    /// What it wants to do.
    calls: Vec<Call>,
}
impl Contender {
    /// Whether it leaves room for another one.
    fn coexists(&self, other: &Contender) -> bool {
        let outer = if self.depth <= other.depth { self } else { other };
        outer.priority == Priority::Simultaneous
    }
    /// Whether it leaves room for a built-in gesture.
    fn coexists_at(&self, depth: usize) -> bool {
        self.priority == Priority::Simultaneous && self.depth < depth
    }
    fn shares_finger(&self, other: &Contender) -> bool {
        self.fingers.iter().any(|f| other.fingers.contains(f))
    }
    fn is_open(&self) -> bool {
        matches!(self.phase, Phase::Possible | Phase::Active)
    }
}

/// What has to run once the host is not borrowed any more.
#[derive(Default)]
pub(crate) struct Outcome {
    pub calls: Vec<Call>,
    /// A touch that nothing reacted to.
    pub unused_tap: bool,
}

#[derive(Default)]
pub(crate) struct Contest {
    pointers: Vec<Pointer>,
    contenders: Vec<Contender>,
    last_tap: Option<(f64, Id)>,
}

const DOUBLE_TAP: f64 = 0.3;

impl Contest {
    pub fn is_empty(&self) -> bool {
        self.pointers.is_empty() && self.contenders.is_empty()
    }
    pub fn is_dragging(&self, finger: u64) -> bool {
        self.pointers.iter().any(|p| p.finger == finger && (p.drag.is_some() || p.taken))
    }
    fn find(&mut self, finger: u64) -> Option<usize> {
        self.pointers.iter().position(|p| p.finger == finger)
    }

    pub fn down(&mut self, finger: u64, at: Point, time: f64, mut hits: Vec<Hit>, out: &mut Outcome) {
        for h in &hits {
            if let Some(f) = &h.gesture.touch_down {
                f();
            }
        }
        // What one finger drags already is not for another one.
        let dragged: Vec<Id> = self.pointers.iter().filter_map(|p| Some(p.hits[p.drag?].id)).collect();
        let taken = self.contenders.iter().any(|c| c.won && c.is_open() && hits.iter().any(|h| h.id == c.node));
        for h in &mut hits {
            if taken || dragged.contains(&h.id) {
                h.gesture = Gesture { attached: std::mem::take(&mut h.gesture.attached), ..Gesture::default() };
            }
            h.track(Some(at));
        }
        let pressed = hits.iter().position(|h| h.gesture.press.is_some());
        let samples = VecDeque::from([(time, at)]);
        let mut p = Pointer { finger, start: at, last: at, down_at: time, samples, hits, drag: None, pressed, tap_cancelled: taken, taken };
        p.set_pressed(true);
        self.pointers.push(p);
        self.join(finger);
        self.step(time, None, Some(finger), None, out);
    }

    /// Enters the gestures below a new finger.
    fn join(&mut self, finger: u64) {
        let Some(p) = self.pointers.iter().find(|p| p.finger == finger) else { return };
        let chain: Vec<Id> = p.hits.iter().map(|h| h.id).collect();
        for (i, h) in p.hits.iter().enumerate() {
            for (slot, Attached { priority, make }) in h.gesture.attached.iter().enumerate() {
                if let Some(c) = self.contenders.iter_mut().find(|c| (c.node, c.slot) == (h.id, slot)) {
                    if c.is_open() {
                        c.fingers.push(finger);
                    }
                    continue;
                }
                let others = || self.pointers.iter().filter(|p| p.hits.iter().any(|o| o.id == h.id));
                // It is too late when something else has one of its fingers.
                if others().any(|p| p.taken || p.drag.is_some()) {
                    continue;
                }
                self.contenders.push(Contender {
                    node: h.id,
                    slot,
                    depth: p.hits.len() - i,
                    priority: *priority,
                    machine: make(),
                    // From the leading edge, like the offsets that follow it.
                    to_local: if h.rtl { Affine::new([-1.0, 0.0, 0.0, 1.0, h.size.width, 0.0]) * h.to_local } else { h.to_local },
                    size: h.size,
                    fingers: others().map(|p| p.finger).collect(),
                    chain: chain.clone(),
                    phase: Phase::Possible,
                    won: false,
                    calls: Vec::new(),
                });
            }
        }
    }

    pub fn moved(&mut self, finger: u64, at: Point, time: f64, out: &mut Outcome) {
        let Some(i) = self.find(finger) else { return };
        let p = &mut self.pointers[i];
        p.last = at;
        p.samples.push_back((time, at));
        while p.samples.len() > 2 && time - p.samples[0].0 > 0.1 {
            p.samples.pop_front();
        }
        p.hits.iter().for_each(|h| h.track(Some(at)));
        let moved = at - p.start;
        if moved.hypot() > TAP_SLOP && !p.tap_cancelled {
            p.tap_cancelled = true;
            p.set_pressed(false);
        }
        let ready = if p.drag.is_none() && !p.taken { p.winning_drag(moved) } else { None };
        let rival = ready.map(|(i, edge)| if edge { usize::MAX } else { p.hits.len() - i });
        self.step(time, None, Some(finger), rival, out);
        let p = &mut self.pointers[i];
        if let Some((winner, _)) = ready.filter(|r| p.hits[r.0].gesture.drag.is_some()) {
            p.drag = Some(winner);
            p.tap_cancelled = true;
            p.set_pressed(false);
            // Scrolling takes the finger away from what is being scrolled.
            if p.hits[winner].gesture.wheel.is_some() {
                p.hits.iter_mut().for_each(|h| {
                    h.track(None);
                    h.gesture.track = None;
                });
            }
            let depth = p.hits.len() - winner;
            self.drop_rivals(finger, depth, out);
        }
        if let Some((drag, value)) = self.pointers[i].drag_value() {
            (drag.changed)(value);
        }
    }

    pub fn up(&mut self, finger: u64, at: Point, time: f64, out: &mut Outcome) {
        self.moved(finger, at, time, out);
        self.check_long_press(out);
        let Some(i) = self.find(finger) else { return };
        let p = &self.pointers[i];
        let tap = p.hits.iter().position(|h| h.gesture.tap.is_some()).filter(|_| p.drag.is_none() && !p.tap_cancelled);
        let rival = tap.map(|t| p.hits.len() - t);
        self.step(time, Some(finger), Some(finger), rival, out);
        let mut p = self.pointers.remove(i);
        for c in &mut self.contenders {
            c.fingers.retain(|f| *f != finger);
        }
        self.sweep(out);
        p.set_pressed(false);
        p.hits.iter().for_each(|h| h.track(None));
        if let Some((drag, value)) = p.drag_value() {
            (drag.ended)(value);
        } else if !p.tap_cancelled && !p.taken {
            self.tap(&p, time, out);
        }
    }

    /// Takes fingers away without triggering anything.
    pub fn cancel(&mut self, finger: Option<u64>, out: &mut Outcome) {
        let gone = |f: u64| finger.is_none_or(|g| g == f);
        for mut p in self.pointers.extract_if(.., |p| gone(p.finger)).collect::<Vec<_>>() {
            p.let_go(|_| true);
        }
        for mut c in self.contenders.extract_if(.., |c| finger.is_none() || c.fingers.iter().any(|f| gone(*f))).collect::<Vec<_>>() {
            c.machine.cancel(&mut out.calls);
        }
    }
    /// Takes fingers away that were never lifted, before a new touch.
    pub fn lift_all(&mut self, out: &mut Outcome) {
        while let Some(p) = self.pointers.first() {
            self.cancel(Some(p.finger), out);
        }
    }
    /// Lets go of views that are not on screen any more.
    pub fn forget(&mut self, shows: impl Fn(Id) -> bool, out: &mut Outcome) {
        for h in self.pointers.iter_mut().flat_map(|p| &mut p.hits).filter(|h| !shows(h.id)) {
            h.gesture = Gesture::default();
        }
        for mut c in self.contenders.extract_if(.., |c| !shows(c.node)).collect::<Vec<_>>() {
            c.machine.cancel(&mut out.calls);
        }
    }

    fn tap(&mut self, p: &Pointer, time: f64, out: &mut Outcome) {
        let previous = self.last_tap.take();
        if let Some(h) = p.hits.iter().find(|h| h.gesture.tap_count == 2) {
            if previous.is_some_and(|(t, id)| id == h.id && time - t < DOUBLE_TAP) {
                return h.run_tap(p.last);
            }
            self.last_tap = Some((time, h.id));
        }
        match p.hits.iter().find(|h| h.gesture.tap.is_some() && h.gesture.tap_count == 1) {
            Some(h) => h.run_tap(p.last),
            None => out.unused_tap = true,
        }
    }

    // Recognizers

    /// Tells the recognizers what happened, and lets those that recognize
    /// something win or lose. `rival` is how deep a built-in gesture is that
    /// happens now as well.
    fn step(&mut self, time: f64, lifted: Option<u64>, finger: Option<u64>, rival: Option<usize>, out: &mut Outcome) {
        let pointers = &self.pointers;
        for c in self.contenders.iter_mut().filter(|c| finger.is_none_or(|f| c.fingers.contains(&f))) {
            let touch = |f: &u64| {
                let p = pointers.iter().find(|p| p.finger == *f)?;
                let velocity = p.velocity(time);
                let local = c.to_local * velocity.to_point() - c.to_local * Point::ZERO;
                Some(Touch {
                    id: *f,
                    since: p.down_at,
                    start: c.to_local * p.start,
                    at: c.to_local * p.last,
                    global: (p.start, p.last),
                    velocity: (local, velocity),
                    down: lifted != Some(*f),
                })
            };
            let touches: Vec<Touch> = c.fingers.iter().filter_map(touch).collect();
            c.phase = c.machine.update(&mut Event { touches: &touches, time, size: c.size, calls: &mut c.calls });
        }
        self.settle(rival, out);
    }

    fn settle(&mut self, rival: Option<usize>, out: &mut Outcome) {
        // Those that go first: outermost of high priority, then innermost.
        let mut order: Vec<usize> = (0..self.contenders.len()).collect();
        order.sort_by_key(|i| {
            let c = &self.contenders[*i];
            if c.priority == Priority::High { (0, c.depth) } else { (1, usize::MAX - c.depth) }
        });
        for i in order {
            let c = &self.contenders[i];
            let claims = matches!(c.phase, Phase::Active | Phase::Ended) && !c.won;
            if claims {
                let beaten = self.contenders.iter().any(|w| w.won && w.shares_finger(c) && !w.coexists(c))
                    || rival.is_some_and(|d| d == usize::MAX || d > c.depth && c.priority == Priority::Normal)
                    || self.pointers.iter().any(|p| c.fingers.contains(&p.finger) && p.drag.is_some_and(|d| !c.coexists_at(p.hits.len() - d)));
                if beaten {
                    let c = &mut self.contenders[i];
                    c.phase = Phase::Failed;
                    c.calls.clear();
                    c.machine.cancel(&mut out.calls);
                    continue;
                }
                // A tap waits for the second one that a view inside may get.
                let waits =
                    |o: &Contender| o.phase == Phase::Possible && o.machine.pending() && o.depth > c.depth && o.chain.contains(&c.node) && !o.coexists(c);
                if c.phase == Phase::Ended && c.priority != Priority::High && self.contenders.iter().any(waits) {
                    continue;
                }
                self.win(i, out);
            }
            out.calls.append(&mut self.contenders[i].calls);
        }
        self.sweep(out);
    }

    fn win(&mut self, winner: usize, out: &mut Outcome) {
        self.contenders[winner].won = true;
        let mut c = self.contenders.swap_remove(winner);
        for o in &mut self.contenders {
            // Also one that waited for a finger that is gone.
            if o.phase != Phase::Failed && !o.won && (o.shares_finger(&c) || o.chain.contains(&c.node)) && !o.coexists(&c) {
                o.phase = Phase::Failed;
                o.calls.clear();
                o.machine.cancel(&mut out.calls);
            }
        }
        for p in self.pointers.iter_mut().filter(|p| c.fingers.contains(&p.finger)) {
            let count = p.hits.len();
            p.let_go(|i| !c.coexists_at(count - i));
            p.taken |= c.priority != Priority::Simultaneous;
        }
        out.calls.append(&mut c.calls);
        // Back where it was.
        self.contenders.push(c);
        let last = self.contenders.len() - 1;
        self.contenders.swap(winner, last);
    }

    /// Drops what cannot win any more after a built-in gesture did.
    fn drop_rivals(&mut self, finger: u64, depth: usize, out: &mut Outcome) {
        for c in self.contenders.iter_mut().filter(|c| c.fingers.contains(&finger) && !c.coexists_at(depth)) {
            c.phase = Phase::Failed;
            c.calls.clear();
            c.machine.cancel(&mut out.calls);
        }
        self.sweep(out);
    }

    /// Forgets the recognizers that are done. One that has won stays as long as
    /// its fingers, so that nothing else gets them.
    fn sweep(&mut self, out: &mut Outcome) {
        for mut c in std::mem::take(&mut self.contenders) {
            let waits = c.phase == Phase::Ended && !c.won;
            let keep = match c.phase {
                Phase::Failed => false,
                _ if !c.fingers.is_empty() => true,
                Phase::Ended => waits,
                Phase::Possible | Phase::Active => c.machine.wake().is_some(),
            };
            if keep {
                self.contenders.push(c);
            } else if c.is_open() {
                c.machine.cancel(&mut out.calls);
            }
        }
    }

    // Time

    /// When something happens although no finger moves.
    pub fn wake(&self) -> Option<f64> {
        let open = self.contenders.iter().filter(|c| c.is_open()).filter_map(|c| c.machine.wake());
        open.chain(self.pointers.iter().filter_map(Pointer::long_press_due)).reduce(f64::min)
    }
    pub fn check_time(&mut self, out: &mut Outcome) {
        if self.contenders.iter().any(|c| c.is_open() && c.machine.wake().is_some_and(|t| t <= now())) {
            self.step(now(), None, None, None, out);
        }
        self.check_long_press(out);
    }
    fn check_long_press(&mut self, out: &mut Outcome) {
        for i in 0..self.pointers.len() {
            let p = &mut self.pointers[i];
            if p.long_press_due().is_none_or(|t| now() < t) {
                continue;
            }
            p.tap_cancelled = true;
            p.set_pressed(false);
            let Some(at) = p.hits.iter().position(|h| h.long_press_delay().is_some()) else { continue };
            // Menus open and rows come loose with a bump.
            feedback(SensoryFeedback::IMPACT);
            let (finger, depth) = (p.finger, p.hits.len() - at);
            let gesture = &mut p.hits[at].gesture;
            if let Some((_, f)) = &gesture.long_press {
                f();
            } else if let Some((_, drag)) = gesture.hold.take() {
                gesture.drag = Some(drag);
                p.drag = Some(at);
                if let Some((drag, value)) = p.drag_value() {
                    (drag.changed)(value);
                }
            }
            self.drop_rivals(finger, depth, out);
        }
    }
}

impl Hit {
    fn long_press_delay(&self) -> Option<f64> {
        let g = &self.gesture;
        g.long_press.as_ref().map(|l| l.0).or(g.hold.as_ref().map(|h| h.0))
    }
    fn track(&self, at: Option<Point>) {
        if let Some(f) = &self.gesture.track {
            f(at.map(|p| self.to_local * p));
        }
    }
    fn run_tap(&self, at: Point) {
        if let Some(f) = &self.gesture.tap {
            f(self.to_local * at);
        }
    }
}

impl Pointer {
    fn set_pressed(&mut self, pressed: bool) {
        let target = if pressed { self.pressed } else { self.pressed.take() };
        if let Some(f) = target.and_then(|i| self.hits[i].gesture.press.as_ref()) {
            f(pressed);
        }
    }
    /// Takes the finger away from some of the built-in gestures.
    fn let_go(&mut self, from: impl Fn(usize) -> bool) {
        if self.pressed.is_some_and(&from) {
            self.set_pressed(false);
        }
        if self.drag.is_some_and(&from) {
            if let Some((drag, value)) = self.drag_value() {
                (drag.ended)(DragValue { velocity: Vec2::ZERO, ..value });
            }
            self.drag = None;
        }
        for (_, h) in self.hits.iter_mut().enumerate().filter(|(i, _)| from(*i)) {
            h.track(None);
            h.gesture = Gesture { attached: std::mem::take(&mut h.gesture.attached), ..Gesture::default() };
        }
    }
    fn long_press_due(&self) -> Option<f64> {
        let delay = self.hits.iter().find_map(|h| h.long_press_delay()).filter(|_| !self.tap_cancelled && !self.taken)?;
        Some(self.down_at + delay)
    }

    /// The innermost drag that accepts the movement so far. Drags from the
    /// screen's edge go first, as the system's own do.
    fn winning_drag(&self, moved: Vec2) -> Option<(usize, bool)> {
        let accepts = |h: &Hit, edge: bool| {
            let Some(d) = &h.gesture.drag else { return false };
            let x = (h.to_local * self.start).x;
            let at_edge = d.starts_at_edge(x).unwrap_or(false);
            if at_edge != edge || d.leading_edge.is_some_and(|w| moved.x * w <= 0.0) {
                return false;
            }
            let distance = match d.axis {
                None => moved.hypot(),
                Some(Axis::Horizontal) if moved.x.abs() >= moved.y.abs() => moved.x.abs(),
                Some(Axis::Vertical) if moved.y.abs() >= moved.x.abs() => moved.y.abs(),
                Some(_) => return false,
            };
            distance >= d.min_distance && d.accepts.as_ref().is_none_or(|f| f(moved))
        };
        let find = |edge: bool| self.hits.iter().position(|h| accepts(h, edge)).map(|i| (i, edge));
        find(true).or_else(|| find(false))
    }

    /// Points per second in the window.
    fn velocity(&self, time: f64) -> Vec2 {
        let (Some(first), Some(last)) = (self.samples.front(), self.samples.back()) else { return Vec2::ZERO };
        let dt = last.0 - first.0;
        // A finger that rested before lifting has no velocity.
        if dt > 0.001 && time - last.0 <= 0.05 { (last.1 - first.1) / dt } else { Vec2::ZERO }
    }
    fn drag_value(&self) -> Option<(Drag, DragValue)> {
        let h = &self.hits[self.drag?];
        let drag = h.gesture.drag.clone()?;
        let to = if drag.in_window { Affine::IDENTITY } else { h.to_local };
        let (start, at) = (to * self.start, to * self.last);
        let velocity = to * self.velocity(now()).to_point() - to * Point::ZERO;
        Some((drag, DragValue { start_location: start, location: at, translation: at - start, velocity }))
    }
}
