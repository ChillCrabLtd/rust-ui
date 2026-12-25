//! Shapes, colours and gradients as views.

use crate::element::*;
use crate::geometry::*;
use crate::style::{Appearance, Color};
use crate::view::{Dynamic, Never, View, primitive};
use peniko::Brush;
use peniko::color::{AlphaColor, Srgb};
use std::rc::Rc;

pub(crate) fn solid(c: [f32; 4]) -> Brush {
    Brush::Solid(AlphaColor::<Srgb>::new(c))
}

/// What a shape is painted with.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Color(Color),
    Linear(LinearGradient),
}
impl From<Color> for Fill {
    fn from(c: Color) -> Self {
        Fill::Color(c)
    }
}
impl From<LinearGradient> for Fill {
    fn from(g: LinearGradient) -> Self {
        Fill::Linear(g)
    }
}

/// Paint resolved for an appearance, whose colours can animate.
pub(crate) struct Paint {
    colors: Vec<[f32; 4]>,
    line: Option<(Alignment, Alignment)>,
}
impl Paint {
    pub fn new(fill: &Fill, scheme: impl Into<Appearance>) -> Self {
        let scheme = scheme.into();
        let on_screen = |p: Alignment| if scheme.direction.is_rtl() { Alignment(1.0 - p.0, p.1) } else { p };
        match fill {
            Fill::Color(c) => Paint { colors: vec![c.resolve(scheme)], line: None },
            Fill::Linear(g) => Paint { colors: g.colors.iter().map(|c| c.resolve(scheme)).collect(), line: Some((on_screen(g.start), on_screen(g.end))) },
        }
    }
    pub fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.colors.iter().flatten().map(|v| *v as f64));
    }
    /// The brush for `bounds`, with colours from the animated `data`.
    pub fn brush(&self, bounds: Rect, data: &[f64]) -> Brush {
        let colors: Vec<[f32; 4]> = data.as_chunks::<4>().0.iter().map(|c| c.map(|v| v as f32)).collect();
        match self.line {
            Some((a, b)) if colors.len() > 1 => {
                let at = |p: Alignment| bounds.origin() + p.point(bounds.size()).to_vec2();
                let stops: Vec<AlphaColor<Srgb>> = colors.iter().map(|c| AlphaColor::new(*c)).collect();
                Brush::Gradient(peniko::Gradient::new_linear(at(a), at(b)).with_stops(&stops[..]))
            }
            _ => solid(colors.first().copied().unwrap_or_default()),
        }
    }
}

/// An outline that adapts to the rectangle it is given. Every shape is a view.
pub trait Shape: Clone + 'static {
    fn path(&self, rect: Rect) -> BezPath;
    /// The size the shape takes for a proposal; all of it by default.
    fn size_that_fits(&self, proposal: Proposal) -> Size {
        proposal.or_default()
    }
    /// Whether it is drawn the other way round where text starts from the right.
    fn mirrors(&self) -> bool {
        true
    }
    /// Numbers that should animate when they change.
    fn animatable_data(&self) -> Vec<f64> {
        Vec::new()
    }
    fn with_animatable_data(&self, _data: &[f64]) -> Self {
        self.clone()
    }

    fn fill(self, fill: impl Into<Fill>) -> ShapeView<Self> {
        ShapeView { shape: self, fill: Some(fill.into()), stroke: None }
    }
    fn stroke(self, style: impl Into<Fill>, line_width: impl Into<f64>) -> ShapeView<Self> {
        ShapeView { shape: self, fill: None, stroke: Some((style.into(), line_width.into())) }
    }
    /// The part of the outline between two fractions of its length.
    fn trim(self, from: impl Into<f64>, to: impl Into<f64>) -> Trimmed<Self> {
        Trimmed { shape: self, from: from.into(), to: to.into() }
    }
}

impl<S: Shape> Dynamic for S {}
impl<S: Shape> View for S {
    fn body(self) -> impl View {
        Never
    }
    fn build(self, cx: &mut BuildCx) {
        let fill = Fill::Color(cx.env.foreground.unwrap_or(Color::PRIMARY));
        ShapeView { shape: self, fill: Some(fill), stroke: None }.build(cx);
    }
}

#[derive(Clone, Copy)]
pub struct Rectangle {}
#[allow(non_snake_case)]
pub fn Rectangle() -> Rectangle {
    Rectangle {}
}
impl Shape for Rectangle {
    fn mirrors(&self) -> bool {
        false
    }
    fn path(&self, rect: Rect) -> BezPath {
        rect.to_path(0.1)
    }
}

