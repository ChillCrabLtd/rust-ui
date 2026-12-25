//! `cargo xtask <command>`: builds, packages and runs rustui apps without an
//! Xcode or Gradle project.

mod android;
mod ios;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub type Result<T> = std::result::Result<T, String>;

const HELP: &str = "\
Usage: cargo xtask <command> [options]

Commands:
  ios        Build an .app and run it in an iOS simulator
  android    Build an .apk and run it on a connected device or emulator

Options:
  -p, --package <name>   App to build (default: showcase)
      --device <id>      Simulator UDID or adb serial
      --debug            Build without optimisations; rendering will be slow
      --build-only       Package the app but do not run it
      --stats            Print frame timings (iOS)

An app sets its name and identifier in Cargo.toml:

  [package.metadata.rustui]
  title = \"My App\"
  identifier = \"com.example.myapp\"";

pub struct Options {
    pub package: String,
    pub device: Option<String>,
    pub release: bool,
    pub run: bool,
    pub stats: bool,
}

/// What packaging needs to know about the app.
pub struct App {
    /// Name of the library crate, with underscores.
    pub lib: String,
    pub bin: String,
    pub title: String,
    pub identifier: String,
    pub version: String,
    /// Languages the app is translated into, starting with its own.
    pub languages: Vec<String>,
    pub target_dir: PathBuf,
}
impl App {
    pub fn artifact(&self, triple: &str, o: &Options, file: &str) -> PathBuf {
        self.target_dir.join(triple).join(if o.release { "release" } else { "debug" }).join(file)
    }
    pub fn bundle_dir(&self, platform: &str) -> Result<PathBuf> {
        let dir = self.target_dir.join("rustui").join(platform);
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        Ok(dir)
    }
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<()> {
    let mut args = args.into_iter();
    let command = args.next().unwrap_or_default();
    let mut o = Options { package: "showcase".into(), device: None, release: true, run: true, stats: false };
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "-p" | "--package" => o.package = value()?,
            "--device" => o.device = Some(value()?),
            "--debug" => o.release = false,
            "--build-only" => o.run = false,
            "--stats" => o.stats = true,
            _ => return Err(format!("unknown option {a}\n\n{HELP}")),
        }
    }
    match command.as_str() {
        "ios" => ios::run(&load(&o.package)?, &o),
        "android" => android::run(&load(&o.package)?, &o),
        "" | "help" | "--help" | "-h" => {
            println!("{HELP}");
            Ok(())
        }
        other => Err(format!("unknown command {other}\n\n{HELP}")),
    }
}

fn load(package: &str) -> Result<App> {
    let json = capture(Command::new(cargo()).args(["metadata", "--format-version", "1", "--no-deps"]))?;
    let metadata: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    let packages = metadata["packages"].as_array().ok_or("cargo metadata has no packages")?;
    let p = packages.iter().find(|p| p["name"] == package).ok_or(format!("no package named {package}"))?;
    let target = |kind: &str| {
        let targets = p["targets"].as_array()?;
        let t = targets.iter().find(|t| t["kind"].as_array().is_some_and(|k| k.iter().any(|k| k == kind)))?;
        t["name"].as_str().map(String::from)
    };
    let setting = |key: &str| p["metadata"]["rustui"][key].as_str().map(String::from);
    Ok(App {
        lib: target("cdylib").ok_or(format!("{package} needs a library with crate-type = [\"cdylib\", \"rlib\"]"))?.replace('-', "_"),
        bin: target("bin").ok_or(format!("{package} needs a src/main.rs"))?,
        title: setting("title").unwrap_or(package.into()),
        identifier: setting("identifier").ok_or("set `identifier` under [package.metadata.rustui]")?,
        version: p["version"].as_str().unwrap_or("0.1.0").into(),
        languages: languages(Path::new(p["manifest_path"].as_str().unwrap_or_default()))?,
        target_dir: metadata["target_directory"].as_str().ok_or("cargo metadata has no target directory")?.into(),
    })
}

/// The languages in the string catalog of the app with this `Cargo.toml`. The
/// system needs them to offer a language setting for the app.
fn languages(manifest: &Path) -> Result<Vec<String>> {
    let catalog = manifest.with_file_name("resources").join("Localizable.xcstrings");
    let Ok(text) = std::fs::read_to_string(&catalog) else { return Ok(vec!["en".into()]) };
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", catalog.display()))?;
    let source = json["sourceLanguage"].as_str().unwrap_or("en");
    let localizations = json["strings"].as_object().into_iter().flat_map(|s| s.values()).filter_map(|s| s["localizations"].as_object());
    let others: std::collections::BTreeSet<&String> = localizations.flat_map(|l| l.keys()).filter(|l| *l != source).collect();
    Ok(std::iter::once(source).chain(others.into_iter().map(String::as_str)).map(String::from).collect())
}

pub fn cargo() -> String {
    std::env::var("CARGO").unwrap_or("cargo".into())
}

/// Starts a `cargo build` for one crate target.
pub fn build(app: &Options, triple: &str, kind: &[&str]) -> Command {
    let mut c = Command::new(cargo());
    c.args(["build", "--package", &app.package, "--target", triple]).args(kind);
    if app.release {
        c.arg("--release");
    }
    c
}

pub fn check(c: &mut Command) -> Result<()> {
    let status = c.status().map_err(|e| format!("cannot run {:?}: {e}", c.get_program()))?;
    if status.success() { Ok(()) } else { Err(format!("{:?} failed", c.get_program())) }
}

pub fn capture(c: &mut Command) -> Result<String> {
    let out = c.output().map_err(|e| format!("cannot run {:?}: {e}", c.get_program()))?;
    if !out.status.success() {
        return Err(format!("{:?} failed: {}", c.get_program(), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn write(path: &Path, content: &str) -> Result<()> {
    std::fs::write(path, content).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
pub fn copy(from: &Path, to: &Path) -> Result<()> {
    std::fs::copy(from, to).map(drop).map_err(|e| format!("cannot copy {}: {e}", from.display()))
}

/// Escapes text for XML.
pub fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
