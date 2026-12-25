//! What the core asks of the system it runs on. The shell fills this in.

use std::cell::Cell;

type Hook = Cell<Option<fn(&str)>>;
type ColorName = fn([f32; 4]) -> String;
thread_local! {
    static OPEN: Hook = const { Cell::new(None) };
    static SHARE: Hook = const { Cell::new(None) };
    static COLOR_NAME: Cell<Option<ColorName>> = const { Cell::new(None) };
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
/// Sets how to describe a colour in words, such as "dark blue".
pub fn set_color_name(name: ColorName) {
    COLOR_NAME.set(Some(name));
}
pub(crate) fn color_name(color: [f32; 4]) -> String {
    let [r, g, b, _] = color.map(|v| (v * 255.0).round() as u8);
    COLOR_NAME.get().map_or_else(|| format!("#{r:02X}{g:02X}{b:02X}"), |name| name(color))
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
