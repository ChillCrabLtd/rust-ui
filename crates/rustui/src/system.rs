//! What the system does for apps: its pickers, notices, secrets and folders.
//!
//! Each of these costs an app nothing until it is used. What needs a reason in
//! the app's `Cargo.toml`, such as the camera, is in a crate of its own. See
//! [Calling iOS from Rust](https://github.com/ChillCrabLtd/rust-ui/blob/main/docs/native.md)
//! for how such crates are made.
//!
//! What a platform does not have yet fails with a message that says so. In tests
//! and snapshots nothing here reaches the system: pickers close again unless
//! [`set_picker`] answers for them, and secrets are kept in memory.

mod files;
mod folders;
mod keychain;
mod network;
mod notifications;
mod permission;
mod photos;

pub use files::*;
pub use folders::*;
pub use keychain::*;
pub use network::*;
pub use notifications::*;
pub use permission::*;
pub use photos::*;

use crate::prelude::*;
use crate::state::StateObject;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

/// A place on Earth, in degrees: north of the equator and east of Greenwich.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Coordinate {
    /// From -90 at the South Pole to 90 at the North Pole.
    pub latitude: f64,
    /// From -180 to 180.
    pub longitude: f64,
}
/// A place by its latitude and longitude: `Coordinate(21.03, 105.83)`.
#[allow(non_snake_case)]
pub const fn Coordinate(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate { latitude, longitude }
}

/// Modifiers that show something of the system.
pub trait SystemExt: View {
    /// Shows the photos of the user, who picks one or several. The app sees no
    /// others, and needs no permission. In `ui!`:
    /// `.photosPicker(isPresented: $open, selection: $photo, matching: .images)`.
    ///
    /// `selection` is an `Option` for one photo or a `Vec` for several, and
    /// `max_selection_count` limits those.
    fn photos_picker<S: PhotosSelection>(
        self,
        is_presented: impl Into<Binding<bool>>,
        selection: impl Into<Binding<S>>,
        max_selection_count: Option<usize>,
        matching: impl Into<Option<PhotosPickerFilter>>,
    ) -> impl View {
        let (open, selection, filter) = (is_presented.into(), selection.into(), matching.into());
        presenting(self, open.clone(), move || {
            let (open, selection) = (open.clone(), selection.clone());
            let limit = if S::ONE { 1 } else { max_selection_count.unwrap_or(0) };
            let done = move |picked: Vec<PhotosPickerItem>| {
                open.set(false);
                // Closing it without a choice changes nothing.
                if !picked.is_empty() {
                    selection.set(S::of(picked));
                }
            };
            show(SystemPicker::Photos { limit, filter: filter.clone(), done: Box::new(done) }, photos::show)
        })
    }

    /// Lets the user pick a file, of which the app gets a copy. In `ui!`:
    /// `.fileImporter(isPresented: $open, allowedContentTypes: [.pdf]) { |file| .. }`.
    fn file_importer(
        self,
        is_presented: impl Into<Binding<bool>>,
        allowed_content_types: impl Into<Vec<UTType>>,
        on_completion: impl Fn(Result<PathBuf, String>) + 'static,
    ) -> impl View {
        self.file_importer_multiple(is_presented, allowed_content_types, false, move |files| {
            if let Some(file) = files.map(|f| f.into_iter().next()).transpose() {
                on_completion(file);
            }
        })
    }
    /// The same for several files. In `ui!`:
    /// `.fileImporter(isPresented: $open, allowedContentTypes: [.image], allowsMultipleSelection: true) { |files| .. }`.
    fn file_importer_multiple(
        self,
        is_presented: impl Into<Binding<bool>>,
        allowed_content_types: impl Into<Vec<UTType>>,
        allows_multiple_selection: bool,
        on_completion: impl Fn(Result<Vec<PathBuf>, String>) + 'static,
    ) -> impl View {
        let (open, types, run) = (is_presented.into(), allowed_content_types.into(), Rc::new(on_completion));
        presenting(self, open.clone(), move || {
            let done = finish(&open, &run);
            show(SystemPicker::Import { types: types.clone(), multiple: allows_multiple_selection, done }, files::show)
        })
    }
    /// Lets the user choose where to save something. In `ui!`:
    /// `.fileExporter(isPresented: $open, item: text, contentType: .plainText, defaultFilename: "Notes") { |file| .. }`.
    fn file_exporter(
        self,
        is_presented: impl Into<Binding<bool>>,
        item: impl Into<ExportItem>,
        content_type: UTType,
        default_filename: impl Into<String>,
        on_completion: impl Fn(Result<PathBuf, String>) + 'static,
    ) -> impl View {
        let (open, item, name) = (is_presented.into(), item.into(), default_filename.into());
        let run = Rc::new(move |files: Result<Vec<PathBuf>, String>| {
            if let Some(file) = files.map(|f| f.into_iter().next()).transpose() {
                on_completion(file);
            }
        });
        presenting(self, open.clone(), move || {
            let done = finish(&open, &run);
            show(SystemPicker::Export { item: item.clone(), content_type: content_type.clone(), name: name.clone(), done }, files::show)
        })
    }
    /// Shows a file over everything while there is one: a picture, a PDF, a film
    /// and much else. In `ui!`: `.quickLookPreview($file)`.
    fn quick_look_preview(self, item: impl Into<Binding<Option<PathBuf>>>) -> impl View {
        let item = item.into();
        let (file, clear) = (item.clone(), item.clone());
        let open = Binding::new(
            move || file.get().is_some(),
            move |on| {
                if !on {
                    clear.set(None)
                }
            },
        );
        presenting(self, open.clone(), move || {
            let (Some(file), open) = (item.get(), open.clone()) else { return Box::new(|| {}) };
            show(SystemPicker::Preview { file, done: Box::new(move || open.set(false)) }, files::show)
        })
    }

