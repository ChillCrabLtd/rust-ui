//! Looking at something up close.

use super::modifiers::ElementExt;
use super::scroll::rubber_band;
use crate::animation::Animation;
use crate::element::*;
use crate::geometry::*;
use crate::gesture::{Event, Gesture as AppGesture, Pair, Phase, Recognizer, SpatialTapGesture};
use crate::state::request_repaint;
use crate::view::{View, primitive};
use std::cell::Cell;
use std::ops::RangeInclusive;
use std::rc::Rc;

/// Coming to rest after a finger let go.
const SETTLE: Animation = Animation::spring(0.5, 1.0);
/// Seconds that a thrown picture goes on for.
const GLIDE: f64 = 0.25;

/// Shows its content as large as it fits, and lets it be zoomed with two
/// fingers or two taps, and moved around while it is larger than the view. A
/// drag that cannot move it any further is left to the views around it, such as
/// the pages of a `TabView`.
///
/// ```ignore
/// ZoomView(in: 1.0..=5.0) { Image(.photo).resizable().scaledToFit() }
/// ```
#[derive(Clone)]
pub struct ZoomView<C> {
    range: (f64, f64),
    content: C,
}
/// In `ui!`: `ZoomView(in: 1.0..=5.0) { Image(.photo).resizable().scaledToFit() }`.
#[allow(non_snake_case)]
pub fn ZoomView<C: View>(scales: RangeInclusive<f64>, content: C) -> ZoomView<C> {
    ZoomView { range: (*scales.start(), *scales.end()), content }
}
primitive!([C: View] ZoomView<C>, |this, cx| {
    let state = (*cx.local(|| Rc::new(Zoom::new(this.range)))).clone();
    state.range.set(this.range);
    let twice = SpatialTapGesture().count(2).on_ended({
        let state = state.clone();
        move |v| state.toggle(v.location)
    });
    let view = super::VStack(this.content).element(ZoomEl(state.clone()));
    view.gesture_of(ZoomGesture(state)).gesture_of(twice).build(cx);
});

/// Where the content is: how large, and how far its middle is from that of the
/// view.
struct Zoom {
    range: Cell<(f64, f64)>,
    scale: Cell<Tween>,
    x: Cell<Tween>,
    y: Cell<Tween>,
    view: Cell<Size>,
    /// Of the content at its natural scale.
    size: Cell<Size>,
}
impl Zoom {
    fn new(range: (f64, f64)) -> Self {
        Zoom {
            range: Cell::new(range),
            scale: Cell::new(Tween::at(range.0.max(1.0).min(range.1))),
            x: Cell::default(),
            y: Cell::default(),
            view: Cell::default(),
            size: Cell::default(),
        }
    }
    fn now(&self) -> (f64, Vec2) {
        (self.scale.get().value().0, Vec2::new(self.x.get().value().0, self.y.get().value().0))
    }
    /// How far the content may move either way at a scale.
    fn room(&self, scale: f64) -> Vec2 {
        let (view, size) = (self.view.get(), self.size.get());
        Vec2::new(((size.width * scale - view.width) / 2.0).max(0.0), ((size.height * scale - view.height) / 2.0).max(0.0))
    }
    fn put(&self, scale: f64, at: Vec2) {
        self.scale.set(Tween::at(scale));
        self.x.set(Tween::at(at.x));
        self.y.set(Tween::at(at.y));
        request_repaint();
    }
    /// Moves on to a scale and a place it is allowed to have.
    fn head_for(&self, scale: f64, at: Vec2, velocity: Vec2) {
        let room = self.room(scale);
        let mut s = self.scale.get();
        if s.value().0 != scale {
            s.retarget(scale, SETTLE);
            self.scale.set(s);
        }
        for (cell, to, limit, speed) in [(&self.x, at.x, room.x, velocity.x), (&self.y, at.y, room.y, velocity.y)] {
            let mut t = cell.get();
            t.throw(to.clamp(-limit, limit), if limit > 0.0 { speed } else { 0.0 }, SETTLE);
            cell.set(t);
        }
        request_repaint();
    }
    fn off_middle(&self, p: Point) -> Vec2 {
        p.to_vec2() - self.view.get().to_vec2() / 2.0
    }
    /// Two taps show the point they are on up close, or everything again.
    fn toggle(&self, at: Point) {
        let ((low, high), (scale, place)) = (self.range.get(), self.now());
        if scale > low * 1.01 {
            return self.head_for(low, Vec2::ZERO, Vec2::ZERO);
        }
        let to = (low * 2.5).min(high);
        let p = self.off_middle(at);
        self.head_for(to, p - (p - place) * (to / scale), Vec2::ZERO);
    }
}

