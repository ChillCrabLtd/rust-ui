//! Effects on a view as a whole: blur, colours, blending, masks and depth.

use super::modifiers::ElementExt;
use crate::element::*;
use crate::geometry::*;
use crate::scene::{ColorMatrix, Effect, multiply, projection};
use crate::style::Color;
use crate::view::{View, primitive};
use peniko::{Compose, Mix};

/// How a view's colours mix with those behind it, for [`ViewExt::blend_mode`](super::ViewExt::blend_mode).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    SoftLight,
    HardLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    PlusLighter,
    /// Shows only where there is something behind.
    SourceAtop,
    /// Goes behind what is there.
    DestinationOver,
    /// Cuts a hole into what is behind.
    DestinationOut,
}
impl BlendMode {
    pub const NORMAL: Self = Self::Normal;
    pub const MULTIPLY: Self = Self::Multiply;
    pub const SCREEN: Self = Self::Screen;
    pub const OVERLAY: Self = Self::Overlay;
    pub const DARKEN: Self = Self::Darken;
    pub const LIGHTEN: Self = Self::Lighten;
    pub const COLOR_DODGE: Self = Self::ColorDodge;
    pub const COLOR_BURN: Self = Self::ColorBurn;
    pub const SOFT_LIGHT: Self = Self::SoftLight;
    pub const HARD_LIGHT: Self = Self::HardLight;
    pub const DIFFERENCE: Self = Self::Difference;
    pub const EXCLUSION: Self = Self::Exclusion;
    pub const HUE: Self = Self::Hue;
    pub const SATURATION: Self = Self::Saturation;
    pub const COLOR: Self = Self::Color;
    pub const LUMINOSITY: Self = Self::Luminosity;
    pub const PLUS_LIGHTER: Self = Self::PlusLighter;
    pub const SOURCE_ATOP: Self = Self::SourceAtop;
    pub const DESTINATION_OVER: Self = Self::DestinationOver;
    pub const DESTINATION_OUT: Self = Self::DestinationOut;

    pub(crate) fn resolve(self) -> peniko::BlendMode {
        let (mix, compose) = match self {
            Self::Normal => (Mix::Normal, Compose::SrcOver),
            Self::Multiply => (Mix::Multiply, Compose::SrcOver),
            Self::Screen => (Mix::Screen, Compose::SrcOver),
            Self::Overlay => (Mix::Overlay, Compose::SrcOver),
            Self::Darken => (Mix::Darken, Compose::SrcOver),
            Self::Lighten => (Mix::Lighten, Compose::SrcOver),
            Self::ColorDodge => (Mix::ColorDodge, Compose::SrcOver),
            Self::ColorBurn => (Mix::ColorBurn, Compose::SrcOver),
            Self::SoftLight => (Mix::SoftLight, Compose::SrcOver),
            Self::HardLight => (Mix::HardLight, Compose::SrcOver),
            Self::Difference => (Mix::Difference, Compose::SrcOver),
            Self::Exclusion => (Mix::Exclusion, Compose::SrcOver),
            Self::Hue => (Mix::Hue, Compose::SrcOver),
            Self::Saturation => (Mix::Saturation, Compose::SrcOver),
            Self::Color => (Mix::Color, Compose::SrcOver),
            Self::Luminosity => (Mix::Luminosity, Compose::SrcOver),
            Self::PlusLighter => (Mix::Normal, Compose::PlusLighter),
            Self::SourceAtop => (Mix::Normal, Compose::SrcAtop),
            Self::DestinationOver => (Mix::Normal, Compose::DestOver),
            Self::DestinationOut => (Mix::Normal, Compose::DestOut),
        };
        peniko::BlendMode::new(mix, compose)
    }
}

