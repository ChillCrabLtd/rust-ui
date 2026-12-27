use crate::*;

const MIN_SDK: u32 = 26;

/// What the window adapts to by itself, without being made again.
const CHANGES: &str = "orientation|screenSize|smallestScreenSize|screenLayout|keyboard|keyboardHidden|navigation|touchscreen|density|uiMode|locale|\
    layoutDirection|fontScale|fontWeightAdjustment|colorMode|mcc|mnc";
/// The class of the window, which is in `rustui-shell`.
const ACTIVITY: &str = "dev.rustui.RustUIActivity";

pub struct Sdk {
    pub root: PathBuf,
    /// A Java of version 17 or later, which compiles and signs.
    java: PathBuf,
    build_tools: PathBuf,
    android_jar: PathBuf,
    api: String,
    ndk_bin: PathBuf,
}

pub fn run(app: &App, o: &Options) -> Result<()> {
    let sdk = find_sdk()?;
    let adb = sdk.root.join("platform-tools/adb");
    let on_device = |args: &[&str]| {
        let mut c = command(&adb);
        if let Some(d) = &o.device {
            c.args(["-s", d]);
        }
        c.args(args);
        c
    };
    let abi = if o.run {
        capture(&mut on_device(&["shell", "getprop", "ro.product.cpu.abi"])).map_err(|e| format!("{e}\nIs a device or emulator connected?"))?
    } else {
        "arm64-v8a".into()
    };
    let abi = abi.trim();
    let triple = match abi {
        "arm64-v8a" => "aarch64-linux-android",
        "x86_64" => "x86_64-linux-android",
        other => return Err(format!("unsupported device architecture {other}")),
    };
    let app = &app.with_crates(triple)?;
    compile(app, o, &sdk, triple)?;
    let apk = package(app, o, &sdk, triple, abi)?;
    println!("Packaged {}", apk.display());
    if !o.run {
        return Ok(());
    }
    capture(on_device(&["install", "-r"]).arg(&apk))?;
    let activity = format!("{}/{ACTIVITY}", app.identifier);
    let start = ["shell", "am", "start", "-S", "-n", &activity, "--ez", "dev.rustui.stats", if o.stats { "true" } else { "false" }];
    if !o.logs {
        return capture(&mut on_device(&start)).map(drop);
    }
    capture(&mut on_device(&["logcat", "-c"]))?;
    capture(&mut on_device(&start))?;
    let mut log = on_device(&["logcat", "-v", "raw", "-s", "RustStdoutStderr:V", "System.err:W", "AndroidRuntime:E", "DEBUG:F"]);
    log.status().map(drop).map_err(|e| format!("cannot read the log: {e}"))
}

fn compile(app: &App, o: &Options, sdk: &Sdk, triple: &str) -> Result<()> {
    let clang = sdk.ndk_bin.join(format!("{triple}{MIN_SDK}-clang"));
    let lower = triple.replace('-', "_");
    check(
        build(app, o, Some(triple), &["--lib"])
            .env(format!("CARGO_TARGET_{}_LINKER", lower.to_uppercase()), &clang)
            .env(format!("CC_{lower}"), &clang)
            .env(format!("AR_{lower}"), sdk.ndk_bin.join("llvm-ar")),
    )
}

