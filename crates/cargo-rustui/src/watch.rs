//! Builds and starts an app again whenever one of its files changes.

use crate::*;
use std::time::{Duration, SystemTime};

pub fn watch(app: &App, o: &Options, run: fn(&App, &Options) -> Result<()>) -> Result<()> {
    let once = Options { logs: false, stats: false, ..o.clone() };
    let mut seen = newest(&app.dir);
    let mut app = App::load(Some(&app.package))?;
    loop {
        match run(&app, &once) {
            Ok(()) => println!("Waiting for changes in {}", app.dir.display()),
            Err(e) => eprintln!("error: {e}\nWaiting for changes in {}", app.dir.display()),
        }
        while newest(&app.dir) == seen {
            std::thread::sleep(Duration::from_millis(300));
        }
        // Editors often save several files at once.
        std::thread::sleep(Duration::from_millis(100));
        seen = newest(&app.dir);
        match App::load(Some(&app.package)) {
            Ok(changed) => app = changed,
            Err(e) => eprintln!("error: {e}"),
        }
    }
}

/// When a file of the app last changed, and how many there are.
fn newest(dir: &Path) -> (SystemTime, usize) {
    fn visit(path: &Path, found: &mut (SystemTime, usize)) {
        if let Ok(entries) = std::fs::read_dir(path) {
            entries.flatten().for_each(|e| visit(&e.path(), found));
        } else if let Ok(changed) = path.metadata().and_then(|m| m.modified()) {
            *found = (found.0.max(changed), found.1 + 1);
        }
    }
    let mut found = (SystemTime::UNIX_EPOCH, 0);
    ["src", "resources", "Cargo.toml"].iter().for_each(|p| visit(&dir.join(p), &mut found));
    found
}
