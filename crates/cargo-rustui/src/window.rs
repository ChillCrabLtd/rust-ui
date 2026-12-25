//! Runs an app in a window on this computer.

use crate::*;
use std::process::Child;

/// Builds the app and opens its window. Compiled as fast as possible, unlike
/// for phones: RustUI itself is optimised in any case.
pub fn start(app: &App, o: &Options) -> Result<Child> {
    let o = Options { release: false, ..o.clone() };
    check(&mut build(app, &o, None, &["--bin", &app.bin]))?;
    let mut c = Command::new(app.artifact(None, &o, &app.bin));
    if let Some(folder) = &o.hot {
        c.env("RUSTUI_HOT", folder);
    }
    if let Some(name) = &o.look.preview {
        c.env("RUSTUI_PREVIEW", name);
    }
    if o.stats {
        c.env("RUSTUI_STATS", "1");
    }
    c.spawn().map_err(|e| format!("cannot run {:?}: {e}", c.get_program()))
}
/// Until its window is closed.
pub fn run(app: &App, o: &Options) -> Result<()> {
    let status = start(app, o)?.wait().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err(format!("the app ended: {status}")) }
}
