//! Shapes, colours and gradients as views.

use crate::element::*;
use crate::geometry::*;
use crate::scene::DrawOp;
use crate::style::{Appearance, Color, ColorScheme};
use crate::view::{Dynamic, Never, View, primitive};
use peniko::Brush;
use peniko::color::{AlphaColor, ColorSpaceTag, Srgb};
use std::rc::Rc;

pub(crate) fn solid(c: [f32; 4]) -> Brush {
    Brush::Solid(AlphaColor::<Srgb>::new(c))
}

/// What a shape is painted with.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Color(Color),
    Linear(LinearGradient),
    Radial(RadialGradient),
    Angular(AngularGradient),
    Material(Material),
}
macro_rules! fills {
    ($($ty:ident $variant:ident),*) => {$(impl From<$ty> for Fill {
        fn from(v: $ty) -> Self {
            Fill::$variant(v)
        }
    })*};
}
impl Fill {
    /// The colour, or the first one of a gradient.
    pub(crate) fn first_color(&self) -> Option<Color> {
        match self {
            Fill::Color(c) => Some(*c),
            Fill::Linear(LinearGradient { colors, .. }) | Fill::Radial(RadialGradient { colors, .. }) | Fill::Angular(AngularGradient { colors, .. }) => {
                colors.stops.first().map(|s| s.color)
            }
            Fill::Material(_) => None,
        }
    }
    pub(crate) fn is_gradient(&self) -> bool {
        matches!(self, Fill::Linear(_) | Fill::Radial(_) | Fill::Angular(_))
    }
}
fills!(Color Color, LinearGradient Linear, RadialGradient Radial, AngularGradient Angular, Material Material);

/// Colours, and where each is on the way from the first to the last.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    stops: Vec<GradientStop>,
}
/// A colour of a gradient, and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    /// The colour there.
    pub color: Color,
    /// From 0 to 1.
    pub location: f64,
}
/// `Gradient(stops: [(.red, 0.0), (.blue, 0.8)])` in `ui!`. A list of colours
/// makes one with even steps.
#[allow(non_snake_case)]
pub fn Gradient<L: Into<f64>>(stops: impl IntoIterator<Item = (Color, L)>) -> Gradient {
    Gradient { stops: stops.into_iter().map(|(color, location)| GradientStop { color, location: location.into() }).collect() }
}
impl From<Vec<Color>> for Gradient {
    fn from(colors: Vec<Color>) -> Self {
        let last = colors.len().saturating_sub(1).max(1) as f64;
        Gradient(colors.into_iter().enumerate().map(|(i, c)| (c, i as f64 / last)))
    }
}
impl<const N: usize> From<[Color; N]> for Gradient {
    fn from(colors: [Color; N]) -> Self {
        colors.to_vec().into()
    }
}

