//! Scrolling with iOS physics.

use crate::element::*;
use crate::geometry::*;
use crate::state::request_repaint;
use crate::style::Axis;
use crate::view::{View, primitive};
use std::cell::Cell;
use std::rc::Rc;

/// A scrollable region. Content continues under bars at the screen's edges.
#[derive(Clone)]
pub struct ScrollView<C> {
    axis: Axis,
    content: C,
    indicators: bool,
}
#[allow(non_snake_case)]
pub fn ScrollView<C: View>(content: C) -> ScrollView<C> {
    ScrollView { axis: Axis::Vertical, content, indicators: true }
}
impl<C> ScrollView<C> {
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }
    pub fn shows_indicators(mut self, shows: bool) -> Self {
        self.indicators = shows;
        self
    }
}
/// When scrolling puts the keyboard away, for [`ViewExt::scroll_dismisses_keyboard`].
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
    let kids = cx.with_env(|e| (e.stack, e.scroll) = (Some(this.axis), Some(scroll)), |cx| cx.collect("s", |cx| super::VStack(this.content).build(cx)));
    let bar = cx.env.nav.as_ref().filter(|_| this.axis == Axis::Vertical).map(|n| n.info.clone());
    let folding = cx.env.folding.clone().filter(|_| this.axis == Axis::Vertical);
    let dark = cx.env.scheme == crate::style::ColorScheme::Dark;
    let backdrop = cx.env.backdrop.resolve(cx.env.scheme);
    let dismisses = cx.env.scroll_dismisses;
    cx.push(ScrollEl { axis: this.axis, state, indicators: this.indicators, bar, folding, dark, backdrop, dismisses, passive: false }, kids);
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
    max: Cell<f64>,
    viewport: Cell<f64>,
    /// How far the view extends past its frame, under bars.
    insets: Cell<(f64, f64)>,
    /// Scrolling never comes to rest between the top and here, so that a large
    /// title is either whole or gone.
    snap: Cell<f64>,
    /// Where it is heading instead.
    snapping: Cell<Option<f64>>,
    /// A wheel may still be turning until this time.
    hold: Cell<f64>,
}

/// UIScrollView's normal deceleration rate, per millisecond.
const DECELERATION: f64 = 0.998;
const RUBBER_BAND: f64 = 0.55;

fn rubber_band(distance: f64, dimension: f64) -> f64 {
    if dimension <= 0.0 { 0.0 } else { (1.0 - 1.0 / (distance * RUBBER_BAND / dimension + 1.0)) * dimension }
}

