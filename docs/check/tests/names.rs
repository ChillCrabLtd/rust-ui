//! What docs/src/swiftui.md says about names is true.

use std::fs;
use std::path::Path;

fn sources(folder: &Path, out: &mut String) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            *out += &fs::read_to_string(path).unwrap();
        }
    }
}
/// `camelCase` to `snake_case`, as `ui!` does it.
fn snake(name: &str) -> String {
    match name {
        "rotation3DEffect" => return "rotation_3d_effect".into(),
        "glassEffectID" => return "glass_effect_id".into(),
        "onOpenURL" => return "on_open_url".into(),
        _ => {}
    }
    let word = |c: char| if c.is_ascii_uppercase() { format!("_{}", c.to_ascii_lowercase()) } else { c.to_string() };
    name.chars().map(word).collect()
}

#[test]
fn names_are_there_or_not_as_the_table_says() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut code = String::new();
    for name in ["rustui", "rustui-core"] {
        sources(&root.join("crates").join(name).join("src"), &mut code);
    }
    // Several types are made by one macro, which starts a line with their name.
    let starts = |name: &str| {
        let rest = |l: &str| l.trim().strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with(['(', ',', ';', ':', ' ']));
        code.lines().any(rest)
    };
    // A function, a modifier that a macro makes, or a type.
    let exists = |name: &str| {
        if let Some(modifier) = name.strip_prefix('.') {
            let name = snake(modifier);
            return code.contains(&format!("fn {name}("))
                || code.contains(&format!("fn {name}<"))
                || code.lines().any(|l| l.trim_start().starts_with(&format!("{name}(")));
        }
        if name == "withAnimation" {
            return code.contains("fn with_animation");
        }
        let makes = |kind: &str| code.contains(&format!("pub {kind} {name}")) || code.contains(&format!("pub(crate) {kind} {name}"));
        ["struct", "enum", "fn", "trait", "type"].iter().any(|k| makes(k)) || starts(name)
    };
    let table = fs::read_to_string(root.join("docs/src/swiftui.md")).unwrap();
    let (mut wrong, mut count) = (Vec::new(), 0);
    for line in table.lines().filter(|l| l.starts_with("| ")) {
        let cells: Vec<&str> = line.trim_matches('|').split(" | ").map(str::trim).collect();
        let [names, here, ..] = cells[..] else { continue };
        let expected = match here {
            "same" => true,
            "—" => false,
            _ => continue,
        };
        // Only plain names; the rest is prose.
        let is_name = |n: &&str| n.trim_start_matches('.').chars().all(|c| c.is_ascii_alphanumeric());
        for name in names.split('`').skip(1).step_by(2).filter(is_name) {
            count += 1;
            if exists(name) != expected {
                wrong.push(format!("{name} is {}", if expected { "missing" } else { "there" }));
            }
        }
    }
    assert!(count > 250, "only {count} names were found in the table");
    assert!(wrong.is_empty(), "{wrong:#?}");
}
