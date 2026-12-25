//! Builds and starts an app again whenever one of its files changes.

use crate::*;
use std::process::Child;
use std::time::{Duration, SystemTime};

/// `run` returns the app if it is a process of this computer.
pub fn watch(app: &App, o: &Options, run: impl Fn(&App, &Options) -> Result<Option<Child>>) -> Result<()> {
    let once = Options { logs: false, stats: false, ..o.clone() };
    let mut seen = newest(&app.dir);
    let mut app = App::load(Some(&app.package))?;
    let mut running = None;
    loop {
        match run(&app, &once) {
            // The old window stays until there is a new one.
            Ok(new) => std::mem::replace(&mut running, new).into_iter().for_each(end),
            Err(e) => eprintln!("error: {e}"),
        }
        println!("Waiting for changes in {}", app.dir.display());
        while newest(&app.dir) == seen {
            std::thread::sleep(Duration::from_millis(300));
        }
        // Editors often save several files at once.
        std::thread::sleep(Duration::from_millis(100));
        let before = std::mem::replace(&mut seen, newest(&app.dir));
        if before.2 != seen.2 {
            // Cargo does not know about new resources.
            touch(&app.dir.join("src/lib.rs"));
            seen = newest(&app.dir);
        }
        match App::load(Some(&app.package)) {
            Ok(changed) => app = changed,
            Err(e) => eprintln!("error: {e}"),
        }
    }
}

/// Has Cargo compile a file again.
pub fn touch(file: &Path) {
    let open = std::fs::File::options().append(true).open(file);
    let _ = open.and_then(|f| f.set_modified(SystemTime::now()));
}
pub fn end(mut app: Child) {
    let _ = app.kill();
    let _ = app.wait();
}

/// When a file of the app last changed, how many there are, and how many of
/// them are resources.
pub fn newest(dir: &Path) -> (SystemTime, usize, usize) {
    fn visit(path: &Path, found: &mut (SystemTime, usize)) {
        if let Ok(entries) = std::fs::read_dir(path) {
            entries.flatten().for_each(|e| visit(&e.path(), found));
        } else if let Ok(changed) = path.metadata().and_then(|m| m.modified()) {
            *found = (found.0.max(changed), found.1 + 1);
        }
    }
    let mut found = (SystemTime::UNIX_EPOCH, 0);
    visit(&dir.join("resources"), &mut found);
    let resources = found.1;
    ["src", "Cargo.toml"].iter().for_each(|p| visit(&dir.join(p), &mut found));
    (found.0, found.1, resources)
}
