# Calling iOS and Android

What RustUI does not have yet, an app or a crate of its own can take from iOS or Android, in Rust and without an Xcode or Gradle project. [rustui-location](https://github.com/ChillCrabLtd/rust-ui/tree/main/crates/rustui-location) and [rustui-map](https://github.com/ChillCrabLtd/rust-ui/tree/main/crates/rustui-map) are made this way, and work as examples.

## Functions of iOS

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

## Functions of Android

Java is called with [jni](https://docs.rs/jni), and `rustui::android_kit` has what connects it to the app:

```toml
[target.'cfg(target_os = "android")'.dependencies]
jni = "0.22.5"
```

```rust
pub fn battery() -> Option<i32> {
    const CAPACITY: i32 = 4;
    android_kit::with_activity(|env, activity| {
        let manager = android_kit::system_service(env, activity, "batterymanager")?;
        env.call_method(&manager, jni_str!("getIntProperty"), jni_sig!("(I)I"), &[JValue::Int(CAPACITY)])?.i()
    })
}
```

- **Two threads:** `body`, actions and `.task { }` run on the main thread of the app, which is not Android's UI thread. Views and what belongs to them are for `android_kit::on_ui_thread(|env, activity| ..)`. Never wait there or for it: Android has each of the two wait for the other at times. `android_kit::on_main_thread(..)` goes back.
- **Results that come later** become futures with `with_checked_continuation`, as on iOS.
- **Listeners** are closures: `android_kit::implement(env, "android.location.LocationListener", |env, method, arguments| ..)` makes an object with that interface.
- **Permissions and other apps:** `android_kit::request_permissions(&["android.permission.CAMERA"]).await`, and `android_kit::start_activity(..)` with a closure for the result.
- **Java of your own** is the way to extend an abstract class, or to do in ten lines what would be fifty calls. Put it in a folder of the crate and name that in its `Cargo.toml`. `cargo rustui` compiles it, with nothing but the Android SDK. `android_kit::class(env, "com.example.Scanner")` finds it, and `android_kit::closure(..)` makes a `dev.rustui.Closure` that it can call.

An error of Java is printed and becomes `None`, so nothing is left behind for the next call.

## What a crate asks of the app

A crate says in its own `Cargo.toml` what iOS and Android have to know. `cargo rustui` collects this from all crates that the app uses:

```toml
[package.metadata.rustui]
usage_descriptions = ["NSCameraUsageDescription"]   # reasons that the app has to give
permissions = ["android.permission.CAMERA"]
java = "java"                                       # a folder with Java for Android
android_manifest = '''<service android:name="com.example.Player" android:exported="false"/>'''

[package.metadata.rustui.info_plist]                # added to the app's Info.plist
UIBackgroundModes = ["audio"]
```

What `android_manifest` says goes into the `<application>` of the manifest, where `${applicationId}` stands for the identifier of the app.

iOS ends an app that asks for something without a reason, so `cargo rustui ios` does not build it, and says what to fill in:

```toml
[package.metadata.rustui.info_plist]
NSCameraUsageDescription = "To take a picture of your plant"
```

If `resources/strings/de.toml` translates this text, iOS shows the translation. What Apple has to allow, such as notifications from a server, goes under `[package.metadata.rustui.entitlements]` in the app. So far it reaches apps in the simulator, as signing for devices is not included yet.

## Views of iOS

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

## Views of Android

`AndroidViewRepresentable` is the same for an `android.view.View`. The view is made and changed on the UI thread, so what goes there has to be `Send`:

```rust
#[view]
struct Spinner {}

#[view]
impl AndroidViewRepresentable for Spinner {
    fn make_android_view(&self, _: &Context<()>) -> MakeView {
        Box::new(|env, activity| {
            let class = android_kit::class(env, "android.widget.ProgressBar")?;
            env.new_object(&class, jni_sig!("(Landroid/content/Context;)V"), &[JValue::Object(activity)])
        })
    }
}
```

A struct with a view for each system needs a `cfg` before each of them, as only one can make it a view: `#[cfg(target_os = "ios")]` before the one of iOS, and `#[cfg(not(target_os = "ios"))]` before the one of Android. `PageControl` in the [showcase](https://github.com/ChillCrabLtd/rust-ui/blob/main/examples/showcase/src/system.rs) has one for each, and shows how `OnMain` brings what the user does back to the state of the app.

`update_android_view` gets an `AndroidView`, whose `update(|env, view| ..)` changes it. Without `size_that_fits` the view takes all the room that is offered.

## How they fit into the picture

RustUI draws one picture of the whole window. Views of the system are behind it, and seen through holes in it. This means:

- They move, scroll, turn and scale with what they are in, in the same frame. They are clipped by any shape, can be transparent and have a shadow.
- Whatever comes after them in the view tree is in front of them: buttons, bars, sheets.
- A finger on them scrolls what they are in, unless they scroll themselves. A swipe from the edge goes back.
- VoiceOver reads what is in them. TalkBack finds them too.
- Glass and materials in front of them show the colour of the page instead of them. Blur, colour effects, blend modes and `rotation3DEffect` leave them as they are, and a mask only works if it is a single shape.
- With `.opacity(0.5)`, what is behind the view in the same group shines through a little more than it should.
- In snapshots, previews and tests there is a box with their name.