impl ScrollState {
    fn drag(&self, translation: f64) {
        let start = self.grabbed.get().unwrap_or_else(|| {
            self.grabbed.set(Some(self.offset.get()));
            self.snapping.set(None);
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
    fn release(&self, velocity: f64) {
        self.grabbed.set(None);
        self.velocity.set(-velocity);
        self.last_step.set(now());
        request_repaint();
    }
    fn wheel(&self, delta: f64) {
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
    fn stop(&self) {
        self.velocity.set(0.0);
        self.snapping.set(None);
    }

    /// Advances momentum and bounce; returns whether it is still moving.
    fn step(&self) -> bool {
        let t = now();
        let dt = (t - self.last_step.replace(t)).clamp(0.0, 0.1);
        if self.grabbed.get().is_some() {
            return false;
        }
        let max = self.max.get();
        // Small fixed steps keep the motion independent of the frame rate.
        let steps = (dt * 1000.0).round() as usize;
        let (mut x, mut v, mut snapping) = (self.offset.get(), self.velocity.get(), self.snapping.get());
        let snap = self.snap.get().min(max);
        let between = |x: f64| x > 0.0 && x < snap;
        let held = t < self.hold.get();
        for _ in 0..steps {
            if snapping.is_none() && between(x) && v.abs() < 150.0 && !held {
                snapping = Some(if x + v * 0.2 > snap / 2.0 { snap } else { 0.0 });
            }
            let target = snapping.unwrap_or(x).clamp(0.0, max);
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
        let target = snapping.unwrap_or(x).clamp(0.0, max);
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
}
impl Scroller {
    /// Length of the visible part once animations have ended.
    pub fn viewport(&self) -> f64 {
        self.state.viewport.get()
    }
    /// Scrolls an area of the window into view.
    pub fn show(&self, area: Rect) {
        let r = self.to_window.inverse().transform_rect_bbox(area);
        match self.axis {
            Axis::Horizontal => self.state.show(r.x0, r.x1),
            Axis::Vertical => self.state.show(r.y0, r.y1),
        }
    }
}

pub(crate) struct ScrollEl {
    axis: Axis,
    state: Rc<ScrollState>,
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
}
impl ScrollEl {
    /// The scrolling part of a text field.
    pub fn for_text(state: Rc<ScrollState>, scheme: crate::style::ColorScheme) -> Self {
        ScrollEl {
            axis: Axis::Vertical,
            state,
            indicators: true,
            bar: None,
            folding: None,
            dark: scheme == crate::style::ColorScheme::Dark,
            backdrop: [0.0; 4],
            dismisses: ScrollDismissesKeyboardMode::Interactively,
            passive: true,
        }
    }
    fn along(&self, v: f64) -> Vec2 {
        match self.axis {
            Axis::Horizontal => Vec2::new(v, 0.0),
            Axis::Vertical => Vec2::new(0.0, v),
        }
    }
    fn child_proposal(&self, p: Proposal) -> Proposal {
        match self.axis {
            Axis::Horizontal => Proposal { width: None, ..p },
            Axis::Vertical => Proposal { height: None, ..p },
        }
    }
}
impl Element for ScrollEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let content = n.children[0].measure(self.child_proposal(p), cx);
        match self.axis {
            Axis::Horizontal => Size::new(p.width.unwrap_or(content.width), content.height),
            Axis::Vertical => {
                Size::new(p.width.map_or(content.width, |w| if w.is_finite() { w.max(content.width) } else { w }), p.height.unwrap_or(content.height))
            }
        }
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let q = self.child_proposal(p);
        let content = n.children[0].measure(q, cx);
        let (length, extent, at) = match self.axis {
            Axis::Horizontal => (size.width, content.width, Point::ZERO),
            Axis::Vertical => (size.height, content.height, Point::new((size.width - content.width) / 2.0, 0.0)),
        };
        let o = match self.axis {
            Axis::Horizontal => Insets::ZERO,
            Axis::Vertical => cx.overflow(size, Edge::VERTICAL),
        };
        let s = &self.state;
        s.insets.set((o.y0, o.y1));
        s.viewport.set(length);
        s.snap.set(self.bar.as_ref().map_or(0.0, |b| b.large.get()));
        // Content that scrolls at all can scroll the large title away.
        let max = if extent > length { (extent - length).max(s.snap.get()) } else { 0.0 };
        // Otherwise it may be on its way back from past the edge.
        if s.max.replace(max) != max && s.grabbed.get().is_none() && s.velocity.get() == 0.0 {
            s.offset.set(s.offset.get().clamp(0.0, s.max.get()));
        }
        // Nothing inside touches the screen's edges in a fixed way.
        cx.with_safe(NOWHERE, |cx| n.children[0].place(at, q, cx));
    }
    fn child_transform(&self, _: &Node, _: Size, _: &[f64]) -> Affine {
        Affine::translate(-self.along(self.state.offset.get()))
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        cx.animating |= self.state.step();
        let offset = self.state.offset.get();
        if let Some(bar) = &self.bar {
            bar.scroll.set(offset);
            bar.backdrop.set(self.backdrop);
        }
        if let Some(f) = &self.folding {
            f.scrolled(offset, self.state.max.get());
        }
        let (top, bottom) = self.state.insets.get();
        let clip = Rect::new(0.0, -top, cx.size.width, cx.size.height + bottom);
        cx.push_clip(clip.to_path(0.1));
        cx.with_transform(Affine::translate(-self.along(offset)), |cx| {
            cx.scrollers.push(Scroller { state: self.state.clone(), axis: self.axis, to_window: cx.transform });
            n.paint_children(cx);
            cx.scrollers.pop();
        });
        cx.pop();
        self.paint_indicator(cx);
    }
    fn clips_hits(&self) -> bool {
        true
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        if self.passive && self.state.max.get() <= 0.0 {
            return None;
        }
        let (axis, dismisses) = (self.axis, self.dismisses);
        let pick = move |v: Vec2| if axis == Axis::Horizontal { v.x } else { v.y };
        let (a, b, c, d) = (self.state.clone(), self.state.clone(), self.state.clone(), self.state.clone());
        Some(Gesture {
            drag: Some(Drag {
                axis: Some(axis),
                min_distance: 10.0,
                leading_edge: None,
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
                    a.drag(pick(v.translation));
                }),
                ended: Rc::new(move |v| b.release(pick(v.velocity))),
            }),
            wheel: Some(Rc::new(move |v| c.wheel(if axis == Axis::Horizontal && v.x == 0.0 { 0.0 } else { pick(v) }))),
            touch_down: Some(Rc::new(move || d.stop())),
            ..Gesture::default()
        })
    }
}
impl ScrollEl {
    fn paint_indicator(&self, cx: &mut PaintCx) {
        let s = &self.state;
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
        let track = view - 6.0;
        let length = (track * view / (view + max) - past).max(8.0_f64).max(if past > 0.0 { 8.0 } else { 36.0 });
        let at = 3.0 + (track - length) * (offset / max).clamp(0.0, 1.0);
        let r = match self.axis {
            Axis::Vertical => Rect::new(cx.size.width - 6.0, at, cx.size.width - 3.0, at + length),
            Axis::Horizontal => Rect::new(at, cx.size.height - 6.0, at + length, cx.size.height - 3.0),
        };
        let c = if self.dark { 1.0 } else { 0.0 };
        cx.fill(r.to_rounded_rect(1.5).to_path(0.1), super::shapes::solid([c, c, c, alpha]));
    }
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
