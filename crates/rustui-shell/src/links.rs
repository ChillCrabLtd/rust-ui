//! Opening addresses, and the sheet for sharing, on Apple's systems.

use crate::pasteboard::string;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use rustui_core::platform;
#[cfg(target_os = "ios")]
use rustui_core::platform::ShareItem;

/// An NSURL, or `None` for text that is not an address.
fn address(text: &str) -> Option<Retained<AnyObject>> {
    // The system would encode spaces, and make an address of "Note: buy milk".
    if !text.contains(':') || text.contains(char::is_whitespace) {
        return None;
    }
    // SAFETY: the class method takes an NSString and returns an object or null.
    unsafe { msg_send![class!(NSURL), URLWithString: string(text).as_deref()] }
}

#[cfg(target_os = "macos")]
pub fn connect() {
    platform::set_open_url(|url| {
        let Some(url) = address(url) else { return };
        // SAFETY: called on the main thread.
        unsafe {
            let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            let _: bool = msg_send![workspace, openURL: &*url];
        }
    });
}

#[cfg(target_os = "ios")]
pub fn connect() {
    platform::set_open_url(|url| {
        let Some(url) = address(url) else { return };
        // SAFETY: called on the main thread.
        unsafe {
            let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
            let options: *mut AnyObject = msg_send![class!(NSDictionary), dictionary];
            let _: () = msg_send![app, openURL: &*url, options: options, completionHandler: NoBlock(std::ptr::null())];
        }
    });
    platform::set_share(share);
}

/// A completion handler that is not needed.
#[cfg(target_os = "ios")]
#[repr(transparent)]
struct NoBlock(*const std::ffi::c_void);
// SAFETY: a null pointer is a valid value for a nullable block.
#[cfg(target_os = "ios")]
unsafe impl objc2::Encode for NoBlock {
    const ENCODING: objc2::Encoding = objc2::Encoding::Block;
}

#[cfg(target_os = "ios")]
fn share(items: &[ShareItem]) {
    let object = |item: &ShareItem| -> Option<Retained<AnyObject>> {
        // SAFETY: the class methods take a string or data, and return an object or
        // null.
        unsafe {
            match item {
                ShareItem::Text(text) => address(text).or_else(|| string(text)),
                ShareItem::File(path) => msg_send![class!(NSURL), fileURLWithPath: string(&path.to_string_lossy()).as_deref()],
                ShareItem::Image(file) => {
                    let data: Retained<AnyObject> = msg_send![class!(NSData), dataWithBytes: file.as_ptr().cast::<std::ffi::c_void>(), length: file.len()];
                    msg_send![class!(UIImage), imageWithData: &*data]
                }
            }
        }
    };
    let objects: Vec<Retained<AnyObject>> = items.iter().filter_map(object).collect();
    if objects.is_empty() {
        return;
    }
    // SAFETY: called on the main thread, with an array of such objects.
    unsafe {
        let sheet: *mut AnyObject = msg_send![class!(UIActivityViewController), alloc];
        let items = objc2_foundation::NSArray::from_retained_slice(&objects);
        let sheet: *mut objc2_ui_kit::UIViewController = msg_send![sheet, initWithActivityItems: &*items, applicationActivities: std::ptr::null::<AnyObject>()];
        if let Some(sheet) = Retained::from_raw(sheet) {
            rustui_core::ui_kit::present(&sheet);
        }
    }
}