/// Paint resolved for an appearance, whose numbers can animate.
pub(crate) struct Paint {
    /// Four for each colour, then those of the geometry.
    numbers: Vec<f64>,
    colors: usize,
    kind: PaintKind,
}
enum PaintKind {
    Solid,
    Linear,
    Radial,
    Angular,
    Material(crate::scene::Frost),
}
impl Paint {
    pub fn new(fill: &Fill, scheme: impl Into<Appearance>) -> Self {
        let scheme = scheme.into();
        let on_screen = |p: Alignment| if scheme.direction.is_rtl() { Alignment(1.0 - p.0, p.1) } else { p };
        let flat = |c: Color| c.resolve(scheme).map(f64::from);
        let gradient = |g: &Gradient, geometry: &[f64], kind| {
            let mut numbers: Vec<f64> = g.stops.iter().flat_map(|s| flat(s.color)).collect();
            numbers.extend(g.stops.iter().map(|s| s.location));
            numbers.extend(geometry);
            Paint { numbers, colors: g.stops.len(), kind }
        };
        match fill {
            Fill::Color(c) => Paint { numbers: flat(*c).to_vec(), colors: 1, kind: PaintKind::Solid },
            Fill::Linear(g) => gradient(&g.colors, &[on_screen(g.start).0, g.start.1, on_screen(g.end).0, g.end.1], PaintKind::Linear),
            Fill::Radial(g) => gradient(&g.colors, &[on_screen(g.center).0, g.center.1, g.start_radius, g.end_radius], PaintKind::Radial),
            // Turned around, colours follow each other the other way.
            Fill::Angular(g) if scheme.direction.is_rtl() => {
                let stops = g.colors.stops.iter().rev().map(|s| GradientStop { location: 1.0 - s.location, ..*s }).collect();
                gradient(&Gradient { stops }, &[1.0 - g.center.0, g.center.1, 180.0 - g.end_angle, 180.0 - g.start_angle], PaintKind::Angular)
            }
            Fill::Angular(g) => gradient(&g.colors, &[g.center.0, g.center.1, g.start_angle, g.end_angle], PaintKind::Angular),
            Fill::Material(m) => Paint { numbers: vec![], colors: 0, kind: PaintKind::Material(m.frost(scheme.scheme, scheme.reduce_transparency)) },
        }
    }
    pub fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(&self.numbers);
    }
    /// How many numbers that are.
    pub fn count(&self) -> usize {
        self.numbers.len()
    }
    /// Whether nothing shows through it.
    fn is_opaque(&self) -> bool {
        self.colors > 0 && self.numbers.chunks(4).take(self.colors).all(|c| c[3] >= 1.0)
    }
    /// The brush for `bounds`, with the numbers from the animated `data`.
    pub fn brush(&self, bounds: Rect, data: &[f64]) -> Brush {
        let data = if data.len() < self.numbers.len() { &self.numbers } else { data };
        let color = |i: usize| -> [f32; 4] { std::array::from_fn(|k| data[4 * i + k] as f32) };
        if self.colors < 2 {
            return solid(if self.colors == 0 { [0.0; 4] } else { color(0) });
        }
        let (locations, g) = data[4 * self.colors..].split_at(self.colors);
        let at = |x: f64, y: f64| bounds.origin() + Alignment(x, y).point(bounds.size()).to_vec2();
        let gradient = match self.kind {
            PaintKind::Radial => peniko::Gradient::new_two_point_radial(at(g[0], g[1]), g[2] as f32, at(g[0], g[1]), g[3].max(g[2] + 0.01) as f32),
            PaintKind::Angular => peniko::Gradient::new_sweep(at(g[0], g[1]), g[2].to_radians() as f32, g[3].max(g[2] + 0.01).to_radians() as f32),
            _ => peniko::Gradient::new_linear(at(g[0], g[1]), at(g[2], g[3])),
        };
        let stops: Vec<peniko::ColorStop> = (0..self.colors).map(|i| (locations[i] as f32, AlphaColor::<Srgb>::new(color(i))).into()).collect();
        // As SwiftUI does, so that what is between two colours is no darker than they are.
        Brush::Gradient(gradient.with_interpolation_cs(ColorSpaceTag::Oklab).with_stops(&stops[..]))
    }
    /// Fills a path, laid out in `bounds`.
    pub fn fill(&self, cx: &mut PaintCx, path: BezPath, bounds: Rect, data: &[f64]) {
        match self.kind {
            PaintKind::Material(material) => cx.scene.ops.push(DrawOp::Material { path, material, transform: cx.transform }),
            _ => cx.fill(path, self.brush(bounds, data)),
        }
    }
}

/// How a line is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct StrokeStyle {
    width: f64,
    cap: LineCap,
    join: LineJoin,
    miter_limit: f64,
    dash: Vec<f64>,
    dash_phase: f64,
}
/// The ends of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineCap {
    #[default]
    Butt,
    Round,
    Square,
}
impl LineCap {
    pub const BUTT: Self = Self::Butt;
    pub const ROUND: Self = Self::Round;
    pub const SQUARE: Self = Self::Square;
}
/// The corners of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}
impl LineJoin {
    pub const MITER: Self = Self::Miter;
    pub const ROUND: Self = Self::Round;
    pub const BEVEL: Self = Self::Bevel;
}
/// `StrokeStyle(lineWidth: 4, lineCap: .round, dash: [8, 6])` in `ui!`.
#[allow(non_snake_case)]
pub fn StrokeStyle() -> StrokeStyle {
    StrokeStyle { width: 1.0, cap: LineCap::Butt, join: LineJoin::Miter, miter_limit: 10.0, dash: Vec::new(), dash_phase: 0.0 }
}
impl StrokeStyle {
    /// How wide the line is.
    pub fn line_width(mut self, width: impl Into<f64>) -> Self {
        self.width = width.into();
        self
    }
    /// What the ends of the line look like.
    pub fn line_cap(mut self, cap: LineCap) -> Self {
        self.cap = cap;
        self
    }
    /// What the corners of the line look like.
    pub fn line_join(mut self, join: LineJoin) -> Self {
        self.join = join;
        self
    }
    /// How long a sharp corner may get before it is cut off.
    pub fn miter_limit(mut self, limit: impl Into<f64>) -> Self {
        self.miter_limit = limit.into();
        self
    }
    /// The lengths of the dashes and of the gaps between them, in turns.
    pub fn dash<N: Into<f64>>(mut self, lengths: impl IntoIterator<Item = N>) -> Self {
        self.dash = lengths.into_iter().map(Into::into).collect();
        self
    }
    /// How far into the pattern the line starts. Animate it to make dashes move.
    pub fn dash_phase(mut self, phase: impl Into<f64>) -> Self {
        self.dash_phase = phase.into();
        self
    }
    pub(crate) fn stroke(&self) -> kurbo::Stroke {
        self.resolve(self.width, self.dash_phase)
    }
    pub(crate) fn resolve(&self, width: f64, dash_phase: f64) -> kurbo::Stroke {
        let cap = match self.cap {
            LineCap::Butt => kurbo::Cap::Butt,
            LineCap::Round => kurbo::Cap::Round,
            LineCap::Square => kurbo::Cap::Square,
        };
        let join = match self.join {
            LineJoin::Miter => kurbo::Join::Miter,
            LineJoin::Round => kurbo::Join::Round,
            LineJoin::Bevel => kurbo::Join::Bevel,
        };
        let stroke = kurbo::Stroke::new(width).with_caps(cap).with_join(join).with_miter_limit(self.miter_limit);
        // A pattern without any length would never end.
        let total: f64 = self.dash.iter().sum();
        if total > 0.01 { stroke.with_dashes(dash_phase.rem_euclid(2.0 * total), &self.dash[..]) } else { stroke }
    }
}
macro_rules! stroke_width {
    ($($ty:ty),*) => {$(impl From<$ty> for StrokeStyle {
        fn from(width: $ty) -> Self {
            StrokeStyle().line_width(width)
        }
    })*};
}
stroke_width!(f64, f32, i32);

