//! Pictures: files of pixels, decoded at about the size they are shown and off
//! the main thread when they are large, and drawings made of paths.

use crate::state::request_repaint;
use crate::task;
use image::metadata::Orientation;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageFormat as Format, ImageReader};
use kurbo::BezPath;
use peniko::{Blob, Brush, ImageAlphaType, ImageData, ImageFormat};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Cursor;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};

/// A decoded file. Most have one frame.
pub struct Decoded {
    /// The size of the picture in the file, which can be larger than that of
    /// the frames.
    pub natural: (u32, u32),
    /// One, or several if it moves.
    pub frames: Vec<Frame>,
}
/// A picture of an animation.
pub struct Frame {
    /// 8-bit RGBA.
    pub image: ImageData,
    /// Seconds until the next one.
    pub delay: f64,
}
/// Turns 8-bit RGBA pixels into a picture the renderer knows.
pub fn pixels(data: Vec<u8>, (width, height): (u32, u32), premultiplied: bool) -> ImageData {
    let alpha_type = if premultiplied { ImageAlphaType::AlphaPremultiplied } else { ImageAlphaType::Alpha };
    ImageData { data: Blob::new(Arc::new(data)), format: ImageFormat::Rgba8, alpha_type, width, height }
}
/// The size that fits in a square of this many pixels, and never larger.
pub fn fitted((width, height): (u32, u32), limit: u32) -> (u32, u32) {
    let longer = width.max(height);
    if longer <= limit {
        return (width, height);
    }
    let shrink = |v: u32| ((u64::from(v) * u64::from(limit) + u64::from(longer) / 2) / u64::from(longer)).max(1) as u32;
    (shrink(width), shrink(height))
}
/// How many bytes the frames of a moving picture may take, before they are made
/// smaller.
pub const MOST_FRAME_BYTES: u64 = 64 << 20;

/// Decodes a file, with neither side longer than `limit` pixels.
pub(crate) fn decode(bytes: &[u8], limit: u32) -> Result<Decoded, String> {
    if let Some(done) = crate::platform::decode_image(bytes, limit) {
        return done;
    }
    let read = || ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string());
    let error = |e: image::ImageError| e.to_string();
    let frames = match read()?.format() {
        Some(Format::Gif) => Some(image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).map_err(error)?.into_frames()),
        Some(Format::WebP) => {
            let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes)).map_err(error)?;
            decoder.has_animation().then(|| decoder.into_frames())
        }
        _ => None,
    };
    if let Some(frames) = frames {
        return decode_frames(frames, limit).map_err(error);
    }
    let mut decoder = read()?.into_decoder().map_err(error)?;
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(error)?;
    image.apply_orientation(turn);
    let natural = (image.width(), image.height());
    Ok(Decoded { natural, frames: vec![Frame { image: shrunk(image, fitted(natural, limit)), delay: 0.0 }] })
}
fn shrunk(image: DynamicImage, size: (u32, u32)) -> ImageData {
    let image = if (image.width(), image.height()) == size { image } else { image.thumbnail_exact(size.0, size.1) };
    pixels(image.into_rgba8().into_raw(), size, false)
}
fn decode_frames(frames: image::Frames, limit: u32) -> image::ImageResult<Decoded> {
    let mut out = Decoded { natural: (0, 0), frames: Vec::new() };
    let mut size = (0, 0);
    let mut used = 0;
    for frame in frames {
        let (numerator, denominator) = frame.as_ref().map_or((0, 1), |f| f.delay().numer_denom_ms());
        let image = DynamicImage::from(frame?.into_buffer());
        if out.frames.is_empty() {
            out.natural = (image.width(), image.height());
            size = fitted(out.natural, limit);
        }
        used += u64::from(size.0) * u64::from(size.1) * 4;
        if used > MOST_FRAME_BYTES {
            break;
        }
        let delay = f64::from(numerator) / f64::from(denominator.max(1)) / 1000.0;
        // As browsers and iOS do with files that ask for no time at all.
        out.frames.push(Frame { image: shrunk(image, size), delay: if delay < 0.011 { 0.1 } else { delay } });
    }
    if out.frames.is_empty() {
        return Err(image::ImageError::IoError(std::io::Error::other("the picture has no frames")));
    }
    Ok(out)
}
/// The size of the picture in a file, from its first bytes.
fn natural_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut decoder = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    let turned = [Orientation::Rotate90, Orientation::Rotate270, Orientation::Rotate90FlipH, Orientation::Rotate270FlipH];
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    Some(if turned.contains(&turn) { (height, width) } else { (width, height) })
}

