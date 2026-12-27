//! Photos and videos that the user picks.

use super::{Close, SystemPicker};
use crate::prelude::*;
use std::path::PathBuf;
use std::rc::Rc;

/// Which photos can be picked, like PhotosUI's `PHPickerFilter`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhotosPickerFilter {
    Images,
    Videos,
    LivePhotos,
    Screenshots,
    /// Any of these.
    Any(Vec<PhotosPickerFilter>),
}
impl PhotosPickerFilter {
    pub const IMAGES: Self = Self::Images;
    pub const VIDEOS: Self = Self::Videos;
    pub const LIVE_PHOTOS: Self = Self::LivePhotos;
    pub const SCREENSHOTS: Self = Self::Screenshots;
    /// `.any(of: [.images, .videos])` in `ui!`.
    pub fn any(of: impl Into<Vec<Self>>) -> Self {
        Self::Any(of.into())
    }
}

/// A photo or a video that was picked, which is loaded when it is needed.
#[derive(Clone)]
pub struct PhotosPickerItem {
    source: Source,
}
#[derive(Clone)]
enum Source {
    Data(Rc<Vec<u8>>),
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    File(PathBuf),
    #[cfg(target_os = "ios")]
    Provider(objc2::rc::Retained<objc2::runtime::AnyObject>),
    /// Under which another app has it.
    #[cfg(target_os = "android")]
    Address(String),
}
impl PartialEq for PhotosPickerItem {
    fn eq(&self, other: &Self) -> bool {
        match (&self.source, &other.source) {
            (Source::Data(a), Source::Data(b)) => Rc::ptr_eq(a, b),
            (Source::File(a), Source::File(b)) => a == b,
            #[cfg(target_os = "ios")]
            (Source::Provider(a), Source::Provider(b)) => objc2::rc::Retained::as_ptr(a) == objc2::rc::Retained::as_ptr(b),
            #[cfg(target_os = "android")]
            (Source::Address(a), Source::Address(b)) => a == b,
            #[allow(unreachable_patterns)]
            _ => false,
        }
    }
}
impl PhotosPickerItem {
    /// An item with this file in it, for tests.
    pub fn from_data(data: Vec<u8>) -> Self {
        PhotosPickerItem { source: Source::Data(Rc::new(data)) }
    }
    /// Loads the file as it is in the library, such as a HEIC or a JPEG. It may
    /// have to come from iCloud first.
    pub async fn load_data(&self) -> Result<Vec<u8>, String> {
        match &self.source {
            Source::Data(data) => Ok(data.to_vec()),
            Source::File(path) => {
                let path = path.clone();
                detached(move || std::fs::read(path).map_err(|e| e.to_string())).await
            }
            #[cfg(target_os = "ios")]
            Source::Provider(provider) => ios::load_data(provider).await,
            #[cfg(target_os = "android")]
            Source::Address(address) => {
                let address = address.clone();
                detached(move || super::files::android::read(&address)).await
            }
        }
    }
    /// Loads a photo to show it: `self.photo = item.load_image().await.ok()`.
    pub async fn load_image(&self) -> Result<Image, String> {
        Image::decoded(self.load_data().await?).await
    }
    /// Copies the file into a folder for temporary files, for videos, which can be
    /// too large to be in memory.
    pub async fn load_file(&self) -> Result<PathBuf, String> {
        match &self.source {
            Source::File(path) => Ok(path.clone()),
            Source::Data(data) => {
                let (path, data) = (super::temporary_directory().join("photo"), data.to_vec());
                detached(move || std::fs::write(&path, data).map(|()| path).map_err(|e| e.to_string())).await
            }
            #[cfg(target_os = "ios")]
            Source::Provider(provider) => ios::load_file(provider).await,
            #[cfg(target_os = "android")]
            Source::Address(address) => {
                let address = address.clone();
                detached(move || super::files::android::copy(&address)).await
            }
        }
    }
}

/// One photo, which can be missing, or several.
pub trait PhotosSelection: Clone + 'static {
    #[doc(hidden)]
    const ONE: bool;
    #[doc(hidden)]
    fn of(picked: Vec<PhotosPickerItem>) -> Self;
}
impl PhotosSelection for Option<PhotosPickerItem> {
    const ONE: bool = true;
    fn of(picked: Vec<PhotosPickerItem>) -> Self {
        picked.into_iter().next()
    }
}
impl PhotosSelection for Vec<PhotosPickerItem> {
    const ONE: bool = false;
    fn of(picked: Vec<PhotosPickerItem>) -> Self {
        picked
    }
}