/// Something whose numbers follow an animation when they change: a [`Shape`], or
/// a view made with `#[animatable]`, whose body then runs for every frame.
pub trait Animatable: Clone + 'static {
    /// The numbers that an animation moves.
    fn animatable_data(&self) -> Vec<f64> {
        Vec::new()
    }
    /// The same with other numbers.
    fn with_animatable_data(&self, _data: &[f64]) -> Self {
        self.clone()
    }
}
/// The type of a field that `#[animatable]` can animate.
pub trait AnimatableValue: Clone {
    #[doc(hidden)]
    fn write(&self, out: &mut Vec<f64>);
    /// Takes as many numbers from the front as it wrote.
    #[doc(hidden)]
    fn read(&self, data: &mut &[f64]) -> Self;
}
fn next(data: &mut &[f64]) -> f64 {
    data.split_off_first().copied().unwrap_or_default()
}
macro_rules! animatable_values {
    ($($ty:ty: |$v:ident| [$($number:expr),*], |$d:ident| $make:expr;)*) => {$(impl AnimatableValue for $ty {
        fn write(&self, out: &mut Vec<f64>) {
            let $v = self;
            out.extend([$($number),*]);
        }
        fn read(&self, $d: &mut &[f64]) -> Self {
            $make
        }
    })*};
}
animatable_values! {
    f64: |v| [*v], |d| next(d);
    f32: |v| [f64::from(*v)], |d| next(d) as f32;
    Vec2: |v| [v.x, v.y], |d| Vec2::new(next(d), next(d));
    Point: |v| [v.x, v.y], |d| Point::new(next(d), next(d));
    Size: |v| [v.width, v.height], |d| Size::new(next(d), next(d));
    Rect: |v| [v.x0, v.y0, v.x1, v.y1], |d| Rect::new(next(d), next(d), next(d), next(d));
    Alignment: |v| [v.0, v.1], |d| Alignment(next(d), next(d));
}
impl AnimatableValue for Color {
    fn write(&self, out: &mut Vec<f64>) {
        out.extend([ColorScheme::Light, ColorScheme::Dark].iter().flat_map(|s| self.resolve(*s)).map(f64::from));
    }
    fn read(&self, data: &mut &[f64]) -> Self {
        let mut side = || Color::rgba(next(data) as f32, next(data) as f32, next(data) as f32, next(data) as f32);
        Color::light_dark(side(), side())
    }
}
impl<T: AnimatableValue> AnimatableValue for Vec<T> {
    fn write(&self, out: &mut Vec<f64>) {
        self.iter().for_each(|v| v.write(out));
    }
    fn read(&self, data: &mut &[f64]) -> Self {
        self.iter().map(|v| v.read(data)).collect()
    }
}

/// An outline that adapts to the rectangle it is given. Every shape is a view.
///
/// Write `#[animatable]` above a shape of your own to have its numbers animate:
///
/// ```ignore
/// #[animatable]
/// struct Wedge { angle: f64 }
/// impl Shape for Wedge {
///     fn path(&self, rect: Rect) -> BezPath { .. }
/// }
/// ```
pub trait Shape: Animatable {
    /// The outline inside a rectangle.
    fn path(&self, rect: Rect) -> BezPath;
    /// The size the shape takes for a proposal; all of it by default.
    fn size_that_fits(&self, proposal: Proposal) -> Size {
        proposal.or_default()
    }
    /// Whether it is drawn the other way round where text starts from the right.
    fn mirrors(&self) -> bool {
        true
    }
    /// The outline moved inwards everywhere.
    fn inset_path(&self, rect: Rect, by: f64) -> BezPath {
        self.path(rect.inset(-by))
    }
    /// The corner radius if it is a rectangle, round or not.
    #[doc(hidden)]
    fn corner(&self, _size: Size) -> Option<f64> {
        None
    }

