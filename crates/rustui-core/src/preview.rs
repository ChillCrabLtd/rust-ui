//! Views to look at while they are written: see `cargo rustui preview`.

use crate::view::{AnyView, View};

/// A function with `#[preview]`. There are none in release builds.
pub struct Preview {
    pub name: &'static str,
    /// Where it is in the code.
    pub file: &'static str,
    pub line: u32,
    make: fn() -> AnyView,
}
crate::resource::inventory::collect!(Preview);

impl Preview {
    #[doc(hidden)]
    pub const fn new(name: &'static str, file: &'static str, line: u32, make: fn() -> AnyView) -> Self {
        Preview { name, file, line, make }
    }
    pub fn view(&self) -> impl View {
        (self.make)()
    }
    /// All previews of the app, in the order of the code. While the app runs,
    /// new versions replace the old ones.
    pub fn all() -> Vec<&'static Preview> {
        let mut all: Vec<&Preview> = Vec::new();
        // The newest come first.
        for p in crate::resource::inventory::iter::<Preview> {
            if !all.iter().any(|a| (a.name, a.file) == (p.name, p.file)) {
                all.push(p);
            }
        }
        all.sort_by_key(|p| (p.file, p.line));
        all
    }
    /// Those whose name contains `name`, whatever the case.
    pub fn named(name: &str) -> Vec<&'static Preview> {
        let name = name.to_lowercase();
        let mut all = Preview::all();
        all.retain(|p| p.name.to_lowercase().contains(&name));
        all
    }
}