    /// Runs when the user taps a notification of the app, or one of its buttons,
    /// also when that starts the app. In `ui!`: `.onNotificationResponse { |response| .. }`.
    fn on_notification_response(self, action: impl Fn(NotificationResponse) + 'static) -> impl View {
        notifications::Answering { content: self, action: Rc::new(action) }
    }
}
impl<V: View> SystemExt for V {}

/// What the system is asked to show, for tests that answer in its place.
pub enum SystemPicker {
    Photos {
        /// 0 for any number.
        limit: usize,
        /// What can be chosen.
        filter: Option<PhotosPickerFilter>,
        /// Takes what was picked, which is nothing if the user closes it.
        done: Box<dyn FnOnce(Vec<PhotosPickerItem>)>,
    },
    Import {
        /// What can be chosen.
        types: Vec<UTType>,
        /// Whether several files can be chosen.
        multiple: bool,
        /// Takes the files that were chosen.
        done: Done,
    },
    Export {
        /// What to save.
        item: ExportItem,
        /// What kind of file it is.
        content_type: UTType,
        /// What to call it at first.
        name: String,
        /// Takes the files that were chosen.
        done: Done,
    },
    Preview {
        /// What to show.
        file: PathBuf,
        /// Runs when it is closed.
        done: Box<dyn FnOnce()>,
    },
}
/// Takes the files; `Ok` with none if the user closes the picker.
pub type Done = Box<dyn FnOnce(Result<Vec<PathBuf>, String>)>;
/// Closes what is shown.
type Close = Box<dyn Fn()>;

thread_local! {
    static STAND_IN: Cell<Option<fn(SystemPicker)>> = const { Cell::new(None) };
}
/// Answers in place of the system, in tests: `set_picker(|p| if let SystemPicker::Import { done, .. } = p { done(Ok(vec![file])) })`.
pub fn set_picker(answer: fn(SystemPicker)) {
    STAND_IN.set(Some(answer));
}
fn show(picker: SystemPicker, system: fn(SystemPicker) -> Close) -> Close {
    match STAND_IN.get() {
        Some(answer) => {
            answer(picker);
            Box::new(|| {})
        }
        None if crate::platform::is_live() => system(picker),
        None => {
            match picker {
                SystemPicker::Photos { done, .. } => done(Vec::new()),
                SystemPicker::Import { done, .. } | SystemPicker::Export { done, .. } => done(Ok(Vec::new())),
                SystemPicker::Preview { done, .. } => done(),
            }
            Box::new(|| {})
        }
    }
}

/// Closes the binding and runs the action, unless nothing was chosen.
fn finish<F: Fn(Result<Vec<PathBuf>, String>) + 'static>(open: &Binding<bool>, run: &Rc<F>) -> Done {
    let (open, run) = (open.clone(), run.clone());
    Box::new(move |files| {
        open.set(false);
        if files.as_ref().map_or(true, |f| !f.is_empty()) {
            run(files);
        }
    })
}