/// A change to the colours of a view, with a number that can animate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Tone {
    Brightness,
    Contrast,
    Saturation,
    /// In degrees.
    Hue,
    Invert,
}
impl Tone {
    /// The number that changes nothing.
    pub fn neutral(self) -> f64 {
        match self {
            Tone::Brightness | Tone::Hue | Tone::Invert => 0.0,
            Tone::Contrast | Tone::Saturation => 1.0,
        }
    }
    pub fn matrix(self, amount: f64) -> ColorMatrix {
        const LIGHT: [f64; 3] = [0.2126, 0.7152, 0.0722];
        let plain = |scale: f64, add: f64| {
            std::array::from_fn(|i| {
                std::array::from_fn(|j| {
                    if i == j {
                        scale
                    } else if j == 3 {
                        add
                    } else {
                        0.0
                    }
                })
            })
        };
        let m: [[f64; 4]; 3] = match self {
            Tone::Brightness => plain(1.0, amount),
            Tone::Contrast => plain(amount, 0.5 - 0.5 * amount),
            Tone::Invert => plain(1.0 - 2.0 * amount, amount),
            Tone::Saturation => {
                std::array::from_fn(|i| std::array::from_fn(|j| if j == 3 { 0.0 } else { LIGHT[j] * (1.0 - amount) + if i == j { amount } else { 0.0 } }))
            }
            Tone::Hue => {
                // As in SVG and CSS, whose results are SwiftUI's.
                let (sin, cos) = amount.to_radians().sin_cos();
                const L: [f64; 3] = [0.213, 0.715, 0.072];
                const S: [[f64; 3]; 3] = [[-0.213, -0.715, 0.928], [0.143, 0.140, -0.283], [-0.787, 0.715, 0.072]];
                std::array::from_fn(|i| {
                    std::array::from_fn(|j| if j == 3 { 0.0 } else { L[j] + cos * (if i == j { 1.0 } else { 0.0 } - L[j]) + sin * S[i][j] })
                })
            }
        };
        ColorMatrix(m.map(|row| row.map(|v| v as f32)))
    }
}
impl PaintCx<'_> {
    pub(crate) fn toned(&mut self, tone: Tone, amount: f64, paint: impl FnOnce(&mut Self)) {
        if (amount - tone.neutral()).abs() < 1e-4 { paint(self) } else { self.group(Effect::Color(tone.matrix(amount)), paint) }
    }
    pub(crate) fn turned(&mut self, turn: Turn, size: Size, paint: impl FnOnce(&mut Self)) {
        if turn.degrees.rem_euclid(360.0).abs() < 1e-3 {
            return paint(self);
        }
        let (to, from) = (projection(self.transform), projection(self.transform.inverse()));
        self.group(Effect::Project(multiply(&multiply(&to, &turn.matrix(size)), &from)), paint);
    }
}

