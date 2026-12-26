//! The display list handed to a renderer. Coordinates are in points.

use crate::text::GlyphRun;
use kurbo::{Affine, BezPath, Point, Rect, Size, Stroke, Vec2};
use peniko::{Brush, ImageData};
use std::rc::Rc;

#[derive(Clone)]
pub enum DrawOp {
    Fill {
        path: BezPath,
        brush: Brush,
        transform: Affine,
    },
    FillRect {
        rect: Rect,
        color: [f32; 4],
        transform: Affine,
    },
    Stroke {
        path: BezPath,
        style: Stroke,
        brush: Brush,
        transform: Affine,
    },
    Glyphs {
        run: Rc<GlyphRun>,
        color: [f32; 4],
        /// Goes before the colour, which is then its first one. It is laid out where
        /// the glyphs are.
        gradient: Option<Rc<Brush>>,
        transform: Affine,
    },
    Shadow {
        rect: Rect,
        radius: f64,
        blur: f64,
        color: [f32; 4],
        transform: Affine,
    },
    Image {
        image: ImageData,
        rect: Rect,
        /// Its pixels stay squares when it is shown larger.
        sharp: bool,
        transform: Affine,
    },
    PushClip {
        path: BezPath,
        transform: Affine,
    },
    PushOpacity(f32),
    /// Ends the innermost clip or opacity layer.
    Pop,
    /// Liquid Glass over everything drawn so far.
    Glass(Rc<GlassLayer>),
    /// A lens over everything drawn so far. `content` is seen only through it.
    Lens {
        lens: Lens,
        content: Rc<Vec<DrawOp>>,
    },
    /// Drawn as one picture, which is then changed.
    Group {
        effect: Effect,
        content: Rc<Vec<DrawOp>>,
    },
    /// An area that shows a blur of everything drawn so far.
    Material {
        path: BezPath,
        material: Frost,
        transform: Affine,
    },
    /// A hole that shows a view of the system, which is behind the window's
    /// picture. In a group it only leaves room for one.
    Native {
        /// Which view, for the shell.
        id: u64,
        size: Size,
        transform: Affine,
        /// What glass over it shows instead.
        backdrop: [f32; 4],
    },
    /// Something the renderer drew before, by its number. Only it makes these.
    #[doc(hidden)]
    Texture {
        id: u64,
        area: Rect,
    },
    /// Blurs what is under a bar and washes it out.
    ScrollEdge {
        rect: Rect,
        /// The page's background.
        color: [f32; 4],
        /// Fades instead of ending at a line.
        soft: bool,
        /// At the bottom of the screen instead of the top.
        bottom: bool,
        transform: Affine,
    },
}

impl DrawOp {
    /// The same drawing somewhere else in the window.
    pub(crate) fn transformed(&self, by: Affine) -> DrawOp {
        let mut op = self.clone();
        match &mut op {
            DrawOp::Fill { transform, .. }
            | DrawOp::FillRect { transform, .. }
            | DrawOp::Stroke { transform, .. }
            | DrawOp::Glyphs { transform, .. }
            | DrawOp::Shadow { transform, .. }
            | DrawOp::Image { transform, .. }
            | DrawOp::PushClip { transform, .. }
            | DrawOp::Material { transform, .. }
            | DrawOp::Native { transform, .. }
            | DrawOp::ScrollEdge { transform, .. } => *transform = by * *transform,
            DrawOp::Group { effect, content } => {
                *content = moved(content, by);
                effect.transform(by);
            }
            DrawOp::Glass(layer) => Rc::make_mut(layer).shapes.iter_mut().for_each(|s| s.transform = by * s.transform),
            DrawOp::Lens { lens, content } => {
                lens.transform = by * lens.transform;
                *content = moved(content, by);
            }
            DrawOp::PushOpacity(_) | DrawOp::Pop | DrawOp::Texture { .. } => {}
        }
        op
    }
}

fn moved(ops: &[DrawOp], by: Affine) -> Rc<Vec<DrawOp>> {
    Rc::new(ops.iter().map(|op| op.transformed(by)).collect())
}

