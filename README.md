# RustUI

Build iOS and Android apps from one Rust codebase, with syntax in the style of SwiftUI and the same interface on both platforms.

<p>
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/src/pictures/app-notes-dark.png"><img src="docs/src/pictures/app-notes.png" width="200" alt="A list of notes"></picture>
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/src/pictures/app-news-dark.png"><img src="docs/src/pictures/app-news.png" width="200" alt="Articles with pictures"></picture>
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/src/pictures/app-chat-dark.png"><img src="docs/src/pictures/app-chat.png" width="200" alt="A chat"></picture>
</p>

[Guides](https://chillcrabltd.github.io/rust-ui/) · [Components in pictures](https://chillcrabltd.github.io/rust-ui/components.html) · [RustUI for people who know SwiftUI](https://chillcrabltd.github.io/rust-ui/swiftui.html) · [Example apps](examples)

## Why RustUI

I wanted a UI framework that does all of this:

- **One codebase for iOS and Android.**
- **Modern, declarative syntax like SwiftUI's**, without bringing the web world into app development: no HTML, CSS or JavaScript.
- **A safe, high-performance language.**
- **The same UI on both platforms**, not two versions that drift apart.

I found no project that brought these together, so I am building RustUI.

## Example

```rust
use rustui::prelude::*;

rustui::app!(Counter("Apples"));

#[view]
struct Counter {
    title: String,
    #[state(0)]
    count: i32,
}

impl View for Counter {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 12) {
                Text("{self.title}: {self.count}").font(.title.bold())
                Button("Add one") {
                    withAnimation(.snappy) { self.count += 1 }
                }
                .buttonStyle(.borderedProminent)
            }
            .padding()
        }
    }
}
```

When `count` changes, the interface updates to match. RustUI draws every pixel itself on the GPU, which is why the app looks the same on iOS and Android.

## Start an app

```sh
cargo install --git https://github.com/ChillCrabLtd/rust-ui cargo-rustui
cargo rustui doctor              # what this computer still needs
cargo rustui new notes
cd notes
cargo rustui run --hot           # in a desktop window
cargo rustui ios --hot           # in an iOS simulator
cargo rustui android             # on a connected device or emulator
```

With `--hot`, what you save shows up in the running app in about a second, and the app keeps its state, its pages and its scroll positions. It needs a Mac; `--watch` works everywhere, and starts the app again. There is no Xcode or Gradle project to maintain: the name, the icon and permissions are in [`Cargo.toml`](https://chillcrabltd.github.io/rust-ui/guide/shipping.html).

| Platform | Needs |
| --- | --- |
| All | Rust 1.96 or later |
| iOS simulator | Xcode, `rustup target add aarch64-apple-ios-sim` |
| Android | SDK, NDK and build tools, a JDK, `rustup target add aarch64-linux-android` |

The [first guide](https://chillcrabltd.github.io/rust-ui/guide/start.html) goes on from here. Some of what the others are about:

- [Resources](https://chillcrabltd.github.io/rust-ui/guide/resources.html): put pictures, colours, icons, fonts and translations into a folder, and use them as `Image(.logo)`, `.foregroundStyle(.brand)` and `Text(.greeting)`. The compiler checks the names, and light mode, dark mode and languages need no code.
- [Testing](https://chillcrabltd.github.io/rust-ui/guide/testing.html): `app.tap("New note")`, `app.type_text("Milk")`, `assert!(app.shows("1 note"))`, without a window. `cargo rustui preview` and `snapshot` draw screens into files, for you or for CI.
- [Network and storage](https://chillcrabltd.github.io/rust-ui/guide/network.html): requests, pictures, files, settings and secrets.
- [Calling iOS from Rust](https://chillcrabltd.github.io/rust-ui/native.html): functions of the system, and views of UIKit between your own.

### Crates

Pickers, sharing, notifications, the keychain, folders, requests and the state of the network come with RustUI. Some things are crates of their own, so that only the apps that use them get them, and are asked for a reason if iOS wants one:

| Crate | Has |
| --- | --- |
| [rustui-web](crates/rustui-web) | `WebView`, `WebPage` |
| [rustui-map](crates/rustui-map) | `Map`, `Marker` |
| [rustui-video](crates/rustui-video) | `VideoPlayer`, `AVPlayer` |
| [rustui-camera](crates/rustui-camera) | `.cameraCapture(isPresented:)` |
| [rustui-location](crates/rustui-location) | where the device is, once or as it moves |
| [rustui-authentication](crates/rustui-authentication) | Face ID, Touch ID and passcode |

All of this is for iOS so far; on Android it compiles, and says that it is not available yet.

### Examples

| App | Shows |
| --- | --- |
| [notes](examples/notes) | Files on the device, search, swipe actions, an editor that saves by itself |
| [news](examples/news) | The network with pictures, errors and no connection at all; pages that grow out of a card |
| [chat](examples/chat) | A long list that starts at its end, bubbles, a field above the keyboard |
| [showcase](examples/showcase) | Everything that RustUI can do so far |

Each works on phones and iPads, in light and dark mode, in English and Vietnamese, and has tests. In a copy of this repository, run one with `cargo run -p notes` or `cargo rustui ios --package notes`.

## What is included

- **State:** `#[state]`, bindings and shared `#[observable]` models; a change runs only the views that read it
- **Layout:** stacks, grids, scroll views that snap, scroll both ways and go where code sends them, safe areas, layouts of your own, and lazy stacks, grids and lists with rows of any height
- **Storage:** `#[app_storage("name", "")]` and `#[scene_storage("draft", "")]` keep values between launches on iOS and on computers, and so the pages that were open
- **Text:** Markdown, links, `AttributedString`, pictures between words, fonts of your own, line and letter spacing, text that shrinks or can be selected
- **Async:** `.task { }` that ends with its view, and works with Tokio
- **Controls:** buttons, toggles, sliders, steppers, pickers, date and colour pickers, gauges, progress views, with styles of your own
- **Lists:** several styles, swipe actions, pull to refresh, deleting, moving and selecting rows, headers that stay in sight, also in lazy stacks
- **Text input:** fields and editors with selection, fields for numbers, prices and dates, an edit menu, undo, `#[focus_state]`, and the system's keyboards on iOS, including those that compose text
- **Screens:** navigation by links or values, tabs with badges, toolbars, search with suggestions and scopes, sheets with several heights, full-screen covers, alerts, nested menus, popovers, groups that open
- **iPad and iPhone Duo:** columns with `NavigationSplitView`, tabs at the top or in a sidebar, bars beside the page, size classes; state stays when the window changes or the phone folds
- **Links:** `.onOpenURL` for links that open the app, on iOS
- **The system, on iOS:** photos, files, camera, sharing, notifications with buttons and from a server, keychain, Face ID, location, web pages, maps, films, and views of UIKit
- **Charts:** bars, lines, areas, points, rules and pies in the style of Swift Charts, which animate and say what is under the finger
- **Resources:** colours, images, SVG icons, fonts and translations with plurals, in plain files
- **Pictures:** `AsyncImage` with placeholders and a cache; PNG, JPEG, WebP, animated GIF and SVG, and on Apple systems HEIC; decoded in the background at about the size they are shown
- **Look:** Liquid Glass, blurred materials, light and dark mode, shapes, gradients, shadows, masks, blend modes, colour effects, drawing with `Canvas`, over 100 icons
- **Gestures:** tap, long press, drag, pinch and turn, alone or combined, `#[gesture_state]`, pictures that zoom, drag and drop, haptic feedback on iOS
- **Motion:** springs that keep their speed, transitions, phases and keyframes, rolling digits, `#[animatable]` shapes and views, matched geometry, pages that grow out of a card
- **Accessibility:** VoiceOver on iOS, text sizes, bold text, contrast, less motion and transparency, right-to-left languages, numbers and dates as each language writes them
- **Tools:** new code in the running app, previews, screenshots and scripts from the command line, mistakes in `ui!` explained at the word that is wrong, completion in editors with rust-analyzer
- **Testing:** use an app, compare pictures and check labels, contrast and touch areas in ordinary tests, without a window

## Status

RustUI is at version 0.1 and not ready for production. It runs on the iOS simulator, the Android emulator and macOS, but has not been tested on physical phones or iPads, so its speed there is unknown. The main gaps:

- **Text input on Android:** keyboards that compose text, such as Vietnamese Telex, Chinese, Japanese and Korean, do not work properly, and copied text stays inside the app. On iOS some Chinese characters are missing, because the system's font for them cannot be drawn yet.
- **Storage and the network on Android:** values are forgotten when the app ends, and requests and pictures from the network need a loader of the app's own (`rustui::platform::set_fetch`); the same goes for the network on Linux and Windows.
- **What the phone has:** the camera has not been tried, as simulators have none, and nothing of it is there on Android yet.
- **Accessibility on Android:** TalkBack and the system's text size are not supported yet. On iOS, VoiceOver has only been tried in the simulator.
- **Release builds:** signing for iPhones, the App Store and Google Play is not included.
- **Android versions:** safe areas and keyboard height need Android 11 or later.

The [roadmap](TODO.md) lists what comes next (in Vietnamese).

## Licence

RustUI is available under the [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE) licence, whichever you prefer. The Inter font inside it has [its own](crates/rustui-core/assets/Inter-OFL.txt), the SIL Open Font License.
