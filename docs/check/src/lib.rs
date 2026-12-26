//! The code of the guides, see `build.rs`. A module is named after the file and
//! the line that its block starts at.

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::type_complexity)]

rustui::resources!();
include!(concat!(env!("OUT_DIR"), "/blocks.rs"));

#[cfg(test)]
mod tests {
    #[test]
    fn the_views_in_the_guides_can_be_shown() {
        for (name, view) in super::VIEWS {
            println!("{name}");
            rustui::TestApp::new(*view);
        }
    }
    #[test]
    fn every_component_has_its_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/pictures");
        for (name, _) in super::COMPONENTS {
            for file in [format!("{name}.png"), format!("{name}-dark.png")] {
                assert!(folder.join(&file).exists(), "there is no {file}; `cargo run -p guide-check --example pictures` makes it");
            }
        }
    }
}
