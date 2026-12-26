//! Bitmaps and the built-in icon set.

use super::ViewExt;
use super::accessibility::{AccessibilityExt, Unseen, icon_words};
use super::modifiers::ElementExt;
use super::shapes::Paint;
use crate::accessibility::{AccessCx, AccessibilityTraits};
use crate::element::*;
use crate::env::{Env, MakeBody, Rows};
use crate::geometry::*;
use crate::picture::{self, Picture, VectorImage};
use crate::resource::{self, ImageResource, Loaded};
use crate::scene::{DrawOp, Effect};
use crate::style::{Color, ColorScheme, Font, FontWeight, LayoutDirection};
use crate::symbol_metrics::{SymbolSize, symbol_size};
use crate::view::{AnyView, Either, IntoLabel, View, primitive};
use kurbo::{Cap, Join, Stroke, StrokeOpts};
use peniko::Brush;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// An icon by the name of an SF Symbol, or one of the app's own from
/// `resources/icons`.
#[derive(Clone, Debug, PartialEq, Hash)]
pub enum Symbol {
    System(String),
    Own(ImageResource),
}
impl<S: Into<String>> From<S> for Symbol {
    fn from(name: S) -> Self {
        Symbol::System(name.into())
    }
}
impl From<ImageResource> for Symbol {
    fn from(icon: ImageResource) -> Self {
        Symbol::Own(icon)
    }
}

#[derive(Clone)]
enum Source {
    Symbol(Symbol),
    /// With its pixels per point.
    Picture(Rc<Picture>, f64),
}
impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Source::Symbol(a), Source::Symbol(b)) => a == b,
            (Source::Picture(a, s), Source::Picture(b, t)) => Rc::ptr_eq(a, b) && s == t,
            _ => false,
        }
    }
}

/// A picture, or a named icon that behaves like text.
#[derive(Clone, PartialEq)]
pub struct Image {
    source: Source,
    resizable: bool,
    decorative: bool,
    /// Whether it is drawn as it is, if the app says so.
    rendering: Option<TemplateRenderingMode>,
    interpolation: Interpolation,
}
/// How a picture is drawn, for `Image(.logo).renderingMode(..)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateRenderingMode {
    /// In its own colours.
    Original,
    /// In the colour of text, wherever it is not transparent.
    Template,
}
impl TemplateRenderingMode {
    pub const ORIGINAL: Self = Self::Original;
    pub const TEMPLATE: Self = Self::Template;
}
/// What becomes of the pixels of a picture that is shown larger, for
/// `Image(.sprite).interpolation(.none)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interpolation {
    /// They stay squares with sharp edges.
    None,
    /// Smooth. All that are not `None` are the same.
    Low,
    #[default]
    Medium,
    High,
}
impl Interpolation {
    pub const NONE: Self = Self::None;
    pub const LOW: Self = Self::Low;
    pub const MEDIUM: Self = Self::Medium;
    pub const HIGH: Self = Self::High;
}
impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.source {
            Source::Symbol(s) => write!(f, "Image({s:?})"),
            Source::Picture(p, _) => write!(f, "Image({} × {})", p.natural.0, p.natural.1),
        }
    }
}
/// A picture from the app's `resources/images`, in the version for the appearance and
/// screen it is shown on: `Image(ImageResource::LOGO)`. Those from `resources/icons`
/// have the size and the colour of text.
#[allow(non_snake_case)]
pub fn Image(resource: ImageResource) -> Image {
    Image::from(Source::Symbol(Symbol::Own(resource)))
}
impl Image {
    fn from(source: Source) -> Self {
        Image { source, resizable: false, decorative: false, rendering: None, interpolation: Interpolation::default() }
    }
    /// A picture that says nothing, which VoiceOver leaves out.
    pub fn decorative(resource: ImageResource) -> Self {
        Image { decorative: true, ..Image(resource) }
    }
    /// An icon from the built-in set, named after the matching SF Symbol.
    /// See [`ICON_NAMES`].
    pub fn system(name: impl Into<String>) -> Self {
        Self::from(Source::Symbol(Symbol::System(name.into())))
    }
    pub(crate) fn symbol(symbol: Symbol) -> Self {
        Self::from(Source::Symbol(symbol))
    }
    /// Reads PNG, JPEG, WebP or GIF data, and what else the system can decode,
    /// such as HEIC on Apple's. GIFs move. Large pictures are decoded in the
    /// background, at about the size they are shown.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        Ok(Self::picture(Picture::from_bytes(bytes)?, 1.0))
    }
    /// The same, and does all of the work in the background, for photos that only
    /// the system can read.
    pub async fn decoded(bytes: Vec<u8>) -> Result<Self, String> {
        // About the width of a phone; more is decoded when it is shown larger.
        const GUESS: u32 = 1536;
        let bytes: std::sync::Arc<[u8]> = bytes.into();
        let data = bytes.clone();
        let decoded = crate::task::detached(move || picture::in_turn(|| picture::decode(&data, GUESS))).await?;
        Ok(Self::picture(Picture::decoded(bytes, decoded, GUESS), 1.0))
    }
    /// The picture as a file: the one that it was read from, or a PNG. Icons have
    /// none.
    pub fn data(&self) -> Option<Vec<u8>> {
        if let Source::Picture(p, _) = &self.source { p.file() } else { None }
    }
    /// Uses 8-bit RGBA pixels with straight alpha.
    ///
    /// # Panics
    /// If `pixels` does not hold `width * height` pixels.
    pub fn from_rgba(pixels: Vec<u8>, width: u32, height: u32) -> Self {
        assert_eq!(pixels.len(), width as usize * height as usize * 4, "pixel buffer does not match the image size");
        Self::picture(Picture::from_pixels(picture::pixels(pixels, (width, height), false)), 1.0)
    }
    pub(crate) fn picture(picture: Rc<Picture>, scale: f64) -> Self {
        Self::from(Source::Picture(picture, scale))
    }
    /// Draws a picture in the colour of text, or in its own colours.
    pub fn rendering_mode(mut self, mode: impl Into<Option<TemplateRenderingMode>>) -> Self {
        self.rendering = mode.into();
        self
    }
    /// Keeps the pixels of small pictures sharp when they are shown larger.
    pub fn interpolation(mut self, interpolation: Interpolation) -> Self {
        self.interpolation = interpolation;
        self
    }
    /// Lets the image take the size it is offered instead of its own.
    pub fn resizable(mut self) -> Self {
        self.resizable = true;
        self
    }

    /// What to draw here for text in this font.
    pub(crate) fn art(&self, env: &Env, font: Font) -> Art {
        let mut art = self.look(env, font);
        art.font_size = font.size;
        (art.template, art.sharp) = (self.rendering == Some(TemplateRenderingMode::Template), self.interpolation == Interpolation::None);
        art
    }
    fn look(&self, env: &Env, font: Font) -> Art {
        let picture = |picture: &Rc<Picture>, scale: f64, label: String| {
            let size = Size::new(f64::from(picture.natural.0) / scale, f64::from(picture.natural.1) / scale);
            Art {
                kind: ArtKind::Picture(picture.clone()),
                size,
                baseline: size.height,
                label,
                font_size: 0.0,
                name: String::new(),
                template: false,
                sharp: false,
            }
        };
        let scale = if env.in_bar && env.image_scale == ImageScale::Medium { ImageScale::Large } else { env.image_scale }.factor();
        let height = font.size * 1.18 * scale;
        match &self.source {
            Source::Picture(p, scale) => picture(p, *scale, String::new()),
            Source::Symbol(Symbol::System(name)) => {
                let shown = directional(name, env.direction);
                let icon = icon(shown).zip(symbol_size(shown));
                debug_assert!(icon.is_some(), "no icon named {name:?}; see ICON_NAMES");
                let label = resource::spoken(&icon_words(name), &env.locale, &[]);
                let (w, h) = icon.map_or((100.0, 100.0), |(_, s)| (s.frame.0 * scale, s.frame.1 * scale));
                let outlines = icon.map(|(i, s)| i.outline(s, font.weight.0, scale)).into_iter().map(|o| (o, 1.0)).collect();
                // Larger ones are not higher above the letters.
                let base = icon.map_or(80.0, |(_, s)| s.base + s.frame.1 * (scale - 1.0) / 2.0);
                let pixels = |v: f64| (v * font.size * 0.03 - 1e-6).ceil() / 3.0;
                let kind = ArtKind::Icon(outlines, Size::new(w, h));
                Art {
                    kind,
                    size: Size::new(pixels(w), pixels(h)),
                    baseline: base * font.size / 100.0,
                    label,
                    font_size: 0.0,
                    name: name.clone(),
                    template: false,
                    sharp: false,
                }
            }
            Source::Symbol(Symbol::Own(own)) => {
                let label = own.name().replace('_', " ");
                match own.load(env.scheme == ColorScheme::Dark, env.display_scale) {
                    Loaded::Picture(p, scale) => picture(&p, scale, label),
                    Loaded::Drawing(d) => {
                        let size = Size::new(d.width, d.height);
                        Art {
                            kind: ArtKind::Drawing(d),
                            size,
                            baseline: size.height,
                            label,
                            font_size: 0.0,
                            name: String::new(),
                            template: false,
                            sharp: false,
                        }
                    }
                    Loaded::Icon(d) => {
                        let outlines = picture::outlines(d, Some(font.weight.0));
                        let outlines = outlines.iter().map(|(path, _, opacity)| (Rc::new(path.clone()), *opacity)).collect();
                        let size = Size::new(height * d.width / d.height.max(1e-6), height);
                        Art {
                            kind: ArtKind::Icon(outlines, Size::new(d.width, d.height)),
                            size,
                            baseline: height * ICON_BASELINE,
                            label,
                            font_size: 0.0,
                            name: String::new(),
                            template: false,
                            sharp: false,
                        }
                    }
                }
            }
        }
    }
}
/// Where the baseline of the text around an icon is, from its top.
const ICON_BASELINE: f64 = 0.81;