/// What [`DrawOp::Group`] does to a picture. Lengths are in the window's points.
#[derive(Clone)]
pub enum Effect {
    /// Nothing, except that blend modes inside do not see what is outside.
    Isolate,
    /// With this standard deviation.
    Blur(f64),
    /// Puts a shadow of the picture beneath it.
    Shadow {
        color: [f32; 4],
        blur: f64,
        offset: Vec2,
    },
    Blend(peniko::BlendMode),
    /// Keeps the picture where these are opaque.
    Mask(Rc<Vec<DrawOp>>),
    Color(ColorMatrix),
    /// Maps places in the window as a projection does: rows of a 3 by 3 matrix.
    Project([f64; 9]),
}
/// The area that all of these are drawn in, in points.
pub fn all_bounds(ops: &[DrawOp]) -> Rect {
    // What a clip leaves of what is in it.
    let mut clips: Vec<Rect> = Vec::new();
    let mut all: Option<Rect> = None;
    let whole = Rect::new(-1e6, -1e6, 1e6, 1e6);
    for op in ops {
        let clip = clips.last().copied().unwrap_or(whole);
        match op {
            DrawOp::PushClip { path, transform } => clips.push(clip.intersect(transform.transform_rect_bbox(path.control_box()))),
            DrawOp::PushOpacity(_) => clips.push(clip),
            DrawOp::Pop => _ = clips.pop(),
            op => {
                let r = bounds(op).intersect(clip);
                if r.area() > 0.0 {
                    all = Some(all.map_or(r, |a| a.union(r)));
                }
            }
        }
    }
    all.unwrap_or_default()
}
/// The area that something is drawn in, in points.
pub fn bounds(op: &DrawOp) -> Rect {
    match op {
        DrawOp::Fill { path, transform, .. } | DrawOp::Material { path, transform, .. } => transform.transform_rect_bbox(path.control_box()),
        DrawOp::FillRect { rect, transform, .. } | DrawOp::Image { rect, transform, .. } | DrawOp::ScrollEdge { rect, transform, .. } => {
            transform.transform_rect_bbox(*rect)
        }
        // Corners and square ends reach further than half the width.
        DrawOp::Stroke { path, style, transform, .. } => transform.transform_rect_bbox(path.control_box().inflate(style.width * 2.0, style.width * 2.0)),
        DrawOp::Glyphs { run, transform, .. } => {
            let size = f64::from(run.size);
            let spots = run.glyphs.iter().map(|g| Rect::new(g.x.into(), g.y.into(), g.x.into(), g.y.into()));
            let line = spots.reduce(|a, b| a.union(b)).unwrap_or_default();
            transform.transform_rect_bbox(Rect::new(line.x0 - size * 0.3, line.y0 - size, line.x1 + size * 1.3, line.y1 + size * 0.4))
        }
        DrawOp::Shadow { rect, blur, transform, .. } => transform.transform_rect_bbox(rect.inflate(*blur * 1.5, *blur * 1.5)),
        DrawOp::Glass(layer) => layer.bounds(),
        DrawOp::Lens { lens, .. } => lens.bounds(),
        DrawOp::Native { size, transform, .. } => transform.transform_rect_bbox(size.to_rect()),
        DrawOp::Texture { area, .. } => *area,
        DrawOp::Group { effect, content } => {
            let r = all_bounds(content);
            match effect {
                Effect::Isolate | Effect::Blend(_) | Effect::Color(_) => r,
                Effect::Blur(blur) => r.inflate(blur * 3.0, blur * 3.0),
                Effect::Shadow { blur, offset, .. } => r.union((r + *offset).inflate(blur * 3.0, blur * 3.0)),
                Effect::Mask(mask) => r.intersect(all_bounds(mask)),
                Effect::Project(m) => {
                    let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].map(|(x, y)| {
                        // Behind the eye it goes on for ever.
                        let w = (m[6] * x + m[7] * y + m[8]).max(1e-3);
                        ((m[0] * x + m[1] * y + m[2]) / w, (m[3] * x + m[4] * y + m[5]) / w)
                    });
                    let first = Rect::from_points(corners[0], corners[1]);
                    first.union(Rect::from_points(corners[2], corners[3]))
                }
            }
        }
        DrawOp::PushClip { .. } | DrawOp::PushOpacity(_) | DrawOp::Pop => Rect::ZERO,
    }
}

