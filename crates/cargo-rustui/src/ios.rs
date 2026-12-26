use crate::*;
use serde_json::{Value, json};
use std::cmp::Reverse;

pub const TRIPLE: &str = if cfg!(target_arch = "x86_64") { "x86_64-apple-ios" } else { "aarch64-apple-ios-sim" };

pub fn run(app: &App, o: &Options) -> Result<()> {
    if !cfg!(target_os = "macos") {
        return Err("apps for iOS can only be built on a Mac".into());
    }
    let app = &app.with_crates(TRIPLE)?;
    let rights = simulated_entitlements(app)?;
    let mut build = build(app, o, Some(TRIPLE), &["--bin", &app.bin]);
    // `cargo rustc` hands these to the linker for the app alone.
    if o.hot.is_none() {
        build.arg("--");
    }
    build.arg(format!("-Clink-arg=-Wl,-sectcreate,__TEXT,__entitlements,{}", rights.display()));
    check(&mut build)?;
    let bundle = package(app, o)?;
    println!("Packaged {}", bundle.display());
    if !o.run {
        return Ok(());
    }
    let device = choose(simulators()?, o.device.as_deref())?;
    if !device.booted {
        println!("Starting {}", device.name);
        // Waits until it is ready, and starts it if needed.
        capture(&mut simctl(&["bootstatus", &device.udid, "-b"]))?;
    }
    show_simulators();
    capture(simctl(&["install", &device.udid]).arg(&bundle))?;
    let mut launch = simctl(&["launch", "--terminate-running-process"]);
    if o.logs {
        launch.arg("--console-pty").env("SIMCTL_CHILD_RUST_BACKTRACE", "1");
    }
    if o.stats {
        launch.env("SIMCTL_CHILD_RUSTUI_STATS", "1");
    }
    if let Some(folder) = &o.hot {
        launch.env("SIMCTL_CHILD_RUSTUI_HOT", folder);
    }
    println!("Running on {}", device.name);
    launch.args([&device.udid, &app.identifier]);
    if o.logs { check(&mut launch) } else { capture(&mut launch).map(drop) }
}

fn package(app: &App, o: &Options) -> Result<PathBuf> {
    let dir = app.output_dir("ios")?;
    let bundle = dir.join(format!("{}.app", app.bin));
    if bundle.exists() {
        std::fs::remove_dir_all(&bundle).map_err(|e| format!("cannot replace {}: {e}", bundle.display()))?;
    }
    create_dir(&bundle)?;
    copy(&app.artifact(Some(TRIPLE), o, &app.bin), &bundle.join(&app.bin))?;
    let icon = app.icon.as_deref().map(|icon| compile_icon(app, icon, &dir.join(format!("{}-icon", app.bin)))).transpose()?;
    for file in icon.iter().flat_map(std::fs::read_dir).flatten().flatten() {
        copy(&file.path(), &bundle.join(file.file_name()))?;
    }
    write(&bundle.join("Info.plist"), &info_plist(app))?;
    for (language, strings) in translated_reasons(app) {
        let folder = bundle.join(format!("{language}.lproj"));
        create_dir(&folder)?;
        write(&folder.join("InfoPlist.strings"), &strings)?;
    }
    capture(command("codesign").args(["--force", "--sign", "-"]).arg(&bundle))?;
    Ok(bundle)
}