/// Shows something of the system while `open` is true.
#[derive(Clone)]
struct Presenting<V> {
    content: V,
    open: Binding<bool>,
    show: Rc<dyn Fn() -> Close>,
}
fn presenting(content: impl View, open: Binding<bool>, show: impl Fn() -> Close + 'static) -> impl View {
    Presenting { content, open, show: Rc::new(show) }
}
impl<V> crate::view::Dynamic for Presenting<V> {}
impl<V: View> View for Presenting<V> {
    fn body(self) -> impl View {
        let Presenting { content, open, show } = self;
        let now = open.get();
        // Kept with the view, and new with each of its appearances.
        Showing { now, show, close: StateObject::new(RefCell::default), content }
    }
}
#[derive(Clone)]
struct Showing<V> {
    now: bool,
    show: Rc<dyn Fn() -> Close>,
    close: StateObject<RefCell<Option<Close>>>,
    content: V,
}
impl<V> crate::view::Dynamic for Showing<V> {
    fn bind(&mut self, cx: &mut crate::BindCx) {
        cx.state_object(&mut self.close);
    }
}
impl<V: View> View for Showing<V> {
    fn body(self) -> impl View {
        let Showing { now, show, close, content } = self;
        let turn = Rc::new(move |on: bool| {
            if on {
                let new = show();
                close.replace(Some(new));
            } else if let Some(close) = close.take() {
                close();
            }
        });
        let first = turn.clone();
        content
            .on_appear(move || {
                if now {
                    first(true)
                }
            })
            .on_change(now, move |_, now| turn(now))
    }
}

/// For what a platform does not have yet.
#[allow(dead_code)]
fn missing(what: &str) -> String {
    let message = format!("{what} not available on this platform yet");
    eprintln!("rustui: {message}");
    message
}

#[cfg(target_vendor = "apple")]
mod apple {
    //! Small things that several of these need.

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::{NSArray, NSString, NSURL};
    use std::path::PathBuf;

    #[link(name = "Foundation", kind = "framework")]
    unsafe extern "C" {}

    pub fn text(s: &str) -> Retained<NSString> {
        NSString::from_str(s)
    }
    pub fn paths(urls: &NSArray<NSURL>) -> Vec<PathBuf> {
        urls.iter().filter_map(|u| Some(PathBuf::from(u.path()?.to_string()))).collect()
    }
    pub fn file_url(path: &std::path::Path) -> Retained<NSURL> {
        NSURL::fileURLWithPath(&text(&path.to_string_lossy()))
    }
    /// The words of an NSError.
    ///
    /// # Safety
    /// With an NSError or null.
    #[cfg(target_os = "ios")]
    pub unsafe fn reason(error: *mut AnyObject) -> Option<String> {
        // SAFETY: as the caller says.
        let words: Retained<NSString> = unsafe { msg_send![error.as_ref()?, localizedDescription] };
        Some(words.to_string())
    }
    /// UTType objects.
    pub fn types(all: &[super::UTType]) -> Retained<NSArray<AnyObject>> {
        // SAFETY: a class method that takes a string and returns an object or null.
        let object = |t: &super::UTType| -> Option<Retained<AnyObject>> { unsafe { msg_send![class!(UTType), typeWithIdentifier: &*text(&t.identifier)] } };
        NSArray::from_retained_slice(&all.iter().filter_map(object).collect::<Vec<_>>())
    }
    #[cfg(target_os = "macos")]
    pub fn load_framework(name: &str) {
        let path = text(&format!("/System/Library/Frameworks/{name}.framework"));
        // SAFETY: a class method that takes a path, and one without arguments.
        unsafe {
            let bundle: Option<Retained<AnyObject>> = msg_send![class!(NSBundle), bundleWithPath: &*path];
            let _: bool = bundle.is_some_and(|b| msg_send![&*b, load]);
        }
    }
}
#[cfg(target_os = "ios")]
use crate::ui_kit::load_framework;

#[cfg(target_os = "ios")]
mod ios {
    use objc2::rc::Retained;
    use objc2_ui_kit::UIViewController;

    /// Shows a controller, and returns how to close it.
    pub fn present(controller: Retained<UIViewController>) -> super::Close {
        crate::ui_kit::present(&controller);
        Box::new(move || {
            if controller.presentingViewController().is_some() && !controller.isBeingDismissed() {
                controller.dismissViewControllerAnimated_completion(true, None);
            }
        })
    }
}
