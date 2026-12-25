//! Views whose content depends on the space they get.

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
    pub size: Size,
    /// How far system UI and bars intrude past the edges of a [`GeometryReader`].
    /// Zero elsewhere.
    pub safe_area_insets: Insets,
    /// The view's frame in the window. In a [`GeometryReader`] it does not
    /// follow scrolling, as that does not build the content again.
    pub frame: Rect,
}

type Builder = Rc<dyn Fn(GeometryProxy, &mut BuildCx)>;

/// Builds its content from its own size, and takes all the space it is offered.
#[derive(Clone)]
pub struct GeometryReader {
    build: Builder,
}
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
    scale: f64,
    degrees: f64,
    opacity: f64,
}
impl VisualEffect {
    const NONE: Self = VisualEffect { offset: Vec2::ZERO, scale: 1.0, degrees: 0.0, opacity: 1.0 };

    pub fn offset(mut self, x: impl Into<f64>, y: impl Into<f64>) -> Self {
        self.offset += Vec2::new(x.into(), y.into());
        self
    }
    pub fn scale_effect(mut self, scale: impl Into<f64>) -> Self {
        self.scale *= scale.into();
        self
    }
    pub fn rotation_effect(mut self, degrees: impl Into<f64>) -> Self {
        self.degrees += degrees.into();
        self
    }
    pub fn opacity(mut self, opacity: impl Into<f64>) -> Self {
        self.opacity *= opacity.into();
        self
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
        let e = self.now.get();
        let side = if n.rtl { -1.0 } else { 1.0 };
        let c = size.to_vec2() / 2.0;
        // A zero scale would not be invertible for hit testing.
        let scale = if e.scale.abs() < 1e-4 { 1e-4 } else { e.scale };
        Affine::translate(Vec2::new(e.offset.x * side, e.offset.y) + c)
            * Affine::rotate(e.degrees.to_radians() * side)
            * Affine::scale(scale)
            * Affine::translate(-c)
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let proxy = GeometryProxy { size: cx.size, safe_area_insets: Insets::ZERO, frame: cx.transform.transform_rect_bbox(cx.bounds()) };
        let e = (self.effect)(VisualEffect::NONE, proxy);
        self.now.set(e);
        if e.opacity <= 0.0 {
            return;
        }
        let fades = e.opacity < 1.0;
        if fades {
            cx.push_opacity(e.opacity);
        }
        cx.with_transform(self.child_transform(n, cx.size, &[]), |cx| n.paint_children(cx));
        if fades {
            cx.pop();
        }
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