/// A button that shows the photos of the user:
/// `PhotosPicker("Choose a photo", selection: $photo, matching: .images)`.
#[derive(Clone)]
pub struct PhotosPicker<L, S: 'static> {
    label: L,
    selection: Binding<S>,
    limit: Option<usize>,
    filter: Option<PhotosPickerFilter>,
    open: State<bool>,
}
/// In `ui!`: `PhotosPicker("Choose a photo", selection: $photo, matching: .images)`.
#[allow(non_snake_case)]
pub fn PhotosPicker<S: PhotosSelection>(label: impl IntoLabel, selection: impl Into<Binding<S>>) -> PhotosPicker<impl View, S> {
    PhotosPicker { label: label.into_label(), selection: selection.into(), limit: None, filter: None, open: State::new(false) }
}
impl<L, S> PhotosPicker<L, S> {
    /// How many can be chosen, for several.
    pub fn max_selection_count(mut self, count: impl Into<Option<usize>>) -> Self {
        self.limit = count.into();
        self
    }
    /// What can be chosen.
    pub fn matching(mut self, filter: impl Into<Option<PhotosPickerFilter>>) -> Self {
        self.filter = filter.into();
        self
    }
}
impl<L, S> crate::view::Dynamic for PhotosPicker<L, S> {
    fn bind(&mut self, cx: &mut crate::BindCx) {
        cx.state(&mut self.open);
    }
}
impl<L: View, S: PhotosSelection> View for PhotosPicker<L, S> {
    fn body(self) -> impl View {
        use super::SystemExt as _;
        let open = self.open;
        Button(self.label, move || open.set(true)).photos_picker(self.open, self.selection, self.limit, self.filter)
    }
}