fn package(app: &App, o: &Options, sdk: &Sdk, triple: &str, abi: &str) -> Result<PathBuf> {
    let dir = app.output_dir("android")?;
    for old in ["res", "lib"].map(|f| dir.join(f)).iter().filter(|f| f.exists()) {
        std::fs::remove_dir_all(old).map_err(|e| format!("cannot replace {}: {e}", old.display()))?;
    }
    for (folder, light) in [("values", true), ("values-night", false)] {
        let folder = dir.join("res").join(folder);
        create_dir(&folder)?;
        write(&folder.join("styles.xml"), &styles(light))?;
    }
    let xml_folder = dir.join("res/xml");
    create_dir(&xml_folder)?;
    write(&xml_folder.join("languages.xml"), &locale_config(app))?;
    for (folder, icon) in [("drawable-nodpi", &app.icon), ("drawable-night-nodpi", &app.dark_icon)] {
        let folder = dir.join("res").join(folder);
        if let Some(icon) = icon {
            create_dir(&folder)?;
            copy(icon, &folder.join("icon_picture.png"))?;
        }
    }
    if app.icon.is_some() {
        let folder = dir.join("res/mipmap-anydpi");
        create_dir(&folder)?;
        write(&folder.join("icon.xml"), ICON)?;
    }
    let libs = dir.join("lib").join(abi);
    create_dir(&libs)?;
    let so = format!("lib{}.so", app.lib);
    copy(&app.artifact(Some(triple), o, &so), &libs.join(&so))?;
    write(&dir.join("AndroidManifest.xml"), &manifest(app, sdk, !o.release))?;

    let tool = |name: &str| {
        let mut c = sdk.with_java(sdk.build_tools.join(name));
        c.current_dir(&dir);
        c
    };
    compile_java(app, sdk, &dir)?;
    capture(tool("aapt2").args(["compile", "--dir", "res", "-o", "res.zip"]))?;
    capture(tool("aapt2").args(["link", "-o", "unaligned.apk", "--manifest", "AndroidManifest.xml", "-I"]).arg(&sdk.android_jar).arg("res.zip"))?;
    capture(command("zip").current_dir(&dir).args(["-q", "unaligned.apk", "classes.dex", &format!("lib/{abi}/{so}")]))?;
    let apk = dir.join(format!("{}.apk", app.bin));
    capture(tool("zipalign").args(["-f", "-P", "16", "4", "unaligned.apk"]).arg(&apk))?;
    let key = debug_key(sdk)?;
    capture(tool("apksigner").args(["sign", "--ks-pass", "pass:android", "--ks"]).arg(key).arg(&apk))?;
    Ok(apk)
}

/// Compiles the Java of the crates that the app uses, unless it is the same as last
/// time. People who write apps do not see any of it.
fn compile_java(app: &App, sdk: &Sdk, dir: &Path) -> Result<()> {
    let mut sources = Vec::new();
    for folder in &app.java {
        find_java(folder, &mut sources)?;
    }
    sources.sort();
    let mut all = format!("{} {}\n", sdk.build_tools.display(), sdk.android_jar.display());
    for file in &sources {
        all += &std::fs::read_to_string(file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    }
    let (known, classes) = (dir.join("classes.txt"), dir.join("classes"));
    if dir.join("classes.dex").exists() && std::fs::read_to_string(&known).is_ok_and(|k| k == all) {
        return Ok(());
    }
    if classes.exists() {
        std::fs::remove_dir_all(&classes).map_err(|e| format!("cannot replace {}: {e}", classes.display()))?;
    }
    create_dir(&classes)?;
    let mut javac = sdk.with_java(sdk.java.join("bin/javac"));
    javac.args(["-encoding", "UTF-8", "-source", "17", "-target", "17", "-Xlint:-options", "-nowarn", "-classpath"]).arg(&sdk.android_jar);
    capture(javac.arg("-d").arg(&classes).args(&sources))?;
    let mut compiled = Vec::new();
    find_files(&classes, "class", &mut compiled)?;
    let mut d8 = sdk.with_java(sdk.build_tools.join("d8"));
    d8.args(["--release", "--min-api", &MIN_SDK.to_string(), "--lib"]).arg(&sdk.android_jar).arg("--output").arg(dir);
    capture(d8.args(&compiled))?;
    write(&known, &all)
}
fn find_java(folder: &Path, found: &mut Vec<PathBuf>) -> Result<()> {
    find_files(folder, "java", found)
}
/// The files with an ending, in a folder and in those inside it.
fn find_files(folder: &Path, ending: &str, found: &mut Vec<PathBuf>) -> Result<()> {
    let entries = std::fs::read_dir(folder).map_err(|e| format!("cannot read {}: {e}", folder.display()))?;
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            find_files(&path, ending, found)?;
        } else if path.extension().is_some_and(|e| e == ending) && !path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
            found.push(path);
        }
    }
    Ok(())
}

