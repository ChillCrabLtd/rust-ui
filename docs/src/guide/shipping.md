# Shipping

What the stores and the system need to know is in the `Cargo.toml` of the app. There is no Xcode or Gradle project.

```toml
[package]
name = "notes"
version = "1.2.0"

[package.metadata.rustui]
title = "Notes"
identifier = "com.example.notes"
build = 7                                # goes up with each upload to a store
orientations = ["portrait"]              # all of them if left out
url_schemes = ["notes"]                  # links that open the app
permissions = ["android.permission.CAMERA"]

[package.metadata.rustui.info_plist]     # added to the Info.plist of iOS
NSCameraUsageDescription = "To take a picture of your plant"
```

On Android, notifications for a certain time can be some minutes late or more. An app that has to be exact, such as an alarm clock, adds `"android.permission.SCHEDULE_EXACT_ALARM"`, and the user has to allow it.

The icon is `resources/icon.png`, and `resources/icon.dark.png` for dark mode, both 1024 × 1024 pixels.

If a crate needs a reason for a permission and there is none, `cargo rustui ios` stops and says what to write. Reasons are translated like other text.

## Before you ship

- `cargo test`, with pictures of the most important screens
- `cargo rustui snapshot --size iphone-se,iphone-max,ipad --scheme light,dark --text-size large,accessibility3 --language en,de` draws it on small and large screens, with large text and in all languages
- VoiceOver on a device: can everything be reached, and does it say enough?
- A slow network, and none
- A device with little space

## Builds

```sh
cargo rustui ios --build-only        # an optimised .app for the simulator
cargo rustui android --build-only    # an optimised .apk, signed for tests
```

Both are optimised unless you add `--debug` or `--hot`. Previews, the inspector and the screen that shows errors are only in debug builds.

**Not there yet:** signing for iPhones, the archive for the App Store, and the bundle for Google Play. RustUI is at version 0.1, and has not been tried on physical iPhones and iPads. See the [roadmap](https://github.com/ChillCrabLtd/rust-ui/blob/main/TODO.md).
