use crate::*;

const TRIPLE: &str = "aarch64-apple-ios-sim";

pub fn run(app: &App, o: &Options) -> Result<()> {
    check(&mut build(o, TRIPLE, &["--bin", &app.bin]))?;
    let bundle = app.bundle_dir("ios")?.join(format!("{}.app", app.bin));
    std::fs::create_dir_all(&bundle).map_err(|e| e.to_string())?;
    copy(&app.artifact(TRIPLE, o, &app.bin), &bundle.join(&app.bin))?;
    write(&bundle.join("Info.plist"), &info_plist(app))?;
    capture(Command::new("codesign").args(["--force", "--sign", "-"]).arg(&bundle))?;
    println!("Packaged {}", bundle.display());
    if !o.run {
        return Ok(());
    }
    let device = o.device.as_deref().unwrap_or("booted");
    let simctl = |args: &[&str]| {
        let mut c = Command::new("xcrun");
        c.arg("simctl").args(args);
        c
    };
    capture(simctl(&["install", device]).arg(&bundle)).map_err(|e| format!("{e}\nIs a simulator running? Start one or pass --device."))?;
    let mut launch = simctl(&["launch", "--terminate-running-process"]);
    if o.stats {
        launch.arg("--console-pty").env("SIMCTL_CHILD_RUSTUI_STATS", "1");
    }
    check(launch.args([device, &app.identifier]))
}

fn info_plist(app: &App) -> String {
    let (bin, title, id, version) = (xml(&app.bin), xml(&app.title), xml(&app.identifier), xml(&app.version));
    let (language, languages) = (xml(&app.languages[0]), app.languages.iter().map(|l| format!("<string>{}</string>", xml(l))).collect::<String>());
    // The scene delegate is defined in rustui-shell; iOS 27 requires scenes.
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>{language}</string>
  <key>CFBundleExecutable</key><string>{bin}</string>
  <key>CFBundleIdentifier</key><string>{id}</string>
  <key>CFBundleLocalizations</key><array>{languages}</array>
  <key>CFBundleName</key><string>{title}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>CFBundleVersion</key><string>{version}</string>
  <key>CADisableMinimumFrameDurationOnPhone</key><true/>
  <key>LSRequiresIPhoneOS</key><true/>
  <key>MinimumOSVersion</key><string>15.0</string>
  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
  <key>UILaunchScreen</key><dict/>
  <key>UISupportedInterfaceOrientations</key>
  <array>
    <string>UIInterfaceOrientationPortrait</string>
    <string>UIInterfaceOrientationLandscapeLeft</string>
    <string>UIInterfaceOrientationLandscapeRight</string>
  </array>
  <key>UIApplicationSceneManifest</key>
  <dict>
    <key>UIApplicationSupportsMultipleScenes</key><false/>
    <key>UISceneConfigurations</key>
    <dict>
      <key>UIWindowSceneSessionRoleApplication</key>
      <array>
        <dict>
          <key>UISceneConfigurationName</key><string>Default</string>
          <key>UISceneDelegateClassName</key><string>RustUISceneDelegate</string>
        </dict>
      </array>
    </dict>
  </dict>
</dict>
</plist>
"#
    )
}