/// A picture or an icon for one place, by itself or among words.
pub(crate) struct Art {
    kind: ArtKind,
    pub size: Size,
    /// How far the baseline of text is from the top.
    pub baseline: f64,
    pub label: String,
    /// Of the text around it.
    font_size: f64,
    /// The name of a built-in icon.
    name: String,
    /// It has the colour of text, whatever it is.
    template: bool,
    /// Its pixels stay squares.
    sharp: bool,
}
enum ArtKind {
    /// Outlines on a grid, with their opacities. They have the colour of text.
    Icon(Vec<(Rc<BezPath>, f32)>, Size),
    Drawing(&'static VectorImage),
    Picture(Rc<Picture>),
}
impl Art {
    pub fn is_icon(&self) -> bool {
        matches!(self.kind, ArtKind::Icon(..))
    }
    /// Whether it is painted with the brush of the text around it.
    fn takes_color(&self) -> bool {
        self.template || self.is_icon()
    }
    /// `brush` is what icons are painted with, and is laid out like `rect`.
    pub fn paint(&self, rect: Rect, brush: &Brush, moves: bool, cx: &mut PaintCx) {
        let into = |grid: Size| Affine::translate(rect.origin().to_vec2()) * Affine::scale_non_uniform(rect.width() / grid.width, rect.height() / grid.height);
        match &self.kind {
            ArtKind::Icon(outlines, grid) => {
                for (path, opacity) in outlines {
                    cx.fill(into(*grid) * (**path).clone(), brush.clone().multiply_alpha(*opacity));
                }
            }
            ArtKind::Drawing(d) if self.template => {
                for (path, _, opacity) in picture::outlines(d, None).iter() {
                    cx.fill(into(Size::new(d.width, d.height)) * path.clone(), brush.clone().multiply_alpha(*opacity));
                }
            }
            ArtKind::Drawing(d) => cx.with_transform(into(Size::new(d.width, d.height)), |cx| {
                for (path, brush, _) in picture::outlines(d, None).iter() {
                    cx.fill(path.clone(), brush.clone());
                }
            }),
            // The colour, where the picture is.
            ArtKind::Picture(_) if self.template => {
                let below = std::mem::take(&mut cx.scene.ops);
                self.paint_picture(rect, moves, cx);
                let mask = Rc::new(std::mem::replace(&mut cx.scene.ops, below));
                cx.group(Effect::Mask(mask), |cx| cx.fill(rect.to_path(0.1), brush.clone()));
            }
            ArtKind::Picture(_) => self.paint_picture(rect, moves, cx),
        }
    }
    fn paint_picture(&self, rect: Rect, moves: bool, cx: &mut PaintCx) {
        match &self.kind {
            ArtKind::Icon(..) | ArtKind::Drawing(_) => {}
            ArtKind::Picture(p) => {
                let c = cx.transform.as_coeffs();
                let grown = c[0].hypot(c[1]).max(c[2].hypot(c[3]));
                let pixels = rect.width().max(rect.height()) * grown * cx.display_scale;
                if let Some((image, left)) = p.image(pixels, now(), moves) {
                    cx.scene.ops.push(DrawOp::Image { image, rect, sharp: self.sharp, transform: cx.transform });
                    if let Some(left) = left {
                        cx.wake_at(now() + left);
                    }
                }
            }
        }
    }
}

/// The icon to draw where text starts on either side. Those with "left" and
/// "right" in their name are the same everywhere.
fn directional(name: &str, direction: LayoutDirection) -> &str {
    match name {
        _ if !direction.is_rtl() => name,
        "chevron.forward" => "chevron.left",
        "chevron.backward" => "chevron.right",
        "arrow.forward" => "arrow.left",
        "arrow.backward" => "arrow.right",
        "list.bullet" => "list.bullet.rtl",
        _ => name,
    }
}
/// The filled version of an icon, if the set has one.
pub(crate) fn filled(symbol: &Symbol) -> Symbol {
    match symbol {
        Symbol::System(name) if ICON_NAMES.contains(&&format!("{name}.fill")[..]) => Symbol::System(format!("{name}.fill")),
        same => same.clone(),
    }
}
impl Image {
    pub(crate) fn element(self, env: &Env) -> Rc<dyn Element> {
        let art = self.art(env, env.resolved_font());
        let fill = env.foreground.clone().filter(|f| f.first_color().is_some()).unwrap_or(Color::PRIMARY.into());
        let paint = Paint::new(&fill, env.look());
        // As large as the letters around it.
        let redacted = env.is_redacted().then(|| (fill.first_color().unwrap_or(Color::PRIMARY).resolve(env.look()), env.resolved_font().size));
        Rc::new(ArtEl { art, resizable: self.resizable, speaks: !self.decorative, moves: !env.settings.reduce_motion, paint, redacted })
    }
}
/// How large icons are next to text in the same font; set it with
/// `.image_scale(..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageScale {
    Small,
    #[default]
    Medium,
    /// As in bars, and in front of the rows of lists.
    Large,
}
impl ImageScale {
    pub const SMALL: Self = Self::Small;
    pub const MEDIUM: Self = Self::Medium;
    pub const LARGE: Self = Self::Large;
    fn factor(self) -> f64 {
        match self {
            Self::Small => 0.7915,
            Self::Medium => 1.0,
            Self::Large => 1.2777,
        }
    }
}
primitive!([] Image, |this, cx| {
    let is_symbol = matches!(this.source, Source::Symbol(_));
    let node = Node::shared(cx.id, this.element(&cx.env), vec![]);
    cx.out.push(if is_symbol { super::moving(node, cx) } else { node });
});

