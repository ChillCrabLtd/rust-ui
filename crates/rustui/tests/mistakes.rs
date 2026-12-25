//! Compiles `mistakes/lib.rs`, and compares the errors with what it expects:
//! where they are, what they say, and that there is no other.

use std::path::Path;
use std::process::Command;

#[test]
fn each_mistake_gives_one_error_that_explains_it() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = include_str!("mistakes/lib.rs");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("mistakes");
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = format!(
        "[package]\nname = \"mistakes\"\nedition = \"2024\"\n[lib]\npath = {:?}\n[dependencies]\nrustui = {{ path = {here:?} }}\n[workspace]\n",
        here.join("tests/mistakes/lib.rs"),
    );
    std::fs::write(dir.join("Cargo.toml"), manifest).unwrap();
    std::fs::copy(here.join("../../Cargo.lock"), dir.join("Cargo.lock")).unwrap();
    // Everything it needs has been downloaded to build this test.
    let mut cargo = Command::new(env!("CARGO"));
    cargo.args(["check", "--offline", "--message-format=short", "--color=never", "--target-dir"]).arg(dir.join("target")).current_dir(&dir);
    let out = String::from_utf8(cargo.output().unwrap().stderr).unwrap();

    let mut found: Vec<(usize, usize, &str)> = Vec::new();
    for line in out.lines() {
        let Some((place, message)) = line.split_once(": error") else { continue };
        let mut numbers = place.rsplit(':').map(|n| n.parse::<usize>().unwrap());
        let (column, line) = (numbers.next().unwrap(), numbers.next().unwrap());
        found.push((line, column, message.split_once(": ").unwrap().1));
    }
    assert!(!found.is_empty(), "{out}");
    let mut problems = String::new();
    for (i, text) in source.lines().enumerate() {
        let errors: Vec<_> = found.iter().filter(|e| e.0 == i + 1).collect();
        let expected = text.split_once("//~ ").and_then(|(_, e)| e.split_once(" => "));
        let as_expected = match (expected, &errors[..]) {
            (None, []) => true,
            (Some((word, message)), [(_, column, error)]) => {
                let at: String = text.chars().skip(column - 1).collect();
                at.starts_with(word) && error.contains(message)
            }
            _ => false,
        };
        if !as_expected {
            problems += &format!("line {}: expected {expected:?}, but found {errors:?}\n", i + 1);
        }
    }
    assert!(problems.is_empty(), "{problems}");
}
