//! `--hot`: puts new code into the app while it runs, so that it keeps its
//! state, its pages and its scroll positions.
//!
//! Only the app's own crate is compiled, as for any build. Its object files
//! are linked into a small library that finds the rest, RustUI and all other
//! crates, in the running app: that was linked with everything in it for this
//! purpose. The app loads the library and shows the root view from there.
//!
//! That is only sound while values in the app mean the same to old and new
//! code. So when a type has changed, the app starts again instead.

use crate::*;
use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// Where the app runs.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Window,
    Simulator,
}
impl Place {
    fn triple(self) -> Option<&'static str> {
        (self == Place::Simulator).then_some(ios::TRIPLE)
    }
}

pub fn run(app: &App, o: &Options, place: Place) -> Result<()> {
    if !cfg!(target_os = "macos") {
        return Err("--hot only works on a Mac so far; --watch starts the app again after each change".into());
    }
    let folder = app.output_dir("hot")?.join(&app.package);
    create_dir(&folder)?;
    let o = Options { release: false, logs: false, stats: false, hot: Some(folder.clone()), ..o.clone() };
    let linker = Linker::find(place)?;
    let mut app = App::load(Some(&app.package))?;
    let mut number = 0u32;
    // Each round is one run of the app.
    loop {
        let mut files = watch::newest(&app.dir);
        let mut code = Code::read(&app.dir);
        let mut running = match start(&app, &o, place) {
            Ok(process) => Some(process),
            Err(e) => {
                eprintln!("error: {e}");
                None
            }
        };
        println!("Waiting for changes in {}", app.dir.display());
        loop {
            while watch::newest(&app.dir) == files {
                std::thread::sleep(Duration::from_millis(30));
                // The window was closed.
                if let Some(Some(child)) = &mut running
                    && let Ok(Some(status)) = child.try_wait()
                {
                    return if status.success() { Ok(()) } else { Err(format!("the app ended: {status}")) };
                }
            }
            // Editors often save several files at once.
            std::thread::sleep(Duration::from_millis(20));
            let started = Instant::now();
            let resources = files.2 != watch::newest(&app.dir).2;
            files = watch::newest(&app.dir);
            let new = Code::read(&app.dir);
            let reason = match &running {
                None => Some("it is not running".to_string()),
                Some(_) => code.incompatible(&new),
            };
            if let Some(reason) = reason {
                println!("Starting the app again, because {reason}");
                break;
            }
            number += 1;
            let result = library(&app, place, resources, number, &folder, &linker).and_then(|(file, symbol)| replace(&folder, number, &file, &symbol));
            if resources {
                // That touched a file.
                files = watch::newest(&app.dir);
            }
            match result {
                Ok(()) => {
                    println!("Updated in {:.2} s", started.elapsed().as_secs_f64());
                    code = new;
                }
                Err(Problem::Code) => println!("The app stays as it was. Waiting for changes"),
                Err(Problem::Other(e)) => {
                    println!("Starting the app again, because {e}");
                    break;
                }
            }
        }
        running.flatten().into_iter().for_each(watch::end);
        match App::load(Some(&app.package)) {
            Ok(new) => app = new,
            Err(e) => eprintln!("error: {e}"),
        }
    }
}

enum Problem {
    /// The compiler has explained it.
    Code,
    Other(String),
}
impl From<String> for Problem {
    fn from(e: String) -> Self {
        Problem::Other(e)
    }
}

/// Starts the app, as a child process if it is one.
fn start(app: &App, o: &Options, place: Place) -> Result<Option<std::process::Child>> {
    let folder = o.hot.as_deref().ok_or("there is no folder for new code")?;
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(file.path());
    }
    match place {
        Place::Window => window::start(app, o).map(Some),
        Place::Simulator => ios::run(app, o).map(|()| None),
    }
}

/// Has the linker keep what the app does not use yet.
pub fn keep_everything(c: &mut Command) {
    c.args(["--", "-C", "link-dead-code", "-C", "link-arg=-Wl,-all_load"]);
}