/// The picture of the app in the shape that the launcher gives all icons. That shows
/// the middle two thirds; what is around them can be seen while icons move.
const ICON: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
  <background android:drawable="@drawable/icon_picture"/>
  <foreground><inset android:drawable="@drawable/icon_picture" android:inset="16.7%"/></foreground>
</adaptive-icon>
"#;

fn styles(light: bool) -> String {
    let parent = if light { "Theme.DeviceDefault.Light.NoActionBar" } else { "Theme.DeviceDefault.NoActionBar" };
    let background = if light { "#FFFFFF" } else { "#000000" };
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<resources>
  <style name="RustUI" parent="android:{parent}">
    <item name="android:windowLightStatusBar">{light}</item>
    <item name="android:statusBarColor">@android:color/transparent</item>
    <item name="android:navigationBarColor">@android:color/transparent</item>
    <item name="android:windowBackground">@color/rustui_background</item>
  </style>
  <color name="rustui_background">{background}</color>
</resources>
"#
    )
}

/// The languages offered in the system's settings for the app.
fn locale_config(app: &App) -> String {
    let locales: String = app.languages.iter().map(|l| format!("  <locale android:name=\"{}\"/>\n", xml(l))).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<locale-config xmlns:android=\"http://schemas.android.com/apk/res/android\">\n{locales}</locale-config>\n"
    )
}

