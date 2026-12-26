//! Views whose content depends on the space they get.

use super::effects::{Tone, Turn};
use super::modifiers::ElementExt;
use crate::component::Late;
use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::view::{View, primitive};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The size of a view and where it is.
#[derive(Clone, Copy, Debug)]
pub struct GeometryProxy {
    /// The size of the view.
    pub size: Size,
    /// How far system UI and bars intrude past the edges of a [`struct@GeometryReader`].
    /// Zero elsewhere.
    pub safe_area_insets: Insets,
    /// The view's frame in the window. In a [`struct@GeometryReader`] it does not
    /// follow scrolling, as that does not build the content again.
    pub frame: Rect,
}

type Builder = Rc<dyn Fn(GeometryProxy, &mut BuildCx)>;

/// Builds its content from its own size, and takes all the space it is offered.
#[derive(Clone)]
pub struct GeometryReader {
    build: Builder,
}
/// In `ui!`: `GeometryReader { |g| Text("{g.size.width} points") }`.
#[allow(non_snake_case)]
pub fn GeometryReader<V: View>(content: impl Fn(GeometryProxy) -> V + 'static) -> GeometryReader {
    GeometryReader { build: Rc::new(move |g, cx| content(g).build(cx)) }
}
primitive!([] GeometryReader, |this, cx| {
    // The content is a component that only layout can build.
    let content = cx.id.child("reader");
    cx.keep(content);
    let el = ReaderEl { build: this.build, env: cx.env.clone(), content, parent: cx.owner, built: Cell::new(None) };
    cx.push(el, vec![]);
});
struct ReaderEl {
    build: Builder,
    env: Rc<Env>,
    content: Id,
    parent: Id,
    /// What the content was built from.
    built: Cell<Option<(Size, Insets)>>,
}
impl Element for ReaderEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let proxy = GeometryProxy { size, safe_area_insets: cx.overflow(size, Edge::ALL), frame: cx.frame_in_window(size) };
        let input = Some((size, proxy.safe_area_insets));
        if self.built.replace(input) != input {
            let old = std::mem::take(&mut n.children);
            let content = Late { id: self.content, parent: self.parent, env: self.env.clone(), old, from: n.id };
            n.children = cx.build(content, (self.build.clone(), proxy), |(build, proxy), cx| build(proxy, cx));
        }
        for c in &mut n.children {
            c.place(Point::ZERO, Proposal::exact(size), cx);
        }
    }
    fn takes_any_number(&self) -> bool {
        true
    }
    fn keeps_children(&self) -> bool {
        true
    }
}

struct GeometryObserver<V, T> {
    content: V,
    of: Rc<dyn Fn(GeometryProxy) -> T>,
    action: Rc<dyn Fn(T)>,
}
impl<V: Clone, T> Clone for GeometryObserver<V, T> {
    fn clone(&self) -> Self {
        GeometryObserver { content: self.content.clone(), of: self.of.clone(), action: self.action.clone() }
    }
}
pub(crate) fn geometry_observer<T: PartialEq + Clone + 'static>(
    content: impl View,
    of: impl Fn(GeometryProxy) -> T + 'static,
    action: impl Fn(T) + 'static,
) -> impl View {
    GeometryObserver { content, of: Rc::new(of), action: Rc::new(action) }
}
primitive!([V: View, T: PartialEq + Clone + 'static] GeometryObserver<V, T>, |this, cx| {
    let last = cx.local(|| RefCell::new(None));
    this.content.element(ObserverEl { of: this.of, action: this.action, last }).build(cx);
});
struct ObserverEl<T> {
    of: Rc<dyn Fn(GeometryProxy) -> T>,
    action: Rc<dyn Fn(T)>,
    last: Rc<RefCell<Option<T>>>,
}
impl<T: PartialEq + Clone + 'static> ObserverEl<T> {
    fn check(&self, size: Size, frame: Rect, notify: &mut Vec<Rc<dyn Fn()>>) {
        let value = (self.of)(GeometryProxy { size, safe_area_insets: Insets::ZERO, frame });
        if self.last.borrow().as_ref() != Some(&value) {
            *self.last.borrow_mut() = Some(value.clone());
            let action = self.action.clone();
            notify.push(Rc::new(move || action(value.clone())));
        }
    }
}
impl<T: PartialEq + Clone + 'static> Element for ObserverEl<T> {
    fn updated(&self, n: &Node, frame: Rect, notify: &mut Vec<Rc<dyn Fn()>>) {
        self.check(n.frame.size(), frame, notify);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let store = cx.store;
        self.check(n.frame.size(), cx.transform.transform_rect_bbox(cx.bounds()), &mut store.noticed.borrow_mut());
        n.paint_children(cx);
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// What [`ViewExt::visual_effect`](super::ViewExt::visual_effect) does to a view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisualEffect {
    offset: Vec2,
    scale: Vec2,
    degrees: f64,
    anchor: UnitPoint,
    opacity: f64,
    blur: f64,
    brightness: f64,
    contrast: f64,
    saturation: f64,
    hue: f64,
    turn: Option<Turn>,
}
impl VisualEffect {
    pub(crate) const NONE: Self = VisualEffect {
        offset: Vec2::ZERO,
        scale: Vec2::new(1.0, 1.0),
        degrees: 0.0,
        anchor: Alignment::CENTER,
        opacity: 1.0,
        blur: 0.0,
        brightness: 0.0,
        contrast: 1.0,
        saturation: 1.0,
        hue: 0.0,
        turn: None,
    };