struct ArtEl {
    art: Art,
    resizable: bool,
    /// Whether it is more than decoration.
    speaks: bool,
    /// Whether pictures that can move do.
    moves: bool,
    paint: Paint,
    /// The colour of the square that is shown instead, and its size for an icon.
    redacted: Option<([f32; 4], f64)>,
}
impl Element for ArtEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let own = self.art.size;
        match (p.width, p.height) {
            _ if !self.resizable => own,
            // Icons keep their proportions.
            (Some(w), Some(h)) if self.art.is_icon() => own * (w / own.width).min(h / own.height),
            (Some(w), None) if self.art.is_icon() => own * (w / own.width),
            (None, Some(h)) if self.art.is_icon() => own * (h / own.height),
            (w, h) => Size::new(w.unwrap_or(own.width), h.unwrap_or(own.height)),
        }
    }
    fn rim(&self, _: &Node, _: bool) -> Rim {
        if self.art.is_icon() && !self.resizable { Rim { icon: Some(self.art.font_size), ..Rim::default() } } else { Rim::PLAIN }
    }
    fn first_baseline(&self, _: &Node, size: Size, _: &mut LayoutCx) -> f64 {
        size.height * self.art.baseline / self.art.size.height.max(1e-6)
    }
    fn last_baseline(&self, n: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        self.first_baseline(n, size, cx)
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        if self.art.takes_color() {
            self.paint.animatable(out);
        }
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let bounds = cx.bounds();
        if let Some((color, size)) = self.redacted {
            let area = if self.art.is_icon() && !self.resizable { Rect::from_center_size(bounds.center(), (size, size)) } else { bounds };
            return cx.fill_rect(area, super::redacted::faint(color));
        }
        let brush = self.paint.brush(bounds, &cx.data);
        self.art.paint(bounds, &brush, self.moves, cx);
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        if self.speaks && self.redacted.is_none() {
            let mut e = cx.element(n);
            e.label.clone_from(&self.art.label);
            e.identifier.clone_from(&self.art.name);
            e.traits.insert(AccessibilityTraits::IS_IMAGE);
            cx.push(e);
        }
    }
    fn is_opaque(&self) -> bool {
        true
    }
}

/// Artwork on a 24 by 24 grid: outlines that are stroked and areas that are filled.
#[derive(Clone, Copy)]
struct Icon {
    stroke: &'static str,
    fill: &'static str,
}
impl Icon {
    /// The icon in a frame of the size that Apple's symbol has with a font of 100
    /// points, `scale` times larger. Merged into a single path so translucent colours
    /// do not double up.
    fn outline(self, size: SymbolSize, weight: u16, scale: f64) -> Rc<BezPath> {
        type Known = HashMap<(&'static str, &'static str, u16, u64), Rc<BezPath>>;
        thread_local! {
            static KNOWN: RefCell<Known> = RefCell::default();
        }
        let make = || {
            let mut path = BezPath::from_svg(self.fill).expect("icon data is valid");
            let mut line = BezPath::from_svg(self.stroke).expect("icon data is valid");
            // Lines stay as thick as they are when what they draw gets larger.
            let thick = |weight| picture::line_width(weight) * 100.0 / (24.0 / 1.18);
            let place = self.fit(size, thick(400), scale);
            path.apply_affine(place);
            line.apply_affine(place);
            if !self.stroke.is_empty() {
                let style = Stroke::new(thick(weight)).with_caps(Cap::Round).with_join(Join::Round);
                path.extend(kurbo::stroke(line.elements().iter().copied(), &style, &StrokeOpts::default(), 0.05));
            }
            Rc::new(path)
        };
        KNOWN.with_borrow_mut(|k| k.entry((self.stroke, self.fill, weight, scale.to_bits())).or_insert_with(make).clone())
    }
    /// What makes the icon with lines of a thickness as large as Apple's.
    fn fit(self, size: SymbolSize, thick: f64, scale: f64) -> Affine {
        let bounds = |data: &str| (!data.is_empty()).then(|| BezPath::from_svg(data).expect("icon data is valid").bounding_box());
        let (line, fill) = (bounds(self.stroke), bounds(self.fill));
        let half = thick / 2.0;
        // Along one axis: how much larger, and how far to move.
        let along = |line: Option<(f64, f64)>, fill: Option<(f64, f64)>, start: f64, length: f64| {
            let ends = |by: f64| {
                let line = line.map(|(a, b)| (a * by - half, b * by + half));
                let fill = fill.map(|(a, b)| (a * by, b * by));
                line.into_iter().chain(fill).reduce(|x, y| (x.0.min(y.0), x.1.max(y.1))).unwrap_or_default()
            };
            let (mut low, mut high) = (0.0, 40.0);
            for _ in 0..40 {
                let mid = (low + high) / 2.0;
                let (a, b) = ends(mid);
                if b - a < length { low = mid } else { high = mid }
            }
            // A line has no width to make larger.
            let by = if ends(40.0).1 - ends(40.0).0 < length { 100.0 / 24.0 } else { low };
            let (a, b) = ends(by);
            (by, start + length / 2.0 - (a + b) / 2.0)
        };
        let (x, y, w, h) = size.ink;
        let (sx, dx) = along(line.map(|r| (r.x0, r.x1)), fill.map(|r| (r.x0, r.x1)), x * scale, w * scale);
        let (sy, dy) = along(line.map(|r| (r.y0, r.y1)), fill.map(|r| (r.y0, r.y1)), y * scale, h * scale);
        Affine::new([sx, 0.0, 0.0, sy, dx, dy])
    }
}

