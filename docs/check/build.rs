//! Turns every block of Rust in the guides into a module, so that none of them
//! can go out of date.
//!
//! A block has whole items, unless a comment before it, which readers do not
//! see, says otherwise:
//!
//! - `<!-- view: #[state(0)] count: i32 -->` is what is inside `ui!`, in a view
//!   with these fields. Such views are also shown once by the tests.
//! - `<!-- code: request: UrlRequest -->` is the inside of an async function
//!   with these parameters.
//!
//! Blocks marked `rust,ignore` are left out. In components.md every view is the
//! one that the heading before it names, for `examples/pictures.rs`.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let docs = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).parent().unwrap().join("src");
    let folder = docs.join("guide");
    let mut files: Vec<PathBuf> = fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "md")).collect();
    files.push(docs.join("components.md"));
    files.push(docs.join("index.md"));
    files.push(docs.join("swiftui.md"));
    files.sort();
    let mut out = String::new();
    let (mut views, mut components) = (Vec::new(), Vec::new());
    println!("cargo::rerun-if-changed={}", folder.display());
    for file in files {
        println!("cargo::rerun-if-changed={}", file.display());
        let text = fs::read_to_string(&file).unwrap_or_default();
        let name = file.file_stem().unwrap().to_string_lossy().replace(['.', '-'], "_");
        let (mut hint, mut block, mut heading) = (None::<String>, None::<(usize, String)>, String::new());
        for (i, line) in text.lines().enumerate() {
            match &mut block {
                None if line.trim() == "```rust" => block = Some((i + 2, String::new())),
                None if line.starts_with("<!--") => hint = Some(line.trim_start_matches("<!--").trim_end_matches("-->").trim().into()),
                None if line.starts_with("## ") => heading = line[3..].to_lowercase().replace(' ', "-"),
                None if !line.trim().is_empty() && !line.starts_with("<p class=\"picture\"") => hint = None,
                None => {}
                Some((at, code)) if line.trim() == "```" => {
                    let module = format!("{name}_line_{at}");
                    let code = match hint.take().as_deref().and_then(|h| h.split_once(':')) {
                        Some(("view", fields)) => {
                            views.push(module.clone());
                            if name == "components" {
                                components.push(format!("(\"{heading}\", || rustui::view::AnyView::new({module}::Block())),\n"));
                            }
                            format!(
                                "#[view]\npub struct Block {{ {fields} }}\nimpl View for Block {{\nfn body(self) -> impl View {{ ui! {{ VStack {{\n{code}\n}} }} }}\n}}"
                            )
                        }
                        Some(("code", parameters)) => {
                            format!("pub async fn block({parameters}) -> Result<(), Box<dyn std::error::Error>> {{\n{code}\nOk(())\n}}")
                        }
                        _ => code.clone(),
                    };
                    writeln!(out, "pub mod {module} {{\n#[allow(unused_imports)] use crate::app_resources::*;\n#[allow(unused_imports)] use rustui::prelude::*;\n{code}\n}}").unwrap();
                    block = None;
                }
                Some((_, code)) => *code += &format!("{line}\n"),
            }
        }
        assert!(block.is_none(), "{}: a block of code has no end", file.display());
    }
    let shows = views.iter().map(|m| format!("(\"{m}\", || rustui::view::AnyView::new({m}::Block())),\n")).collect::<String>();
    writeln!(out, "#[cfg(test)]\nconst VIEWS: &[(&str, fn() -> rustui::view::AnyView)] = &[{shows}];").unwrap();
    writeln!(
        out,
        "/// The views in components.md, by their headings.\npub const COMPONENTS: &[(&str, fn() -> rustui::view::AnyView)] = &[{}];",
        components.concat()
    )
    .unwrap();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("blocks.rs"), out).unwrap();
}
