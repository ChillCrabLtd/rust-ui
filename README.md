# RustUI

Build iOS and Android apps from one Rust codebase, with syntax in the style of SwiftUI and the same interface on both platforms.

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

## Images, colours and languages

Put a `resources` folder next to `Cargo.toml`. Everything in it is a plain file that any editor can open:

```text
resources/
  colors.toml            brand = { light = "#FF6600", dark = "#FF8A5B" }
  images/                logo.png  logo@2x.png  logo.dark.png  map.svg  ball.gif
  icons/                 crab.svg
  fonts/                 Pacifico-Regular.ttf
  strings/en.toml        greeting = "Hello"
  strings/vi.toml        greeting = "Xin chào"
                         "{count} guests" = { other = "{count} khách" }
```

Add `rustui::resources!();` to the app, and all of it has names that the compiler checks:

```rust
Image(.logo)
Label("Crab", image: .crab)
Text("Hello").font(.custom("Pacifico", size: 28))
Text(.greeting).foregroundStyle(.brand)
Text("{self.count} guests")
```

Images and colours follow light and dark mode, icons take the size, weight and colour of the text around them, and text follows the user's language, without any code. A `&str` is translated if there is a translation for it; a `String`, such as something the user typed, never is. `.environment(Locale("vi"))` sets the language of one view or of the whole app.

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

With `--hot`, what you save shows up in the running app in about a second, and the app keeps its state, its pages and its scroll positions. That goes for the bodies of views and all other functions, and for colours, translations and images. When the fields of a type have changed, the app starts again by itself. `--hot` needs a Mac; `--watch` works everywhere, and always starts the app again. If the app panics in a debug build, it shows the message and the line, and goes on once the code is right.

Without `--hot` and `--watch`, `ios` and `android` make optimised builds. The title, identifier, orientations, permissions and `url_schemes` for links that open the app are in `Cargo.toml`, and the icon is `resources/icon.png`. There is no Xcode or Gradle project to maintain.

| Platform | Needs |
| --- | --- |
| iOS simulator | Xcode, `rustup target add aarch64-apple-ios-sim` |
| Android | SDK, NDK and build tools, a JDK, `rustup target add aarch64-linux-android` |

### Look at a screen without running the app

A function with `#[preview]` returns a view with examples in it. It is not part of release builds.

```rust
#[preview]
fn empty_list() -> impl View {
    NoteList(vec![])
}
```

```sh
cargo rustui preview --watch     # draws all previews, light and dark, after each change
cargo rustui preview empty --window --hot
cargo rustui snapshot --size iphone,ipad --scheme light,dark --language en,vi
cargo rustui snapshot --do 'tap "Add"; type "Milk"; return; scroll down' --tree
```

`snapshot` draws the app itself, after the steps you give it, into PNG files whose paths it prints. `--tree` or `--json` describe what is on screen, and `--views` lists the views with their state and how often each has run. `cargo rustui help` has the rest.

### Test it

Tests use the app like a person does. They find views by their label or `.accessibilityIdentifier`, and need no window:

```rust
use rustui::TestApp;

#[test]
fn adding_a_note() {
    let mut app = TestApp::new(|| App());
    app.tap("New note");
    app.type_text("Milk\n");
    assert!(app.shows("1 note"));
    app.scroll_to("Settings");
    app.assert_picture("tests/pictures/notes.png");
}
```

`TestApp::on` takes another device, language, appearance or text size. `app.save("notes.png")` writes a screenshot, `app.wait_for("Loaded")` waits for work on other threads, and `RUSTUI_UPDATE=1 cargo test` makes the pictures to compare with.

### Use what the phone has

```rust
PhotosPicker("Choose a photo", selection: $photo, matching: .images)
Button("Open") { self.opening = true }
    .fileImporter(isPresented: $opening, allowedContentTypes: [.pdf]) { |file| self.show(file) }

let request = UrlRequest("https://example.com/notes").method("POST").body(json);
let (data, response) = UrlSession::shared().data(request).await?;
```

Pickers, sharing, notifications, the keychain, folders, requests and the state of the network come with RustUI. Some things are crates of their own, so that only the apps that use them get them, and are asked for a reason if iOS wants one:

| Crate | Has |
| --- | --- |
| [rustui-web](crates/rustui-web) | `WebView`, `WebPage` |
| [rustui-map](crates/rustui-map) | `Map`, `Marker` |
| [rustui-video](crates/rustui-video) | `VideoPlayer`, `AVPlayer` |
| [rustui-camera](crates/rustui-camera) | `.cameraCapture(isPresented:)` |
| [rustui-location](crates/rustui-location) | where the device is, once or as it moves |
| [rustui-authentication](crates/rustui-authentication) | Face ID, Touch ID and passcode |

For everything else, [an app or a crate can call iOS from Rust](docs/native.md), and put views of UIKit between its own with `UIViewRepresentable`. All of this is for iOS so far; on Android it compiles, and says that it is not available yet.

### Showcase

The [showcase](examples/showcase) app shows what RustUI can do so far. In a copy of this repository, run it with `cargo run -p showcase` or `cargo rustui ios`.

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
