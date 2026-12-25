//! Bitmaps and the built-in icon set.

use super::ViewExt;
use super::accessibility::{AccessibilityExt, Unseen, icon_words};
use super::modifiers::ElementExt;
use crate::accessibility::{AccessCx, AccessibilityTraits};
use crate::element::*;
use crate::env::{Env, MakeBody, Rows};
use crate::geometry::*;
use crate::resource::{self, ImageResource, Locale};
use crate::scene::DrawOp;
use crate::style::{Color, ColorScheme, Font, FontWeight, LayoutDirection};
use crate::view::{AnyView, IntoLabel, View, primitive};
use kurbo::{Cap, Join, Stroke, StrokeOpts};
use peniko::ImageData;
use std::rc::Rc;

#[derive(Clone)]
enum Source {
    Icon(String),
    Bitmap(ImageData),
    Resource(ImageResource),
}

/// A picture, or a named icon that behaves like text.
#[derive(Clone)]
pub struct Image {
    source: Source,
    resizable: bool,
    decorative: bool,
}
/// A picture from the app's `resources/images`, in the version for the appearance and
/// screen it is shown on: `Image(ImageResource::LOGO)`.
#[allow(non_snake_case)]
pub fn Image(resource: ImageResource) -> Image {
    Image::from(Source::Resource(resource))
}
impl Image {
    fn from(source: Source) -> Self {
        Image { source, resizable: false, decorative: false }
    }
    /// A picture that says nothing, which VoiceOver leaves out.
    pub fn decorative(resource: ImageResource) -> Self {
        Image { decorative: true, ..Image(resource) }
    }
    /// An icon from the built-in set, named after the matching SF Symbol.
    /// See [`ICON_NAMES`].
    pub fn system(name: impl Into<String>) -> Self {
        Self::from(Source::Icon(name.into()))
    }
    /// Decodes PNG or JPEG data.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        Ok(Self::from(Source::Bitmap(resource::decode(bytes)?)))
    }
    /// Uses 8-bit RGBA pixels with straight alpha.
    ///
    /// # Panics
    /// If `pixels` does not hold `width * height` pixels.
    pub fn from_rgba(pixels: Vec<u8>, width: u32, height: u32) -> Self {
        assert_eq!(pixels.len(), width as usize * height as usize * 4, "pixel buffer does not match the image size");
        Self::from(Source::Bitmap(resource::from_rgba(pixels, width, height)))
    }
    /// Lets the image take the size it is offered instead of its own.
    pub fn resizable(mut self) -> Self {
        self.resizable = true;
        self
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
pub(crate) fn filled(name: &str) -> String {
    let fill = format!("{name}.fill");
    if ICON_NAMES.contains(&&fill[..]) { fill } else { name.to_string() }
}
impl Image {
    pub(crate) fn element(self, env: &Env) -> Rc<dyn Element> {
        let (speaks, resizable) = (!self.decorative, self.resizable);
        match self.source {
            Source::Bitmap(image) => Rc::new(BitmapEl { image, scale: 1.0, resizable, name: speaks.then_some("") }),
            Source::Resource(resource) => {
                let (image, scale) = resource.load(env.scheme == ColorScheme::Dark, env.display_scale);
                Rc::new(BitmapEl { image, scale, resizable, name: speaks.then_some(resource.name()) })
            }
            Source::Icon(name) => {
                let drawn = directional(&name, env.direction);
                let font = env.resolved_font();
                let color = env.foreground.unwrap_or(Color::PRIMARY).resolve(env.look());
                let icon = icon(drawn);
                debug_assert!(icon.is_some(), "no icon named {name:?}; see ICON_NAMES");
                let size = font.size * if env.in_bar { 1.45 } else { 1.18 };
                Rc::new(IconEl { icon, name, locale: env.locale.clone(), size, weight: font.weight.0, resizable, color })
            }
        }
    }
}
primitive!([] Image, |this, cx| {
    let el = this.element(&cx.env);
    cx.out.push(Node::shared(cx.id, el, vec![]));
});

struct BitmapEl {
    image: ImageData,
    /// Pixels per point.
    scale: f64,
    resizable: bool,
    /// Spoken, unless the picture is only decoration.
    name: Option<&'static str>,
}
impl Element for BitmapEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let own = Size::new(self.image.width as f64 / self.scale, self.image.height as f64 / self.scale);
        if self.resizable { Size::new(p.width.unwrap_or(own.width), p.height.unwrap_or(own.height)) } else { own }
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        cx.scene.ops.push(DrawOp::Image { image: self.image.clone(), rect: cx.bounds(), transform: cx.transform });
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        if let Some(name) = self.name {
            let mut e = cx.element(n);
            e.label = name.replace('_', " ");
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

struct IconEl {
    icon: Option<Icon>,
    name: String,
    locale: Locale,
    size: f64,
    weight: u16,
    resizable: bool,
    color: [f32; 4],
}
impl Element for IconEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        if self.resizable {
            let s = match (p.width, p.height) {
                (Some(w), Some(h)) => w.min(h),
                (Some(v), None) | (None, Some(v)) => v,
                _ => self.size,
            };
            return Size::new(s, s);
        }
        Size::new(self.size, self.size)
    }
    fn first_baseline(&self, _: &Node, size: Size, _: &mut LayoutCx) -> f64 {
        size.height * 0.81
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.color.map(f64::from));
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let Some(icon) = self.icon else { return };
        let mut color = [0.0; 4];
        color.iter_mut().zip(&cx.data).for_each(|(c, v)| *c = *v as f32);
        let brush = super::shapes::solid(color);
        let scale = Affine::scale_non_uniform(cx.size.width / 24.0, cx.size.height / 24.0);
        cx.with_transform(scale, |cx| {
            // Merged into a single path so translucent colours do not double up.
            let mut path = BezPath::from_svg(icon.fill).expect("icon data is valid");
            if !icon.stroke.is_empty() {
                let width = 1.0 + self.weight as f64 / 500.0;
                let style = Stroke::new(width).with_caps(Cap::Round).with_join(Join::Round);
                let line = BezPath::from_svg(icon.stroke).expect("icon data is valid");
                path.extend(kurbo::stroke(line.elements().iter().copied(), &style, &StrokeOpts::default(), 0.02));
            }
            cx.fill(path, brush);
        });
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut e = cx.element(n);
        e.label = resource::spoken(&icon_words(&self.name), &self.locale, &[]);
        e.identifier.clone_from(&self.name);
        e.traits.insert(AccessibilityTraits::IS_IMAGE);
        cx.push(e);
    }
    fn is_opaque(&self) -> bool {
        true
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
    "music.note": "M9.2 18V4.8L18.2 3V15.8", "M9.9 18A3.1 2.6 0 1 1 3.7 18A3.1 2.6 0 1 1 9.9 18ZM18.9 15.8A3.1 2.6 0 1 1 12.7 15.8A3.1 2.6 0 1 1 18.9 15.8Z";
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
}