macro_rules! icons {
    ($($name:literal: $stroke:expr, $fill:expr;)*) => {
        /// Every name `Image::system` accepts.
        pub const ICON_NAMES: &[&str] = &[$($name),*];
        fn icon(name: &str) -> Option<Icon> {
            match name {
                $($name => Some(Icon { stroke: $stroke, fill: $fill }),)*
                _ => None,
            }
        }
    };
}

const FLAG_POLE_AND_CLOTH: &str = "M5 21.5V4C7 3 9.5 3 12 4.2C14.5 5.4 17 5.4 19.5 4.4V14.2C17 15.2 14.5 15.2 12 14C9.5 12.8 7 12.8 5 13.8";
const PIN: &str = "M8 3.4H16L14.7 6.4V10.8C16.7 11.6 18 13.2 18 15H6C6 13.2 7.3 11.6 9.3 10.8V6.4ZM12 15V21.5";
const CIRCLE: &str = "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12Z";
const HEART: &str =
    "M12 20.3C6 16.2 3 12.9 3 9C3 6.2 5.1 4.2 7.6 4.2C9.4 4.2 11 5.1 12 6.8C13 5.1 14.6 4.2 16.4 4.2C18.9 4.2 21 6.2 21 9C21 12.9 18 16.2 12 20.3Z";
const STAR: &str = "M12 3L14.7 8.9L21.1 9.6L16.3 13.9L17.7 20.2L12 17L6.3 20.2L7.7 13.9L2.9 9.6L9.3 8.9Z";
const HOUSE: &str = "M3 11.5L12 4L21 11.5M5.5 9.8V20H18.5V9.8M10 20V14.5H14V20";
const BELL: &str = "M12 3.5C8.7 3.5 6.7 5.9 6.7 9.2C6.7 13.8 4.5 15.2 4.5 17H19.5C19.5 15.2 17.3 13.8 17.3 9.2C17.3 5.9 15.3 3.5 12 3.5Z";
const PERSON: &str = "M16 7.8A4 4 0 1 1 8 7.8A4 4 0 1 1 16 7.8ZM4.5 20C4.5 16.4 7.8 14.3 12 14.3C16.2 14.3 19.5 16.4 19.5 20Z";
const MOON: &str = "M20 14.3A8.5 8.5 0 1 1 9.7 4A7 7 0 0 0 20 14.3Z";
const CART: &str = "M2.8 4H5.2L7.6 15.5H18.2L20.4 7H5.9";
const FOLDER: &str = "M3 7.2C3 6 3.8 5.2 5 5.2H9L11 7.2H19C20.2 7.2 21 8 21 9.2V17C21 18.2 20.2 19 19 19H5C3.8 19 3 18.2 3 17Z";
const BOOKMARK: &str = "M6.5 3.8H17.5V20.5L12 16L6.5 20.5Z";
const PLAY: &str = "M7.5 4.8L19 12L7.5 19.2Z";
const LOCK: &str = "M6 11H18V20H6Z";
const BUBBLE: &str = "M12 4C7 4 3 7.2 3 11.2C3 13.6 4.4 15.7 6.6 17L6 20.5L10.2 18.3C10.8 18.4 11.4 18.4 12 18.4C17 18.4 21 15.2 21 11.2C21 7.2 17 4 12 4Z";
const PHONE: &str = "M6.2 3.5L9 3.8L10.3 8L8.3 9.8C9.3 12.1 11.9 14.7 14.2 15.7L16 13.7L20.2 15L20.5 17.8C20.3 19.6 19 20.7 17.3 20.5C10 19.7 4.3 14 3.5 6.7C3.3 5 4.4 3.7 6.2 3.5Z";
const LOCATION: &str = "M20.5 3.5L3.5 11.2L11.2 12.8L12.8 20.5Z";
const CLOUD: &str = "M7 18.5A4.3 4.3 0 0 1 6.6 10A5.6 5.6 0 0 1 17.3 9.2A4.7 4.7 0 0 1 17 18.5Z";
const DROP: &str = "M12 3C15 7 18 10.5 18 14.2A6 6 0 0 1 6 14.2C6 10.5 9 7 12 3Z";