/// What the simulator lets the app do, for a section of the program, where Xcode
/// puts it too. Without a name for the app there is no keychain.
fn simulated_entitlements(app: &App) -> Result<PathBuf> {
    let mut all = app.entitlements.clone();
    all.insert("application-identifier".into(), json!(format!("RUSTUI.{}", app.identifier)));
    let mut content = String::from(PLIST);
    plist(&Value::Object(all), &mut content);
    content += "</plist>\n";
    // With other content it needs another name, or Cargo would not link again.
    let number = content.bytes().fold(0xcbf2_9ce4_8422_2325u64, |n, b| (n ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    let path = app.output_dir("ios")?.join(format!("{}-{number:016x}.xcent", app.identifier));
    write(&path, &content)?;
    Ok(path)
}

// Simulators

#[derive(Clone, PartialEq, Debug)]
pub struct Simulator {
    pub udid: String,
    pub name: String,
    pub booted: bool,
    /// Of iOS.
    version: Vec<u32>,
}
impl Simulator {
    pub fn version(&self) -> String {
        self.version.iter().map(u32::to_string).collect::<Vec<_>>().join(".")
    }
}

fn simctl(args: &[&str]) -> Command {
    let mut c = command("xcrun");
    c.arg("simctl").args(args);
    c
}

/// Those that can run apps, the best to start first.
pub fn simulators() -> Result<Vec<Simulator>> {
    let json = capture(&mut simctl(&["list", "devices", "available", "-j"]))?;
    Ok(parse(&serde_json::from_str(&json).map_err(|e| e.to_string())?))
}
fn parse(list: &Value) -> Vec<Simulator> {
    let mut all = Vec::new();
    for (runtime, devices) in list["devices"].as_object().into_iter().flatten() {
        let Some((_, version)) = runtime.split_once("SimRuntime.iOS-") else { continue };
        let version: Vec<u32> = version.split('-').filter_map(|n| n.parse().ok()).collect();
        for d in devices.as_array().into_iter().flatten() {
            let text = |key: &str| d[key].as_str().unwrap_or_default().to_string();
            all.push(Simulator { udid: text("udid"), name: text("name"), booted: d["state"] == "Booted", version: version.clone() });
        }
    }
    // The order within a version is Apple's, which starts with the best phone.
    all.sort_by_key(|s| (Reverse(s.booted), Reverse(s.version.clone()), !s.name.starts_with("iPhone")));
    all
}
fn choose(all: Vec<Simulator>, wanted: Option<&str>) -> Result<Simulator> {
    let mut all = all.into_iter();
    match wanted {
        Some(w) => all.find(|s| s.udid == w || s.name == w).ok_or(format!("no simulator is called {w}; cargo rustui devices lists them")),
        None => all.next().ok_or("there is no simulator; add one with: xcodebuild -downloadPlatform iOS".into()),
    }
}

/// Opens the app that shows simulators, whose name depends on Xcode's version.
fn show_simulators() {
    let developer = capture(command("xcode-select").arg("-p")).unwrap_or_default();
    let developer = Path::new(developer.trim());
    let apps = [developer.join("Applications/Simulator.app"), developer.join("../Applications/DeviceHub.app")];
    if let Some(app) = apps.iter().find(|a| a.is_dir()) {
        // In the background, so that it does not take the keyboard away.
        let _ = capture(command("open").arg("-g").arg(app));
    }
}

// Files of the bundle

/// Makes what the system reads icons from, in a folder that it returns.
fn compile_icon(app: &App, icon: &Path, dir: &Path) -> Result<PathBuf> {
    let (set, out) = (dir.join("Assets.xcassets/AppIcon.appiconset"), dir.join("out"));
    let changed = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    let sources = [Some(icon), app.dark_icon.as_deref()];
    let had_dark = set.join("dark.png").exists();
    if let Some(made) = changed(&out.join("Assets.car"))
        && had_dark == app.dark_icon.is_some()
        && sources.iter().flatten().all(|s| changed(s).is_some_and(|c| c < made))
    {
        return Ok(out);
    }
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| format!("cannot replace {}: {e}", dir.display()))?;
    }
    create_dir(&set)?;
    create_dir(&out)?;
    let mut images = Vec::new();
    for (source, name) in sources.into_iter().zip(["light.png", "dark.png"]) {
        let Some(source) = source else { continue };
        copy(source, &set.join(name))?;
        let mut image = json!({ "filename": name, "idiom": "universal", "platform": "ios", "size": "1024x1024" });
        if name == "dark.png" {
            image["appearances"] = json!([{ "appearance": "luminosity", "value": "dark" }]);
        }
        images.push(image);
    }
    write(&set.join("Contents.json"), &json!({ "images": images, "info": { "author": "xcode", "version": 1 } }).to_string())?;
    let mut actool = command("xcrun");
    actool.args(["actool", "--compile"]).arg(&out).args(["--platform", "iphonesimulator", "--minimum-deployment-target", "15.0"]);
    actool.args(["--target-device", "iphone", "--target-device", "ipad", "--app-icon", "AppIcon", "--output-partial-info-plist"]);
    let report = capture(actool.arg(dir.join("icon.plist")).arg(dir.join("Assets.xcassets")))?;
    if out.join("Assets.car").exists() { Ok(out) } else { Err(format!("the icon could not be compiled: {report}")) }
}