/// Runs `work`, but only a few of them at a time. For background threads.
pub(crate) fn in_turn<T>(work: impl FnOnce() -> T) -> T {
    static FREE: (Mutex<u32>, Condvar) = (Mutex::new(3), Condvar::new());
    let mut free = FREE.1.wait_while(FREE.0.lock().unwrap_or_else(|e| e.into_inner()), |n| *n == 0).unwrap_or_else(|e| e.into_inner());
    *free -= 1;
    drop(free);
    let result = work();
    *FREE.0.lock().unwrap_or_else(|e| e.into_inner()) += 1;
    FREE.1.notify_one();
    result
}

/// Pictures with fewer pixels are decoded where they are drawn, so that they are
/// there at once.
const SMALL: u64 = 512 * 512;
thread_local! {
    static AT_ONCE: Cell<bool> = const { Cell::new(false) };
}
/// Whether to decode everything where it is drawn, for screenshots.
pub fn decode_at_once(on: bool) {
    AT_ONCE.set(on);
}

/// A picture file, and its pixels at the size they were last needed.
pub(crate) struct Picture {
    bytes: Bytes,
    /// Pixels of the file itself.
    pub natural: (u32, u32),
    shown: RefCell<Vec<Frame>>,
    /// The longer side the frames were made for.
    limit: Cell<u32>,
    /// It was decoded before its size on screen was known.
    is_guess: Cell<bool>,
    /// The size being decoded, if one is.
    wanted: Cell<Option<u32>>,
    failed: Cell<bool>,
}
#[derive(Clone)]
enum Bytes {
    None,
    Static(&'static [u8]),
    Shared(Arc<[u8]>),
}
impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        match self {
            Bytes::None => &[],
            Bytes::Static(b) => b,
            Bytes::Shared(b) => b,
        }
    }
}
impl Picture {
    fn with(bytes: Bytes, natural: (u32, u32), frames: Vec<Frame>, limit: u32, is_guess: bool) -> Rc<Self> {
        Rc::new(Picture {
            bytes,
            natural,
            shown: RefCell::new(frames),
            limit: Cell::new(limit),
            is_guess: Cell::new(is_guess),
            wanted: Cell::default(),
            failed: Cell::default(),
        })
    }
    /// A file that comes with the app, which is only read once.
    pub fn bundled(bytes: &'static [u8]) -> Result<Rc<Self>, String> {
        thread_local! {
            static KNOWN: RefCell<HashMap<*const u8, Rc<Picture>>> = RefCell::default();
        }
        if let Some(known) = KNOWN.with_borrow(|k| k.get(&bytes.as_ptr()).cloned()) {
            return Ok(known);
        }
        let new = Self::open(Bytes::Static(bytes))?;
        KNOWN.with_borrow_mut(|k| k.insert(bytes.as_ptr(), new.clone()));
        Ok(new)
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Rc<Self>, String> {
        Self::open(Bytes::Shared(bytes.into()))
    }
    fn open(bytes: Bytes) -> Result<Rc<Self>, String> {
        if let Some(natural) = natural_size(bytes.as_ref()) {
            return Ok(Self::with(bytes, natural, Vec::new(), 0, false));
        }
        // What only the system can read has to be decoded to know its size.
        let decoded = decode(bytes.as_ref(), u32::MAX)?;
        Ok(Self::with(bytes, decoded.natural, decoded.frames, u32::MAX, true))
    }
    /// A file that was decoded already, to find out if that works.
    pub fn decoded(bytes: Arc<[u8]>, decoded: Decoded, limit: u32) -> Rc<Self> {
        Self::with(Bytes::Shared(bytes), decoded.natural, decoded.frames, limit, true)
    }
    pub fn from_pixels(image: ImageData) -> Rc<Self> {
        let natural = (image.width, image.height);
        Self::with(Bytes::None, natural, vec![Frame { image, delay: 0.0 }], u32::MAX, false)
    }
    /// The file it was read from, or a PNG of its pixels.
    pub(crate) fn file(&self) -> Option<Vec<u8>> {
        if !self.bytes.as_ref().is_empty() {
            return Some(self.bytes.as_ref().to_vec());
        }
        let shown = self.shown.borrow();
        let image = &shown.first()?.image;
        let mut png = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut png);
        image::ImageEncoder::write_image(encoder, image.data.data(), image.width, image.height, image::ExtendedColorType::Rgba8).ok()?;
        Some(png)
    }
    /// The bytes it takes in memory.
    pub fn weight(&self) -> usize {
        let frames: usize = self.shown.borrow().iter().map(|f| f.image.data.data().len()).sum();
        self.bytes.as_ref().len() + frames
    }

