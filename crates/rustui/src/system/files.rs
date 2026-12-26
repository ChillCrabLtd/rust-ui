//! Files that the user picks, saves and looks at.

use super::{Close, SystemPicker};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// A kind of file, like `UTType` of Uniform Type Identifiers. `.image` stands
/// for all kinds of images, and so on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UTType {
    /// Such as `public.png`.
    pub identifier: Cow<'static, str>,
}
/// A type by its identifier: `UTType("com.example.recipe")`.
#[allow(non_snake_case)]
pub fn UTType(identifier: impl Into<Cow<'static, str>>) -> UTType {
    UTType { identifier: identifier.into() }
}
macro_rules! kinds {
    ($($name:ident $identifier:literal $extension:literal),* $(,)?) => {
        impl UTType {
            $(pub const $name: UTType = UTType { identifier: Cow::Borrowed($identifier) };)*
            /// What the names of such files end with, for the kinds above.
            pub fn preferred_filename_extension(&self) -> Option<&'static str> {
                match &*self.identifier {
                    $($identifier if !$extension.is_empty() => Some($extension),)*
                    _ => None,
                }
            }
        }
    };
}
kinds! {
    ITEM "public.item" "",
    DATA "public.data" "",
    FOLDER "public.folder" "",
    CONTENT "public.content" "",
    TEXT "public.text" "",
    PLAIN_TEXT "public.plain-text" "txt",
    COMMA_SEPARATED_TEXT "public.comma-separated-values-text" "csv",
    JSON "public.json" "json",
    XML "public.xml" "xml",
    HTML "public.html" "html",
    PDF "com.adobe.pdf" "pdf",
    RTF "public.rtf" "rtf",
    IMAGE "public.image" "",
    PNG "public.png" "png",
    JPEG "public.jpeg" "jpeg",
    HEIC "public.heic" "heic",
    GIF "com.compuserve.gif" "gif",
    SVG "public.svg-image" "svg",
    MOVIE "public.movie" "",
    AUDIO "public.audio" "",
    MP3 "public.mp3" "mp3",
    ZIP "public.zip-archive" "zip",
}

/// What a file exporter saves.
#[derive(Clone, Debug, PartialEq)]
pub enum ExportItem {
    Data(Vec<u8>),
    File(PathBuf),
}
impl From<Vec<u8>> for ExportItem {
    fn from(data: Vec<u8>) -> Self {
        ExportItem::Data(data)
    }
}
impl From<String> for ExportItem {
    fn from(text: String) -> Self {
        ExportItem::Data(text.into())
    }
}
impl From<&str> for ExportItem {
    fn from(text: &str) -> Self {
        ExportItem::Data(text.into())
    }
}
impl From<PathBuf> for ExportItem {
    fn from(path: PathBuf) -> Self {
        ExportItem::File(path)
    }
}
impl ExportItem {
    /// Puts it into a file with this name.
    #[cfg_attr(not(target_vendor = "apple"), allow(dead_code))]
    fn write(&self, path: &Path) -> Result<(), String> {
        match self {
            ExportItem::Data(data) => std::fs::write(path, data),
            ExportItem::File(from) if from == path => Ok(()),
            ExportItem::File(from) => std::fs::copy(from, path).map(drop),
        }
        .map_err(|e| e.to_string())
    }
}
/// The name that a file gets, with what its kind ends with.
#[cfg_attr(not(target_vendor = "apple"), allow(dead_code))]
fn file_name(name: &str, kind: &super::UTType) -> String {
    match kind.preferred_filename_extension() {
        Some(end) if Path::new(name).extension().is_none_or(|e| !e.eq_ignore_ascii_case(end)) => format!("{name}.{end}"),
        _ => name.into(),
    }
}

#[cfg(not(target_vendor = "apple"))]
pub(super) fn show(picker: SystemPicker) -> Close {
    match picker {
        SystemPicker::Import { done, .. } | SystemPicker::Export { done, .. } => done(Err(super::missing("Picking files is"))),
        SystemPicker::Preview { done, .. } => {
            super::missing("Looking at files is");
            done();
        }
        SystemPicker::Photos { done, .. } => done(Vec::new()),
    }
    Box::new(|| {})
}

