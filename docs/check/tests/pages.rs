//! Pages of the website lead somewhere, and can be found.

use std::fs;
use std::path::{Path, PathBuf};

fn pages(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            pages(&path, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
}
/// What is between two texts, everywhere.
fn between<'a>(text: &'a str, start: &str, end: char) -> impl Iterator<Item = &'a str> {
    text.split(start).skip(1).filter_map(move |t| t.split(end).next())
}

#[test]
fn links_lead_somewhere() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let site = root.join("docs/src");
    let mut all = Vec::new();
    pages(&site, &mut all);
    assert!(all.len() > 15);
    let summary = fs::read_to_string(site.join("SUMMARY.md")).unwrap();
    let mut wrong = Vec::new();
    for page in &all {
        let text = fs::read_to_string(page).unwrap();
        for link in between(&text, "](", ')').chain(between(&text, "src=\"", '"')) {
            let path = link.split('#').next().unwrap();
            // Files of the repository by their full address.
            let ours = ["tree", "blob"].iter().find_map(|k| path.strip_prefix(&format!("https://github.com/ChillCrabLtd/rust-ui/{k}/main/")));
            let target = match ours {
                Some(path) => root.join(path),
                None if path.is_empty() || path.contains("://") || path.contains([' ', '"', '$']) => continue,
                None => page.parent().unwrap().join(path),
            };
            if !target.exists() {
                wrong.push(format!("{}: {link}", page.display()));
            }
        }
        let name = page.strip_prefix(&site).unwrap().to_str().unwrap();
        if name != "SUMMARY.md" && !summary.contains(&format!("]({name})")) {
            wrong.push(format!("{name} is not in SUMMARY.md"));
        }
    }
    // The README and the pages of the crates lead to the website.
    for file in ["README.md", "crates/rustui/src/lib.rs", "crates/rustui/src/system.rs"] {
        let text = fs::read_to_string(root.join(file)).unwrap();
        for page in between(&text, "https://chillcrabltd.github.io/rust-ui/", '\n').map(|l| l.split([')', '#', ' ']).next().unwrap()) {
            if !page.is_empty() && !site.join(page.replace(".html", ".md")).exists() {
                wrong.push(format!("{file}: {page}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