pub(crate) struct ToneEl(pub Tone, pub f64);
impl Element for ToneEl {
    fn animatable(&self, out: &mut Vec<f64>) {
        out.push(self.1);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        cx.toned(self.0, cx.data[0], |cx| n.paint_children(cx));
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
pub(crate) struct BlurEl(pub f64);
impl Element for BlurEl {
    fn animatable(&self, out: &mut Vec<f64>) {
        out.push(self.0);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        cx.blurred(cx.data[0].max(0.0), |cx| n.paint_children(cx));
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
/// Multiplies colours with one.
#[derive(Clone)]
pub(crate) struct Multiplied<V>(pub V, pub Color);
primitive!([V: View] Multiplied<V>, |this, cx| {
    let color = this.1.resolve(cx.env.scheme);
    this.0.element(MultiplyEl(color)).build(cx);
});
struct MultiplyEl([f32; 4]);
impl Element for MultiplyEl {
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.0.map(f64::from));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let c: [f32; 4] = std::array::from_fn(|i| cx.data[i] as f32);
        let matrix = std::array::from_fn(|i| std::array::from_fn(|j| if i == j { c[i] } else { 0.0 }));
        cx.push_opacity(f64::from(c[3]));
        cx.group(Effect::Color(ColorMatrix(matrix)), |cx| n.paint_children(cx));
        cx.pop();
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

pub(crate) struct BlendEl(pub Option<BlendMode>);
impl Element for BlendEl {
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let effect = match self.0 {
            Some(BlendMode::Normal) => return n.paint_children(cx),
            Some(mode) => Effect::Blend(mode.resolve()),
            None => Effect::Isolate,
        };
        cx.group(effect, |cx| n.paint_children(cx));
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// A view that shows only where another one is opaque.
#[derive(Clone)]
pub(crate) struct Masked<V, M> {
    pub content: V,
    pub mask: M,
    pub alignment: Alignment,
}
primitive!([V: View, M: View] Masked<V, M>, |this, cx| {
    let content = cx.collect("content", |cx| this.content.build(cx));
    let mut mask = cx.with_env(|e| e.stack = None, |cx| cx.collect("mask", |cx| this.mask.build(cx)));
    let el = MaskEl { alignment: this.alignment };
    // One for each view, as with other modifiers; almost always one.
    let mut children = if content.len() == 1 { content } else { vec![Node::new(cx.id.child("group"), super::modifiers::GroupEl, content)] };
    children.append(&mut mask);
    cx.push(el, children);
});
struct MaskEl {
    alignment: Alignment,
}
impl Element for MaskEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        n.children[0].measure(p, cx)
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let q = Proposal::exact(size);
        let [content, mask @ ..] = &mut n.children[..] else { return };
        content.place(Point::ZERO, p, cx);
        for m in mask {
            let s = m.measure(q, cx);
            m.place(self.alignment.offset(size, s), q, cx);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let below = std::mem::take(&mut cx.scene.ops);
        n.children[1..].iter().for_each(|c| c.paint(cx));
        let mask = std::rc::Rc::new(std::mem::replace(&mut cx.scene.ops, below));
        cx.group(Effect::Mask(mask), |cx| n.children[0].paint(cx));
    }
    fn child_takes_hits(&self, _: &Node, index: usize) -> bool {
        index == 0
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// A turn around an axis in space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Turn {
    pub degrees: f64,
    pub axis: (f64, f64, f64),
    pub anchor: UnitPoint,
    pub anchor_z: f64,
    pub perspective: f64,
}
impl Turn {
    /// The mirror image, where text starts from the right.
    pub fn on_screen(mut self, rtl: bool) -> Self {
        if rtl {
            (self.axis.1, self.axis.2) = (-self.axis.1, -self.axis.2);
            self.anchor = self.anchor.on_screen(true);
        }
        self
    }
    /// Where points of a view of this size are seen.
    fn matrix(&self, size: Size) -> [f64; 9] {
        let (x, y, z) = self.axis;
        let length = (x * x + y * y + z * z).sqrt().max(1e-9);
        let (x, y, z) = (x / length, y / length, z / length);
        let (sin, cos) = self.degrees.to_radians().sin_cos();
        let rest = 1.0 - cos;
        let r = [
            [cos + x * x * rest, x * y * rest - z * sin, x * z * rest + y * sin],
            [y * x * rest + z * sin, cos + y * y * rest, y * z * rest - x * sin],
            [z * x * rest - y * sin, z * y * rest + x * sin, cos + z * z * rest],
        ];
        // One over how far away the eye is.
        let near = self.perspective / size.width.max(size.height).max(1.0);
        let depth = self.anchor_z;
        let turn =
            [r[0][0], r[0][1], -r[0][2] * depth, r[1][0], r[1][1], -r[1][2] * depth, -r[2][0] * near, -r[2][1] * near, 1.0 - (depth - r[2][2] * depth) * near];
        let c = self.anchor.point(size).to_vec2();
        multiply(&multiply(&projection(Affine::translate(c)), &turn), &projection(Affine::translate(-c)))
    }
    /// The same near a point that is seen at `at`, for what a finger touches.
    pub fn near(&self, size: Size, at: Point) -> Affine {
        let m = self.matrix(size);
        let cofactor = |a: usize, b: usize, c: usize, d: usize| m[a] * m[d] - m[b] * m[c];
        let inverse = [
            cofactor(4, 5, 7, 8),
            -cofactor(1, 2, 7, 8),
            cofactor(1, 2, 4, 5),
            -cofactor(3, 5, 6, 8),
            cofactor(0, 2, 6, 8),
            -cofactor(0, 2, 3, 5),
            cofactor(3, 4, 6, 7),
            -cofactor(0, 1, 6, 7),
            cofactor(0, 1, 3, 4),
        ];
        let map = |m: &[f64; 9], p: Point| {
            let w = m[6] * p.x + m[7] * p.y + m[8];
            let w = if w.abs() < 1e-9 { 1e-9 } else { w };
            Point::new((m[0] * p.x + m[1] * p.y + m[2]) / w, (m[3] * p.x + m[4] * p.y + m[5]) / w)
        };
        let p = map(&inverse, at);
        let (dx, dy) = (map(&m, p + Vec2::new(0.5, 0.0)) - at, map(&m, p + Vec2::new(0.0, 0.5)) - at);
        let t = Affine::new([2.0 * dx.x, 2.0 * dx.y, 2.0 * dy.x, 2.0 * dy.y, 0.0, 0.0]);
        // Seen from the side there is nothing to touch.
        if t.determinant().abs() < 1e-6 { Affine::translate((1e9, 1e9)) } else { Affine::translate(at - t * p) * t }
    }
}
pub(crate) struct TurnEl(pub Turn);
impl TurnEl {
    fn now(&self, data: &[f64]) -> Turn {
        Turn { degrees: data.first().copied().unwrap_or(self.0.degrees), ..self.0 }
    }
}
impl Element for TurnEl {
    fn animatable(&self, out: &mut Vec<f64>) {
        out.push(self.0.degrees);
    }
    fn hit_transform(&self, n: &Node, size: Size, data: &[f64], at: Point) -> Affine {
        self.now(data).on_screen(n.rtl).near(size, at)
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        cx.turned(self.now(&cx.data).on_screen(n.rtl), cx.size, |cx| n.paint_children(cx));
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