/// The panels of a Mac, which leave the app running.
#[cfg(target_os = "macos")]
pub(super) fn show(picker: SystemPicker) -> Close {
    use super::apple::{load_framework, paths, text, types};
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::{NSArray, NSURL};
    use std::cell::Cell;

    const OK: isize = 1;
    // SAFETY: actions run on the main thread, and the arguments are of the types
    // that AppKit declares.
    unsafe {
        match picker {
            SystemPicker::Import { types: kinds, multiple, done } => {
                load_framework("UniformTypeIdentifiers");
                let panel: Retained<AnyObject> = msg_send![class!(NSOpenPanel), openPanel];
                let _: () = msg_send![&*panel, setAllowsMultipleSelection: multiple];
                let folders = kinds.contains(&UTType::FOLDER);
                let _: () = msg_send![&*panel, setCanChooseDirectories: folders];
                let _: () = msg_send![&*panel, setAllowedContentTypes: &*types(&kinds)];
                let (done, chosen) = (Cell::new(Some(done)), panel.clone());
                let answer = RcBlock::new(move |how: isize| {
                    let urls: Retained<NSArray<NSURL>> = msg_send![&*chosen, URLs];
                    let files = if how == OK { paths(&urls) } else { Vec::new() };
                    done.take().into_iter().for_each(|f| f(Ok(files.clone())));
                });
                let _: () = msg_send![&*panel, beginWithCompletionHandler: &*answer];
                Box::new(move || msg_send![&*panel, cancel: std::ptr::null::<AnyObject>()])
            }
            SystemPicker::Export { item, content_type, name, done } => {
                let panel: Retained<AnyObject> = msg_send![class!(NSSavePanel), savePanel];
                let _: () = msg_send![&*panel, setNameFieldStringValue: &*text(&file_name(&name, &content_type))];
                let (done, chosen) = (Cell::new(Some(done)), panel.clone());
                let answer = RcBlock::new(move |how: isize| {
                    let url: Option<Retained<NSURL>> = msg_send![&*chosen, URL];
                    let file = url.filter(|_| how == OK).and_then(|u| u.path()).map(|p| PathBuf::from(p.to_string()));
                    let result = file.map_or(Ok(Vec::new()), |f| item.write(&f).map(|()| vec![f]));
                    done.take().into_iter().for_each(|f| f(result.clone()));
                });
                let _: () = msg_send![&*panel, beginWithCompletionHandler: &*answer];
                Box::new(move || msg_send![&*panel, cancel: std::ptr::null::<AnyObject>()])
            }
            SystemPicker::Preview { file, done } => {
                // In the app that the user has for it.
                let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
                let _: bool = msg_send![workspace, openURL: &*super::apple::file_url(&file)];
                done();
                Box::new(|| {})
            }
            SystemPicker::Photos { .. } => Box::new(|| {}),
        }
    }
}

