//! Takes photos with the system's camera screen.
//!
//! ```ignore
//! Button("Take a photo") { self.taking = true }
//!     .cameraCapture(isPresented: $taking) { |photo|
//!         match photo {
//!             Ok(photo) => self.photo = Some(photo),
//!             Err(why) => self.message = why,
//!         }
//!     }
//! ```
//!
//! The app's `Cargo.toml` has to say what this is for:
//!
//! ```toml
//! [package.metadata.rustui.info_plist]
//! NSCameraUsageDescription = "To take a picture of your plant"
//! ```

use rustui::prelude::*;
use std::rc::Rc;

/// Leave to use the camera. The camera screen asks for it by itself.
#[derive(Clone, Copy, Debug)]
pub struct Camera;
impl Camera {
    /// Simulators have none.
    pub fn is_available() -> bool {
        system::is_available()
    }
}
impl Permission for Camera {
    async fn status(&self) -> PermissionStatus {
        system::status()
    }
    async fn request(&self) -> PermissionStatus {
        system::request().await
    }
}

/// The modifier for the camera.
pub trait CameraExt: View {
    /// Shows the camera while `is_presented` is true. `action` gets the photo, or
    /// why there is none, and is not called if the user closes the camera.
    fn camera_capture(self, is_presented: impl Into<Binding<bool>>, action: impl Fn(Result<PhotosPickerItem, String>) + 'static) -> impl View {
        let open = is_presented.into();
        let (now, action) = (open.get(), Rc::new(action));
        let show = move || {
            let (open, action) = (open.clone(), action.clone());
            system::show(Box::new(move |photo: Option<Result<Vec<u8>, String>>| {
                open.set(false);
                if let Some(photo) = photo {
                    action(photo.map(PhotosPickerItem::from_data));
                }
            }));
        };
        let first = show.clone();
        self.on_appear(move || {
            if now {
                first()
            }
        })
        .on_change(now, move |_, now| {
            if now {
                show()
            }
        })
    }
}
impl<V: View> CameraExt for V {}

type Done = Box<dyn FnOnce(Option<Result<Vec<u8>, String>>)>;

#[cfg(not(target_os = "ios"))]
mod system {
    use super::*;
    pub fn is_available() -> bool {
        false
    }
    pub fn status() -> PermissionStatus {
        PermissionStatus::Unavailable
    }
    pub async fn request() -> PermissionStatus {
        PermissionStatus::Unavailable
    }
    pub fn show(done: Done) {
        done(Some(Err("The camera is not available on this platform yet".into())));
    }
}

#[cfg(target_os = "ios")]
mod system {
    use super::*;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send};
    use objc2_foundation::{NSData, NSDictionary, NSString};
    use objc2_ui_kit::UIViewController;
    use std::cell::RefCell;

    #[link(name = "AVFoundation", kind = "framework")]
    unsafe extern "C" {
        static AVMediaTypeVideo: &'static NSString;
    }
    #[link(name = "UIKit", kind = "framework")]
    unsafe extern "C" {
        static UIImagePickerControllerOriginalImage: &'static NSString;
        fn UIImageJPEGRepresentation(image: *mut AnyObject, quality: f64) -> *mut NSData;
    }
    const CAMERA: isize = 1;

    pub fn is_available() -> bool {
        // SAFETY: a class method that takes a number.
        unsafe { msg_send![class!(UIImagePickerController), isSourceTypeAvailable: CAMERA] }
    }
    pub fn status() -> PermissionStatus {
        if !is_available() {
            return PermissionStatus::Unavailable;
        }
        // SAFETY: a class method that takes one of AVFoundation's constants.
        let status: isize = unsafe { msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: AVMediaTypeVideo] };
        match status {
            0 => PermissionStatus::NotDetermined,
            1 => PermissionStatus::Restricted,
            2 => PermissionStatus::Denied,
            _ => PermissionStatus::Authorized,
        }
    }
    pub async fn request() -> PermissionStatus {
        if status() != PermissionStatus::NotDetermined {
            return status();
        }
        with_checked_continuation(|done| {
            let answer = RcBlock::new(move |_: Bool| done.resume(()));
            // SAFETY: the same. It copies the block, and calls it on any thread.
            unsafe { msg_send![class!(AVCaptureDevice), requestAccessForMediaType: AVMediaTypeVideo, completionHandler: &*answer] }
        })
        .await;
        status()
    }

    pub fn show(done: Done) {
        if !is_available() {
            return done(Some(Err("This device has no camera".into())));
        }
        let mtm = MainThreadMarker::new().expect("actions run on the main thread");
        // SAFETY: called on the main thread, with the properties of the controller.
        // The delegate is kept for as long as that.
        unsafe {
            let camera: Retained<UIViewController> = msg_send![class!(UIImagePickerController), new];
            let _: () = msg_send![&*camera, setSourceType: CAMERA];
            let delegate = Delegate::alloc(mtm).set_ivars(RefCell::new(Some(done)));
            let delegate: Retained<Delegate> = msg_send![super(delegate), init];
            let _: () = msg_send![&*camera, setDelegate: &*delegate];
            rustui::ui_kit::keep(&camera, delegate.into_super());
            rustui::ui_kit::present(&camera);
        }
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RustUICameraDelegate"]
        #[ivars = RefCell<Option<Done>>]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        // UIImagePickerControllerDelegate
        impl Delegate {
            #[unsafe(method(imagePickerController:didFinishPickingMediaWithInfo:))]
            fn taken(&self, camera: &UIViewController, info: &NSDictionary<NSString, AnyObject>) {
                camera.dismissViewControllerAnimated_completion(true, None);
                // SAFETY: what is under this key is a UIImage. The function returns
                // data that belongs to nobody yet, or null.
                let data = unsafe {
                    let image = info.objectForKey(UIImagePickerControllerOriginalImage);
                    image.and_then(|i| Retained::retain(UIImageJPEGRepresentation(Retained::as_ptr(&i).cast_mut(), 0.9)))
                };
                let photo = data.map(|d| d.to_vec()).ok_or("The photo cannot be read".into());
                self.ivars().take().into_iter().for_each(|done| done(Some(photo.clone())));
            }
            #[unsafe(method(imagePickerControllerDidCancel:))]
            fn cancelled(&self, camera: &UIViewController) {
                camera.dismissViewControllerAnimated_completion(true, None);
                self.ivars().take().into_iter().for_each(|done| done(None));
            }
        }
    );
}