fn manifest(app: &App, sdk: &Sdk, debug: bool) -> String {
    let debuggable = if debug { "\n      android:debuggable=\"true\"" } else { "" };
    let (id, title, version, lib, api) = (xml(&app.identifier), xml(&app.title), xml(&app.version), &app.lib, &sdk.api);
    let languages = if api.parse().is_ok_and(|api: u32| api >= 33) { "\n      android:localeConfig=\"@xml/languages\"" } else { "" };
    let icon = if app.icon.is_some() { "\n      android:icon=\"@mipmap/icon\"" } else { "" };
    let build = app.build;
    let permissions: String = app.permissions.iter().map(|p| format!("\n  <uses-permission android:name=\"{}\"/>", xml(p))).collect();
    let orientation = match (app.portrait, app.landscape) {
        (true, false) => "\n        android:screenOrientation=\"portrait\"",
        (false, true) => "\n        android:screenOrientation=\"sensorLandscape\"",
        _ => "",
    };
    let stripped = |s: &str| s.trim().replace('\n', "\n    ");
    let own: String = app.android_manifest.iter().map(|m| format!("\n    {}", stripped(m))).collect();
    let links: String = app
        .url_schemes
        .iter()
        .map(|s| {
            format!(
                r#"
      <intent-filter>
        <action android:name="android.intent.action.VIEW"/>
        <category android:name="android.intent.category.DEFAULT"/>
        <category android:name="android.intent.category.BROWSABLE"/>
        <data android:scheme="{}"/>
      </intent-filter>"#,
                xml(s)
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="{id}" android:versionCode="{build}" android:versionName="{version}">
  <uses-sdk android:minSdkVersion="{MIN_SDK}" android:targetSdkVersion="{api}"/>{permissions}
  <queries>
    <intent><action android:name="android.intent.action.VIEW"/><data android:scheme="*"/></intent>
  </queries>
  <application android:label="{title}" android:theme="@style/RustUI" android:supportsRtl="true"{languages}{icon}{debuggable}
      android:enableOnBackInvokedCallback="true">
    <activity android:name="{ACTIVITY}" android:exported="true" android:launchMode="singleTask"
        android:windowSoftInputMode="adjustResize|stateHidden"{orientation}
        android:configChanges="{CHANGES}">
      <meta-data android:name="android.app.lib_name" android:value="{lib}"/>
      <intent-filter>
        <action android:name="android.intent.action.MAIN"/>
        <category android:name="android.intent.category.LAUNCHER"/>
      </intent-filter>{links}
    </activity>{own}
  </application>
</manifest>
"#
    )
}

/// The phones and emulators that are connected.
pub fn devices() -> Result<Vec<String>> {
    let list = capture(command(find_sdk()?.root.join("platform-tools/adb")).args(["devices", "-l"]))?;
    Ok(list.lines().skip(1).filter(|l| !l.trim().is_empty()).map(String::from).collect())
}

/// The key Android Studio also uses for debug builds, created when missing.
fn debug_key(sdk: &Sdk) -> Result<PathBuf> {
    let dir = home()?.join(".android");
    let key = dir.join("debug.keystore");
    if !key.exists() {
        create_dir(&dir)?;
        let name = "CN=Android Debug,O=Android,C=US";
        capture(
            sdk.with_java(sdk.java.join("bin/keytool"))
                .args(["-genkeypair", "-alias", "androiddebugkey", "-keyalg", "RSA", "-validity", "10000", "-dname", name])
                .args(["-storepass", "android", "-keypass", "android", "-keystore"])
                .arg(&key),
        )?;
    }
    Ok(key)
}

impl Sdk {
    /// A tool of the SDK, which looks for Java by itself.
    fn with_java(&self, tool: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
        let mut c = command(tool);
        c.env("JAVA_HOME", &self.java);
        c
    }
}

/// The Java that `JAVA_HOME` or the path names, or the one in Android Studio.
pub fn find_java_home() -> Result<PathBuf> {
    let compiles = |home: &PathBuf| ["bin/javac", "bin/javac.exe"].iter().any(|c| home.join(c).is_file());
    let mut candidates: Vec<PathBuf> = std::env::var_os("JAVA_HOME").map(PathBuf::from).into_iter().collect();
    if let Ok(settings) = capture(command("java").args(["-XshowSettings:properties", "-version"]).env("LC_ALL", "C")) {
        candidates.extend(settings.lines().find_map(|l| l.trim().strip_prefix("java.home = ")).map(PathBuf::from));
    }
    let studio = "Android Studio.app/Contents/jbr/Contents/Home";
    candidates.push(Path::new("/Applications").join(studio));
    candidates.push(home()?.join("Applications").join(studio));
    candidates.push(home()?.join("android-studio/jbr"));
    candidates.push("/opt/android-studio/jbr".into());
    candidates.push("C:/Program Files/Android/Android Studio/jbr".into());
    candidates.into_iter().find(compiles).ok_or("no Java found; install Android Studio, or a JDK of version 17 or later".into())
}

fn home() -> Result<PathBuf> {
    std::env::home_dir().ok_or("cannot find the home directory".into())
}

pub fn find_sdk() -> Result<Sdk> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut candidates: Vec<PathBuf> = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].iter().filter_map(|k| env(k)).collect();
    candidates.push(home()?.join("Library/Android/sdk"));
    candidates.push(home()?.join("Android/Sdk"));
    let root = candidates.into_iter().find(|p| p.is_dir()).ok_or("no Android SDK found; set ANDROID_HOME")?;
    let ndk = match env("ANDROID_NDK_HOME") {
        Some(p) => p,
        None => newest(&root.join("ndk"), "").ok_or("no NDK found; install one or set ANDROID_NDK_HOME")?,
    };
    let host = newest(&ndk.join("toolchains/llvm/prebuilt"), "").ok_or("the NDK has no toolchain for this computer")?;
    let platform = newest(&root.join("platforms"), "android-").ok_or("no Android platform is installed")?;
    let api = platform.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("android-")).map(|n| n.split('.').next().unwrap_or(n).to_string());
    Ok(Sdk {
        build_tools: newest(&root.join("build-tools"), "").ok_or("no Android build tools are installed")?,
        android_jar: platform.join("android.jar"),
        api: api.ok_or("the Android platform has an unexpected name")?,
        ndk_bin: host.join("bin"),
        java: find_java_home()?,
        root,
    })
}

/// The entry with the highest version number in its name.
fn newest(dir: &Path, prefix: &str) -> Option<PathBuf> {
    let version = |p: &Path| -> Vec<u32> {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        name.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
    };
    let entries = std::fs::read_dir(dir).ok()?.filter_map(|e| Some(e.ok()?.path()));
    entries.filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix))).max_by_key(|p| version(p))
}
