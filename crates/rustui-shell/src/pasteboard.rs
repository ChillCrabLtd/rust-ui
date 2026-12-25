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
pub fn text(string: *mut AnyObject) -> Option<String> {
    // SAFETY: called with an NSString or null, whose UTF8String is copied while
    // the string is alive.
    unsafe {
        let s: *const c_char = msg_send![string, UTF8String];
        (!s.is_null()).then(|| CStr::from_ptr(s).to_string_lossy().into_owned())
    }
}

#[cfg(target_os = "ios")]
impl editing::Pasteboard for Pasteboard {
    fn read(&self) -> Option<String> {
        // SAFETY: called on the main thread, like all of these.
        text(unsafe { msg_send![general(), string] })
    }
    fn write(&self, text: &str) {
        unsafe { msg_send![general(), setString: string(text).as_deref()] }
    }
    fn has_text(&self) -> bool {
        unsafe { msg_send![general(), hasStrings] }
    }
}
#[cfg(target_os = "ios")]
fn general() -> *mut AnyObject {
    unsafe { msg_send![class!(UIPasteboard), generalPasteboard] }
}

#[cfg(target_os = "macos")]
impl editing::Pasteboard for Pasteboard {
    fn read(&self) -> Option<String> {
        // SAFETY: called on the main thread, like all of these.
        text(unsafe { msg_send![general(), stringForType: string(PLAIN).as_deref()] })
    }
    fn write(&self, text: &str) {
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
    unsafe { msg_send![class!(NSPasteboard), generalPasteboard] }
}

pub fn connect() {
    editing::set_pasteboard(Pasteboard);
}
