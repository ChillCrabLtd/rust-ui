//! What winit does not cover on Android.
//!
//! Apps draw behind the system bars, and the native activity's content
//! rectangle ignores them, so the insets are read from the window's root view.

use jni::objects::{JObject, JString, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};
use rustui_core::style::ColorScheme;
use winit::platform::android::activity::AndroidApp;

/// Space taken by system UI, in pixels: left, top, right, bottom.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct SystemInsets {
    pub bars: [i32; 4],
    /// Height of the on-screen keyboard.
    pub keyboard: i32,
}

// Constants of android.view.WindowInsets.Type.
const SYSTEM_BARS: i32 = 1 | 2 | 4;
const IME: i32 = 8;
const DISPLAY_CUTOUT: i32 = 128;

// Constants of android.view.WindowInsetsController: dark icons on light bars.
const LIGHT_BARS: i32 = 8 | 16;

/// Reads the current insets; `None` until the window is attached, and before
/// Android 11, which lacks the API.
pub fn insets(app: &AndroidApp) -> Option<SystemInsets> {
    with_window(app, |env, window| {
        let view = env.call_method(window, jni_str!("getDecorView"), jni_sig!("()Landroid/view/View;"), &[])?.l()?;
        let insets = env.call_method(&view, jni_str!("getRootWindowInsets"), jni_sig!("()Landroid/view/WindowInsets;"), &[])?.l()?;
        if insets.is_null() {
            return Ok(None);
        }
        let mut read = |kind: i32| -> jni::errors::Result<[i32; 4]> {
            let i = env.call_method(&insets, jni_str!("getInsets"), jni_sig!("(I)Landroid/graphics/Insets;"), &[JValue::Int(kind)])?.l()?;
            let mut side = |name| env.get_field(&i, name, jni_sig!("I"))?.i();
            Ok([side(jni_str!("left"))?, side(jni_str!("top"))?, side(jni_str!("right"))?, side(jni_str!("bottom"))?])
        };
        let bars = read(SYSTEM_BARS | DISPLAY_CUTOUT)?;
        let keyboard = read(IME)?[3];
        Ok(Some(SystemInsets { bars, keyboard }))
    })
    .flatten()
}

/// The user's languages as tags separated by commas, such as `vi-VN,en-US`.
pub fn language_tags(app: &AndroidApp) -> Option<String> {
    with_activity(app, |env, activity| {
        let resources = env.call_method(activity, jni_str!("getResources"), jni_sig!("()Landroid/content/res/Resources;"), &[])?.l()?;
        let configuration = env.call_method(&resources, jni_str!("getConfiguration"), jni_sig!("()Landroid/content/res/Configuration;"), &[])?.l()?;
        let locales = env.call_method(&configuration, jni_str!("getLocales"), jni_sig!("()Landroid/os/LocaleList;"), &[])?.l()?;
        let tags = env.call_method(&locales, jni_str!("toLanguageTags"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        env.cast_local::<JString>(tags)?.try_to_string(env)
    })
}

/// Makes the system bars' icons readable over a light or dark app. Does
/// nothing before Android 11.
pub fn set_bar_icons(app: &AndroidApp, scheme: ColorScheme) {
    let on_ui_thread = app.clone();
    // Views may only be touched from the thread that created them.
    app.run_on_java_main_thread(Box::new(move || {
        with_window(&on_ui_thread, |env, window| {
            let sig = jni_sig!("()Landroid/view/WindowInsetsController;");
            let controller = env.call_method(window, jni_str!("getInsetsController"), sig, &[])?.l()?;
            if !controller.is_null() {
                let appearance = if scheme == ColorScheme::Light { LIGHT_BARS } else { 0 };
                let args = [JValue::Int(appearance), JValue::Int(LIGHT_BARS)];
                env.call_method(&controller, jni_str!("setSystemBarsAppearance"), jni_sig!("(II)V"), &args)?;
            }
            Ok(())
        });
    }));
}

/// Calls Java with the activity's window; `None` if that throws.
fn with_window<T>(app: &AndroidApp, call: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    with_activity(app, |env, activity| {
        let window = env.call_method(activity, jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
        call(env, &window)
    })
}

/// Calls Java with the activity; `None` if that throws.
fn with_activity<T>(app: &AndroidApp, call: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    // SAFETY: android-activity guarantees a valid VM pointer.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let result = vm.attach_current_thread(|env| -> jni::errors::Result<T> {
        // SAFETY: a global reference owned by `app`, which outlives this call.
        // `JObject` does not delete references when dropped.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        call(env, &activity)
    });
    if result.is_err() {
        // An exception left pending would crash the next JNI call.
        let _ = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
            env.exception_clear();
            Ok(())
        });
    }
    result.ok()
}
