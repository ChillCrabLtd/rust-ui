//! `cargo rustui <command>`: creates, packages and runs RustUI apps without an
//! Xcode or Gradle project.

mod android;
mod app;
mod doctor;
mod hot;
mod ios;
mod look;
mod new;
mod watch;
mod window;

use app::App;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::OnceLock;

pub type Result<T> = std::result::Result<T, String>;

const HELP: &str = "\
Usage: cargo rustui <command> [options]

Commands:
  new <name>   Create an app in a new folder
  run          Run an app in a window on this computer
  ios          Build an .app and run it in an iOS simulator
  android      Build an .apk and run it on a connected device or emulator
  snapshot     Draw the app into a PNG file, without a window
  preview      Draw the functions with #[preview], light and dark. With a name,
               only those that contain it
  devices      List the simulators and devices that can run apps
  doctor       Check that this computer has all it needs, and say how to fix it

Options of new:
      --id <identifier>  Such as com.example.notes
      --path <folder>    Use the RustUI in this folder instead of the one online

Options of run, ios and android:
  -p, --package <name>   App to build, if there are several
      --device <device>  Name or UDID of a simulator, or serial of an Android device
      --debug            Build faster, without optimisations; the app runs slower
      --build-only       Package the app but do not run it
      --watch            Build and start it again whenever a file changes
      --hot              Put changes into the app while it runs (run, ios). It
                         keeps its state, unless the fields of a type changed
      --logs             Show what the app prints, until it ends (iOS)
      --stats            The same, with frame timings (iOS)

Options of snapshot and preview, which take several values with commas:
      --size <sizes>     iphone, iphone-max, iphone-se, iphone-landscape, ipad,
                         ipad-landscape, or in points, such as 300x200
      --scheme <schemes> light, dark
      --text-size <s>    From xSmall to xxxLarge, accessibility1 to 5
      --language <l>     Such as en,vi
      --do <steps>       What to do before, such as 'tap \"Add\"; scroll down'.
                         There are: tap, hold, type, return, delete, scroll,
                         scroll to, back, wait, wait for, expect
      --script <file>    The same from a file
      --tree, --json     Describe what is on screen, as text or for programs
      --views            List the views with their state and how often they ran
      --out <folder>     Instead of target/rustui/snapshots or previews
      --scale <number>   Pixels for each point, 2 if left out
      --watch            Draw again whenever a file changes
      --window           Show a preview in a window, also with --hot (preview)