/// The parts of a label a custom style arranges.
pub struct LabelStyleConfiguration {
    pub title: AnyView,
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
    pub fn custom<V: View>(make_body: impl Fn(LabelStyleConfiguration) -> V + 'static) -> Self {
        Self::Custom(MakeBody::new(make_body))
    }
}

/// An icon next to a title.
#[allow(non_snake_case)]
pub fn Label(title: impl IntoLabel, system_image: impl Into<String>) -> impl View {
    LabelView { title: title.into_label(), icon: system_image.into() }
}
#[derive(Clone)]
struct LabelView<T> {
    title: T,
    icon: String,
}
primitive!([T: View] LabelView<T>, |this, cx| {
    use super::{Frame, HStack, VStack};
    // The title says it all.
    let name = this.icon.clone();
    let icon = Image::system(this.icon).accessibility_hidden(true);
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
        (Rows::Swipe(_), _) => super::rows::swipe_label(Image::system(filled(&name)), this.title, cx),
        (_, LabelStyle::IconOnly) => icon.overlay(super::ZStack(this.title).element(Unseen)).build(cx),
        (_, LabelStyle::Automatic) if cx.env.in_bar => {
            // Alone on its glass, an icon makes a circle.
            let tight = matches!(cx.env.button_style, super::ButtonStyle::Glass | super::ButtonStyle::GlassProminent);
            let icon = icon.overlay(super::ZStack(this.title).element(Unseen));
            icon.padding((Edge::HORIZONTAL, if tight { -8.0 } else { 0.0 })).build(cx)
        }
        // Rows of a list have a column for icons too.
        _ if cx.env.in_list => {
            let color = cx.env.foreground.unwrap_or(cx.env.tint);
            HStack((icon.foreground_style(color).frame(Frame::new().width(24)), this.title)).spacing(16.0).build(cx)
        }
        _ => HStack((icon, this.title)).spacing(8.0).build(cx),
    }
});

#[cfg(test)]
mod tests {
    use super::*;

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
