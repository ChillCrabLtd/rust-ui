//! Decodes pictures with ImageIO on Apple's systems: every format they know, such
//! as HEIC and AVIF, in the right colours, and at the size that is needed without
//! unpacking all of a large photo.

use rustui_core::picture::{Decoded, Frame, MOST_FRAME_BYTES, fitted, pixels};
use rustui_core::platform;
use std::ffi::{c_char, c_void};
use std::ptr::null;

type Ref = *const c_void;
#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}
#[repr(C)]
struct Callbacks([usize; 6]);
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFTypeDictionaryKeyCallBacks: Callbacks;
    static kCFTypeDictionaryValueCallBacks: Callbacks;
    static kCFBooleanTrue: Ref;
    fn CFRelease(object: Ref);
    fn CFDataCreate(allocator: Ref, bytes: *const u8, length: isize) -> Ref;
    fn CFNumberCreate(allocator: Ref, kind: isize, value: *const c_void) -> Ref;
    fn CFNumberGetValue(number: Ref, kind: isize, value: *mut c_void) -> bool;
    fn CFDictionaryCreate(allocator: Ref, keys: *const Ref, values: *const Ref, count: isize, keys: *const Callbacks, values: *const Callbacks) -> Ref;
    fn CFDictionaryGetValue(dictionary: Ref, key: Ref) -> Ref;
    fn CFStringCreateWithCString(allocator: Ref, text: *const c_char, encoding: u32) -> Ref;
}
#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    static kCGImageSourceCreateThumbnailFromImageAlways: Ref;
    static kCGImageSourceCreateThumbnailWithTransform: Ref;
    static kCGImageSourceThumbnailMaxPixelSize: Ref;
    static kCGImagePropertyPixelWidth: Ref;
    static kCGImagePropertyPixelHeight: Ref;
    static kCGImagePropertyOrientation: Ref;
    static kCGImagePropertyGIFDictionary: Ref;
    static kCGImagePropertyPNGDictionary: Ref;
    static kCGImagePropertyWebPDictionary: Ref;
    fn CGImageSourceCreateWithData(data: Ref, options: Ref) -> Ref;
    fn CGImageSourceGetCount(source: Ref) -> usize;
    fn CGImageSourceCopyPropertiesAtIndex(source: Ref, index: usize, options: Ref) -> Ref;
    fn CGImageSourceCreateThumbnailAtIndex(source: Ref, index: usize, options: Ref) -> Ref;
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: Ref;
    fn CGColorSpaceCreateWithName(name: Ref) -> Ref;
    fn CGBitmapContextCreate(data: *mut c_void, width: usize, height: usize, bits: usize, row: usize, space: Ref, info: u32) -> Ref;
    fn CGContextDrawImage(context: Ref, rect: Rect, image: Ref);
    fn CGImageGetWidth(image: Ref) -> usize;
    fn CGImageGetHeight(image: Ref) -> usize;
}

/// Something to be released, or null.
struct Owned(Ref);
impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: created by a function whose name says so, and released once.
            unsafe { CFRelease(self.0) }
        }
    }
}

pub fn connect() {
    platform::set_decode_image(read);
}
fn read(bytes: &[u8], limit: u32) -> Option<Result<Decoded, String>> {
    // SAFETY: the arguments of all calls are live objects of the types that the
    // functions want, and results are checked before they are used.
    unsafe {
        let data = Owned(CFDataCreate(null(), bytes.as_ptr(), bytes.len() as isize));
        let source = Owned(CGImageSourceCreateWithData(data.0, null()));
        // What this does not know, the core may.
        if source.0.is_null() || CGImageSourceGetCount(source.0) == 0 {
            return None;
        }
        Some(decode(source.0, limit).ok_or_else(|| "the picture is damaged".into()))
    }
}

const INT: isize = 9;
const DOUBLE: isize = 13;
/// # Safety
/// With a CFDictionary whose numbers are CFNumbers, or null.
unsafe fn number(dictionary: Ref, key: Ref) -> Option<f64> {
    // SAFETY: as the caller says; `out` is a double, as is asked for.
    unsafe {
        let value = if dictionary.is_null() { null() } else { CFDictionaryGetValue(dictionary, key) };
        let mut out = 0.0f64;
        (!value.is_null() && CFNumberGetValue(value, DOUBLE, (&raw mut out).cast())).then_some(out)
    }
}

