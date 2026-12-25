//! Drawing with code.

use super::shapes::{Fill, Paint, StrokeStyle};
use super::{BlendMode, Image, Text};
use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::scene::Effect;
use crate::view::primitive;
use std::rc::Rc;

type Draw = Rc<dyn Fn(&mut GraphicsContext, Size)>;

/// Draws whatever its closure does, into all the space it is offered:
///
/// ```ignore
/// Canvas { |context, size|
///     context.fill(Circle().path(Rect::from_origin_size(Point::ZERO, size)), Color::BLUE);
/// }
/// ```
#[derive(Clone)]
pub struct Canvas {
    draw: Draw,
}
#[allow(non_snake_case)]
pub fn Canvas(draw: impl Fn(&mut GraphicsContext, Size) + 'static) -> Canvas {
    Canvas { draw: Rc::new(draw) }
}
primitive!([] Canvas, |this, cx| {
    cx.push(CanvasEl { draw: this.draw, env: cx.env.clone() }, vec![]);
});
struct CanvasEl {
    draw: Draw,
    env: Rc<Env>,
}
impl Element for CanvasEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let size = cx.size;
        (self.draw)(&mut GraphicsContext { cx, env: &self.env, opacity: 1.0, blend_mode: BlendMode::Normal }, size);
    }
}

/// What a [`Canvas`] draws with. Everything is in the canvas's own points.
pub struct GraphicsContext<'a, 'b> {
    cx: &'a mut PaintCx<'b>,
    env: &'a Rc<Env>,
    /// For what is drawn from now on.
    pub opacity: f64,
    pub blend_mode: BlendMode,
}
impl GraphicsContext<'_, '_> {
    fn with(&mut self, paint: impl FnOnce(&mut PaintCx)) {
        let (opacity, blend) = (self.opacity, self.blend_mode);
        let faded = |cx: &mut PaintCx| {
            if opacity >= 1.0 {
                return paint(cx);
            }
            cx.push_opacity(opacity);
            paint(cx);
            cx.pop();
        };
        match blend {
            BlendMode::Normal => faded(self.cx),
            mode => self.cx.group(Effect::Blend(mode.resolve()), faded),
        }
    }
    pub fn fill(&mut self, path: BezPath, with: impl Into<Fill>) {
        let paint = Paint::new(&with.into(), self.env.scheme);
        let bounds = path.bounding_box();
        self.with(|cx| paint.fill(cx, path, bounds, &[]));
    }
    /// `style` is the width of the line, or a [`StrokeStyle`].
    pub fn stroke(&mut self, path: BezPath, with: impl Into<Fill>, style: impl Into<StrokeStyle>) {
        let (paint, style) = (Paint::new(&with.into(), self.env.scheme), style.into());
        let brush = paint.brush(path.bounding_box(), &[]);
        self.with(|cx| cx.stroke_styled(path, style.stroke(), brush));
    }
    /// The size of a text on one line.
    pub fn measure(&mut self, text: &Text) -> Size {
        text.clone().element(self.env).size(self.cx.text)
    }
    /// Draws a text on one line with its middle at `at`.
    pub fn draw(&mut self, text: Text, at: Point) {
        self.draw_anchored(text, at, Alignment::CENTER);
    }
    /// The same with another part of the text at `at`.
    pub fn draw_anchored(&mut self, text: Text, at: Point, anchor: UnitPoint) {
        let text = text.element(self.env);
        let size = text.size(self.cx.text);
        let place = Affine::translate(at - anchor.point(size));
        self.with(|cx| cx.with_transform(place, |cx| text.paint_in(size, cx)));
    }
    /// Draws an image into a rectangle.
    pub fn draw_image(&mut self, image: Image, rect: Rect) {
        let el = image.element(self.env);
        self.with(|cx| {
            let outer = std::mem::replace(&mut cx.size, rect.size());
            cx.data.clear();
            el.animatable(&mut cx.data);
            let node = Node::new(Id::ROOT, Nothing, vec![]);
            cx.with_transform(Affine::translate(rect.origin().to_vec2()), |cx| el.paint(&node, cx));
            cx.size = outer;
        });
    }
    pub fn translate_by(&mut self, x: impl Into<f64>, y: impl Into<f64>) {
        self.cx.transform *= Affine::translate((x.into(), y.into()));
    }
    pub fn scale_by(&mut self, x: impl Into<f64>, y: impl Into<f64>) {
        self.cx.transform *= Affine::scale_non_uniform(x.into(), y.into());
    }
    pub fn rotate(&mut self, degrees: impl Into<f64>) {
        self.cx.transform *= Affine::rotate(degrees.into().to_radians());
    }
    /// Draws with a context of its own: what is changed in it, such as the
    /// opacity or the origin, is as before afterwards.
    pub fn draw_layer(&mut self, content: impl FnOnce(&mut GraphicsContext)) {
        let env = self.env;
        let saved = self.cx.transform;
        self.with(|cx| content(&mut GraphicsContext { cx, env, opacity: 1.0, blend_mode: BlendMode::Normal }));
        self.cx.transform = saved;
    }
    /// The same, and keeps it inside a path.
    pub fn clipped(&mut self, to: BezPath, content: impl FnOnce(&mut GraphicsContext)) {
        self.draw_layer(|c| {
            c.cx.push_clip(to);
            c.draw_layer(content);
            c.cx.pop();
        });
    }
    /// The same, blurred.
    pub fn blurred(&mut self, radius: impl Into<f64>, content: impl FnOnce(&mut GraphicsContext)) {
        let (radius, env) = (radius.into(), self.env);
        let saved = self.cx.transform;
        self.with(|cx| cx.blurred(radius, |cx| content(&mut GraphicsContext { cx, env, opacity: 1.0, blend_mode: BlendMode::Normal })));
        self.cx.transform = saved;
    }
}
/// The node of an element that is drawn without one.
struct Nothing;
impl Element for Nothing {}