impl Effect {
    fn transform(&mut self, by: Affine) {
        let scale = crate::element::scale_of(by);
        match self {
            Effect::Blur(blur) => *blur *= scale,
            Effect::Shadow { blur, offset, .. } => {
                *blur *= scale;
                *offset = (by * offset.to_point()) - (by * Point::ZERO);
            }
            Effect::Mask(ops) => *ops = moved(ops, by),
            Effect::Project(m) => *m = multiply(&multiply(&projection(by), m), &projection(by.inverse())),
            Effect::Isolate | Effect::Blend(_) | Effect::Color(_) => {}
        }
    }
}
/// An affine transform as a projection.
pub(crate) fn projection(t: Affine) -> [f64; 9] {
    let c = t.as_coeffs();
    [c[0], c[2], c[4], c[1], c[3], c[5], 0.0, 0.0, 1.0]
}
pub(crate) fn multiply(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    std::array::from_fn(|i| (0..3).map(|k| a[i / 3 * 3 + k] * b[k * 3 + i % 3]).sum())
}
/// Red, green and blue of a colour as sums of what they were, each with a
/// constant at the end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorMatrix(pub [[f32; 4]; 3]);

/// The kind of a [`DrawOp::Material`]: how colours come through it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frost {
    /// The brightness it gives to greys of brightness 0, ¼, ½, ¾ and 1.
    pub greys: [f32; 5],
    /// How much of the difference between a colour and its brightness is left.
    pub chroma: f32,
}
impl Frost {
    /// What an even colour behind it looks like.
    pub fn over(&self, c: [f32; 3]) -> [f32; 3] {
        let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let at = (y * 4.0).clamp(0.0, 3.999);
        let (i, share) = (at as usize, at.fract());
        let grey = self.greys[i] + (self.greys[i + 1] - self.greys[i]) * share;
        c.map(|v| (grey + self.chroma * (v - y)).clamp(0.0, 1.0))
    }
}

/// How glass changes the colours behind it. Measured from iOS 27.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassTone {
    #[default]
    Light,
    Dark,
    /// Barely changes them, in either appearance.
    Clear,
}

/// A drop of clear glass over a control that a finger is moving.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// A capsule.
    pub rect: Rect,
    /// Placement in the window. Scales must be the same on both axes.
    pub transform: Affine,
    /// From 0, which shows nothing, to 1.
    pub strength: f32,
    /// Whether the rim splits light into colours. Small knobs do not.
    pub prism: bool,
}
impl Lens {
    /// The window area the lens and its shadow draw in.
    pub fn bounds(&self) -> Rect {
        self.transform.transform_rect_bbox(self.rect).inflate(20.0, 24.0)
    }
}

/// One or more pieces of glass that flow into each other when close.
#[derive(Clone, Debug, PartialEq)]
pub struct GlassLayer {
    /// At most [`GlassLayer::MAX_SHAPES`]; the renderer ignores the rest.
    pub shapes: Vec<GlassShape>,
    /// Distance at which shapes begin to merge.
    pub blend: f64,
    pub tone: GlassTone,
    /// How much of the sharp picture remains, from 0 to 1. The rest is a wide blur.
    pub clarity: f32,
    /// How strongly the rim bends what is behind it; 1 is ordinary glass.
    pub refraction: f32,
    /// Opacity of the shadow, from 0 to 1.
    pub shadow: f32,
    /// Added brightness while the control is touched, from 0 to 1.
    pub light: f32,
    /// A darker capsule that marks a selection, in the first shape's
    /// coordinates, and how visible it is.
    pub mark: Option<(Rect, f32)>,
    /// Sheets let as much through as small pieces of glass.
    pub sheet: bool,
    pub opacity: f32,
}
impl GlassLayer {
    pub const MAX_SHAPES: usize = 8;

    /// The window area the glass and its shadow draw in.
    pub fn bounds(&self) -> Rect {
        let all = self.shapes.iter().map(|s| s.transform.transform_rect_bbox(s.rect)).reduce(|a, b| a.union(b));
        all.unwrap_or_default().inflate(24.0, 24.0 + 32.0 * f64::from(self.shadow > 0.0))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GlassShape {
    pub rect: Rect,
    /// Corner radius; half the height or more makes a capsule.
    pub radius: f64,
    /// The radii from the top left, clockwise, where they are not all the same.
    pub corners: Option<[f64; 4]>,
    /// Placement in the window. Scales must be the same on both axes.
    pub transform: Affine,
    /// Colours the glass, like stained glass. Transparent for none.
    pub tint: [f32; 4],
    /// Brightness of the glow under a finger, from 0 to 1.
    pub glow: f32,
    /// The finger, in the shape's coordinates.
    pub glow_at: Point,
}

#[derive(Default, Clone)]
pub struct Scene {
    pub ops: Vec<DrawOp>,
}