    /// Fills the shape with a colour, a gradient or a material.
    fn fill(self, fill: impl Into<Fill>) -> ShapeView<Self> {
        ShapeView { shape: self, fill: Some(fill.into()), stroke: None }
    }
    /// Draws the outline, half inside and half outside: `.stroke(.blue, lineWidth: 3)`
    /// or `.stroke(.blue, style: StrokeStyle(lineWidth: 3, dash: [6, 4]))`.
    fn stroke(self, fill: impl Into<Fill>, style: impl Into<StrokeStyle>) -> ShapeView<Self> {
        ShapeView { shape: self, fill: None, stroke: Some((fill.into(), style.into(), false)) }
    }
    /// The same with all of the line inside the shape.
    fn stroke_border(self, fill: impl Into<Fill>, style: impl Into<StrokeStyle>) -> ShapeView<Self> {
        ShapeView { shape: self, fill: None, stroke: Some((fill.into(), style.into(), true)) }
    }
    /// The part of the outline between two fractions of its length.
    fn trim(self, from: impl Into<f64>, to: impl Into<f64>) -> Trimmed<Self> {
        Trimmed { shape: self, from: from.into(), to: to.into() }
    }
    /// The same shape, smaller by this much on all sides.
    fn inset(self, by: impl Into<f64>) -> Inset<Self> {
        Inset { shape: self, by: by.into() }
    }
}

impl<S: Shape> Dynamic for S {}
impl<S: Shape> View for S {
    fn body(self) -> impl View {
        Never
    }
    fn build(self, cx: &mut BuildCx) {
        let fill = cx.env.foreground.clone().unwrap_or(Fill::Color(Color::PRIMARY));
        ShapeView { shape: self, fill: Some(fill), stroke: None }.build(cx);
    }
}

/// A shape that fills its frame.
#[derive(Clone, Copy)]
pub struct Rectangle {}
/// See [`struct@Rectangle`].
#[allow(non_snake_case)]
pub fn Rectangle() -> Rectangle {
    Rectangle {}
}
impl Animatable for Rectangle {}
impl Shape for Rectangle {
    fn mirrors(&self) -> bool {
        false
    }
    /// The outline inside a rectangle.
    fn path(&self, rect: Rect) -> BezPath {
        rect.to_path(0.1)
    }
    fn corner(&self, _: Size) -> Option<f64> {
        Some(0.0)
    }
}

/// A rectangle with iOS's continuous corners.
#[derive(Clone, Copy)]
pub struct RoundedRectangle {
    radius: f64,
}
/// In `ui!`: `RoundedRectangle(cornerRadius: 12)`.
#[allow(non_snake_case)]
pub fn RoundedRectangle(corner_radius: impl Into<f64>) -> RoundedRectangle {
    RoundedRectangle { radius: corner_radius.into() }
}
impl RoundedRectangle {
    pub(crate) fn radius(&self) -> f64 {
        self.radius
    }
}
impl Animatable for RoundedRectangle {
    /// The numbers that an animation moves.
    fn animatable_data(&self) -> Vec<f64> {
        vec![self.radius]
    }
    fn with_animatable_data(&self, data: &[f64]) -> Self {
        RoundedRectangle { radius: data[0] }
    }
}
impl Shape for RoundedRectangle {
    fn mirrors(&self) -> bool {
        false
    }
    /// The outline inside a rectangle.
    fn path(&self, rect: Rect) -> BezPath {
        smooth_rect(rect, [self.radius; 4])
    }
    fn inset_path(&self, rect: Rect, by: f64) -> BezPath {
        smooth_rect(rect.inset(-by), [(self.radius - by).max(0.0); 4])
    }
    fn corner(&self, size: Size) -> Option<f64> {
        Some(self.radius.min(size.width.min(size.height) / 2.0))
    }
}