/// A filled circle with a shape left out of it, which goes the other way round.
macro_rules! concat_filled {
    ($hole:literal) => {
        concat!("M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12Z", $hole)
    };
}
icons! {
    "plus": "M12 4.5V19.5M4.5 12H19.5", "";
    "minus": "M4.5 12H19.5", "";
    "xmark": "M5.5 5.5L18.5 18.5M18.5 5.5L5.5 18.5", "";
    "checkmark": "M4.5 12.8L9.8 18.2L19.5 6", "";
    "chevron.right": "M9 5L16 12L9 19", "";
    "chevron.left": "M15 5L8 12L15 19", "";
    "chevron.forward": "M9 5L16 12L9 19", "";
    "chevron.backward": "M15 5L8 12L15 19", "";
    "chevron.down": "M5 9L12 16L19 9", "";
    "sidebar.leading": "M6 4.5H18A3.5 3.5 0 0 1 21.5 8V16A3.5 3.5 0 0 1 18 19.5H6A3.5 3.5 0 0 1 2.5 16V8A3.5 3.5 0 0 1 6 4.5ZM9.3 4.5V19.5M5 8H6.8M5 10.7H6.8M5 13.4H6.8", "";
    "rectangle.topthird.inset": "M6 4.5H18A3.5 3.5 0 0 1 21.5 8V16A3.5 3.5 0 0 1 18 19.5H6A3.5 3.5 0 0 1 2.5 16V8A3.5 3.5 0 0 1 6 4.5ZM6.5 8.2H17.5", "";
    "chevron.up": "M5 15L12 8L19 15", "";
    "chevron.up.chevron.down": "M7 9.5L12 4.5L17 9.5M7 14.5L12 19.5L17 14.5", "";
    "arrow.left": "M20 12H4M10.5 5.5L4 12L10.5 18.5", "";
    "arrow.right": "M4 12H20M13.5 5.5L20 12L13.5 18.5", "";
    "arrow.forward": "M4 12H20M13.5 5.5L20 12L13.5 18.5", "";
    "arrow.backward": "M20 12H4M10.5 5.5L4 12L10.5 18.5", "";
    "arrow.up": "M12 20V4M5.5 10.5L12 4L18.5 10.5", "";
    "arrow.down": "M12 4V20M5.5 13.5L12 20L18.5 13.5", "";
    "arrow.clockwise": "M19.5 12A7.5 7.5 0 1 1 16.8 6.2M17.3 2.8V6.7H13.4", "";
    "circle": CIRCLE, "";
    "circle.fill": "", CIRCLE;
    "checkmark.circle": "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM8 12.5L11 15.5L16.2 9", "";
    "plus.circle": "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM12 8V16M8 12H16", "";
    "xmark.circle": "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM9 9L15 15M15 9L9 15", "";
    "xmark.circle.fill": "", concat_filled!("M8.2 9.3L10.9 12L8.2 14.7L9.3 15.8L12 13.1L14.7 15.8L15.8 14.7L13.1 12L15.8 9.3L14.7 8.2L12 10.9L9.3 8.2Z");
    "info.circle": "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM12 11V16.5M12 7.8V7.9", "";
    "exclamationmark.triangle": "M12 4L21.5 19.5H2.5ZM12 10V14M12 16.8V16.9", "";
    "square": "M5 4H19Q20 4 20 5V19Q20 20 19 20H5Q4 20 4 19V5Q4 4 5 4Z", "";
    "heart": HEART, "";
    "heart.fill": "", HEART;
    "sparkles": "", "M10 5C10.8 10 12 11.2 17 12C12 12.8 10.8 14 10 19C9.2 14 8 12.8 3 12C8 11.2 9.2 10 10 5ZM18 3C18.3 5 19 5.7 21 6C19 6.3 18.3 7 18 9C17.7 7 17 6.3 15 6C17 5.7 17.7 5 18 3ZM18.5 15C18.8 17 19.5 17.7 21.5 18C19.5 18.3 18.8 19 18.5 21C18.2 19 17.5 18.3 15.5 18C17.5 17.7 18.2 17 18.5 15Z";
    "star": STAR, "";
    "star.fill": "", STAR;
    "house": HOUSE, "";
    "house.fill": "M1.6 11.9L11.2 3.7Q12 3 12.8 3.7L22.4 11.9", "M17.3 3.6H19.4Q20 3.6 20 4.2V8.6L17.3 6.3ZM12 6.3L19.6 12.8V20.4Q19.6 22.3 17.7 22.3H14.6V15.4Q14.6 14.6 13.8 14.6H10.2Q9.4 14.6 9.4 15.4V22.3H6.3Q4.4 22.3 4.4 20.4V12.8Z";
    "bell": "M12 3.5C8.7 3.5 6.7 5.9 6.7 9.2C6.7 13.8 4.5 15.2 4.5 17H19.5C19.5 15.2 17.3 13.8 17.3 9.2C17.3 5.9 15.3 3.5 12 3.5ZM10 20C10.8 20.9 13.2 20.9 14 20", "";
    "bell.fill": "M10 20C10.8 20.9 13.2 20.9 14 20", BELL;
    "person": PERSON, "";
    "person.fill": "", PERSON;
    "magnifyingglass": "M17 10.5A6.5 6.5 0 1 1 4 10.5A6.5 6.5 0 1 1 17 10.5ZM15.3 15.3L20.5 20.5", "";
    "gearshape": "M15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12ZM12 2.8V5.6M12 18.4V21.2M2.8 12H5.6M18.4 12H21.2M5.5 5.5L7.5 7.5M16.5 16.5L18.5 18.5M5.5 18.5L7.5 16.5M16.5 7.5L18.5 5.5M18.4 12A6.4 6.4 0 1 1 5.6 12A6.4 6.4 0 1 1 18.4 12Z", "";
    "gearshape.fill": "", "M18.6 12A6.6 6.6 0 1 1 5.4 12A6.6 6.6 0 1 1 18.6 12ZM15 12A3 3 0 1 0 9 12A3 3 0 1 0 15 12ZM17.98 12.20L21.20 14.35L20.17 16.84L16.37 16.08ZM16.08 16.37L16.84 20.17L14.35 21.20L12.20 17.98ZM11.80 17.98L9.65 21.20L7.16 20.17L7.92 16.37ZM7.63 16.08L3.83 16.84L2.80 14.35L6.02 12.20ZM6.02 11.80L2.80 9.65L3.83 7.16L7.63 7.92ZM7.92 7.63L7.16 3.83L9.65 2.80L11.80 6.02ZM12.20 6.02L14.35 2.80L16.84 3.83L16.08 7.63ZM16.37 7.92L20.17 7.16L21.20 9.65L17.98 11.80Z";
    "ellipsis": "", "M7 12A1.8 1.8 0 1 1 3.4 12A1.8 1.8 0 1 1 7 12ZM13.8 12A1.8 1.8 0 1 1 10.2 12A1.8 1.8 0 1 1 13.8 12ZM20.6 12A1.8 1.8 0 1 1 17 12A1.8 1.8 0 1 1 20.6 12Z";
    "list.bullet": "M9 6H20.5M9 12H20.5M9 18H20.5M4.2 6V6.01M4.2 12V12.01M4.2 18V18.01", "";
    "list.bullet.rtl": "M3.5 6H15M3.5 12H15M3.5 18H15M19.8 6V6.01M19.8 12V12.01M19.8 18V18.01", "";
    "trash": "M4 6.5H20M9 6.2V4H15V6.2M6 6.5L7 20.5H17L18 6.5M10 10.5V16.5M14 10.5V16.5", "";
    "pencil": "M4.5 19.5L5.5 15.3L16 4.8L19.2 8L8.7 18.5Z", "";
    "envelope": "M3.5 6H20.5V18.5H3.5ZM4 6.5L12 13L20 6.5", "";
    "lock": "M6 11H18V20H6ZM8 11V8A4 4 0 0 1 16 8V11", "";
    "lock.fill": "M8 11V8A4 4 0 0 1 16 8V11", LOCK;
    "moon": MOON, "";
    "moon.fill": "", MOON;
    "sun.max": "M16 12A4 4 0 1 1 8 12A4 4 0 1 1 16 12ZM12 2.5V4.6M12 19.4V21.5M2.5 12H4.6M19.4 12H21.5M5.3 5.3L6.8 6.8M17.2 17.2L18.7 18.7M5.3 18.7L6.8 17.2M17.2 6.8L18.7 5.3", "";
    "photo": "M3.5 5H20.5V19H3.5ZM3.8 16.5L9 11.5L13 15.5L15.5 13L20.2 17.5M16.5 9V9.01", "";
    "play.fill": "", PLAY;
    "pause.fill": "", "M7 5H10.2V19H7ZM13.8 5H17V19H13.8Z";
    "bolt.fill": "", "M14.2 0.8Q15.3 0 15 1.4L13.1 9.4H19Q20.2 9.4 19.4 10.4L10 23.1Q9 24 9.3 22.7L11.2 14.1H5.1Q3.9 14.1 4.7 13.1Z";
    "cart": CART, "M10 19A1.5 1.5 0 1 1 7 19A1.5 1.5 0 1 1 10 19ZM18.5 19A1.5 1.5 0 1 1 15.5 19A1.5 1.5 0 1 1 18.5 19Z";
    "folder": FOLDER, "";
    "folder.fill": "", FOLDER;
    "bookmark": BOOKMARK, "";
    "bookmark.fill": "", BOOKMARK;
    "message": BUBBLE, "";
    "message.fill": "", BUBBLE;
    "wifi": "M3 9.8C8 5 16 5 21 9.8M6 13.2C9.4 10 14.6 10 18 13.2M9 16.5C10.8 15 13.2 15 15 16.5M12 19.4V19.41", "";
    "square.grid.2x2": "M3.7 2.3H8.8Q10.2 2.3 10.2 3.7V8.8Q10.2 10.2 8.8 10.2H3.7Q2.3 10.2 2.3 8.8V3.7Q2.3 2.3 3.7 2.3ZM15.2 2.3H20.3Q21.7 2.3 21.7 3.7V8.8Q21.7 10.2 20.3 10.2H15.2Q13.8 10.2 13.8 8.8V3.7Q13.8 2.3 15.2 2.3ZM3.7 13.8H8.8Q10.2 13.8 10.2 15.2V20.3Q10.2 21.7 8.8 21.7H3.7Q2.3 21.7 2.3 20.3V15.2Q2.3 13.8 3.7 13.8ZM15.2 13.8H20.3Q21.7 13.8 21.7 15.2V20.3Q21.7 21.7 20.3 21.7H15.2Q13.8 21.7 13.8 20.3V15.2Q13.8 13.8 15.2 13.8Z", "";
    "square.grid.2x2.fill": "", "M3.5 1.6H9Q10.9 1.6 10.9 3.5V9Q10.9 10.9 9 10.9H3.5Q1.6 10.9 1.6 9V3.5Q1.6 1.6 3.5 1.6ZM15 1.6H20.5Q22.4 1.6 22.4 3.5V9Q22.4 10.9 20.5 10.9H15Q13.1 10.9 13.1 9V3.5Q13.1 1.6 15 1.6ZM3.5 13.1H9Q10.9 13.1 10.9 15V20.5Q10.9 22.4 9 22.4H3.5Q1.6 22.4 1.6 20.5V15Q1.6 13.1 3.5 13.1ZM15 13.1H20.5Q22.4 13.1 22.4 15V20.5Q22.4 22.4 20.5 22.4H15Q13.1 22.4 13.1 20.5V15Q13.1 13.1 15 13.1Z";
    "doc.on.doc": "M9 7.5V4.2Q9 3 10.2 3H14.5L19.5 8V15.8Q19.5 17 18.3 17H15M14.3 3.3V8.2H19.2M4.5 8.7Q4.5 7.5 5.7 7.5H10L15 12.5V19.8Q15 21 13.8 21H5.7Q4.5 21 4.5 19.8ZM9.8 7.8V12.7H14.7", "";
    "line.3.horizontal": "M4 6.5H20M4 12H20M4 17.5H20", "";
    "square.and.pencil": "M12.5 4.5H6.5Q4 4.5 4 7V17.5Q4 20 6.5 20H17Q19.5 20 19.5 17.5V11.5M9.8 14.2L10.6 11.4L18.8 3.2L20.8 5.2L12.6 13.4Z", "";
    "music.note": "M11.4 18V5.4", "M12.3 18A3.4 2.8 0 1 1 5.5 18A3.4 2.8 0 1 1 12.3 18ZM10.5 5.6C10.5 4.7 11 4.2 11.8 4L17 2.7C17.8 2.5 18.2 2.9 18.2 3.6V6.9C18.2 7.6 17.8 8 17.1 8.2L10.5 9.8Z";
    "person.2.fill": "", "M12 8.2A3.2 3.4 0 1 1 5.6 8.2A3.2 3.4 0 1 1 12 8.2ZM1.6 19C1.6 15.6 4.6 13.4 8.8 13.4C10.3 13.4 11.6 13.7 12.7 14.2C11 15.4 10.1 17.1 10.1 19ZM19.9 7.6A3.4 3.7 0 1 1 13.1 7.6A3.4 3.7 0 1 1 19.9 7.6ZM11.3 19C11.3 15.4 13.6 13 16.8 13C20 13 22.6 15.4 22.6 19Z";
    "calendar": "M4 5.5H20V20H4ZM4 10H20M8 3.5V7M16 3.5V7", "";
    "clock": "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM12 6.8V12L15.5 14", "";
    "trash.fill": "", "M9.2 2.6H14.8C15.8 2.6 16.4 3.2 16.4 4.2V4.8H20.2C20.7 4.8 21 5.1 21 5.6C21 6.1 20.7 6.4 20.2 6.4H19.3L18.4 19.4C18.3 20.8 17.4 21.6 16.1 21.6H7.9C6.6 21.6 5.7 20.8 5.6 19.4L4.7 6.4H3.8C3.3 6.4 3 6.1 3 5.6C3 5.1 3.3 4.8 3.8 4.8H7.6V4.2C7.6 3.2 8.2 2.6 9.2 2.6ZM9.2 4.8H14.8V4.2H9.2ZM8.3 9L8.8 18.6H10L9.5 9ZM11.4 9V18.6H12.6V9ZM14.5 9L14 18.6H15.2L15.7 9Z";
    "flag": FLAG_POLE_AND_CLOTH, "";
    "flag.fill": "M5 21.5V3.5", "M5 4C7 3 9.5 3 12 4.2C14.5 5.4 17 5.4 19.5 4.4V14.2C17 15.2 14.5 15.2 12 14C9.5 12.8 7 12.8 5 13.8Z";
    "pin": PIN, "";
    "pin.fill": "M12 15.5V21.5", "M8 2.8H16C16.6 2.8 16.9 3.2 16.7 3.7L15.3 6.6V10.4C17.2 11.3 18.4 12.9 18.6 14.7C18.6 15.3 18.3 15.6 17.7 15.6H6.3C5.7 15.6 5.4 15.3 5.4 14.7C5.6 12.9 6.8 11.3 8.7 10.4V6.6L7.3 3.7C7.1 3.2 7.4 2.8 8 2.8Z";
    "tray": "M3 13L6 5.8Q6.4 5 7.3 5H16.7Q17.6 5 18 5.8L21 13V17.5Q21 19 19.5 19H4.5Q3 19 3 17.5ZM3 13H8.2C8.6 15 10.1 16 12 16C13.9 16 15.4 15 15.8 13H21", "";
    "archivebox": "M3.5 4.5H20.5V8.5H3.5ZM5 8.5V18Q5 19.8 6.8 19.8H17.2Q19 19.8 19 18V8.5M9.5 12H14.5", "";
    "globe": "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM3.2 12H20.8M12 3C14.7 5.4 16 8.5 16 12C16 15.5 14.7 18.6 12 21C9.3 18.6 8 15.5 8 12C8 8.5 9.3 5.4 12 3Z", "";
    "square.and.arrow.up": "M12 15V3.5M7.8 7.5L12 3.5L16.2 7.5M8 10.5H5V20.5H19V10.5H16", "";
    "checkmark.circle.fill": "", concat_filled!("M8.5 11.4L7.4 12.5L11 16.2L16.9 9.2L15.6 8.2L10.9 13.9Z");
    "plus.circle.fill": "", concat_filled!("M11.2 7.5V11.2H7.5V12.8H11.2V16.5H12.8V12.8H16.5V11.2H12.8V7.5Z");
    "minus.circle": "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM8 12H16", "";
    "minus.circle.fill": "", concat_filled!("M7.5 11.2V12.8H16.5V11.2Z");
    "questionmark.circle": "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM9.4 9.6A2.6 2.6 0 1 1 13.2 11.9Q12 12.6 12 13.8M12 16.6V16.61", "";
    "exclamationmark.circle": "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM12 7.3V13M12 16.4V16.41", "";
    "person.crop.circle": "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM14.8 9.6A2.8 2.8 0 1 1 9.2 9.6A2.8 2.8 0 1 1 14.8 9.6ZM6 18.3C7 16 9.2 14.7 12 14.7C14.8 14.7 17 16 18 18.3", "";
    "clock.fill": "", concat_filled!("M11.2 6.5V12.5L15.2 14.8L16 13.4L12.8 11.6V6.5Z");
    "doc": "M6 4.7Q6 3 7.7 3H13.5L18.5 8V19.3Q18.5 21 16.8 21H7.7Q6 21 6 19.3ZM13.3 3.2V8.2H18.3", "";
    "doc.text": "M6 4.7Q6 3 7.7 3H13.5L18.5 8V19.3Q18.5 21 16.8 21H7.7Q6 21 6 19.3ZM13.3 3.2V8.2H18.3M9 12.5H15.5M9 16H15.5", "";
    "eye": "M2.5 12C5 8 8.2 6 12 6C15.8 6 19 8 21.5 12C19 16 15.8 18 12 18C8.2 18 5 16 2.5 12ZM15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12Z", "";
    "eye.slash": "M2.5 12C5 8 8.2 6 12 6C15.8 6 19 8 21.5 12C19 16 15.8 18 12 18C8.2 18 5 16 2.5 12ZM15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12ZM4.5 4L19.5 20", "";
    "link": "M10.2 13.8A4 4 0 0 0 15.9 13.8L19 10.7A4 4 0 0 0 13.3 5L11.8 6.5M13.8 10.2A4 4 0 0 0 8.1 10.2L5 13.3A4 4 0 0 0 10.7 19L12.2 17.5", "";
    "paperclip": "M19 11.5L11.8 18.7A4.6 4.6 0 0 1 5.3 12.2L13 4.5A3 3 0 0 1 17.3 8.8L9.7 16.4A1.5 1.5 0 0 1 7.5 14.2L14.2 7.5", "";
    "camera": "M3 9.2Q3 7.5 4.7 7.5H7.5L9 5H15L16.5 7.5H19.3Q21 7.5 21 9.2V17.3Q21 19 19.3 19H4.7Q3 19 3 17.3ZM15.5 13A3.5 3.5 0 1 1 8.5 13A3.5 3.5 0 1 1 15.5 13Z", "";
    "camera.fill": "", "M3 9.2Q3 7.5 4.7 7.5H7.5L9 5H15L16.5 7.5H19.3Q21 7.5 21 9.2V17.3Q21 19 19.3 19H4.7Q3 19 3 17.3ZM15.5 13A3.5 3.5 0 1 0 8.5 13A3.5 3.5 0 1 0 15.5 13Z";
    "phone": PHONE, "";
    "phone.fill": "", PHONE;
    "video": "M3 8Q3 6.3 4.7 6.3H13.8Q15.5 6.3 15.5 8V16Q15.5 17.7 13.8 17.7H4.7Q3 17.7 3 16ZM15.5 10.7L21 7.5V16.5L15.5 13.3", "";
    "video.fill": "", "M3 8Q3 6.3 4.7 6.3H13.8Q15.5 6.3 15.5 8V16Q15.5 17.7 13.8 17.7H4.7Q3 17.7 3 16ZM16.8 10.6L21.3 7.5V16.5L16.8 13.4Z";
    "map": "M3 6.2L9 4L15 6.2L21 4V17.8L15 20L9 17.8L3 20ZM9 4V17.8M15 6.2V20", "";
    "location": LOCATION, "";
    "location.fill": "", LOCATION;
    "paperplane": "M21 3L3 10.2L10 14L13.8 21ZM21 3L10 14", "";
    "paperplane.fill": "", "M21 3L13.8 21L10.6 14.6L15.5 8.5L9.4 13.4L3 10.2Z";
    "tag": "M12.3 3.5H19Q20.5 3.5 20.5 5V11.7L12 20.2Q11 21.2 10 20.2L3.8 14Q2.8 13 3.8 12ZM16.6 7.4V7.41", "";
    "tag.fill": "", "M12.3 3.5H19Q20.5 3.5 20.5 5V11.7L12 20.2Q11 21.2 10 20.2L3.8 14Q2.8 13 3.8 12ZM17.8 7.4A1.2 1.2 0 1 0 15.4 7.4A1.2 1.2 0 1 0 17.8 7.4Z";
    "gift": "M4.5 12H19.5V20.5H4.5ZM3 8H21V12H3ZM12 8V20.5M12 8C9 8 7 7 7 5.2C7 3.2 10.5 2.6 12 8C13.5 2.6 17 3.2 17 5.2C17 7 15 8 12 8Z", "";
    "creditcard": "M3 7Q3 5.3 4.7 5.3H19.3Q21 5.3 21 7V17Q21 18.7 19.3 18.7H4.7Q3 18.7 3 17ZM3 9.7H21M6.5 14.8H10", "";
    "chart.bar": "M4 13H7.5V20H4ZM10.2 4H13.8V20H10.2ZM16.5 9H20V20H16.5Z", "";
    "chart.bar.fill": "", "M3.2 12.5H8V20.8H3.2ZM9.6 3.2H14.4V20.8H9.6ZM16 8.2H20.8V20.8H16Z";
    "cloud": CLOUD, "";
    "cloud.fill": "", CLOUD;
    "book": "M12 6.2C9.5 4.5 6.3 4.2 3 5V18.5C6.3 17.7 9.5 18 12 19.7C14.5 18 17.7 17.7 21 18.5V5C17.7 4.2 14.5 4.5 12 6.2ZM12 6.2V19.7", "";
    "play": "M7.5 4.8L19 12L7.5 19.2Z", "";
    "pause": "M7.3 5.5H9.9V18.5H7.3ZM14.1 5.5H16.7V18.5H14.1Z", "";
    "stop.fill": "", "M6.5 5H17.5Q19 5 19 6.5V17.5Q19 19 17.5 19H6.5Q5 19 5 17.5V6.5Q5 5 6.5 5Z";
    "backward.fill": "", "M21 6V18L12 12ZM12 6V18L3 12Z";
    "forward.fill": "", "M3 6L12 12L3 18ZM12 6L21 12L12 18Z";
    "speaker.wave.2": "M4 9.5H7.5L12 5.5V18.5L7.5 14.5H4ZM15 9.2A4 4 0 0 1 15 14.8M17.8 6.5A8 8 0 0 1 17.8 17.5", "";
    "mic": "M9 6.5A3 3 0 0 1 15 6.5V11.5A3 3 0 0 1 9 11.5ZM5.5 11.5A6.5 6.5 0 0 0 18.5 11.5M12 18V21M8.5 21H15.5", "";
    "mic.fill": "M5.5 11.5A6.5 6.5 0 0 0 18.5 11.5M12 18V21M8.5 21H15.5", "M9 6.5A3 3 0 0 1 15 6.5V11.5A3 3 0 0 1 9 11.5Z";
    "drop": DROP, "";
    "drop.fill": "", DROP;
    "sun.max.fill": "M12 2.5V4.6M12 19.4V21.5M2.5 12H4.6M19.4 12H21.5M5.3 5.3L6.8 6.8M17.2 17.2L18.7 18.7M5.3 18.7L6.8 17.2M17.2 6.8L18.7 5.3", "M16.8 12A4.8 4.8 0 1 1 7.2 12A4.8 4.8 0 1 1 16.8 12Z";
    "cart.fill": CART, "M5.9 7H20.4L18.2 15.5H7.6ZM10 19A1.5 1.5 0 1 1 7 19A1.5 1.5 0 1 1 10 19ZM18.5 19A1.5 1.5 0 1 1 15.5 19A1.5 1.5 0 1 1 18.5 19Z";
    "envelope.fill": "", "M3.3 7.6L12 14.2L20.7 7.6V17.3Q20.7 19 19 19H5Q3.3 19 3.3 17.3ZM4.2 5.5H19.8L12 11.5Z";
    "square.and.arrow.down": "M12 3.5V15M7.8 11L12 15L16.2 11M8 9.5H5V20.5H19V9.5H16", "";
    "arrow.up.right": "M6.5 17.5L17.5 6.5M8.5 6.5H17.5V15.5", "";
    "arrow.counterclockwise": "M4.5 12A7.5 7.5 0 1 0 7.2 6.2M6.7 2.8V6.7H10.6", "";
}