Settings of an app, in its Cargo.toml:

  [package.metadata.rustui]
  title = \"My App\"
  identifier = \"com.example.myapp\"
  build = 1                              # goes up with each upload to a store
  orientations = [\"portrait\"]            # all of them if left out
  permissions = [\"android.permission.CAMERA\"]

  [package.metadata.rustui.info_plist]   # added to the Info.plist
  NSCameraUsageDescription = \"To scan codes\"

Crates can ask for the same in theirs. Those that need a reason name its key:
  usage_descriptions = [\"NSCameraUsageDescription\"]

Its icon is resources/icon.png, 1024 pixels wide and high, and icon.dark.png.";

#[derive(Clone, Default)]
pub struct Options {
    pub package: Option<String>,
    pub device: Option<String>,
    pub release: bool,
    pub run: bool,
    pub watch: bool,
    pub logs: bool,
    pub stats: bool,
    /// Where new code is put for the app while it runs.
    pub hot: Option<PathBuf>,
    pub look: look::Look,
    /// The name of a new app.
    name: Option<String>,
    id: Option<String>,
    path: Option<PathBuf>,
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
    // Cargo passes the name of the subcommand along.
    let mut args = args.into_iter().peekable();
    args.next_if(|a| a == "rustui");
    let command = args.next().unwrap_or_default();
    let mut o = Options { release: true, run: true, ..Options::default() };
    let mut hot = false;
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "-p" | "--package" => o.package = Some(value()?),
            "--device" => o.device = Some(value()?),
            "--debug" => o.release = false,
            "--build-only" => o.run = false,
            "--watch" => o.watch = true,
            "--hot" => hot = true,
            "--logs" => o.logs = true,
            "--stats" => (o.logs, o.stats) = (true, true),
            "--id" => o.id = Some(value()?),
            "--path" => o.path = Some(value()?.into()),
            "-h" | "--help" => return help(),
            name if ["snapshot", "preview"].contains(&command.as_str()) && o.look.take(name, &mut value)? => {}
            name if command == "preview" && o.look.preview.is_none() && !name.starts_with('-') => o.look.preview = Some(a),
            name if command == "new" && o.name.is_none() && !name.starts_with('-') => o.name = Some(a),
            _ => return Err(format!("unknown option {a}\n\n{HELP}")),
        }
    }
    let start = |run: fn(&App, &Options) -> Result<()>, place: Option<hot::Place>| {
        let app = App::load(o.package.as_deref())?;
        match place {
            Some(place) if hot => hot::run(&app, &o, place),
            None if hot && command != "android" => Err("--hot needs a window: use cargo rustui preview <name> --window --hot".into()),
            None if hot => Err("--hot does not work on Android yet; --watch starts the app again after each change".into()),
            Some(hot::Place::Window) if o.watch => watch::watch(&app, &o, |app, o| window::start(app, o).map(Some)),
            _ if o.watch => watch::watch(&app, &o, |app, o| run(app, o).map(|()| None)),
            _ => run(&app, &o),
        }
    };
    match command.as_str() {
        "new" => new::run(o.name.as_deref().ok_or("give the app a name: cargo rustui new notes")?, o.id.as_deref(), o.path.as_deref()),
        "run" => start(window::run, Some(hot::Place::Window)),
        "ios" => start(ios::run, Some(hot::Place::Simulator)),
        "android" => start(android::run, None),
        "snapshot" => start(look::snapshot, None),
        "preview" if o.look.window => start(window::run, Some(hot::Place::Window)),
        "preview" => start(look::preview, None),
        "devices" => doctor::devices(),
        "doctor" => doctor::run(),
        "" | "help" | "--help" | "-h" => help(),
        other => Err(format!("unknown command {other}\n\n{HELP}")),
    }
}
fn help() -> Result<()> {
    println!("{HELP}");
    Ok(())
}

/// A command that finds Xcode even if `xcode-select` points somewhere else.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    static XCODE: OnceLock<Option<PathBuf>> = OnceLock::new();
    let xcode = XCODE.get_or_init(|| {
        if !cfg!(target_os = "macos") || std::env::var_os("DEVELOPER_DIR").is_some() {
            return None;
        }
        let selected = capture(Command::new("xcode-select").arg("-p")).unwrap_or_default();
        let xcode = PathBuf::from("/Applications/Xcode.app/Contents/Developer");
        (!selected.contains(".app/") && xcode.is_dir()).then_some(xcode)
    });
    let mut c = Command::new(program);
    if let Some(dir) = xcode {
        c.env("DEVELOPER_DIR", dir);
    }
    c
}
pub fn cargo() -> Command {
    command(std::env::var("CARGO").unwrap_or("cargo".into()))
}

/// Starts a `cargo build` for one crate target.
pub fn build(app: &App, o: &Options, triple: Option<&str>, kind: &[&str]) -> Command {
    let mut c = cargo();
    // For iOS the linker is told about the app.
    let command = if o.hot.is_some() || triple == Some(ios::TRIPLE) { "rustc" } else { "build" };
    c.args([command, "--package", &app.package]).args(kind);
    if let Some(triple) = triple {
        c.args(["--target", triple]);
    }
    if o.release {
        c.arg("--release");
    }
    if o.hot.is_some() {
        hot::keep_everything(&mut c);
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

pub fn create_dir(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path).map_err(|e| format!("cannot create {}: {e}", path.display()))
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