/// A rectangle whose corners differ.
#[derive(Clone, Copy)]
pub struct UnevenRoundedRectangle {
    /// Clockwise from the top left.
    radii: [f64; 4],
}
/// `UnevenRoundedRectangle(topLeadingRadius: 20, topTrailingRadius: 20)` in
/// `ui!`. Corners that are not named are square.
#[allow(non_snake_case)]
pub fn UnevenRoundedRectangle() -> UnevenRoundedRectangle {
    UnevenRoundedRectangle { radii: [0.0; 4] }
}
impl UnevenRoundedRectangle {
    /// The corner where text starts.
    pub fn top_leading_radius(mut self, radius: impl Into<f64>) -> Self {
        self.radii[0] = radius.into();
        self
    }
    /// The corner at the end of the first line.
    pub fn top_trailing_radius(mut self, radius: impl Into<f64>) -> Self {
        self.radii[1] = radius.into();
        self
    }
    /// The corner at the end of the last line.
    pub fn bottom_trailing_radius(mut self, radius: impl Into<f64>) -> Self {
        self.radii[2] = radius.into();
        self
    }
    /// The corner where the last line starts.
    pub fn bottom_leading_radius(mut self, radius: impl Into<f64>) -> Self {
        self.radii[3] = radius.into();
        self
    }
}
impl Animatable for UnevenRoundedRectangle {
    /// The numbers that an animation moves.
    fn animatable_data(&self) -> Vec<f64> {
        self.radii.to_vec()
    }
    fn with_animatable_data(&self, data: &[f64]) -> Self {
        UnevenRoundedRectangle { radii: std::array::from_fn(|i| data[i]) }
    }
}
impl Shape for UnevenRoundedRectangle {
    /// The outline inside a rectangle.
    fn path(&self, rect: Rect) -> BezPath {
        smooth_rect(rect, self.radii)
    }
    fn inset_path(&self, rect: Rect, by: f64) -> BezPath {
        smooth_rect(rect.inset(-by), self.radii.map(|r| (r - by).max(0.0)))
    }
}

/// Corners start curving earlier than a circular arc would, which is what gives
/// iOS shapes their softer look. Radii run clockwise from the top left. The
/// numbers are those of Apple's own curve, for a radius of 1.
pub(crate) fn smooth_rect(r: Rect, radii: [f64; 4]) -> BezPath {
    let (across, down) = (r.width() / 2.0, r.height() / 2.0);
    let mut path = BezPath::new();
    let corners = [
        (Point::new(r.x0, r.y0), Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0)),
        (Point::new(r.x1, r.y0), Vec2::new(-1.0, 0.0), Vec2::new(0.0, 1.0)),
        (Point::new(r.x1, r.y1), Vec2::new(0.0, -1.0), Vec2::new(-1.0, 0.0)),
        (Point::new(r.x0, r.y1), Vec2::new(1.0, 0.0), Vec2::new(0.0, -1.0)),
    ];
    for (i, (corner, incoming, outgoing)) in corners.into_iter().enumerate() {
        let radius = radii[i].clamp(0.0, across.min(down));
        // On short sides the curve starts later, down to that of a capsule.
        let along = |side: Vec2, v: f64| side * (v * radius).min(if side.x == 0.0 { down } else { across });
        let near = |a: f64, b: f64| corner + incoming * (a * radius) + outgoing * (b * radius);
        let start = corner + along(incoming, 1.528_665);
        if i == 0 {
            path.move_to(start)
        } else {
            path.line_to(start)
        }
        if radius > 0.0 {
            path.curve_to(corner + along(incoming, 1.088_493), corner + along(incoming, 0.868_407), near(0.631_494, 0.074_911));
            path.curve_to(near(0.372_824, 0.169_06), near(0.169_06, 0.372_824), near(0.074_911, 0.631_494));
            path.curve_to(corner + along(outgoing, 0.868_407), corner + along(outgoing, 1.088_493), corner + along(outgoing, 1.528_665));
        }
    }
    path.close_path();
    path
}

/// A rectangle with round ends, which start to curve early too.
pub(crate) fn capsule(r: Rect) -> BezPath {
    let (long, short) = (r.width().max(r.height()), r.width().min(r.height()));
    // A square one is a circle.
    if long < short * 1.05 { r.to_rounded_rect(short / 2.0).to_path(0.05) } else { smooth_rect(r, [short / 2.0; 4]) }
}

