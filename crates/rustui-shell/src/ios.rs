//! What winit does not cover on iOS.
//!
//! Apps built with the iOS 27 SDK must adopt the scene life cycle or they are
//! terminated at launch. winit 0.30 predates that, so this module provides the
//! scene delegate named in `Info.plist` and moves winit's window into the scene.

pub mod accessibility;
pub mod input;
pub mod storage;

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, NSObject, Sel};
use objc2::{ClassType, DefinedClass, class, define_class, msg_send};
use objc2_core_foundation::CGRect;
use rustui_core::ScenePhase;
use rustui_core::host::Host;
use rustui_core::platform::{ImpactWeight, SensoryFeedback};
use rustui_core::style::ColorScheme;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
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

thread_local! {
    /// Shown between the launch screen and winit's window, which comes later.
    /// The screen would be black meanwhile.
    static PLACEHOLDER: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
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
                this.observe("keyboardWillChangeFrame", unsafe { UIKeyboardWillChangeFrameNotification });
                this.observe("memoryIsShort", unsafe { UIApplicationDidReceiveMemoryWarningNotification });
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

    // The life of the app's only scene.
    impl SceneDelegate {
        #[unsafe(method(sceneDidBecomeActive:))]
        fn did_become_active(&self, _: &AnyObject) {
            // Settings may have been changed in the system's app for them.
            rustui_core::storage::reload();
            enter(ScenePhase::Active);
        }
        #[unsafe(method(sceneWillResignActive:))]
        fn will_resign_active(&self, _: &AnyObject) {
            enter(ScenePhase::Inactive);
        }
        #[unsafe(method(sceneWillEnterForeground:))]
        fn will_enter_foreground(&self, _: &AnyObject) {
            enter(ScenePhase::Inactive);
        }
        #[unsafe(method(sceneDidEnterBackground:))]
        fn did_enter_background(&self, _: &AnyObject) {
            enter(ScenePhase::Background);
        }
        #[unsafe(method_id(stateRestorationActivityForScene:))]
        fn state_restoration(&self, _: &AnyObject) -> Option<Retained<AnyObject>> {
            storage::scene_activity()
        }
        #[unsafe(method(memoryIsShort:))]
        fn memory_is_short(&self, _: &AnyObject) {
            rustui_core::views::forget_unused_images();
        }
    }

    unsafe impl UISceneDelegate for SceneDelegate {}
    unsafe impl UIWindowSceneDelegate for SceneDelegate {}

    impl SceneDelegate {
        #[unsafe(method(scene:willConnectToSession:options:))]
        fn will_connect(&self, scene: &AnyObject, _: &AnyObject, _: &AnyObject) {
            // SAFETY: called on the main thread with the app's window scene.
            let window = unsafe {
                let window: Allocated<AnyObject> = msg_send![class!(UIWindow), alloc];
                let window: Retained<AnyObject> = msg_send![window, initWithWindowScene: scene];
                let color: *mut AnyObject = msg_send![class!(UIColor), systemBackgroundColor];
                let _: () = msg_send![&*window, setBackgroundColor: color];
                let _: () = msg_send![&*window, setHidden: false];
                window
            };
            PLACEHOLDER.set(Some(window));
        }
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
    static UIApplicationDidReceiveMemoryWarningNotification: *const AnyObject;
}

thread_local! {
    static HOST: RefCell<Weak<RefCell<Host>>> = const { RefCell::new(Weak::new()) };
}
/// Tells the host about the life of the app's scene.
pub fn watch_scene(host: &Rc<RefCell<Host>>) {
    HOST.set(Rc::downgrade(host));
}
fn enter(phase: ScenePhase) {
    let host = HOST.with_borrow(Weak::upgrade);
    // UIKit calls this between events, when nothing else uses the host.
    if let Some(mut host) = host.as_ref().and_then(|h| h.try_borrow_mut().ok()) {
        host.set_scene_phase(phase);
    }
}

impl SceneDelegate {
    /// Has a method with this name called for a notification.
    fn observe(&self, method: &str, name: *const AnyObject) {
        let method = std::ffi::CString::new(format!("{method}:")).expect("names have no zeros");
        // SAFETY: the callers name methods of this class that take a notification,
        // and the delegate lives as long as the app's only scene.
        unsafe {
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let _: () = msg_send![
                center,
                addObserver: self,
                selector: Sel::register(&method),
                name: name,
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
        storage::restore_scene(scene);
        if !ui_window.is_null() && !scene.is_null() {
            let _: () = msg_send![ui_window, setWindowScene: scene];
        }
    }
}

/// Lets the window be seen once it has something to show. Until the first frame
/// is drawn, that is the colour of the launch screen.
pub fn take_over_from_launch_screen(window: &Window) {
    PLACEHOLDER.take();
    let view = ui_view(window);
    // SAFETY: called on the main thread with live objects; messages to null do
    // nothing.
    unsafe {
        let color: *mut AnyObject = msg_send![class!(UIColor), systemBackgroundColor];
        let _: () = msg_send![ui_window(window), setBackgroundColor: color];
        let _: () = msg_send![view, setBackgroundColor: color];
        let layer: *mut AnyObject = msg_send![view, layer];
        let layers: *mut AnyObject = msg_send![layer, sublayers];
        let drawn: *mut AnyObject = msg_send![layers, firstObject];
        // The colour of the view, for the appearance the system is in.
        let color: *mut accessibility::CgColor = msg_send![layer, backgroundColor];
        let _: () = msg_send![drawn, setBackgroundColor: color];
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

/// Plays what iPhones can. The others are for watches and trackpads, as in
/// SwiftUI.
pub fn feedback(kind: SensoryFeedback) {
    // UINotificationFeedbackType and UIImpactFeedbackStyle.
    let (notification, impact): (Option<isize>, Option<(isize, f64)>) = match kind {
        SensoryFeedback::Success => (Some(0), None),
        SensoryFeedback::Warning => (Some(1), None),
        SensoryFeedback::Error => (Some(2), None),
        SensoryFeedback::Selection => (None, None),
        SensoryFeedback::Impact(weight, intensity) => {
            let style = match weight {
                ImpactWeight::Light => 0,
                ImpactWeight::Medium => 1,
                ImpactWeight::Heavy => 2,
                ImpactWeight::Soft => 3,
                ImpactWeight::Rigid => 4,
            };
            (None, Some((style, intensity.clamp(0.0, 1.0))))
        }
        _ => return,
    };
    // SAFETY: called on the main thread. The generators are made and released
    // here, and the arguments are of the types that UIKit declares.
    unsafe {
        if let Some(kind) = notification {
            let generator: Retained<AnyObject> = msg_send![class!(UINotificationFeedbackGenerator), new];
            let _: () = msg_send![&*generator, notificationOccurred: kind];
        } else if let Some((style, intensity)) = impact {
            let generator: Allocated<AnyObject> = msg_send![class!(UIImpactFeedbackGenerator), alloc];
            let generator: Retained<AnyObject> = msg_send![generator, initWithStyle: style];
            let _: () = msg_send![&*generator, impactOccurredWithIntensity: intensity];
        } else {
            let generator: Retained<AnyObject> = msg_send![class!(UISelectionFeedbackGenerator), new];
            let _: () = msg_send![&*generator, selectionChanged];
        }
    }
}
