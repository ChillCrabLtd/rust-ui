//! What the core asks of the system it runs on. The shell fills this in.

use std::cell::Cell;

type Hook = Cell<Option<fn(&str)>>;
thread_local! {
    static OPEN: Hook = const { Cell::new(None) };
    static SHARE: Hook = const { Cell::new(None) };
}

/// Sets how to open an address in the browser or the app that handles it. Call
/// it from the main thread.
pub fn set_open_url(open: fn(&str)) {
    OPEN.set(Some(open));
}
/// Sets how to show the system's sheet for sharing text or an address.
pub fn set_share(share: fn(&str)) {
    SHARE.set(Some(share));
}
fn run(hook: Option<fn(&str)>, what: &str, value: &str) {
    match hook {
        Some(f) => f(value),
        None => eprintln!("rustui: {what} is not available on this platform yet: {value}"),
    }
}
pub(crate) fn open_url(url: &str) {
    run(OPEN.get(), "opening links", url);
}
pub(crate) fn share(text: &str) {
    run(SHARE.get(), "sharing", text);
}