/// As large as fits into its frame.
#[derive(Clone, Copy)]
pub struct Circle {}
/// See [`struct@Circle`].
#[allow(non_snake_case)]
pub fn Circle() -> Circle {
    Circle {}
}
impl Animatable for Circle {}
impl Shape for Circle {
    fn mirrors(&self) -> bool {
        false
    }
    /// The outline inside a rectangle.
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

/// A rectangle whose short sides are half circles.
#[derive(Clone, Copy)]
pub struct Capsule {}
/// See [`struct@Capsule`].
#[allow(non_snake_case)]
pub fn Capsule() -> Capsule {
    Capsule {}
}
impl Animatable for Capsule {}
impl Shape for Capsule {
    fn mirrors(&self) -> bool {
        false
    }
    fn corner(&self, size: Size) -> Option<f64> {
        Some(size.width.min(size.height) / 2.0)
    }
    /// The outline inside a rectangle.
    fn path(&self, rect: Rect) -> BezPath {
        capsule(rect)
    }
}

/// A circle that is stretched to its frame.
#[derive(Clone, Copy)]
pub struct Ellipse {}
/// See [`struct@Ellipse`].
#[allow(non_snake_case)]
pub fn Ellipse() -> Ellipse {
    Ellipse {}
}
impl Animatable for Ellipse {}
impl Shape for Ellipse {
    fn mirrors(&self) -> bool {
        false
    }
    /// The outline inside a rectangle.
    fn path(&self, rect: Rect) -> BezPath {
        kurbo::Ellipse::from_rect(rect).to_path(0.05)
    }
}

/// A shape drawn by a closure.
#[derive(Clone)]
pub struct Path {
    draw: Rc<dyn Fn(Rect) -> BezPath>,
}
/// A shape from a function that draws its outline into a rectangle.
#[allow(non_snake_case)]
pub fn Path(draw: impl Fn(Rect) -> BezPath + 'static) -> Path {
    Path { draw: Rc::new(draw) }
}
impl Animatable for Path {}
impl Shape for Path {
    /// The outline inside a rectangle.
    fn path(&self, rect: Rect) -> BezPath {
        (self.draw)(rect)
    }
}

/// A part of a shape's outline, made by `.trim(..)`.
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
    /// The outline inside a rectangle.
    fn path(&self, rect: Rect) -> BezPath {
        trim_path(&self.shape.path(rect), self.from, self.to)
    }
    fn size_that_fits(&self, p: Proposal) -> Size {
        self.shape.size_that_fits(p)
    }
}
impl<S: Shape> Animatable for Trimmed<S> {
    /// The numbers that an animation moves.
    fn animatable_data(&self) -> Vec<f64> {
        [&[self.from, self.to][..], &self.shape.animatable_data()].concat()
    }
    fn with_animatable_data(&self, data: &[f64]) -> Self {
        Trimmed { shape: self.shape.with_animatable_data(&data[2..]), from: data[0], to: data[1] }
    }
}

