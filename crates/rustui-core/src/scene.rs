//! The display list handed to a renderer. Coordinates are in points.

use crate::text::GlyphRun;
use kurbo::{Affine, BezPath, Point, Rect};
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
        width: f64,
        brush: Brush,
        transform: Affine,
    },
    Glyphs {
        run: Rc<GlyphRun>,
        color: [f32; 4],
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
    /// Blurs what is under a bar and washes it out.
    ScrollEdge {
        rect: Rect,
        /// The page's background.
        color: [f32; 4],
        transform: Affine,
    },
}

/// How glass changes the colours behind it. Measured from iOS 27.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassTone {
    #[default]
    Light,
    Dark,
    /// Barely changes them, in either appearance.
    Clear,
    /// Only bends them, like the lens over a control being dragged.
    Lens,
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