struct ZoomEl(Rc<Zoom>);
impl Element for ZoomEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let own = n.children[0].measure(p, cx);
        Size::new(p.width.unwrap_or(own.width), p.height.unwrap_or(own.height))
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let q = Proposal::exact(size);
        let s = n.children[0].measure(q, cx);
        n.children[0].place(Alignment::CENTER.offset(size, s), q, cx);
        let before = (self.0.view.replace(size), self.0.size.replace(s));
        if before != (size, s) {
            let (scale, at) = self.0.now();
            let room = self.0.room(scale);
            self.0.put(scale, Vec2::new(at.x.clamp(-room.x, room.x), at.y.clamp(-room.y, room.y)));
        }
    }
    fn child_transform(&self, _: &Node, size: Size, _: &[f64]) -> Affine {
        let ((scale, at), c) = (self.0.now(), size.to_vec2() / 2.0);
        Affine::translate(c + at) * Affine::scale(scale.max(0.01)) * Affine::translate(-c)
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        cx.animating |= [&self.0.scale, &self.0.x, &self.0.y].iter().any(|t| t.get().value().1);
        cx.push_clip(cx.bounds().to_path(0.1));
        cx.with_transform(self.child_transform(n, cx.size, &[]), |cx| n.paint_children(cx));
        cx.pop();
    }
    fn clips_hits(&self) -> bool {
        true
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn mirrors(&self) -> bool {
        false
    }
}

/// Moves with one finger, zooms with two.
#[derive(Clone)]
struct ZoomGesture(Rc<Zoom>);
impl AppGesture for ZoomGesture {
    type Value = ();
    fn recognizer(&self) -> Box<dyn Recognizer<()>> {
        Box::new(Zooming { zoom: self.0.clone(), pair: None, start: (1.0, Vec2::ZERO), finger: None, active: false, velocity: Vec2::ZERO })
    }
}
struct Zooming {
    zoom: Rc<Zoom>,
    pair: Option<Pair>,
    /// Scale and place when the fingers last changed.
    start: (f64, Vec2),
    /// The one that moves it, and where it was then.
    finger: Option<(u64, Point)>,
    active: bool,
    velocity: Vec2,
}
impl Zooming {
    fn let_go(&mut self) {
        if std::mem::take(&mut self.active) {
            let ((scale, at), (low, high)) = (self.zoom.now(), self.zoom.range.get());
            let to = scale.clamp(low, high);
            // What is in the middle stays there.
            self.zoom.head_for(to, at * (to / scale) + self.velocity * GLIDE, self.velocity);
        }
    }
}
impl Recognizer<()> for Zooming {
    fn update(&mut self, e: &mut Event) -> Phase {
        let down: Vec<_> = e.touches.iter().filter(|t| t.down).copied().collect();
        let zoom = self.zoom.clone();
        if down.len() >= 2 {
            self.finger = None;
            if self.pair.is_none() {
                self.start = zoom.now();
            }
            let pair = self.pair.get_or_insert_default();
            let Some(m) = pair.follow(e) else {
                self.pair = None;
                return if self.active { Phase::Active } else { Phase::Possible };
            };
            self.active |= (m.scale - 1.0).abs() > 0.01 || (m.middle - pair.middle).hypot() > 10.0;
            if self.active {
                let ((scale, at), (low, high)) = (self.start, zoom.range.get());
                let wanted = scale * m.scale;
                // It gives a little past the ends.
                let give = |past: f64| 1.0 + rubber_band((past - 1.0) * 300.0, 300.0) / 300.0;
                let to = if wanted > high {
                    high * give(wanted / high)
                } else if wanted < low {
                    low / give(low / wanted.max(0.01))
                } else {
                    wanted
                };
                // The same point of the content stays between the fingers.
                let (from, middle) = (zoom.off_middle(pair.middle), zoom.off_middle(m.middle));
                zoom.put(to, middle - (from - at) * (to / scale));
                self.velocity = Vec2::ZERO;
            }
        } else if let [t] = down[..] {
            self.pair = None;
            let since = match self.finger {
                Some((id, p)) if id == t.id => p,
                _ => {
                    self.start = zoom.now();
                    // One that has just landed counts from there.
                    let p = if self.active { t.at } else { t.start };
                    self.finger = Some((t.id, p));
                    p
                }
            };
            let (by, room, at) = (t.at - since, zoom.room(self.start.0), self.start.1);
            if !self.active && by.hypot() >= 10.0 {
                let (moves, place, limit) = if by.x.abs() > by.y.abs() { (by.x, at.x, room.x) } else { (by.y, at.y, room.y) };
                // At the end, the views around it take over.
                if limit < 1.0 || moves.signum() * place >= limit - 0.5 {
                    return Phase::Failed;
                }
                self.active = true;
            }
            if self.active {
                let along = |v: f64, limit: f64, size: f64| {
                    let past = v.abs() - limit;
                    if past > 0.0 { v.signum() * (limit + rubber_band(past, size)) } else { v }
                };
                let (to, view) = (at + by, zoom.view.get());
                zoom.put(self.start.0, Vec2::new(along(to.x, room.x, view.width), along(to.y, room.y, view.height)));
                // A finger that is left over from two throws nothing.
                self.velocity = if by.hypot() > 1.0 { t.velocity.0 } else { Vec2::ZERO };
            }
        } else {
            if !self.active {
                return Phase::Failed;
            }
            self.let_go();
            return Phase::Ended;
        }
        if self.active { Phase::Active } else { Phase::Possible }
    }
    fn value(&self) -> Option<()> {
        Some(())
    }
    fn cancel(&mut self, _: &mut Vec<crate::gesture::Call>) {
        self.velocity = Vec2::ZERO;
        self.let_go();
    }
}