/// A shape that keeps away from the edges of its frame.
#[derive(Clone)]
pub struct Inset<S> {
    shape: S,
    by: f64,
}
impl<S: Shape> Shape for Inset<S> {
    /// The outline inside a rectangle.
    fn path(&self, rect: Rect) -> BezPath {
        self.shape.inset_path(rect, self.by)
    }
    fn inset_path(&self, rect: Rect, by: f64) -> BezPath {
        self.shape.inset_path(rect, self.by + by)
    }
    fn size_that_fits(&self, p: Proposal) -> Size {
        self.shape.size_that_fits(p)
    }
}
impl<S: Shape> Animatable for Inset<S> {
    /// The numbers that an animation moves.
    fn animatable_data(&self) -> Vec<f64> {
        [&[self.by][..], &self.shape.animatable_data()].concat()
    }
    fn with_animatable_data(&self, data: &[f64]) -> Self {
        Inset { shape: self.shape.with_animatable_data(&data[1..]), by: data[0] }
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
    /// The last one says whether the line stays inside.
    stroke: Option<(Fill, StrokeStyle, bool)>,
}
primitive!([S: Shape] ShapeView<S>, |this, cx| {
    let scheme = cx.env.look();
    cx.push(
        ShapeEl {
            shape: this.shape,
            fill: this.fill.map(|f| Paint::new(&f, scheme)),
            stroke: this.stroke.map(|(f, style, inside)| (Paint::new(&f, scheme), style, inside)),
        },
        vec![],
    );
});

/// The outline of a shape for a place where text may start from the right.
pub(crate) fn on_screen(shape: &impl Shape, bounds: Rect, rtl: bool) -> BezPath {
    turned(shape, shape.path(bounds), bounds, rtl)
}
fn turned(shape: &impl Shape, path: BezPath, bounds: Rect, rtl: bool) -> BezPath {
    if rtl && shape.mirrors() { Affine::new([-1.0, 0.0, 0.0, 1.0, bounds.x0 + bounds.x1, 0.0]) * path } else { path }
}

struct ShapeEl<S> {
    shape: S,
    fill: Option<Paint>,
    stroke: Option<(Paint, StrokeStyle, bool)>,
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
        if let Some((paint, style, _)) = &self.stroke {
            out.extend([style.width, style.dash_phase]);
            paint.animatable(out);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let bounds = cx.bounds();
        let data = std::mem::take(&mut cx.data);
        let (own, paint) = data.split_at(self.shape.animatable_data().len());
        let shape = if own.is_empty() { self.shape.clone() } else { self.shape.with_animatable_data(own) };
        if let Some(f) = &self.fill {
            f.fill(cx, on_screen(&shape, bounds, n.rtl), bounds, paint);
        } else if let Some((s, style, inside)) = &self.stroke {
            let path = turned(&shape, if *inside { shape.inset_path(bounds, paint[0] / 2.0) } else { shape.path(bounds) }, bounds, n.rtl);
            cx.stroke_styled(path, style.resolve(paint[0], paint[1]), s.brush(bounds, &paint[2..]));
        }
    }
    fn silhouette(&self, n: &Node, size: Size) -> Option<f64> {
        let fills = self.fill.as_ref().is_some_and(Paint::is_opaque) && n.frame.size() == size;
        self.shape.corner(size).filter(|_| fills)
    }
    fn is_opaque(&self) -> bool {
        self.fill.is_some()
    }
}

impl Color {
    /// From a little lighter at the top to the colour itself: `.blue.gradient` in
    /// `ui!`, for `.fill(..)`, `.foregroundStyle(..)` and `.background(..)`.
    pub fn gradient(self) -> LinearGradient {
        // Measured with the system's colours: bright parts change less.
        let lighter = |v: f32| if v >= 0.98 { 1.0 } else { v + (1.0 - v) * (0.196 + 0.14 * v + 0.137 * v * v) };
        let ends = |c: [f32; 4]| {
            // White has nowhere to go, and ends darker instead.
            let white = c[..3].iter().all(|v| *v >= 0.98);
            let end = if white { [0.9, 0.9, 0.9, c[3]] } else { c };
            (Color::rgba(lighter(c[0]), lighter(c[1]), lighter(c[2]), c[3]), Color::rgba(end[0], end[1], end[2], end[3]))
        };
        let (light, dark) = (ends(self.resolve(ColorScheme::Light)), ends(self.resolve(ColorScheme::Dark)));
        LinearGradient([Color::light_dark(light.0, dark.0), Color::light_dark(light.1, dark.1)], Alignment::TOP, Alignment::BOTTOM)
    }
}

// Colours are views that fill the space they are offered.
primitive!([] Color, |this, cx| {
    let paint = Paint::new(&Fill::Color(this), cx.env.look());
    cx.push(FillEl { paint, spills: cx.env.fills_edges }, vec![]);
});

/// Colours blended along a line.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    colors: Gradient,
    start: UnitPoint,
    end: UnitPoint,
}
/// In `ui!`: `LinearGradient(colors: [.pink, .purple], startPoint: .leading, endPoint:
/// .trailing)`.
#[allow(non_snake_case)]
pub fn LinearGradient(colors: impl Into<Gradient>, start_point: UnitPoint, end_point: UnitPoint) -> LinearGradient {
    LinearGradient { colors: colors.into(), start: start_point, end: end_point }
}
/// Colours blended outwards from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct RadialGradient {
    colors: Gradient,
    center: UnitPoint,
    start_radius: f64,
    end_radius: f64,
}
/// In `ui!`: `RadialGradient(colors: [.white, .blue], center: .center, startRadius: 0,
/// endRadius: 100)`.
#[allow(non_snake_case)]
pub fn RadialGradient(colors: impl Into<Gradient>, center: UnitPoint, start_radius: impl Into<f64>, end_radius: impl Into<f64>) -> RadialGradient {
    RadialGradient { colors: colors.into(), center, start_radius: start_radius.into(), end_radius: end_radius.into() }
}
/// Colours blended around a point, clockwise from three o'clock.
#[derive(Clone, Debug, PartialEq)]
pub struct AngularGradient {
    colors: Gradient,
    center: UnitPoint,
    start_angle: f64,
    end_angle: f64,
}
/// A whole turn. For a part of one, in `ui!`:
/// `AngularGradient(colors: [..], center: .center, startAngle: .degrees(0), endAngle: .degrees(90))`.
#[allow(non_snake_case)]
pub fn AngularGradient(colors: impl Into<Gradient>, center: UnitPoint) -> AngularGradient {
    AngularGradient { colors: colors.into(), center, start_angle: 0.0, end_angle: 360.0 }
}
impl AngularGradient {
    /// Where the first colour is, in degrees.
    pub fn start_angle(mut self, degrees: impl Into<f64>) -> Self {
        self.start_angle = degrees.into();
        self
    }
    /// Where the last colour is, in degrees.
    pub fn end_angle(mut self, degrees: impl Into<f64>) -> Self {
        self.end_angle = degrees.into();
        self
    }
    /// Turns the whole gradient.
    pub fn angle(mut self, degrees: impl Into<f64>) -> Self {
        let degrees = degrees.into();
        (self.start_angle, self.end_angle) = (degrees, degrees + 360.0);
        self
    }
}
macro_rules! fill_views {
    ($($ty:ident),*) => {$(primitive!([] $ty, |this, cx| {
        let paint = Paint::new(&this.into(), cx.env.look());
        cx.push(FillEl { paint, spills: cx.env.fills_edges }, vec![]);
    });)*};
}
fill_views!(LinearGradient, RadialGradient, AngularGradient, Material);

