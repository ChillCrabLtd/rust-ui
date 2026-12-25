//! Opening addresses, and the sheet for sharing, on Apple's systems.

use crate::pasteboard::string;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use rustui_core::platform;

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
fn share(text: &str) {
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    let Some(item) = address(text).or_else(|| string(text)) else { return };
    // SAFETY: called on the main thread. Messages to null do nothing, and the
    // arguments are of the types that UIKit declares.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
        let scenes: *mut AnyObject = msg_send![app, connectedScenes];
        let scene: *mut AnyObject = msg_send![scenes, anyObject];
        let window: *mut AnyObject = msg_send![scene, keyWindow];
        let controller: *mut AnyObject = msg_send![window, rootViewController];
        if controller.is_null() {
            return;
        }
        let items: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: &*item];
        let sheet: *mut AnyObject = msg_send![class!(UIActivityViewController), alloc];
        let sheet: *mut AnyObject = msg_send![sheet, initWithActivityItems: items, applicationActivities: std::ptr::null::<AnyObject>()];
        let Some(sheet) = Retained::from_raw(sheet) else { return };
        // iPads show it as a popover, which has to point somewhere.
        let popover: *mut AnyObject = msg_send![&*sheet, popoverPresentationController];
        if !popover.is_null() {
            let bounds: CGRect = msg_send![window, bounds];
            let middle = CGRect::new(CGPoint::new(bounds.size.width / 2.0, bounds.size.height / 2.0), CGSize::new(1.0, 1.0));
            let _: () = msg_send![popover, setSourceView: window];
            let _: () = msg_send![popover, setSourceRect: middle];
        }
        let _: () = msg_send![controller, presentViewController: &*sheet, animated: true, completion: NoBlock(std::ptr::null())];
    }
}