/// Compiles the app's crate and makes a library of it that can be loaded.
/// Returns that and the name of the function for the root view.
fn library(app: &App, place: Place, resources: bool, number: u32, folder: &Path, linker: &Linker) -> std::result::Result<(PathBuf, String), Problem> {
    if resources {
        // Cargo does not know about new files in there.
        watch::touch(&app.dir.join("src/lib.rs"));
    }
    let mut c = cargo();
    c.args(["build", "--lib", "--package", &app.package, "--message-format=json-render-diagnostics"]);
    if let Some(triple) = place.triple() {
        c.args(["--target", triple]);
    }
    let out = c.stderr(std::process::Stdio::inherit()).output().map_err(|e| format!("cannot run cargo: {e}"))?;
    if !out.status.success() {
        return Err(Problem::Code);
    }
    let objects = artifact(&String::from_utf8_lossy(&out.stdout), app).ok_or(format!("{} is not built as an \"rlib\"", app.package))?;
    // A new name each time, as a library that is loaded cannot be replaced.
    let library = folder.join(format!("{}-{number}.dylib", app.lib));
    let mut link = Command::new(&linker.program);
    link.args(&linker.args).args(["-dynamiclib", "-undefined", "dynamic_lookup", "-Wl,-all_load"]).arg(objects).arg("-o").arg(&library);
    capture(&mut link)?;
    let names = capture(Command::new(&linker.names).args(["-gU"]).arg(&library))?;
    let symbol = names.lines().filter_map(|l| l.split_whitespace().last()).find(|s| s.ends_with("__rustui_root"));
    // dlsym adds the first underscore by itself.
    let symbol = symbol.and_then(|s| s.strip_prefix('_')).ok_or("src/lib.rs has no rustui::app!(..)".to_string())?;
    Ok((library, symbol.into()))
}
/// The file with the compiled crate, from what cargo reports.
fn artifact(report: &str, app: &App) -> Option<PathBuf> {
    let all = report.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
    let mut own = all.filter(|m| m["reason"] == "compiler-artifact" && m["target"]["name"].as_str().is_some_and(|n| n.replace('-', "_") == app.lib));
    own.find_map(|m| m["filenames"].as_array()?.iter().filter_map(|f| f.as_str()).find(|f| f.ends_with(".rlib")).map(PathBuf::from))
}
struct Linker {
    program: PathBuf,
    names: PathBuf,
    args: Vec<String>,
}
impl Linker {
    fn find(place: Place) -> Result<Linker> {
        let sdk = if place == Place::Simulator { "iphonesimulator" } else { "macosx" };
        let ask = |args: &[&str]| capture(command("xcrun").args(["--sdk", sdk]).args(args)).map(|s| s.trim().to_string());
        let mut args = vec!["-isysroot".into(), ask(&["--show-sdk-path"])?];
        if place == Place::Simulator {
            let cpu = if cfg!(target_arch = "x86_64") { "x86_64" } else { "arm64" };
            args.extend(["-target".into(), format!("{cpu}-apple-ios15.0-simulator")]);
        }
        Ok(Linker { program: ask(&["-f", "clang"])?.into(), names: ask(&["-f", "nm"])?.into(), args })
    }
}