/// A blur of what is behind it, for backgrounds: `.background(.regularMaterial)`
/// or `.background(.thinMaterial, in: .rect(cornerRadius: 20))`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    UltraThin,
    Thin,
    Regular,
    Thick,
    UltraThick,
    /// That of toolbars before Liquid Glass.
    Bar,
}
impl Material {
    pub const ULTRA_THIN_MATERIAL: Self = Self::UltraThin;
    pub const THIN_MATERIAL: Self = Self::Thin;
    pub const REGULAR_MATERIAL: Self = Self::Regular;
    pub const THICK_MATERIAL: Self = Self::Thick;
    pub const ULTRA_THICK_MATERIAL: Self = Self::UltraThick;
    pub const BAR_MATERIAL: Self = Self::Bar;

    /// Measured over greys and pure colours on iOS 27.3.
    fn frost(self, scheme: ColorScheme, opaque: bool) -> crate::scene::Frost {
        let light = scheme == ColorScheme::Light;
        let (greys, chroma) = match (self, light) {
            (Self::UltraThin, true) => ([0.345, 0.51, 0.667, 0.82, 0.96], 0.55),
            (Self::Thin, true) => ([0.555, 0.684, 0.786, 0.873, 0.959], 0.544),
            (Self::Regular, true) => ([0.775, 0.818, 0.88, 0.935, 0.963], 0.38),
            (Self::Thick | Self::UltraThick, true) => ([0.915, 0.926, 0.95, 0.966, 0.962], 0.18),
            (Self::Bar, true) => ([0.701, 0.826, 0.94, 1.0, 0.972], 0.28),
            (Self::UltraThin, false) => ([0.121, 0.25, 0.391, 0.536, 0.693], 0.545),
            (Self::Thin, false) => ([0.12, 0.214, 0.296, 0.382, 0.488], 0.535),
            (Self::Regular, false) => ([0.122, 0.208, 0.251, 0.278, 0.325], 0.38),
            (Self::Thick | Self::UltraThick, false) => ([0.122, 0.154, 0.166, 0.162, 0.146], 0.184),
            (Self::Bar, false) => ([0.075, 0.234, 0.293, 0.313, 0.344], 0.505),
        };
        if opaque {
            return crate::scene::Frost { greys: [if light { 0.96 } else { 0.122 }; 5], chroma: 0.0 };
        }
        crate::scene::Frost { greys, chroma }
    }
}

/// The pane that the sidebar of an iPad is on.
pub(crate) fn sidebar_frost(look: Appearance) -> crate::scene::Frost {
    let (greys, chroma) = match look.scheme {
        ColorScheme::Light => ([0.64, 0.71, 0.779, 0.848, 0.917], 1.06),
        ColorScheme::Dark => ([0.114, 0.21, 0.306, 0.402, 0.498], 0.8),
    };
    if look.reduce_transparency { Material::Regular.frost(look.scheme, true) } else { crate::scene::Frost { greys, chroma } }
}

/// Whether a view is nothing but a colour or the like, which backgrounds have
/// reach to the edges of the screen.
pub(crate) fn is_fill(view: &dyn std::any::Any) -> bool {
    view.is::<Color>() || view.is::<LinearGradient>() || view.is::<RadialGradient>() || view.is::<AngularGradient>() || view.is::<Material>()
}
struct FillEl {
    paint: Paint,
    /// Goes on under what is at the edges of the screen.
    spills: bool,
}
impl Element for FillEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        if !self.spills {
            return;
        }
        let o = cx.overflow(size, Edge::ALL);
        n.frame = Rect::new(n.frame.x0 - o.x0, n.frame.y0 - o.y0, n.frame.x1 + o.x1, n.frame.y1 + o.y1);
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        self.paint.animatable(out);
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let (bounds, data) = (cx.bounds(), std::mem::take(&mut cx.data));
        match self.paint.kind {
            PaintKind::Solid => cx.fill_rect(bounds, std::array::from_fn(|i| data[i] as f32)),
            _ => self.paint.fill(cx, bounds.to_path(0.1), bounds, &data),
        }
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn silhouette(&self, n: &Node, size: Size) -> Option<f64> {
        (self.paint.is_opaque() && n.frame.size() == size).then_some(0.0)
    }
}
