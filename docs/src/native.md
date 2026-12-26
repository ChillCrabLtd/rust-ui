# Calling iOS from Rust

What RustUI does not have yet, an app or a crate of its own can take from iOS, in Rust and without an Xcode project. [rustui-location](https://github.com/ChillCrabLtd/rust-ui/tree/main/crates/rustui-location) and [rustui-map](https://github.com/ChillCrabLtd/rust-ui/tree/main/crates/rustui-map) are made this way, and work as examples.

## Functions

Apple's classes are called with [objc2](https://docs.rs/objc2) and its crates for each framework, such as `objc2-ui-kit`, or with `msg_send!` where these have no type for something. Declare them for iOS only, and give the other platforms an answer too:

```toml
[target.'cfg(target_os = "ios")'.dependencies]
block2 = "0.6"
objc2 = "0.6"
```

- **The main thread:** `body`, actions and `.task { }` all run on it, so they can call UIKit directly. Delegates of UIKit are called on it too.
- **Results that come later** become futures with `with_checked_continuation`, as in Swift. The block can be called on any thread, and what is after `.await` is on the main thread again:

```rust
pub async fn may_use_camera() -> bool {
    with_checked_continuation(|done| {
        let answer = RcBlock::new(move |granted: Bool| done.resume(granted.as_bool()));
        // SAFETY: the block takes what the method passes.
        unsafe { msg_send![class!(AVCaptureDevice), requestAccessForMediaType: AVMediaTypeVideo, completionHandler: &*answer] }
    })
    .await
}
```

- **Views that follow something**, such as a place that changes, read a field of an `#[observable]` model that a delegate writes to.
- **Screens of the system:** `rustui::ui_kit::present(&controller)` shows a view controller over the app. UIKit does not keep delegates; `ui_kit::keep(&controller, delegate.into_super())` does.
- **Frameworks** are linked by the crate, with `#[link(name = "AVFoundation", kind = "framework")] unsafe extern "C" {}`. `ui_kit::load_framework("PhotosUI")` loads one when it is first needed instead, so that apps start without it.

In a debug build, `msg_send!` panics when it is sent to null. Use `Option<Retained<..>>` for what can be missing.

## What a crate asks of the app

A crate says in its own `Cargo.toml` what iOS and Android have to know. `cargo rustui` collects this from all crates that the app uses:

```toml
[package.metadata.rustui]
usage_descriptions = ["NSCameraUsageDescription"]   # reasons that the app has to give
permissions = ["android.permission.CAMERA"]

[package.metadata.rustui.info_plist]                # added to the app's Info.plist
UIBackgroundModes = ["audio"]
```

iOS ends an app that asks for something without a reason, so `cargo rustui ios` does not build it, and says what to fill in:

```toml
[package.metadata.rustui.info_plist]
NSCameraUsageDescription = "To take a picture of your plant"
```

If `resources/strings/de.toml` translates this text, iOS shows the translation. What Apple has to allow, such as notifications from a server, goes under `[package.metadata.rustui.entitlements]` in the app. So far it reaches apps in the simulator, as signing for devices is not included yet.

## Views

`UIViewRepresentable` and `UIViewControllerRepresentable` are those of SwiftUI. `#[view]` on the implementation makes the struct a view, which says on other platforms that it is missing there:

```rust
#[view]
struct Spinner {
    #[binding]
    spins: bool,
}

#[view]
impl UIViewRepresentable for Spinner {
    type UIViewType = UIActivityIndicatorView;
    fn make_ui_view(&self, context: &Context<()>) -> Retained<UIActivityIndicatorView> {
        UIActivityIndicatorView::new(context.main_thread())
    }
    fn update_ui_view(&self, view: &UIActivityIndicatorView, _: &Context<()>) {
        if self.spins.get() { view.startAnimating() } else { view.stopAnimating() }
    }
}
```

`make_coordinator`, `dismantle_ui_view` and `size_that_fits` are optional. A coordinator is what targets and delegates talk to; `PageControl` in the [showcase](https://github.com/ChillCrabLtd/rust-ui/blob/main/examples/showcase/src/system.rs) has one. For a view of your own on another platform, put `#[cfg(target_os = "ios")]` before `#[view]`, and write an `impl View` for the others.

RustUI draws one picture of the whole window. Views of the system are behind it, and seen through holes in it. This means:

- They move, scroll, turn and scale with what they are in, in the same frame. They are clipped by any shape, can be transparent and have a shadow.
- Whatever comes after them in the view tree is in front of them: buttons, bars, sheets.
- A finger on them scrolls what they are in, unless they scroll themselves. A swipe from the edge goes back.
- VoiceOver reads what is in them.
- Glass and materials in front of them show the colour of the page instead of them. Blur, colour effects, blend modes and `rotation3DEffect` leave them as they are, and a mask only works if it is a single shape.
- With `.opacity(0.5)`, what is behind the view in the same group shines through a little more than it should.
- In snapshots, previews and tests there is a box with their name.
