//! Checks what this computer can build, and lists where apps can run.

use crate::*;

pub fn run() -> Result<()> {
    println!("Rust");
    report("Rust", capture(command("rustc").arg("--version")).map(|v| v.trim().into()), "install it from https://rustup.rs");
    if cfg!(target_os = "macos") {
        println!("\niOS");
        let sdk = capture(command("xcrun").args(["--sdk", "iphonesimulator", "--show-sdk-version"]));
        report("Xcode", sdk.map(|v| format!("iOS {}", v.trim())), "install Xcode from the App Store and open it once");
        target(ios::TRIPLE);
        let simulators = ios::simulators().and_then(|s| if s.is_empty() { Err("none".into()) } else { Ok(format!("{} found", s.len())) });
        report("Simulators", simulators, "xcodebuild -downloadPlatform iOS");
    }
    println!("\nAndroid");
    let sdk = android::find_sdk();
    let fix = sdk.as_ref().err().map_or(String::new(), |e| format!("{e}; Android Studio's SDK Manager installs it"));
    report("SDK and NDK", sdk.map(|s| s.root.display().to_string()), &fix);
    let java = android::find_java_home();
    report("Java", java.map(|j| j.display().to_string()), "install Android Studio, which has one, or a JDK of version 17 or later");
    target("aarch64-linux-android");
    Ok(())
}

fn report(name: &str, found: Result<String>, fix: &str) {
    match found {
        Ok(what) => println!("  ✓ {name}: {what}"),
        Err(_) => println!("  ✗ {name}: missing\n      {fix}"),
    }
}

fn target(triple: &str) {
    let library = capture(command("rustc").args(["--print", "target-libdir", "--target", triple]));
    let found = library.and_then(|l| if Path::new(l.trim()).is_dir() { Ok("installed".into()) } else { Err(l) });
    report(triple, found, &format!("rustup target add {triple}"));
}

pub fn devices() -> Result<()> {
    if cfg!(target_os = "macos") {
        println!("iOS simulators");
        match ios::simulators() {
            Ok(all) => all.iter().for_each(|s| println!("  {}  {}, iOS {}{}", s.udid, s.name, s.version(), if s.booted { ", running" } else { "" })),
            Err(e) => println!("  {e}"),
        }
        println!();
    }
    println!("Android devices");
    match android::devices() {
        Ok(all) if all.is_empty() => println!("  none connected"),
        Ok(all) => all.iter().for_each(|d| println!("  {d}")),
        Err(e) => println!("  {e}"),
    }
    Ok(())
}