/// Whoever cannot show photos picks nothing.
#[cfg(not(any(target_os = "ios", target_os = "macos", target_os = "android")))]
pub(super) fn show(picker: SystemPicker) -> Close {
    super::missing("Picking photos is");
    if let SystemPicker::Photos { done, .. } = picker {
        done(Vec::new());
    }
    Box::new(|| {})
}
/// On a Mac they are files.
#[cfg(target_os = "macos")]
pub(super) fn show(picker: SystemPicker) -> Close {
    use super::UTType;
    fn types(filter: &PhotosPickerFilter) -> Vec<UTType> {
        match filter {
            PhotosPickerFilter::Videos => vec![UTType::MOVIE],
            PhotosPickerFilter::Any(all) => all.iter().flat_map(types).collect(),
            _ => vec![UTType::IMAGE],
        }
    }
    let SystemPicker::Photos { limit, filter, done } = picker else { return Box::new(|| {}) };
    let types = filter.as_ref().map_or(vec![UTType::IMAGE, UTType::MOVIE], types);
    let done = Box::new(move |files: Result<Vec<PathBuf>, String>| {
        done(files.unwrap_or_default().into_iter().map(|f| PhotosPickerItem { source: Source::File(f) }).collect());
    });
    super::files::show(SystemPicker::Import { types, multiple: limit != 1, done })
}
/// The photo picker of Android, or where there is none, all apps that have photos.
#[cfg(target_os = "android")]
pub(super) fn show(picker: SystemPicker) -> Close {
    use crate::android_kit::strings;
    use jni::objects::JValue;
    use jni::{jni_sig, jni_str};
    /// Live Photos and screenshots are only pictures here.
    fn types(filter: &PhotosPickerFilter) -> Vec<&'static str> {
        match filter {
            PhotosPickerFilter::Videos => vec!["video/*"],
            PhotosPickerFilter::Any(all) => {
                let mut types: Vec<_> = all.iter().flat_map(types).collect();
                types.sort_unstable();
                types.dedup();
                types
            }
            _ => vec!["image/*"],
        }
    }
    let SystemPicker::Photos { limit, filter, done } = picker else { return Box::new(|| {}) };
    let types = filter.as_ref().map_or(vec!["image/*", "video/*"], types);
    let most = if limit == 0 { usize::MAX } else { limit };
    let items = move |addresses: Vec<String>| addresses.into_iter().take(most).collect();
    let done = move |addresses: Vec<String>| done(addresses.into_iter().map(|a| PhotosPickerItem { source: Source::Address(a) }).collect());
    super::files::android::pick(
        move |env, class| {
            let types = strings(env, &types)?;
            let arguments = [JValue::Object(&types), JValue::Int(limit as i32)];
            env.call_static_method(class, jni_str!("photos"), jni_sig!("([Ljava/lang/String;I)Landroid/content/Intent;"), &arguments)?.l()
        },
        items,
        Box::new(done),
    )
}
#[cfg(target_os = "ios")]
pub(super) use ios::show;
#[cfg(target_os = "ios")]
mod ios {
    use super::super::apple::reason;
    use super::super::ios::present;
    use super::super::load_framework;
    use super::*;
    use crate::ui_kit::keep;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send};
    use objc2_foundation::{NSArray, NSData, NSString, NSURL};
    use objc2_ui_kit::UIViewController;
    use std::cell::RefCell;

    pub fn show(picker: SystemPicker) -> Close {
        let SystemPicker::Photos { limit, filter, done } = picker else { return Box::new(|| {}) };
        load_framework("PhotosUI");
        let mtm = MainThreadMarker::new().expect("actions run on the main thread");
        // SAFETY: called on the main thread, with the arguments that PhotosUI
        // declares.
        unsafe {
            let settings: Retained<AnyObject> = msg_send![class!(PHPickerConfiguration), new];
            let _: () = msg_send![&*settings, setSelectionLimit: limit as isize];
            if let Some(filter) = filter.as_ref().and_then(filter_object) {
                let _: () = msg_send![&*settings, setFilter: &*filter];
            }
            /// The file as it is, instead of a JPEG made of it, which takes longer.
            const CURRENT: isize = 1;
            let _: () = msg_send![&*settings, setPreferredAssetRepresentationMode: CURRENT];
            let picker: *mut AnyObject = msg_send![class!(PHPickerViewController), alloc];
            let picker: *mut UIViewController = msg_send![picker, initWithConfiguration: &*settings];
            let picker = Retained::from_raw(picker).expect("the picker can be made");
            let delegate = Delegate::alloc(mtm).set_ivars(RefCell::new(Some(done)));
            let delegate: Retained<Delegate> = msg_send![super(delegate), init];
            let _: () = msg_send![&*picker, setDelegate: &*delegate];
            keep(&picker, delegate.into_super());
            present(picker)
        }
    }
    fn filter_object(filter: &PhotosPickerFilter) -> Option<Retained<AnyObject>> {
        let class = class!(PHPickerFilter);
        // SAFETY: class methods and properties of PHPickerFilter.
        unsafe {
            match filter {
                PhotosPickerFilter::Images => msg_send![class, imagesFilter],
                PhotosPickerFilter::Videos => msg_send![class, videosFilter],
                PhotosPickerFilter::LivePhotos => msg_send![class, livePhotosFilter],
                PhotosPickerFilter::Screenshots => msg_send![class, screenshotsFilter],
                PhotosPickerFilter::Any(all) => {
                    let all: Vec<_> = all.iter().filter_map(filter_object).collect();
                    msg_send![class, anyFilterMatchingSubfilters: &*NSArray::from_retained_slice(&all)]
                }
            }
        }
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RustUIPhotosDelegate"]
        #[ivars = RefCell<Option<Box<dyn FnOnce(Vec<PhotosPickerItem>)>>>]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        impl Delegate {
            #[unsafe(method(picker:didFinishPicking:))]
            fn finished(&self, picker: &UIViewController, results: &NSArray<AnyObject>) {
                picker.dismissViewControllerAnimated_completion(true, None);
                // SAFETY: the results have item providers.
                let item = |r: Retained<AnyObject>| PhotosPickerItem { source: Source::Provider(unsafe { msg_send![&*r, itemProvider] }) };
                if let Some(done) = self.ivars().take() {
                    done(results.iter().map(item).collect());
                }
            }
        }
    );

    /// The type of the file, without the parts of a Live Photo.
    fn file_type(provider: &AnyObject) -> Result<Retained<NSString>, String> {
        // SAFETY: a property of NSItemProvider, which is a list of strings.
        let types: Retained<NSArray<NSString>> = unsafe { msg_send![provider, registeredTypeIdentifiers] };
        let found = types.iter().find(|t| !t.to_string().contains("live-photo"));
        found.ok_or("This item has no file".into())
    }
    pub async fn load_data(provider: &AnyObject) -> Result<Vec<u8>, String> {
        let kind = file_type(provider)?;
        let waiting = with_checked_continuation(|done| {
            let answer = RcBlock::new(move |data: *mut NSData, error: *mut AnyObject| {
                // SAFETY: called with data or an error.
                done.resume(unsafe { data.as_ref().map(NSData::to_vec).ok_or_else(|| reason(error).unwrap_or_default()) });
            });
            // SAFETY: the block takes what this method passes, on any thread.
            let _progress: Option<Retained<AnyObject>> =
                unsafe { msg_send![provider, loadDataRepresentationForTypeIdentifier: &*kind, completionHandler: &*answer] };
        });
        waiting.await
    }
    pub async fn load_file(provider: &AnyObject) -> Result<PathBuf, String> {
        let kind = file_type(provider)?;
        let folder = super::super::temporary_directory();
        let waiting = with_checked_continuation(|done| {
            let answer = RcBlock::new(move |url: *mut NSURL, error: *mut AnyObject| {
                // SAFETY: called with an address or an error.
                let file = unsafe { url.as_ref().and_then(|u| u.path()).ok_or_else(|| reason(error).unwrap_or_default()) };
                done.resume(file.and_then(|f| {
                    let from = PathBuf::from(f.to_string());
                    let to = folder.join(from.file_name().unwrap_or_default());
                    std::fs::copy(from, &to).map(|_| to).map_err(|e| e.to_string())
                }));
            });
            // SAFETY: as above.
            let _progress: Option<Retained<AnyObject>> =
                unsafe { msg_send![provider, loadFileRepresentationForTypeIdentifier: &*kind, completionHandler: &*answer] };
        });
        waiting.await
    }
}
