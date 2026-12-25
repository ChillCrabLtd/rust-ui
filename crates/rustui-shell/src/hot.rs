//! Takes new code from `cargo rustui --hot` while the app runs, in debug builds.
//!
//! The command builds the app's own crate as a library that lacks everything
//! else, and says where it is in a file. Loading it connects it with what is in
//! the app already, RustUI and its state above all. Old code stays in memory,
//! as values and actions that came from it are still around.

use rustui_core::view::AnyView;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Mutex;
use std::time::Duration;

type Root = Rc<dyn Fn() -> AnyView>;

/// What the command wrote, until the main thread gets to it.
static NEXT: Mutex<Option<String>> = Mutex::new(None);

fn folder() -> Option<PathBuf> {
    std::env::var_os("RUSTUI_HOT").map(PathBuf::from)
}
pub fn is_on() -> bool {
    folder().is_some()
}

/// Looks for new code from now on, and calls `wake` when there is some.
pub fn start(wake: impl Fn() + Send + 'static) {
    let Some(folder) = folder() else { return };
    std::thread::spawn(move || {
        let mut seen = std::fs::read_to_string(folder.join("next")).unwrap_or_default();
        loop {
            std::thread::sleep(Duration::from_millis(20));
            if let Ok(next) = std::fs::read_to_string(folder.join("next"))
                && next != seen
            {
                *NEXT.lock().unwrap_or_else(|e| e.into_inner()) = Some(next.clone());
                seen = next;
                wake();
            }
        }
    });
}

/// The app's new root view. Tells the command whether that worked.
pub fn take() -> Option<Root> {
    let next = NEXT.lock().unwrap_or_else(|e| e.into_inner()).take()?;
    let mut lines = next.lines();
    let (number, library, symbol) = (lines.next()?, lines.next()?, lines.next()?);
    let root = load(library, symbol);
    let answer = root.as_ref().err().map_or("ok", String::as_str);
    let _ = std::fs::write(folder()?.join("answer"), format!("{number}\n{answer}\n"));
    root.ok()
}

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, symbol: *const c_char) -> *const c_void;
    fn dlerror() -> *const c_char;
}
fn load(library: &str, symbol: &str) -> Result<Root, String> {
    const RTLD_NOW: c_int = 2;
    let (library, symbol) = (CString::new(library).map_err(|e| e.to_string())?, CString::new(symbol).map_err(|e| e.to_string())?);
    // SAFETY: the command built the library from the app's code, with the same
    // compiler and the same RustUI, and named a function of this type in it. It
    // makes sure that no type has changed. The library is never closed.
    unsafe {
        let handle = dlopen(library.as_ptr(), RTLD_NOW);
        let root = if handle.is_null() { handle.cast_const() } else { dlsym(handle, symbol.as_ptr()) };
        if root.is_null() {
            let error = dlerror();
            return Err(if error.is_null() { "it cannot be loaded".into() } else { CStr::from_ptr(error).to_string_lossy().replace('\n', " ") });
        }
        let root = std::mem::transmute::<*const c_void, fn() -> AnyView>(root);
        Ok(Rc::new(root))
    }
}
