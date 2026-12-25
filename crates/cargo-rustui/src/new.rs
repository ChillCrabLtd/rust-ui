//! Creates an app that runs right away.

use crate::*;

const ONLINE: &str = "git = \"https://github.com/ChillCrabLtd/rust-ui\"";
const FILES: [(&str, &[u8]); 9] = [
    ("src/lib.rs", include_bytes!("../template/lib.rs")),
    ("src/main.rs", include_bytes!("../template/main.rs")),
    ("tests/app.rs", include_bytes!("../template/test.rs")),
    ("resources/colors.toml", include_bytes!("../template/colors.toml")),
    ("resources/strings/en.toml", include_bytes!("../template/en.toml")),
    ("resources/strings/vi.toml", include_bytes!("../template/vi.toml")),
    ("resources/icon.png", include_bytes!("../template/icon.png")),
    (".gitignore", b"target/\n.DS_Store\n"),
    ("README.md", include_bytes!("../template/README.md")),
];

pub fn run(name: &str, id: Option<&str>, path: Option<&Path>) -> Result<()> {
    let dir = Path::new(name);
    let package = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let valid = package.starts_with(|c: char| c.is_ascii_lowercase()) && package.chars().all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-' | '_'));
    if !valid {
        return Err(format!("{package:?} cannot be the name of an app: use small letters, digits, - and _, starting with a letter"));
    }
    if matches!(package, "rustui" | "app" | "test" | "core" | "std") {
        return Err(format!("{package} is the name of something else; choose another"));
    }
    if dir.exists() {
        return Err(format!("{} exists already", dir.display()));
    }
    let default = format!("com.example.{}", package.replace(['-', '_'], ""));
    let id = id.unwrap_or(&default);
    if !valid_identifier(id) {
        return Err(format!("{id:?} is not an identifier such as com.example.notes"));
    }
    let source = match path {
        Some(p) => {
            let p = p.canonicalize().map_err(|e| format!("cannot find {}: {e}", p.display()))?;
            let p = if p.join("crates/rustui").is_dir() { p.join("crates/rustui") } else { p };
            format!("path = {:?}", p.display().to_string())
        }
        None => ONLINE.into(),
    };
    let fill = |text: &str| {
        text.replace("{{name}}", package).replace("{{crate}}", &package.replace('-', "_")).replace("{{title}}", &title(package)).replace("{{id}}", id)
    };
    for (file, content) in FILES {
        let to = dir.join(file);
        create_dir(to.parent().unwrap_or(dir))?;
        let content = std::str::from_utf8(content).map_or(content.to_vec(), |text| fill(text).into_bytes());
        std::fs::write(&to, content).map_err(|e| format!("cannot write {}: {e}", to.display()))?;
    }
    let mut manifest = fill(include_str!("../template/app.toml")).replace("{{rustui}}", &source);
    // Otherwise Cargo expects a workspace around it to know the app.
    let parent = std::env::current_dir().ok().map(|d| d.join(dir));
    if parent.iter().flat_map(|d| d.ancestors().skip(1)).any(|d| d.join("Cargo.toml").exists()) {
        manifest += "\n# Keeps the app apart from the workspace around it.\n[workspace]\n";
    }
    write(&dir.join("Cargo.toml"), &manifest)?;
    println!("Created {package}. To run it:\n\n  cd {}\n  cargo rustui run --hot      # in a window; or ios --hot, or android", dir.display());
    Ok(())
}

/// At least two parts of letters and digits, which both systems accept.
fn valid_identifier(id: &str) -> bool {
    let part = |p: &str| p.starts_with(|c: char| c.is_ascii_alphabetic()) && p.chars().all(|c| c.is_ascii_alphanumeric());
    id.contains('.') && id.split('.').all(part)
}

/// "my-notes" becomes "My Notes".
fn title(package: &str) -> String {
    let words = package.split(['-', '_']).filter(|w| !w.is_empty());
    words.map(|w| w[..1].to_uppercase() + &w[1..]).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked() {
        assert_eq!(title("my-notes_2"), "My Notes 2");
        assert!(valid_identifier("com.example.notes"));
        assert!(!valid_identifier("notes") && !valid_identifier("com..notes") && !valid_identifier("com.my-app") && !valid_identifier("com.2do"));
        for name in ["Notes", "2do", "a b", "", "test", ".."] {
            assert!(run(name, None, None).is_err(), "{name}");
        }
    }

    #[test]
    fn a_new_app_has_its_files() {
        let dir = std::env::temp_dir().join(format!("rustui-new-{}", std::process::id())).join("my-notes");
        run(dir.to_str().unwrap(), None, None).unwrap();
        let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
        let manifest = read("Cargo.toml");
        assert!(manifest.contains("identifier = \"com.example.mynotes\"") && manifest.contains("title = \"My Notes\"") && manifest.contains(ONLINE));
        assert!(read("src/main.rs").contains("my_notes::run()"));
        for (file, content) in FILES {
            assert!(std::str::from_utf8(content).is_err() || !read(file).contains("{{"), "{file}");
        }
        assert!(run(dir.to_str().unwrap(), None, None).unwrap_err().ends_with("exists already"));
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
}