const PLIST: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
    \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n";

fn info_plist(app: &App) -> String {
    let mut orientations = Vec::new();
    if app.portrait {
        orientations.push("UIInterfaceOrientationPortrait");
    }
    if app.landscape {
        orientations.extend(["UIInterfaceOrientationLandscapeLeft", "UIInterfaceOrientationLandscapeRight"]);
    }
    let mut all = json!({
        "CFBundleDevelopmentRegion": app.languages[0],
        "CFBundleExecutable": app.bin,
        "CFBundleIdentifier": app.identifier,
        "CFBundleLocalizations": app.languages,
        "CFBundleName": app.title,
        "CFBundleDisplayName": app.title,
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": app.version,
        "CFBundleVersion": app.build.to_string(),
        "CADisableMinimumFrameDurationOnPhone": true,
        "LSRequiresIPhoneOS": true,
        "MinimumOSVersion": "15.0",
        "UIDeviceFamily": [1, 2],
        "UILaunchScreen": {},
        "UISupportedInterfaceOrientations": orientations,
        // The scene delegate is defined in rustui-shell; iOS 27 requires scenes.
        "UIApplicationSceneManifest": {
            "UIApplicationSupportsMultipleScenes": false,
            "UISceneConfigurations": {
                "UIWindowSceneSessionRoleApplication": [{ "UISceneConfigurationName": "Default", "UISceneDelegateClassName": "RustUISceneDelegate" }],
            },
        },
    });
    if app.portrait && app.landscape {
        // iPads can also be held upside down, and only then share their screen.
        orientations.push("UIInterfaceOrientationPortraitUpsideDown");
        all["UISupportedInterfaceOrientations~ipad"] = json!(orientations);
    }
    if !app.url_schemes.is_empty() {
        all["CFBundleURLTypes"] = json!([{ "CFBundleURLName": app.identifier, "CFBundleURLSchemes": app.url_schemes }]);
    }
    if app.icon.is_some() {
        all["CFBundleIcons"] = json!({ "CFBundlePrimaryIcon": { "CFBundleIconName": "AppIcon", "CFBundleIconFiles": ["AppIcon60x60"] } });
        all["CFBundleIcons~ipad"] = json!({ "CFBundlePrimaryIcon": { "CFBundleIconName": "AppIcon", "CFBundleIconFiles": ["AppIcon60x60", "AppIcon76x76"] } });
    }
    for (key, value) in &app.info_plist {
        all[key] = value.clone();
    }
    let mut out = String::from(PLIST);
    plist(&all, &mut out);
    out + "</plist>\n"
}
/// The reasons for permissions in the languages of the app, if its translations
/// have them under their text.
fn translated_reasons(app: &App) -> Vec<(String, String)> {
    let reasons: Vec<(&String, &str)> =
        app.info_plist.iter().filter(|(k, _)| k.ends_with("UsageDescription")).filter_map(|(k, v)| Some((k, v.as_str()?))).collect();
    let in_language = |language: &String| {
        let file = std::fs::read_to_string(app.dir.join(format!("resources/strings/{language}.toml"))).ok()?;
        let strings: String = reasons.iter().filter_map(|(key, why)| Some(format!("{key} = {};\n", Value::from(translation(&file, why)?)))).collect();
        (!strings.is_empty()).then(|| (language.clone(), strings))
    };
    app.languages.iter().filter_map(in_language).collect()
}
/// Finds `"text" = "translation"`.
fn translation(file: &str, text: &str) -> Option<String> {
    let quoted = |s: &str| serde_json::from_str::<String>(s.trim()).ok();
    file.lines().filter_map(|l| l.split_once("\" = \"")).find_map(|(key, value)| {
        let is_it = quoted(&format!("{key}\"")).is_some_and(|k| k == text);
        is_it.then(|| quoted(&format!("\"{value}"))).flatten()
    })
}
fn plist(value: &Value, out: &mut String) {
    match value {
        Value::Null => {}
        Value::Bool(b) => *out += if *b { "<true/>\n" } else { "<false/>\n" },
        Value::Number(n) if n.is_f64() => *out += &format!("<real>{n}</real>\n"),
        Value::Number(n) => *out += &format!("<integer>{n}</integer>\n"),
        Value::String(s) => *out += &format!("<string>{}</string>\n", xml(s)),
        Value::Array(items) => {
            *out += "<array>\n";
            items.iter().for_each(|v| plist(v, out));
            *out += "</array>\n";
        }
        Value::Object(entries) => {
            *out += "<dict>\n";
            for (key, value) in entries {
                *out += &format!("<key>{}</key>", xml(key));
                plist(value, out);
            }
            *out += "</dict>\n";
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_simulator_comes_first_then_the_newest_phone() {
        let device = |name: &str, state: &str| json!({ "udid": format!("id of {name}"), "name": name, "state": state });
        let list = json!({ "devices": {
            "com.apple.CoreSimulator.SimRuntime.iOS-9-3": [device("iPhone 6", "Shutdown")],
            "com.apple.CoreSimulator.SimRuntime.iOS-27-3": [device("iPad Pro", "Shutdown"), device("iPhone 18 Pro", "Shutdown"), device("iPhone 18", "Shutdown")],
            "com.apple.CoreSimulator.SimRuntime.watchOS-13-0": [device("Watch", "Booted")],
        } });
        let all = parse(&list);
        assert_eq!(all.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["iPhone 18 Pro", "iPhone 18", "iPad Pro", "iPhone 6"]);
        assert_eq!(all[0].version(), "27.3");
        assert_eq!(choose(all.clone(), Some("iPad Pro")).unwrap().udid, "id of iPad Pro");
        assert!(choose(all, Some("iPhone 5")).is_err());
        assert!(choose(vec![], None).is_err());
        let running = json!({ "devices": {
            "com.apple.CoreSimulator.SimRuntime.iOS-27-3": [device("iPhone 18", "Shutdown")],
            "com.apple.CoreSimulator.SimRuntime.iOS-26-0": [device("iPad", "Booted")],
        } });
        assert_eq!(parse(&running)[0].name, "iPad");
    }

    #[test]
    fn reasons_are_translated_like_other_text() {
        let file = "title = \"Tên\"\n\n\"To \\\"scan\\\" codes\" = \"Để quét mã\"\n";
        assert_eq!(translation(file, "To \"scan\" codes").as_deref(), Some("Để quét mã"));
        assert_eq!(translation(file, "Else"), None);
    }

    #[test]
    fn values_become_a_property_list() {
        let mut out = String::new();
        plist(&json!({ "Why": "Scan <codes> & more", "On": true, "Count": 2, "Ratio": 0.5, "List": ["a"] }), &mut out);
        assert_eq!(
            out,
            "<dict>\n<key>Count</key><integer>2</integer>\n<key>List</key><array>\n<string>a</string>\n</array>\n<key>On</key><true/>\n\
             <key>Ratio</key><real>0.5</real>\n<key>Why</key><string>Scan &lt;codes&gt; &amp; more</string>\n</dict>\n"
        );
    }
}