#[cfg(target_os = "ios")]
pub(super) use ios::show;
#[cfg(target_os = "ios")]
mod ios {
    use super::super::apple::{file_url, paths, types};
    use super::super::ios::present;
    use super::super::{Done, load_framework, temporary_directory};
    use super::*;
    use crate::ui_kit::keep;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send};
    use objc2_foundation::{NSArray, NSURL};
    use objc2_ui_kit::UIViewController;
    use std::cell::RefCell;

    pub fn show(picker: SystemPicker) -> Close {
        match picker {
            SystemPicker::Import { types: kinds, multiple, done } => {
                load_framework("UniformTypeIdentifiers");
                // SAFETY: called on the main thread with an array of UTType. The app
                // gets copies, which it can read like its own files.
                let picker = unsafe {
                    let picker: *mut AnyObject = msg_send![class!(UIDocumentPickerViewController), alloc];
                    let picker: *mut UIViewController =
                        msg_send![picker, initForOpeningContentTypes: &*types(&kinds), asCopy: !kinds.contains(&UTType::FOLDER)];
                    let picker = Retained::from_raw(picker).expect("the picker can be made");
                    let _: () = msg_send![&*picker, setAllowsMultipleSelection: multiple];
                    picker
                };
                documents(picker, done)
            }
            SystemPicker::Export { item, content_type, name, done } => {
                let file = temporary_directory().join(file_name(&name, &content_type));
                if let Err(e) = item.write(&file) {
                    done(Err(e));
                    return Box::new(|| {});
                }
                // SAFETY: called on the main thread with an array of addresses.
                let picker = unsafe {
                    let picker: *mut AnyObject = msg_send![class!(UIDocumentPickerViewController), alloc];
                    let files = NSArray::from_retained_slice(&[file_url(&file)]);
                    let picker: *mut UIViewController = msg_send![picker, initForExportingURLs: &*files, asCopy: true];
                    Retained::from_raw(picker).expect("the picker can be made")
                };
                documents(picker, done)
            }
            SystemPicker::Preview { file, done } => preview(&file, done),
            SystemPicker::Photos { .. } => Box::new(|| {}),
        }
    }
    fn documents(picker: Retained<UIViewController>, done: Done) -> Close {
        let mtm = MainThreadMarker::new().expect("actions run on the main thread");
        let delegate = Documents::alloc(mtm).set_ivars(RefCell::new(Some(done)));
        // SAFETY: the initializer of NSObject, and a property of the picker.
        unsafe {
            let delegate: Retained<Documents> = msg_send![super(delegate), init];
            let _: () = msg_send![&*picker, setDelegate: &*delegate];
            keep(&picker, delegate.into_super());
        }
        present(picker)
    }
    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RustUIDocumentsDelegate"]
        #[ivars = RefCell<Option<Done>>]
        struct Documents;

        unsafe impl NSObjectProtocol for Documents {}

        // UIDocumentPickerDelegate
        impl Documents {
            #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
            fn picked(&self, _: &UIViewController, urls: &NSArray<NSURL>) {
                self.ivars().take().into_iter().for_each(|done| done(Ok(paths(urls))));
            }
            #[unsafe(method(documentPickerWasCancelled:))]
            fn cancelled(&self, _: &UIViewController) {
                self.ivars().take().into_iter().for_each(|done| done(Ok(Vec::new())));
            }
        }
    );

    fn preview(file: &Path, done: Box<dyn FnOnce()>) -> Close {
        load_framework("QuickLook");
        let mtm = MainThreadMarker::new().expect("actions run on the main thread");
        let source = Preview::alloc(mtm).set_ivars(Looking { file: file_url(file), done: RefCell::new(Some(done)) });
        // SAFETY: called on the main thread, and the source lives as long as the
        // controller.
        unsafe {
            let source: Retained<Preview> = msg_send![super(source), init];
            let controller: Retained<UIViewController> = msg_send![class!(QLPreviewController), new];
            let _: () = msg_send![&*controller, setDataSource: &*source];
            let _: () = msg_send![&*controller, setDelegate: &*source];
            keep(&controller, source.into_super());
            present(controller)
        }
    }
    struct Looking {
        file: Retained<NSURL>,
        done: RefCell<Option<Box<dyn FnOnce()>>>,
    }
    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RustUIPreviewSource"]
        #[ivars = Looking]
        struct Preview;

        unsafe impl NSObjectProtocol for Preview {}

        // QLPreviewControllerDataSource and QLPreviewControllerDelegate
        impl Preview {
            #[unsafe(method(numberOfPreviewItemsInPreviewController:))]
            fn count(&self, _: &UIViewController) -> isize {
                1
            }
            #[unsafe(method_id(previewController:previewItemAtIndex:))]
            fn item(&self, _: &UIViewController, _: isize) -> Retained<NSURL> {
                self.ivars().file.clone()
            }
            #[unsafe(method(previewControllerDidDismiss:))]
            fn dismissed(&self, _: &UIViewController) {
                self.ivars().done.take().into_iter().for_each(|done| done());
            }
        }
    );
}