/// Tells the app about the library, and waits until it uses it.
fn replace(folder: &Path, number: u32, library: &Path, symbol: &str) -> std::result::Result<(), Problem> {
    // Renamed, so that the app never sees half of it.
    let draft = folder.join("draft");
    write(&draft, &format!("{number}\n{}\n{symbol}\n", library.display()))?;
    std::fs::rename(&draft, folder.join("next")).map_err(|e| format!("the app cannot be told about it: {e}"))?;
    let asked = Instant::now();
    while asked.elapsed() < Duration::from_secs(5) {
        let answer = std::fs::read_to_string(folder.join("answer")).unwrap_or_default();
        if let Some((n, answer)) = answer.split_once('\n')
            && n == number.to_string()
        {
            return if answer.trim() == "ok" { Ok(()) } else { Err(format!("the new code did not fit: {}", answer.trim()).into()) };
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err(Problem::Other("it does not answer".into()))
}

/// What must stay the same for new code to go with old values.
#[derive(Default, PartialEq, Clone)]
struct Code {
    /// Definitions of types, by file and name.
    types: BTreeMap<(PathBuf, String), String>,
    constants: BTreeMap<String, String>,
    /// Cargo.toml and build scripts.
    package: String,
}
impl Code {
    fn read(dir: &Path) -> Code {
        let mut code = Code::default();
        for file in ["Cargo.toml", "build.rs"] {
            code.package += &std::fs::read_to_string(dir.join(file)).unwrap_or_default();
        }
        let mut folders = vec![dir.join("src")];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    // A file with a syntax error will not compile either.
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    code.scan(&path, text.parse().unwrap_or_default());
                }
            }
        }
        code
    }

    /// Finds `struct Name ..` and the like wherever they are, also in functions
    /// and macros.
    fn scan(&mut self, file: &Path, tokens: TokenStream) {
        let tokens: Vec<TokenTree> = without_docs(tokens).into_iter().collect();
        let word = |i: usize| if let Some(TokenTree::Ident(i)) = tokens.get(i) { Some(i.to_string()) } else { None };
        let is_end = |t: &TokenTree| match t {
            TokenTree::Punct(p) => p.as_char() == ';',
            TokenTree::Group(g) => g.delimiter() == Delimiter::Brace,
            _ => false,
        };
        for (i, t) in tokens.iter().enumerate() {
            if let TokenTree::Group(g) = t {
                self.scan(file, g.stream());
            }
            // It may define types with names of its own.
            if word(i).is_some_and(|w| w == "macro_rules")
                && let (Some(name), Some(TokenTree::Group(rules))) = (word(i + 2), tokens.get(i + 3))
                && ["struct ", "enum "].iter().any(|w| rules.to_string().contains(w))
            {
                self.types.insert((file.into(), name), rules.to_string());
            }
            let (Some(kind), Some(name)) = (word(i), word(i + 1)) else { continue };
            let end = tokens[i..].iter().position(is_end).map_or(tokens.len(), |n| i + n + 1);
            let text = || tokens[i..end].iter().map(|t| t.to_string() + " ").collect::<String>();
            match kind.as_str() {
                "struct" | "enum" | "union" | "type" => {
                    // With the attributes and `pub` before it.
                    let is_before = |t: &&TokenTree| !is_end(t) && !matches!(t, TokenTree::Ident(i) if i == "mod" || i == "fn");
                    let start = i - tokens[..i].iter().rev().take_while(is_before).count();
                    let before: String = tokens[start..i].iter().map(|t| t.to_string() + " ").collect();
                    self.types.entry((file.into(), name)).or_default().push_str(&(before + &text()));
                }
                "const" | "static" if name != "fn" => {
                    let name = if name == "mut" { word(i + 2).unwrap_or_default() } else { name };
                    self.constants.entry(name).or_default().push_str(&text());
                }
                _ => {}
            }
        }
    }

    /// Why the app has to start again to run the new code.
    fn incompatible(&self, new: &Code) -> Option<String> {
        if self.package != new.package {
            return Some("Cargo.toml has changed".into());
        }
        // New types are fine, as there are no values of them yet.
        if let Some(((_, name), _)) = self.types.iter().find(|(key, text)| new.types.get(*key).is_some_and(|n| n != *text)) {
            return Some(format!("the fields of `{name}` have changed"));
        }
        // `[f64; COUNT]`
        let all: BTreeSet<&str> = self.types.values().flat_map(|t| t.split(|c: char| !c.is_alphanumeric() && c != '_')).collect();
        let changed = self.constants.iter().find(|(name, text)| new.constants.get(*name) != Some(text) && all.contains(name.as_str()));
        changed.map(|(name, _)| format!("`{name}` has changed, and a type depends on it"))
    }
}

/// Drops `#[doc = ".."]`, which is what `/// ..` becomes.
fn without_docs(tokens: TokenStream) -> TokenStream {
    let is_doc = |t: &TokenTree| matches!(t, TokenTree::Group(g) if g.stream().into_iter().next().is_some_and(|t| t.to_string() == "doc"));
    let mut tokens = tokens.into_iter().peekable();
    let mut out = TokenStream::new();
    while let Some(t) = tokens.next() {
        match t {
            TokenTree::Punct(p) if p.as_char() == '#' && tokens.peek().is_some_and(is_doc) => _ = tokens.next(),
            TokenTree::Group(g) => out.extend([TokenTree::Group(Group::new(g.delimiter(), without_docs(g.stream())))]),
            t => out.extend([t]),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(text: &str) -> Code {
        let mut code = Code::default();
        code.scan(Path::new("lib.rs"), text.parse().unwrap());
        code
    }

    #[test]
    fn only_changes_that_old_values_do_not_survive_start_the_app_again() {
        let before = "const SIZE: usize = 3; const TITLE: &str = \"A\";
            #[view] struct Counter { #[state(0)] count: [i32; SIZE] }
            impl View for Counter { fn body(self) -> impl View { struct Inner(i32); ui! { Text(\"a\") } } }";
        let check = |from: &str, to: &str| code(before).incompatible(&code(&before.replace(from, to)));
        assert_eq!(check("Text(\"a\")", "VStack { Text(\"b\") } // new\n"), None);
        assert_eq!(check("\"A\"", "\"B\""), None);
        assert_eq!(check("#[state(0)]", "/// How many.\n#[state(0)]"), None);
        assert_eq!(check("impl View", "struct New; impl View"), None);
        assert!(check("count:", "counts:").unwrap().contains("`Counter`"));
        assert!(check("state(0)", "state(5)").unwrap().contains("`Counter`"));
        assert!(check("Inner(i32)", "Inner(i64)").unwrap().contains("`Inner`"));
        assert!(check("= 3", "= 4").unwrap().contains("`SIZE`"));
    }
}