    /// Draws it somewhere else.
    pub fn offset(mut self, x: impl Into<f64>, y: impl Into<f64>) -> Self {
        self.offset += Vec2::new(x.into(), y.into());
        self
    }
    /// Draws it larger or smaller.
    pub fn scale_effect(mut self, scale: impl Into<f64>) -> Self {
        self.scale *= scale.into();
        self
    }
    /// Turns it.
    pub fn rotation_effect(mut self, degrees: impl Into<f64>) -> Self {
        self.degrees += degrees.into();
        self
    }
    /// The point that scaling and turning leave where it is.
    pub fn anchor(mut self, anchor: UnitPoint) -> Self {
        self.anchor = anchor;
        self
    }
    /// Turns the view in space around an axis `(x, y, z)`.
    pub fn rotation_3d_effect(mut self, degrees: impl Into<f64>, axis: (f64, f64, f64)) -> Self {
        self.turn = Some(Turn { degrees: degrees.into(), axis, anchor: self.anchor, anchor_z: 0.0, perspective: 1.0 });
        self
    }
    /// 0 is not seen at all, and 1 as usual.
    pub fn opacity(mut self, opacity: impl Into<f64>) -> Self {
        self.opacity *= opacity.into();
        self
    }
    /// Makes it unsharp.
    pub fn blur(mut self, radius: impl Into<f64>) -> Self {
        self.blur += radius.into();
        self
    }
    /// Adds light.
    pub fn brightness(mut self, amount: impl Into<f64>) -> Self {
        self.brightness += amount.into();
        self
    }
    /// 1 changes nothing, and 0 makes everything grey.
    pub fn contrast(mut self, amount: impl Into<f64>) -> Self {
        self.contrast *= amount.into();
        self
    }
    /// 1 changes nothing, and 0 takes the colour away.
    pub fn saturation(mut self, amount: impl Into<f64>) -> Self {
        self.saturation *= amount.into();
        self
    }
    /// 0 changes nothing, and 1 takes the colour away.
    pub fn grayscale(self, amount: impl Into<f64>) -> Self {
        self.saturation(1.0 - amount.into())
    }
    /// Moves all colours along the colour circle.
    pub fn hue_rotation(mut self, degrees: impl Into<f64>) -> Self {
        self.hue += degrees.into();
        self
    }

    /// Goes `share` of the way to another effect.
    pub(crate) fn mix(self, to: Self, share: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * share;
        let (from, into) = (self.turn.map_or(0.0, |t| t.degrees), to.turn.map_or(0.0, |t| t.degrees));
        VisualEffect {
            offset: self.offset.lerp(to.offset, share),
            scale: self.scale.lerp(to.scale, share),
            degrees: mix(self.degrees, to.degrees),
            anchor: to.anchor,
            opacity: mix(self.opacity, to.opacity),
            blur: mix(self.blur, to.blur),
            brightness: mix(self.brightness, to.brightness),
            contrast: mix(self.contrast, to.contrast),
            saturation: mix(self.saturation, to.saturation),
            hue: mix(self.hue, to.hue),
            turn: to.turn.or(self.turn).map(|t| Turn { degrees: mix(from, into), ..t }),
        }
    }
    /// Everything sideways goes the other way where text starts from the right.
    pub(crate) fn transform(&self, size: Size, rtl: bool) -> Affine {
        let (side, anchor) = (if rtl { -1.0 } else { 1.0 }, self.anchor.on_screen(rtl));
        let c = anchor.point(size).to_vec2();
        // A zero scale would not be invertible for hit testing.
        let nonzero = |v: f64| if v.abs() < 1e-4 { 1e-4 } else { v };
        Affine::translate(Vec2::new(self.offset.x * side, self.offset.y) + c)
            * Affine::rotate(self.degrees.to_radians() * side)
            * Affine::scale_non_uniform(nonzero(self.scale.x), nonzero(self.scale.y))
            * Affine::translate(-c)
    }
    pub(crate) fn paint(&self, rtl: bool, cx: &mut PaintCx, content: impl FnOnce(&mut PaintCx)) {
        if self.opacity <= 0.0 {
            return;
        }
        let e = *self;
        let size = cx.size;
        let fades = e.opacity < 1.0;
        if fades {
            cx.push_opacity(e.opacity);
        }
        let turned = |cx: &mut PaintCx| match e.turn {
            Some(t) => cx.turned(t.on_screen(rtl), size, content),
            None => content(cx),
        };
        cx.with_transform(self.transform(size, rtl), |cx| {
            cx.blurred(e.blur, |cx| {
                cx.toned(Tone::Hue, e.hue, |cx| {
                    cx.toned(Tone::Saturation, e.saturation, |cx| {
                        cx.toned(Tone::Contrast, e.contrast, |cx| cx.toned(Tone::Brightness, e.brightness, turned));
                    });
                });
            });
        });
        if fades {
            cx.pop();
        }
    }
}
type Effect = dyn Fn(VisualEffect, GeometryProxy) -> VisualEffect;
pub(crate) struct VisualEffectEl {
    effect: Box<Effect>,
    /// As last painted, which is what a finger can hit.
    now: Cell<VisualEffect>,
}
impl VisualEffectEl {
    pub fn new(effect: impl Fn(VisualEffect, GeometryProxy) -> VisualEffect + 'static) -> Self {
        VisualEffectEl { effect: Box::new(effect), now: Cell::new(VisualEffect::NONE) }
    }
}
impl Element for VisualEffectEl {
    fn child_transform(&self, n: &Node, size: Size, _: &[f64]) -> Affine {
        self.now.get().transform(size, n.rtl)
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let proxy = GeometryProxy { size: cx.size, safe_area_insets: Insets::ZERO, frame: cx.transform.transform_rect_bbox(cx.bounds()) };
        let e = (self.effect)(VisualEffect::NONE, proxy);
        self.now.set(e);
        e.paint(n.rtl, cx, |cx| n.paint_children(cx));
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