/// A rectangle with iOS's continuous corners.
#[derive(Clone, Copy)]
pub struct RoundedRectangle {
    radius: f64,
}
#[allow(non_snake_case)]
pub fn RoundedRectangle(corner_radius: impl Into<f64>) -> RoundedRectangle {
    RoundedRectangle { radius: corner_radius.into() }
}
impl RoundedRectangle {
    pub(crate) fn radius(&self) -> f64 {
        self.radius
    }
}
impl Shape for RoundedRectangle {
    fn mirrors(&self) -> bool {
        false
    }
    fn path(&self, rect: Rect) -> BezPath {
        smooth_rect(rect, [self.radius; 4])
    }
    fn animatable_data(&self) -> Vec<f64> {
        vec![self.radius]
    }
    fn with_animatable_data(&self, data: &[f64]) -> Self {
        RoundedRectangle { radius: data[0] }
    }
}

/// Corners start curving earlier than a circular arc would, which is what gives
/// iOS shapes their softer look. Radii run clockwise from the top left.
pub(crate) fn smooth_rect(r: Rect, radii: [f64; 4]) -> BezPath {
    let half = r.width().min(r.height()) / 2.0;
    let mut path = BezPath::new();
    let corners = [
        (Point::new(r.x0, r.y0), Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0)),
        (Point::new(r.x1, r.y0), Vec2::new(-1.0, 0.0), Vec2::new(0.0, 1.0)),
        (Point::new(r.x1, r.y1), Vec2::new(0.0, -1.0), Vec2::new(-1.0, 0.0)),
        (Point::new(r.x0, r.y1), Vec2::new(1.0, 0.0), Vec2::new(0.0, -1.0)),
    ];
    for (i, (corner, incoming, outgoing)) in corners.into_iter().enumerate() {
        let radius = radii[i].clamp(0.0, half);
        // Fades to a plain arc as the radius approaches a full half-circle.
        let smooth = if radius > 0.0 { (half / radius - 1.0).clamp(0.0, 0.528) } else { 0.0 };
        let reach = radius * (1.0 + smooth);
        // Puts the middle of the curve where a circular arc of this radius has
        // it: 1 - cos(45°) from each side.
        let control = (8.0 * 0.2929 * radius - reach) / 3.0;
        let (start, end) = (corner + incoming * reach, corner + outgoing * reach);
        if i == 0 {
            path.move_to(start)
        } else {
            path.line_to(start)
        }
        path.curve_to(corner + incoming * control, corner + outgoing * control, end);
    }
    path.close_path();
    path
}

#[derive(Clone, Copy)]
pub struct Circle {}
#[allow(non_snake_case)]
pub fn Circle() -> Circle {
    Circle {}
}
impl Shape for Circle {
    fn mirrors(&self) -> bool {
        false
    }
    fn path(&self, rect: Rect) -> BezPath {
        let radius = rect.width().min(rect.height()) / 2.0;
        // Starts at three o'clock, like SwiftUI, which matters for `trim`.
        kurbo::Circle::new(rect.center(), radius).to_path(0.05)
    }
    fn size_that_fits(&self, p: Proposal) -> Size {
        let s = match (p.width, p.height) {
            (Some(w), Some(h)) => w.min(h),
            (Some(v), None) | (None, Some(v)) => v,
            (None, None) => 10.0,
        };
        Size::new(s, s)
    }
}

#[derive(Clone, Copy)]
pub struct Capsule {}
#[allow(non_snake_case)]
pub fn Capsule() -> Capsule {
    Capsule {}
}
impl Shape for Capsule {
    fn mirrors(&self) -> bool {
        false
    }
    fn path(&self, rect: Rect) -> BezPath {
        rect.to_rounded_rect(rect.width().min(rect.height()) / 2.0).to_path(0.05)
    }
}

#[derive(Clone, Copy)]
pub struct Ellipse {}
#[allow(non_snake_case)]
pub fn Ellipse() -> Ellipse {
    Ellipse {}
}
impl Shape for Ellipse {
    fn mirrors(&self) -> bool {
        false
    }
    fn path(&self, rect: Rect) -> BezPath {
        kurbo::Ellipse::from_rect(rect).to_path(0.05)
    }
}

/// A shape drawn by a closure.
#[derive(Clone)]
pub struct Path {
    draw: Rc<dyn Fn(Rect) -> BezPath>,
}
#[allow(non_snake_case)]
pub fn Path(draw: impl Fn(Rect) -> BezPath + 'static) -> Path {
    Path { draw: Rc::new(draw) }
}
impl Shape for Path {
    fn path(&self, rect: Rect) -> BezPath {
        (self.draw)(rect)
    }
}

#[derive(Clone)]
pub struct Trimmed<S> {
    shape: S,
    from: f64,
    to: f64,
}
impl<S: Shape> Shape for Trimmed<S> {
    fn mirrors(&self) -> bool {
        self.shape.mirrors()
    }
    fn path(&self, rect: Rect) -> BezPath {
        trim_path(&self.shape.path(rect), self.from, self.to)
    }
    fn size_that_fits(&self, p: Proposal) -> Size {
        self.shape.size_that_fits(p)
    }
    fn animatable_data(&self) -> Vec<f64> {
        vec![self.from, self.to]
    }
    fn with_animatable_data(&self, data: &[f64]) -> Self {
        Trimmed { shape: self.shape.clone(), from: data[0], to: data[1] }
    }
}

