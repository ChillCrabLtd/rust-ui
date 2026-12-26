//! The pasteboard of Apple's systems.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use rustui_core::editing;
use std::ffi::{CStr, c_char};

struct Pasteboard;

/// An NSString.
pub fn string(text: &str) -> Option<Retained<AnyObject>> {
    // SAFETY: the bytes are UTF-8 (encoding 4) and are copied.
    unsafe {
        let new: *mut AnyObject = msg_send![class!(NSString), alloc];
        let new: *mut AnyObject = msg_send![new, initWithBytes: text.as_ptr().cast::<std::ffi::c_void>(), length: text.len(), encoding: 4usize];
        Retained::from_raw(new)
    }
}
/// # Safety
/// With an NSString that is alive, or null.
pub unsafe fn text(string: *mut AnyObject) -> Option<String> {
    // SAFETY: as the caller says. The characters are copied while the string is
    // alive.
    unsafe {
        let s: *const c_char = msg_send![string.as_ref()?, UTF8String];
        (!s.is_null()).then(|| CStr::from_ptr(s).to_string_lossy().into_owned())
    }
}

#[cfg(target_os = "ios")]
impl editing::Pasteboard for Pasteboard {
    fn read(&self) -> Option<String> {
        // SAFETY: a property that is a string or null.
        unsafe { text(msg_send![general(), string]) }
    }
    fn write(&self, text: &str) {
        // SAFETY: a property that is a string or null.
        unsafe { msg_send![general(), setString: string(text).as_deref()] }
    }
    fn has_text(&self) -> bool {
        // SAFETY: a property that is a BOOL.
        unsafe { msg_send![general(), hasStrings] }
    }
}
#[cfg(target_os = "ios")]
fn general() -> *mut AnyObject {
    // SAFETY: a class method that always returns an object, which lives as long
    // as the app.
    unsafe { msg_send![class!(UIPasteboard), generalPasteboard] }
}

#[cfg(target_os = "macos")]
impl editing::Pasteboard for Pasteboard {
    fn read(&self) -> Option<String> {
        // SAFETY: takes a string, and returns one or null.
        unsafe { text(msg_send![general(), stringForType: string(PLAIN).as_deref()]) }
    }
    fn write(&self, text: &str) {
        // SAFETY: methods with the arguments that AppKit declares.
        unsafe {
            let _: isize = msg_send![general(), clearContents];
            let _: bool = msg_send![general(), setString: string(text).as_deref(), forType: string(PLAIN).as_deref()];
        }
    }
    fn has_text(&self) -> bool {
        self.read().is_some_and(|s| !s.is_empty())
    }
}
#[cfg(target_os = "macos")]
const PLAIN: &str = "public.utf8-plain-text";
#[cfg(target_os = "macos")]
fn general() -> *mut AnyObject {
    // SAFETY: a class method that always returns an object, which lives as long
    // as the app.
    unsafe { msg_send![class!(NSPasteboard), generalPasteboard] }
}

pub fn connect() {
    editing::set_pasteboard(Pasteboard);
}