/// # Safety
/// With a CGImageSource.
unsafe fn decode(source: Ref, limit: u32) -> Option<Decoded> {
    // SAFETY: as the caller says. What is made here is released when its `Owned`
    // goes, and used no longer than that. The context writes to `data` until it is
    // released, before anything reads that.
    unsafe {
        let properties = Owned(CGImageSourceCopyPropertiesAtIndex(source, 0, null()));
        let side = |key: Ref| number(properties.0, key).map(|v| v as u32);
        let (width, height) = (side(kCGImagePropertyPixelWidth)?, side(kCGImagePropertyPixelHeight)?);
        // From 5 on, the picture is on its side.
        let turned = side(kCGImagePropertyOrientation).is_some_and(|o| o > 4);
        let natural = if turned { (height, width) } else { (width, height) };
        let size = fitted(natural, limit);

        let longer = size.0.max(size.1) as i32;
        let longer = Owned(CFNumberCreate(null(), INT, (&raw const longer).cast()));
        let keys = [kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize];
        let values = [kCFBooleanTrue, kCFBooleanTrue, longer.0];
        let options = Owned(CFDictionaryCreate(
            null(),
            keys.as_ptr(),
            values.as_ptr(),
            3,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        ));
        let space = Owned(CGColorSpaceCreateWithName(kCGColorSpaceSRGB));
        let moving = [kCGImagePropertyGIFDictionary, kCGImagePropertyPNGDictionary, kCGImagePropertyWebPDictionary];
        let own = moving.into_iter().any(|key| !properties.0.is_null() && !CFDictionaryGetValue(properties.0, key).is_null());
        // Other files with several pictures have thumbnails or pages in them.
        let count = if own { CGImageSourceGetCount(source) } else { 1 };
        let most = (MOST_FRAME_BYTES / (u64::from(size.0) * u64::from(size.1) * 4).max(1)).max(1) as usize;
        let mut frames = Vec::new();
        for i in 0..count.min(most) {
            let image = Owned(CGImageSourceCreateThumbnailAtIndex(source, i, options.0));
            if image.0.is_null() {
                break;
            }
            let (w, h) = (CGImageGetWidth(image.0), CGImageGetHeight(image.0));
            let mut data = vec![0u8; w * h * 4];
            const PREMULTIPLIED_LAST: u32 = 1;
            let context = Owned(CGBitmapContextCreate(data.as_mut_ptr().cast(), w, h, 8, w * 4, space.0, PREMULTIPLIED_LAST));
            if context.0.is_null() {
                return None;
            }
            CGContextDrawImage(context.0, Rect { x: 0.0, y: 0.0, width: w as f64, height: h as f64 }, image.0);
            drop(context);
            let delay = if count > 1 { delay(source, i, &moving) } else { 0.0 };
            frames.push(Frame { image: pixels(data, (w as u32, h as u32), true), delay });
        }
        (!frames.is_empty()).then_some(Decoded { natural, frames })
    }
}
/// # Safety
/// With a CGImageSource, and keys of dictionaries in its properties.
unsafe fn delay(source: Ref, index: usize, moving: &[Ref]) -> f64 {
    // SAFETY: as the caller says; null is checked for before it is used.
    unsafe {
        let properties = Owned(CGImageSourceCopyPropertiesAtIndex(source, index, null()));
        // The same names in all three formats.
        const UTF8: u32 = 0x0800_0100;
        let names = [c"UnclampedDelayTime", c"DelayTime"].map(|n| Owned(CFStringCreateWithCString(null(), n.as_ptr(), UTF8)));
        let find = |key: &Ref| {
            let own = if properties.0.is_null() { null() } else { CFDictionaryGetValue(properties.0, *key) };
            names.iter().find_map(|n| number(own, n.0)).filter(|d| *d > 0.0)
        };
        moving.iter().find_map(find).filter(|d| *d >= 0.011).unwrap_or(0.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_read_at_the_size_that_is_wanted() {
        let png = include_bytes!("../../../examples/showcase/resources/images/banner@3x.png");
        let small = read(png, 300).unwrap().unwrap();
        assert_eq!((small.natural, small.frames.len()), ((1140, 420), 1));
        assert_eq!((small.frames[0].image.width, small.frames[0].image.height), (300, 111));
        let full = read(png, u32::MAX).unwrap().unwrap();
        assert_eq!(full.frames[0].image.width, 1140);
        let gif = read(include_bytes!("../../../examples/showcase/resources/images/ball.gif"), 1000).unwrap().unwrap();
        assert!(gif.frames.len() == 20 && gif.frames.iter().all(|f| (f.delay - 0.05).abs() < 0.001));
        assert!(read(b"nothing", 10).is_none());
    }
}
