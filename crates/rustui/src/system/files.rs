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
    #[cfg_attr(not(any(target_vendor = "apple", target_os = "android")), allow(dead_code))]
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
#[cfg_attr(not(any(target_vendor = "apple", target_os = "android")), allow(dead_code))]
fn file_name(name: &str, kind: &super::UTType) -> String {
    match kind.preferred_filename_extension() {
        Some(end) if Path::new(name).extension().is_none_or(|e| !e.eq_ignore_ascii_case(end)) => format!("{name}.{end}"),
        _ => name.into(),
    }
}

/// What Android calls these kinds. One that it does not know stands for all.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn mime_types(kinds: &[UTType]) -> Vec<&'static str> {
    const ALL: &str = "*/*";
    let names = |kind: &UTType| -> &'static [&'static str] {
        match &*kind.identifier {
            "public.text" => &["text/*", "application/json", "application/xml"],
            "public.plain-text" => &["text/plain"],
            "public.comma-separated-values-text" => &["text/csv", "text/comma-separated-values"],
            "public.json" => &["application/json"],
            "public.xml" => &["text/xml", "application/xml"],
            "public.html" => &["text/html"],
            "com.adobe.pdf" => &["application/pdf"],
            "public.rtf" => &["text/rtf", "application/rtf"],
            "public.image" => &["image/*"],
            "public.png" => &["image/png"],
            "public.jpeg" => &["image/jpeg"],
            "public.heic" => &["image/heic", "image/heif"],
            "com.compuserve.gif" => &["image/gif"],
            "public.svg-image" => &["image/svg+xml"],
            "public.movie" => &["video/*"],
            "public.audio" => &["audio/*"],
            "public.mp3" => &["audio/mpeg"],
            "public.zip-archive" => &["application/zip"],
            _ => &[ALL],
        }
    };
    let found: Vec<_> = kinds.iter().flat_map(names).copied().collect();
    if found.is_empty() || found.contains(&ALL) { vec![ALL] } else { found }
}
#[cfg(test)]
#[test]
fn android_shows_all_files_if_it_does_not_know_a_kind() {
    assert_eq!(mime_types(&[UTType::PLAIN_TEXT, UTType::JSON]), ["text/plain", "application/json"]);
    assert_eq!(mime_types(&[UTType::PDF, UTType("com.example.recipe")]), ["*/*"]);
    assert_eq!(mime_types(&[]), ["*/*"]);
}

#[cfg(not(any(target_vendor = "apple", target_os = "android")))]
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
                let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
                let _: bool = msg_send![workspace, openURL: &*super::apple::file_url(&file)];
                done();
                Box::new(|| {})
            }
            SystemPicker::Photos { .. } => Box::new(|| {}),
        }
    }
}

#[cfg(target_os = "android")]
pub(super) use android::show;
#[cfg(target_os = "android")]
pub(super) mod android {
    //! Activities that let the user pick something, and what comes back: addresses
    //! of what other apps have.

    use super::super::temporary_directory;
    use super::*;
    use crate::android_kit::{OnMain, class, read_strings, start_activity, strings, text, try_with_activity};
    use jni::Env;
    use jni::objects::{JClass, JObject, JString, JValue};
    use jni::{jni_sig, jni_str};
    use std::cell::Cell;
    use std::sync::{Arc, Mutex, OnceLock};

    /// The class with the Java side of this.
    const DOCUMENTS: &str = "dev.rustui.system.Documents";
    /// The result code of an activity in which the user chose something.
    const OK: i32 = -1;