    /// The pixels to draw for a longer side of `pixels` on screen at a time, and
    /// how long they are right. Nothing while they are being decoded, after which
    /// there is another frame.
    pub fn image(self: &Rc<Self>, pixels: f64, now: f64, moves: bool) -> Option<(ImageData, Option<f64>)> {
        self.prepare(pixels);
        let frames = self.shown.borrow();
        let length: f64 = frames.iter().map(|f| f.delay).sum();
        if frames.len() < 2 || !moves || length <= 0.0 {
            return frames.first().map(|f| (f.image.clone(), None));
        }
        let mut left = now.rem_euclid(length);
        let at = frames.iter().position(|f| {
            left -= f.delay;
            left < 0.0
        });
        frames.get(at.unwrap_or(0)).map(|f| (f.image.clone(), Some((-left).max(0.001))))
    }
    /// Decodes at half the size, a quarter and so on, if that is enough.
    fn prepare(self: &Rc<Self>, pixels: f64) {
        let longer = self.natural.0.max(self.natural.1);
        let mut limit = longer.max(1);
        while f64::from(limit) / 2.0 >= pixels.max(16.0) {
            limit = limit.div_ceil(2);
        }
        let have = self.limit.get().min(longer);
        let enough = have >= limit && !(self.is_guess.get() && have / 2 >= limit);
        if enough || self.failed.get() || self.wanted.get() == Some(limit) || matches!(self.bytes, Bytes::None) {
            return;
        }
        let size = u64::from(self.natural.0) * u64::from(self.natural.1);
        if self.limit.get() == 0 && (size <= SMALL || AT_ONCE.get()) {
            return self.finish(limit, decode(self.bytes.as_ref(), limit));
        }
        self.wanted.set(Some(limit));
        let (bytes, this) = (self.bytes.clone(), Rc::downgrade(self));
        task::spawn(
            move || in_turn(|| decode(bytes.as_ref(), limit)),
            move |result| {
                if let Some(this) = this.upgrade() {
                    this.finish(limit, result);
                    request_repaint();
                }
            },
        );
    }
    fn finish(&self, limit: u32, result: Result<Decoded, String>) {
        if self.wanted.get() == Some(limit) {
            self.wanted.set(None);
        }
        match result {
            Ok(decoded) => {
                self.shown.replace(decoded.frames);
                self.limit.set(limit);
                self.is_guess.set(false);
            }
            Err(e) => {
                eprintln!("rustui: a picture cannot be shown: {e}");
                self.failed.set(true);
            }
        }
    }
}

// Drawings

