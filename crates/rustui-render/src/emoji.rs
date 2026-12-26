//! Colour emoji on Apple's systems. Their font keeps pictures in a format of
//! its own on iOS, which only CoreText reads, so CoreText draws them once for
//! each size and they are shown as images.

use rustui_core::geometry::{Affine, Point, Rect};
use rustui_core::scene::{DrawOp, Effect};
use rustui_core::text::GlyphRun;
use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::ptr::null;
use std::rc::Rc;
use std::sync::Arc;
use vello_gpu::peniko::{Blob, ImageAlphaType, ImageData, ImageFormat};

/// Room around the baseline's start, as parts of the font's size.
const LEFT: f64 = 0.1;
const ABOVE: f64 = 1.05;
const SIDE: f64 = 1.4;

/// Pictures by glyph and pixels to the em.
#[derive(Default)]
pub struct Emoji(HashMap<(u32, u32), ImageData>);

impl Emoji {
    /// The scene with its emoji as images.
    pub fn drawn<'a>(&mut self, ops: &'a [DrawOp], scale: f64) -> Cow<'a, [DrawOp]> {
        if !ops.iter().any(has_emoji) {
            return Cow::Borrowed(ops);
        }
        if self.0.len() > 1024 {
            self.0.clear();
        }
        let mut out = Vec::with_capacity(ops.len());
        for op in ops {
            match op {
                DrawOp::Glyphs { run, transform, .. } if is_emoji(run) => self.place(run, *transform, scale, &mut out),
                DrawOp::Lens { lens, content } => out.push(DrawOp::Lens { lens: *lens, content: Rc::new(self.drawn(content, scale).into_owned()) }),
                DrawOp::Group { effect, content } => {
                    let mut effect = effect.clone();
                    if let Effect::Mask(mask) = &mut effect {
                        *mask = Rc::new(self.drawn(mask, scale).into_owned());
                    }
                    out.push(DrawOp::Group { effect, content: Rc::new(self.drawn(content, scale).into_owned()) });
                }
                op => out.push(op.clone()),
            }
        }
        Cow::Owned(out)
    }

    fn place(&mut self, run: &GlyphRun, transform: Affine, scale: f64, out: &mut Vec<DrawOp>) {
        let grown = transform.determinant().abs().sqrt();
        let exact = f64::from(run.size) * scale * grown;
        // Emoji that change size are resampled rather than drawn at every size.
        let pixels = if grown == 1.0 { exact.round() } else { (exact / 16.0).ceil() * 16.0 };
        if !(1.0..=512.0).contains(&pixels) {
            return;
        }
        // Points for each pixel of the picture.
        let k = f64::from(run.size) / pixels;
        for g in &run.glyphs {
            let image = self.0.entry((g.id, pixels as u32)).or_insert_with(|| picture(g.id, pixels)).clone();
            // On whole pixels, so that it stays sharp.
            let at = Affine::scale(scale) * transform * Point::new(g.x.into(), g.y.into());
            let at = (Affine::scale(scale) * transform).inverse() * at.round();
            let corner = Point::new(at.x - (LEFT * pixels).round() * k, at.y - (ABOVE * pixels).round() * k);
            let rect = Rect::from_origin_size(corner, (f64::from(image.width) * k, f64::from(image.height) * k));
            out.push(DrawOp::Image { image, rect, sharp: false, transform });
        }
    }
}

fn has_emoji(op: &DrawOp) -> bool {
    match op {
        DrawOp::Glyphs { run, .. } => is_emoji(run),
        DrawOp::Lens { content, .. } => content.iter().any(has_emoji),
        DrawOp::Group { effect, content } => content.iter().any(has_emoji) || matches!(effect, Effect::Mask(m) if m.iter().any(has_emoji)),
        _ => false,
    }
}
fn is_emoji(run: &GlyphRun) -> bool {
    super::has_pictures(run.font.data.data(), run.font.index)
}

type Ref = *const c_void;
#[repr(C)]
struct CGPoint {
    x: f64,
    y: f64,
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(allocator: Ref, text: *const c_char, encoding: u32) -> Ref;
    fn CFRelease(object: Ref);
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: Ref;
    fn CGColorSpaceCreateWithName(name: Ref) -> Ref;
    fn CGBitmapContextCreate(data: *mut c_void, width: usize, height: usize, bits: usize, row: usize, space: Ref, info: u32) -> Ref;
}
#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTFontCreateWithName(name: Ref, size: f64, matrix: Ref) -> Ref;
    fn CTFontDrawGlyphs(font: Ref, glyphs: *const u16, positions: *const CGPoint, count: usize, context: Ref);
}

/// Draws a glyph of the system's emoji font.
fn picture(glyph: u32, pixels: f64) -> ImageData {
    const NAME: &CStr = c"AppleColorEmoji";
    const UTF8: u32 = 0x0800_0100;
    const PREMULTIPLIED_LAST: u32 = 1;
    let side = (SIDE * pixels).ceil() as usize;
    let mut data = vec![0u8; side * side * 4];
    // CoreGraphics counts from the bottom.
    let at = CGPoint { x: (LEFT * pixels).round(), y: side as f64 - (ABOVE * pixels).round() };
    let glyph = glyph as u16;
    // SAFETY: the context writes to `data` only until it is released, and
    // everything created here is released once. Null is passed only where it
    // stands for a default.
    unsafe {
        let name = CFStringCreateWithCString(null(), NAME.as_ptr(), UTF8);
        let font = CTFontCreateWithName(name, pixels, null());
        let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        let context = CGBitmapContextCreate(data.as_mut_ptr().cast(), side, side, 8, side * 4, space, PREMULTIPLIED_LAST);
        if !font.is_null() && !context.is_null() {
            CTFontDrawGlyphs(font, &glyph, &at, 1, context);
        }
        [context, space, font, name].into_iter().filter(|r| !r.is_null()).for_each(|r| CFRelease(r));
    }
    let size = side as u32;
    ImageData { data: Blob::new(Arc::new(data)), format: ImageFormat::Rgba8, alpha_type: ImageAlphaType::AlphaPremultiplied, width: size, height: size }
}