    pub fn show(picker: SystemPicker) -> Close {
        match picker {
            SystemPicker::Import { types, multiple, done } => {
                let types = if types.contains(&UTType::FOLDER) { Vec::new() } else { mime_types(&types) };
                pick(
                    move |env, class| {
                        let types = strings(env, &types)?;
                        let arguments = [JValue::Object(&types), JValue::Bool(multiple)];
                        env.call_static_method(class, jni_str!("open"), jni_sig!("([Ljava/lang/String;Z)Landroid/content/Intent;"), &arguments)?.l()
                    },
                    |addresses| addresses.iter().map(|a| copy(a)).collect(),
                    done,
                )
            }
            SystemPicker::Export { item, content_type, name, done } => {
                let name = file_name(&name, &content_type);
                let file = temporary_directory().join(&name);
                if let Err(e) = item.write(&file) {
                    done(Err(e));
                    return Box::new(|| {});
                }
                pick(
                    move |env, class| {
                        let name = env.new_string(&name)?;
                        env.call_static_method(class, jni_str!("save"), jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"), &[JValue::Object(&name)])?.l()
                    },
                    move |addresses| addresses.first().map(|a| write(&file, a)).into_iter().collect(),
                    done,
                )
            }
            SystemPicker::Preview { file, done } => preview(file, done),
            SystemPicker::Photos { .. } => Box::new(|| {}),
        }
    }

    /// Shows the activity of an intent that `Documents` makes. Then `work` gets the
    /// addresses that the user picked, on a thread of its own, and `done` gets the
    /// result of that.
    pub fn pick<T: Send + 'static>(
        make: impl for<'l> FnOnce(&mut Env<'l>, &JClass) -> jni::errors::Result<JObject<'l>> + Send + 'static,
        work: impl FnOnce(Vec<String>) -> T + Send + 'static,
        done: Box<dyn FnOnce(T)>,
    ) -> Close {
        let (work, done) = (Mutex::new(Some(work)), OnMain::new(Cell::new(Some(done))));
        let started = start_activity(
            move |env, _| {
                let class = class(env, DOCUMENTS)?;
                make(env, &class)
            },
            move |env, code, result| {
                let addresses = if code == OK { picked(env, result)? } else { Vec::new() };
                let work = work.lock().ok().and_then(|mut w| w.take());
                if let Some(work) = work {
                    let done = done.clone();
                    std::thread::spawn(move || {
                        let result = work(addresses);
                        done.take(move |done| done(result));
                    });
                }
                Ok(())
            },
        );
        Box::new(move || started.close())
    }
    fn picked(env: &mut Env, result: &JObject) -> jni::errors::Result<Vec<String>> {
        let class = class(env, DOCUMENTS)?;
        let signature = jni_sig!("(Landroid/content/Intent;)[Ljava/lang/String;");
        let all = env.call_static_method(&class, jni_str!("picked"), signature, &[JValue::Object(result)])?.l()?;
        read_strings(env, &all)
    }

    /// What is at an address. Not for the main thread.
    pub fn read(address: &str) -> Result<Vec<u8>, String> {
        try_with_activity(|env, activity| {
            let (class, address) = (class(env, DOCUMENTS)?, env.new_string(address)?);
            let signature = jni_sig!("(Landroid/content/Context;Ljava/lang/String;)[B");
            let data = env.call_static_method(&class, jni_str!("read"), signature, &[JValue::Object(activity), JValue::Object(&address)])?.l()?;
            let data = env.cast_local::<jni::objects::JByteArray>(data)?;
            env.convert_byte_array(&data)
        })
    }
    /// Copies what is at an address into a folder for a moment. Not for the main
    /// thread.
    pub fn copy(address: &str) -> Result<PathBuf, String> {
        let folder = temporary_directory();
        on_file(&folder, address, |env, class, arguments| {
            let (activity, folder, address) = arguments;
            let signature = jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;");
            env.call_static_method(class, jni_str!("copy"), signature, &[JValue::Object(activity), JValue::Object(address), JValue::Object(folder)])?.l()
        })
        .map(PathBuf::from)
    }
    /// Copies a file to an address. The user may have given it another name, which
    /// the file gets too, as the app can only open that one.
    fn write(file: &Path, address: &str) -> Result<PathBuf, String> {
        let name = on_file(file, address, |env, class, arguments| {
            let (activity, file, address) = arguments;
            let signature = jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;");
            env.call_static_method(class, jni_str!("write"), signature, &[JValue::Object(activity), JValue::Object(file), JValue::Object(address)])?.l()
        })?;
        let renamed = file.with_file_name(name);
        std::fs::rename(file, &renamed).map(|()| renamed).map_err(|e| e.to_string())
    }
    /// The activity, a path and an address.
    type OnFile<'a, 'l> = (&'a JObject<'a>, &'a JString<'l>, &'a JString<'l>);
    fn on_file(
        path: &Path,
        address: &str,
        call: impl for<'l> FnOnce(&mut Env<'l>, &JClass, OnFile<'_, 'l>) -> jni::errors::Result<JObject<'l>>,
    ) -> Result<String, String> {
        try_with_activity(|env, activity| {
            let class = class(env, DOCUMENTS)?;
            let (path, address) = (env.new_string(path.to_string_lossy())?, env.new_string(address)?);
            let answer = call(env, &class, (activity, &path, &address))?;
            text(env, answer)
        })
    }

    fn preview(file: PathBuf, done: Box<dyn FnOnce()>) -> Close {
        let done = OnMain::new(Cell::new(Some(done)));
        let started = Arc::new(OnceLock::new());
        let shown = started.clone();
        std::thread::spawn(move || {
            let intent = try_with_activity(|env, activity| {
                let (class, file) = (class(env, DOCUMENTS)?, env.new_string(file.to_string_lossy())?);
                let signature = jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)Landroid/content/Intent;");
                let intent = env.call_static_method(&class, jni_str!("look"), signature, &[JValue::Object(activity), JValue::Object(&file)])?.l()?;
                env.new_global_ref(&intent)
            });
            match intent {
                Ok(intent) => {
                    let closed = move |_: &mut Env<'_>, _: i32, _: &JObject| {
                        done.take(|done| done());
                        Ok(())
                    };
                    let _ = shown.set(start_activity(move |env, _| env.new_local_ref(&*intent), closed));
                }
                Err(why) => {
                    eprintln!("rustui: this file cannot be shown: {why}");
                    done.take(|done| done());
                }
            }
        });
        Box::new(move || {
            if let Some(started) = started.get() {
                crate::android_kit::StartedActivity::close(started);
            }
        })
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