/// A drawing made of paths, which `resources!` makes from an SVG file.
#[doc(hidden)]
#[derive(Debug, PartialEq)]
pub struct VectorImage {
    pub width: f64,
    pub height: f64,
    pub paths: &'static [VectorPath],
}
#[doc(hidden)]
#[derive(Debug, PartialEq)]
pub struct VectorPath {
    /// The outline in the syntax of SVG.
    pub data: &'static str,
    pub paint: VectorPaint,
    pub stroke: Option<VectorStroke>,
}
#[doc(hidden)]
#[derive(Debug, PartialEq)]
pub enum VectorPaint {
    Color([f32; 4]),
    /// From one point to another, with places from 0 to 1 and their colours.
    Linear([f64; 4], &'static [(f32, [f32; 4])]),
    /// Around a point as far as a radius, starting from another point.
    Radial([f64; 5], &'static [(f32, [f32; 4])]),
}
#[doc(hidden)]
#[derive(Debug, PartialEq)]
pub struct VectorStroke {
    pub width: f64,
    /// 0 for butt, 1 for round, 2 for square.
    pub cap: u8,
    /// 0 for miter, 1 for round, 2 for bevel.
    pub join: u8,
}
impl VectorPaint {
    /// How much of what is behind it can be seen, for icons.
    fn opacity(&self) -> f32 {
        match self {
            VectorPaint::Color(c) => c[3],
            VectorPaint::Linear(_, stops) | VectorPaint::Radial(_, stops) => stops.iter().map(|s| s.1[3]).fold(0.0, f32::max),
        }
    }
    fn brush(&self) -> Brush {
        use peniko::color::{AlphaColor, Srgb};
        let stops = |stops: &[(f32, [f32; 4])]| -> Vec<peniko::ColorStop> { stops.iter().map(|(at, c)| (*at, AlphaColor::<Srgb>::new(*c)).into()).collect() };
        match self {
            VectorPaint::Color(c) => Brush::Solid(AlphaColor::new(*c)),
            VectorPaint::Linear([x0, y0, x1, y1], s) => Brush::Gradient(peniko::Gradient::new_linear((*x0, *y0), (*x1, *y1)).with_stops(&stops(s)[..])),
            VectorPaint::Radial([fx, fy, cx, cy, r], s) => {
                Brush::Gradient(peniko::Gradient::new_two_point_radial((*fx, *fy), 0.0, (*cx, *cy), *r as f32).with_stops(&stops(s)[..]))
            }
        }
    }
}
/// The outlines of a drawing with what fills them. `weight` makes the lines of an
/// icon as heavy as text of that weight.
pub(crate) fn outlines(image: &'static VectorImage, weight: Option<u16>) -> Rc<Vec<(BezPath, Brush, f32)>> {
    type Known = HashMap<(*const VectorImage, Option<u16>), Rc<Vec<(BezPath, Brush, f32)>>>;
    thread_local! {
        static KNOWN: RefCell<Known> = RefCell::default();
    }
    let make = || {
        let heavier = weight.map_or(1.0, |w| line_width(w) / line_width(400));
        let outline = |p: &VectorPath| {
            let path = BezPath::from_svg(p.data).unwrap_or_default();
            let path = match &p.stroke {
                None => path,
                Some(s) => {
                    let cap = [kurbo::Cap::Butt, kurbo::Cap::Round, kurbo::Cap::Square][usize::from(s.cap.min(2))];
                    let join = [kurbo::Join::Miter, kurbo::Join::Round, kurbo::Join::Bevel][usize::from(s.join.min(2))];
                    let style = kurbo::Stroke::new(s.width * heavier).with_caps(cap).with_join(join);
                    kurbo::stroke(path.elements().iter().copied(), &style, &kurbo::StrokeOpts::default(), image.height.max(1.0) / 1200.0)
                }
            };
            (path, p.paint.brush(), p.paint.opacity())
        };
        Rc::new(image.paths.iter().map(outline).collect())
    };
    KNOWN.with_borrow_mut(|k| k.entry((std::ptr::from_ref(image), weight)).or_insert_with(make).clone())
}
/// The lines of built-in icons on their grid of 24, as thick as those of Apple's
/// symbols.
pub(crate) fn line_width(weight: u16) -> f64 {
    const WIDTHS: [f64; 9] = [0.51, 0.81, 1.32, 1.79, 2.14, 2.44, 2.85, 3.4, 3.86];
    let at = (f64::from(weight) / 100.0 - 1.0).clamp(0.0, 8.0);
    let (low, high) = (WIDTHS[at.floor() as usize], WIDTHS[at.ceil() as usize]);
    low + (high - low) * at.fract()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let image = DynamicImage::from(image::RgbaImage::from_pixel(width, height, image::Rgba([255, 0, 0, 255])));
        image.write_to(&mut Cursor::new(&mut out), Format::Png).unwrap();
        out
    }

    #[test]
    fn pictures_are_decoded_about_as_large_as_they_are_shown() {
        let picture = Picture::from_bytes(&png(400, 100)).unwrap();
        assert_eq!(picture.natural, (400, 100));
        let size = |pixels| picture.image(pixels, 0.0, true).map(|i| (i.0.width, i.0.height));
        assert_eq!(size(90.0), Some((100, 25)));
        assert_eq!(picture.weight(), png(400, 100).len() + 100 * 25 * 4);
        // Larger ones are made in the background, while the small one stays.
        assert_eq!(size(399.0), Some((100, 25)));
        while picture.wanted.get().is_some() {
            std::thread::yield_now();
            task::drain();
        }
        assert_eq!(size(399.0), Some((400, 100)));
        assert_eq!(size(50.0), Some((400, 100)));
        assert!(Picture::from_bytes(b"nothing").is_err());
    }

    #[test]
    fn moving_pictures_change_with_time() {
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
        for (red, ms) in [(255, 100), (0, 300)] {
            let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([red, 0, 0, 255]));
            let delay = image::Delay::from_numer_denom_ms(ms, 1);
            encoder.encode_frame(image::Frame::from_parts(image, 0, 0, delay)).unwrap();
        }
        drop(encoder);
        let picture = Picture::from_bytes(&bytes).unwrap();
        let red = |now, moves| picture.image(8.0, now, moves).map(|(i, left)| (i.data.data()[0], left.map(|l| (l * 100.0).round())));
        assert_eq!([red(0.05, true), red(0.2, true), red(0.45, true)], [Some((255, Some(5.0))), Some((0, Some(20.0))), Some((255, Some(5.0)))]);
        assert_eq!(red(0.2, false), Some((255, None)));
    }
}