fn trim_path(path: &BezPath, from: f64, to: f64) -> BezPath {
    use kurbo::{ParamCurve, ParamCurveArclen, PathSeg};
    let segs: Vec<(PathSeg, f64)> = path.segments().map(|s| (s, s.arclen(0.05))).collect();
    let total: f64 = segs.iter().map(|s| s.1).sum();
    let (from, to) = (from.clamp(0.0, 1.0) * total, to.clamp(0.0, 1.0) * total);
    let mut out = BezPath::new();
    let mut at = 0.0;
    let mut end = None;
    for (seg, len) in segs {
        let (a, b) = ((from - at).max(0.0), (to - at).min(len));
        at += len;
        if len <= 0.0 || a >= b {
            continue;
        }
        let part = seg.subsegment(seg.inv_arclen(a, 0.05)..seg.inv_arclen(b, 0.05));
        if end != Some(part.start()) {
            out.move_to(part.start());
        }
        out.push(part.as_path_el());
        end = Some(part.end());
    }
    out
}

/// A shape with an explicit fill or stroke.
#[derive(Clone)]
pub struct ShapeView<S> {
    shape: S,
    fill: Option<Fill>,
    stroke: Option<(Fill, f64)>,
}
primitive!([S: Shape] ShapeView<S>, |this, cx| {
    let scheme = cx.env.look();
    cx.push(
        ShapeEl {
            shape: this.shape,
            fill: this.fill.map(|f| Paint::new(&f, scheme)),
            stroke: this.stroke.map(|(f, w)| (Paint::new(&f, scheme), w)),
        },
        vec![],
    );
});

/// The outline of a shape for a place where text may start from the right.
pub(crate) fn on_screen(shape: &impl Shape, bounds: Rect, rtl: bool) -> BezPath {
    let path = shape.path(bounds);
    if rtl && shape.mirrors() { Affine::new([-1.0, 0.0, 0.0, 1.0, bounds.x0 + bounds.x1, 0.0]) * path } else { path }
}

struct ShapeEl<S> {
    shape: S,
    fill: Option<Paint>,
    stroke: Option<(Paint, f64)>,
}
impl<S: Shape> Element for ShapeEl<S> {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        self.shape.size_that_fits(p)
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.shape.animatable_data());
        if let Some(f) = &self.fill {
            f.animatable(out);
        }
        if let Some((s, w)) = &self.stroke {
            out.push(*w);
            s.animatable(out);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let bounds = cx.bounds();
        let data = std::mem::take(&mut cx.data);
        let (own, paint) = data.split_at(self.shape.animatable_data().len());
        let shape = if own.is_empty() { self.shape.clone() } else { self.shape.with_animatable_data(own) };
        let path = on_screen(&shape, bounds, n.rtl);
        if let Some(f) = &self.fill {
            cx.fill(path, f.brush(bounds, paint));
        } else if let Some((s, _)) = &self.stroke {
            cx.stroke(path, paint[0], s.brush(bounds, &paint[1..]));
        }
    }
    fn is_opaque(&self) -> bool {
        self.fill.is_some()
    }
}

// Colours are views that fill the space they are offered.
primitive!([] Color, |this, cx| {
    let paint = Paint::new(&Fill::Color(this), cx.env.look());
    cx.push(FillEl(paint), vec![]);
});

/// Colours blended along a line.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    colors: Vec<Color>,
    start: UnitPoint,
    end: UnitPoint,
}
#[allow(non_snake_case)]
pub fn LinearGradient(colors: impl Into<Vec<Color>>, start_point: UnitPoint, end_point: UnitPoint) -> LinearGradient {
    LinearGradient { colors: colors.into(), start: start_point, end: end_point }
}
primitive!([] LinearGradient, |this, cx| {
    let paint = Paint::new(&Fill::Linear(this), cx.env.look());
    cx.push(FillEl(paint), vec![]);
});

pub(crate) struct FillEl(pub Paint);
impl Element for FillEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    /// Colours reach under the bars at the edges of the screen by themselves.
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let o = cx.overflow(size, Edge::ALL);
        n.frame = Rect::new(n.frame.x0 - o.x0, n.frame.y0 - o.y0, n.frame.x1 + o.x1, n.frame.y1 + o.y1);
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        self.0.animatable(out);
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let (bounds, data) = (cx.bounds(), std::mem::take(&mut cx.data));
        match self.0.brush(bounds, &data) {
            Brush::Solid(c) => cx.fill_rect(bounds, c.components),
            brush => cx.fill(bounds.to_path(0.1), brush),
        }
    }
    fn is_opaque(&self) -> bool {
        true
    }
}
