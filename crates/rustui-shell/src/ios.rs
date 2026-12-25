//! What winit does not cover on iOS.
//!
//! Apps built with the iOS 27 SDK must adopt the scene life cycle or they are
//! terminated at launch. winit 0.30 predates that, so this module provides the
//! scene delegate named in `Info.plist` and moves winit's window into the scene.

pub mod accessibility;
pub mod input;

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{ClassType, DefinedClass, class, define_class, msg_send, sel};
use objc2_core_foundation::CGRect;
use rustui_core::style::ColorScheme;
use std::cell::{Cell, RefCell};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

thread_local! {
    static KEYBOARD: Cell<f64> = const { Cell::new(0.0) };
}

/// Height the on-screen keyboard covers, in points.
pub fn keyboard_height() -> f64 {
    KEYBOARD.get()
}

objc2::extern_protocol!(
    #[name = "UISceneDelegate"]
    unsafe trait UISceneDelegate {}
);
objc2::extern_protocol!(
    #[name = "UIWindowSceneDelegate"]
    unsafe trait UIWindowSceneDelegate: UISceneDelegate {}
);

struct Ivars {
    window: RefCell<Option<Retained<AnyObject>>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and UIKit only uses
    // the delegate on the main thread.
    #[unsafe(super(NSObject))]
    #[name = "RustUISceneDelegate"]
    #[ivars = Ivars]
    struct SceneDelegate;

    impl SceneDelegate {
        #[unsafe(method_id(init))]
        fn init(this: Allocated<Self>) -> Option<Retained<Self>> {
            let this = this.set_ivars(Ivars { window: RefCell::new(None) });
            let this: Option<Retained<Self>> = unsafe { msg_send![super(this), init] };
            if let Some(this) = &this {
                this.observe_keyboard();
            }
            this
        }

        #[unsafe(method(keyboardWillChangeFrame:))]
        fn keyboard_will_change_frame(&self, notification: &AnyObject) {
            // SAFETY: this notification's userInfo holds an NSValue with the
            // keyboard's CGRect in screen coordinates.
            unsafe {
                let info: *mut AnyObject = msg_send![notification, userInfo];
                let value: *mut AnyObject = msg_send![info, objectForKey: UIKeyboardFrameEndUserInfoKey];
                if value.is_null() {
                    return;
                }
                let frame: CGRect = msg_send![value, CGRectValue];
                let screen: *mut AnyObject = msg_send![class!(UIScreen), mainScreen];
                let bounds: CGRect = msg_send![screen, bounds];
                KEYBOARD.set((bounds.size.height - frame.origin.y).max(0.0));
            }
        }
    }

    unsafe impl UISceneDelegate for SceneDelegate {}
    unsafe impl UIWindowSceneDelegate for SceneDelegate {}

    impl SceneDelegate {
        #[unsafe(method_id(window))]
        fn window(&self) -> Option<Retained<AnyObject>> {
            self.ivars().window.borrow().clone()
        }
        #[unsafe(method(setWindow:))]
        fn set_window(&self, window: Option<&AnyObject>) {
            // SAFETY: retaining a live object UIKit passed in.
            *self.ivars().window.borrow_mut() = window.and_then(|w| unsafe { Retained::retain(std::ptr::from_ref(w).cast_mut()) });
        }
    }
);

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    static UIKeyboardWillChangeFrameNotification: *const AnyObject;
    static UIKeyboardFrameEndUserInfoKey: *const AnyObject;
}

impl SceneDelegate {
    fn observe_keyboard(&self) {
        // SAFETY: the selector exists on this class with the right signature,
        // and the delegate lives as long as the app's only scene.
        unsafe {
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let _: () = msg_send![
                center,
                addObserver: self,
                selector: sel!(keyboardWillChangeFrame:),
                name: UIKeyboardWillChangeFrameNotification,
                object: std::ptr::null::<AnyObject>()
            ];
        }
    }
}

/// Makes the scene delegate known to the runtime, so `Info.plist` can name it.
pub fn register_classes() {
    let _ = SceneDelegate::class();
}

/// Moves the window winit created into the app's scene, without which iOS does
/// not show it.
pub fn attach_to_scene(window: &Window) {
    let ui_window = ui_window(window);
    // SAFETY: called on the main thread; the window is null or live.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
        let scenes: *mut AnyObject = msg_send![app, connectedScenes];
        let scene: *mut AnyObject = msg_send![scenes, anyObject];
        if !ui_window.is_null() && !scene.is_null() {
            let _: () = msg_send![ui_window, setWindowScene: scene];
        }
    }
}

/// Gives system UI over the app, such as the keyboard, the app's appearance.
pub fn set_window_style(window: &Window, scheme: ColorScheme) {
    // UIUserInterfaceStyle: light is 1, dark is 2.
    let style: isize = if scheme == ColorScheme::Dark { 2 } else { 1 };
    // SAFETY: called on the main thread; messages to null do nothing.
    unsafe { msg_send![ui_window(window), setOverrideUserInterfaceStyle: style] }
}

/// The view winit created, or null.
fn ui_view(window: &Window) -> *mut AnyObject {
    let Ok(handle) = window.window_handle() else { return std::ptr::null_mut() };
    let RawWindowHandle::UiKit(handle) = handle.as_raw() else { return std::ptr::null_mut() };
    handle.ui_view.as_ptr().cast()
}
/// The UIWindow winit created, or null.
fn ui_window(window: &Window) -> *mut AnyObject {
    // SAFETY: called on the main thread with a view winit keeps alive.
    unsafe { msg_send![ui_view(window), window] }
}

/// The appearance the user has chosen in Settings.
pub fn color_scheme() -> ColorScheme {
    // SAFETY: called on the main thread; UIScreen always has a trait collection.
    let style: isize = unsafe {
        let screen: *mut AnyObject = msg_send![class!(UIScreen), mainScreen];
        let traits: *mut AnyObject = msg_send![screen, traitCollection];
        msg_send![traits, userInterfaceStyle]
    };
    if style == 2 { ColorScheme::Dark } else { ColorScheme::Light }
}
