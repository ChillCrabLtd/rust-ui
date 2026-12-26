use crate::*;

const MIN_SDK: u32 = 26;

pub struct Sdk {
    pub root: PathBuf,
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
    // Emulators on Intel machines are the only common x86_64 devices.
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
    let activity = format!("{}/android.app.NativeActivity", app.identifier);
    capture(&mut on_device(&["shell", "am", "start", "-n", &activity])).map(drop)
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
    for (folder, light) in [("values", true), ("values-night", false)] {
        let folder = dir.join("res").join(folder);
        create_dir(&folder)?;
        write(&folder.join("styles.xml"), &styles(light))?;
    }
    let xml_folder = dir.join("res/xml");
    create_dir(&xml_folder)?;
    write(&xml_folder.join("languages.xml"), &locale_config(app))?;
    // The system makes it smaller for each screen.
    for (folder, icon) in [("mipmap-xxxhdpi", &app.icon), ("mipmap-night-xxxhdpi", &app.dark_icon)] {
        let folder = dir.join("res").join(folder);
        if folder.exists() {
            std::fs::remove_dir_all(&folder).map_err(|e| format!("cannot replace {}: {e}", folder.display()))?;
        }
        if let Some(icon) = icon {
            create_dir(&folder)?;
            copy(icon, &folder.join("icon.png"))?;
        }
    }
    let libs = dir.join("lib").join(abi);
    create_dir(&libs)?;
    let so = format!("lib{}.so", app.lib);
    copy(&app.artifact(Some(triple), o, &so), &libs.join(&so))?;
    write(&dir.join("AndroidManifest.xml"), &manifest(app, sdk))?;

    let tool = |name: &str| {
        let mut c = command(sdk.build_tools.join(name));
        c.current_dir(&dir);
        c
    };
    capture(tool("aapt2").args(["compile", "--dir", "res", "-o", "res.zip"]))?;
    capture(tool("aapt2").args(["link", "-o", "unaligned.apk", "--manifest", "AndroidManifest.xml", "-I"]).arg(&sdk.android_jar).arg("res.zip"))?;
    capture(command("zip").current_dir(&dir).args(["-q", "unaligned.apk", &format!("lib/{abi}/{so}")]))?;
    let apk = dir.join(format!("{}.apk", app.bin));
    capture(tool("zipalign").args(["-f", "-P", "16", "4", "unaligned.apk"]).arg(&apk))?;
    let key = debug_key()?;
    capture(tool("apksigner").args(["sign", "--ks-pass", "pass:android", "--ks"]).arg(key).arg(&apk))?;
    Ok(apk)
}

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

fn manifest(app: &App, sdk: &Sdk) -> String {
    // Predictive back would finish the activity without telling native code, so
    // it is off and back arrives as a key.
    let (id, title, version, lib, api) = (xml(&app.identifier), xml(&app.title), xml(&app.version), &app.lib, &sdk.api);
    // Older platforms do not know the attribute, and fail to package it.
    let languages = if api.parse().is_ok_and(|api: u32| api >= 33) { "\n      android:localeConfig=\"@xml/languages\"" } else { "" };
    let icon = if app.icon.is_some() { "\n      android:icon=\"@mipmap/icon\"" } else { "" };
    let build = app.build;
    let permissions: String = app.permissions.iter().map(|p| format!("\n  <uses-permission android:name=\"{}\"/>", xml(p))).collect();
    let orientation = match (app.portrait, app.landscape) {
        (true, false) => "\n        android:screenOrientation=\"portrait\"",
        (false, true) => "\n        android:screenOrientation=\"sensorLandscape\"",
        _ => "",
    };
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="{id}" android:versionCode="{build}" android:versionName="{version}">
  <uses-sdk android:minSdkVersion="{MIN_SDK}" android:targetSdkVersion="{api}"/>{permissions}
  <application android:label="{title}" android:hasCode="false" android:theme="@style/RustUI"{languages}{icon}
      android:enableOnBackInvokedCallback="false">
    <activity android:name="android.app.NativeActivity" android:exported="true" android:windowSoftInputMode="adjustResize"{orientation}
        android:configChanges="orientation|screenSize|smallestScreenSize|screenLayout|keyboard|keyboardHidden|density|uiMode|locale|layoutDirection">
      <meta-data android:name="android.app.lib_name" android:value="{lib}"/>
      <intent-filter>
        <action android:name="android.intent.action.MAIN"/>
        <category android:name="android.intent.category.LAUNCHER"/>
      </intent-filter>
    </activity>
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
fn debug_key() -> Result<PathBuf> {
    let dir = home()?.join(".android");
    let key = dir.join("debug.keystore");
    if !key.exists() {
        create_dir(&dir)?;
        let name = "CN=Android Debug,O=Android,C=US";
        capture(
            command("keytool")
                .args(["-genkeypair", "-alias", "androiddebugkey", "-keyalg", "RSA", "-validity", "10000", "-dname", name])
                .args(["-storepass", "android", "-keypass", "android", "-keystore"])
                .arg(&key),
        )?;
    }
    Ok(key)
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