/// The parts of a label a custom style arranges.
pub struct LabelStyleConfiguration {
    /// The words of the label.
    pub title: AnyView,
    /// The icon of the label.
    pub icon: AnyView,
}
/// What labels show; set it with `.label_style(..)`.
#[derive(Clone, Default, PartialEq)]
pub enum LabelStyle {
    /// Depends on where the label is; toolbars only have room for the icon.
    #[default]
    Automatic,
    IconOnly,
    TitleOnly,
    TitleAndIcon,
    Custom(MakeBody<LabelStyleConfiguration>),
}
impl LabelStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const ICON_ONLY: Self = Self::IconOnly;
    pub const TITLE_ONLY: Self = Self::TitleOnly;
    pub const TITLE_AND_ICON: Self = Self::TitleAndIcon;
    /// A look of your own: `.labelStyle(::custom(|c| VStack((c.icon, c.title))))`.
    pub fn custom<V: View>(make_body: impl Fn(LabelStyleConfiguration) -> V + 'static) -> Self {
        Self::Custom(MakeBody::new(make_body))
    }
}

/// An icon next to a title. In `ui!`: `Label("Rain", systemImage: "cloud")`, or
/// `Label("Crab", image: .crab)` with an icon of the app.
#[allow(non_snake_case)]
pub fn Label(title: impl IntoLabel, icon: impl Into<Symbol>) -> impl View {
    LabelView { title: title.into_label(), icon: LabelIcon::Symbol(icon.into()) }
}
/// A [`Label`] with a view as its icon. In `ui!`: `Label { Text("Crab") } icon: {
/// Circle().fill(.red).frame(width: 20, height: 20) }`.
#[allow(non_snake_case)]
pub fn LabelViews(title: impl View, icon: impl View) -> impl View {
    LabelView { title, icon: LabelIcon::View(AnyView::new(icon)) }
}
#[derive(Clone)]
enum LabelIcon {
    Symbol(Symbol),
    View(AnyView),
}
#[derive(Clone)]
struct LabelView<T> {
    title: T,
    icon: LabelIcon,
}
primitive!([T: View] LabelView<T>, |this, cx| {
    use super::{Frame, HStack, VStack};
    // The title says it all.
    let (icon, in_swipe) = match this.icon {
        LabelIcon::Symbol(name) => {
            let filled = Image::symbol(filled(&name));
            (Either::Left(Image::symbol(name)), Either::Left(filled))
        }
        LabelIcon::View(view) => (Either::Right(view.clone()), Either::Right(view)),
    };
    let icon = icon.accessibility_hidden(true);
    let style = cx.env.label_style.clone();
    match (&cx.env.rows, style) {
        (_, LabelStyle::Custom(make)) => make.0(LabelStyleConfiguration { title: AnyView::new(this.title), icon: AnyView::new(icon) }).build(cx),
        (_, LabelStyle::TitleOnly) => this.title.build(cx),
        // Icons share a column.
        (Rows::Menu(_), _) => HStack((icon.frame(Frame::new().width(24)), this.title)).spacing(12.0).build(cx),
        (Rows::Palette(_), _) => {
            let title = this.title.font(Font::CAPTION.weight(FontWeight::MEDIUM)).line_limit(1);
            VStack((icon.font(Font::system(17)).frame(Frame::new().height(24)), title)).spacing(4.0).build(cx);
        }
        (Rows::Swipe(_), _) => super::rows::swipe_label(in_swipe, this.title, cx),
        (_, LabelStyle::IconOnly) => icon.overlay(super::ZStack(this.title).element(Unseen)).build(cx),
        (_, LabelStyle::Automatic) if cx.env.in_bar => {
            // Alone on its glass, an icon makes a circle.
            let tight = matches!(cx.env.button_style, super::ButtonStyle::Glass | super::ButtonStyle::GlassProminent);
            let icon = icon.overlay(super::ZStack(this.title).element(Unseen));
            icon.padding((Edge::HORIZONTAL, if tight { -8.0 } else { 0.0 })).build(cx)
        }
        // Rows of a list have a column for icons too.
        _ if cx.env.in_list => {
            let color = cx.env.foreground.clone().unwrap_or(cx.env.tint.into());
            HStack((icon.image_scale(ImageScale::Large).foreground_style(color).frame(Frame::new().width(24).height(0)), this.title)).spacing(16.0).build(cx)
        }
        _ => HStack((icon, this.title)).spacing(8.0).build(cx),
    }
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_as_large_as_those_of_ios() {
        for name in ICON_NAMES {
            let size = symbol_size(name).unwrap_or_else(|| panic!("no size for {name}"));
            for scale in [1.0, ImageScale::Large.factor()] {
                let b = icon(name).unwrap().outline(size, 400, scale).bounding_box();
                let (x, y, w, h) = size.ink;
                let off = [b.x0 - x * scale, b.y0 - y * scale, b.width() - w * scale, b.height() - h * scale];
                assert!(off.iter().all(|o| o.abs() < 4.0), "{name}: {off:?}");
            }
        }
    }
    #[test]
    fn every_icon_parses_and_stays_on_its_grid() {
        for name in ICON_NAMES {
            let i = icon(name).unwrap();
            for data in [i.stroke, i.fill] {
                let b = BezPath::from_svg(data).unwrap_or_else(|e| panic!("{name}: {e}")).bounding_box();
                assert!(b.x0 >= 0.0 && b.y0 >= 0.0 && b.x1 <= 24.0 && b.y1 <= 24.0, "{name} leaves the grid: {b:?}");
            }
        }
    }
}
