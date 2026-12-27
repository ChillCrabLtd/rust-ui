//! Connects apps to Android: the Java in `java/dev/rustui` calls the functions
//! here on its UI thread, and they leave events for the main thread of the app.

pub mod accessibility;
pub mod frames;
pub mod input;
pub mod native;
pub mod opengl;
mod services;

use jni::errors::Result;
use jni::objects::{JByteArray, JClass, JString, JValue};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{Env, NativeMethod, jni_sig, jni_str, native_method};
use rustui_core::ScenePhase;
use rustui_core::accessibility::AccessibilitySettings;
use rustui_core::android_kit::{class, on_ui_thread, text, with_activity};
use rustui_core::editing::EditCommand;
use rustui_core::resource::Locale;
use rustui_core::style::{ColorScheme, DynamicTypeSize};
use rustui_core::task;
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::sync::{Mutex, OnceLock};
use winit::platform::android::activity::AndroidApp;

/// Something that happened, with places in pixels.
pub enum Event {
    Touch {
        phase: Touch,
        finger: u64,
        at: (f64, f64),
        /// How many seconds ago it was.
        age: f64,
    },
    Hover(Option<(f64, f64)>),
    Wheel {
        at: (f64, f64),
        by: (f64, f64),
    },
    Key(input::Key),
    Edited(input::Edit),
    Submit,
    /// The user has put the keyboard away.
    Dismissed,
    Command(EditCommand),
    Phase(ScenePhase),
    Url(String),
    /// The system's swipe that goes back has come this far, or was given up.
    PreviewBack(Option<f64>),
    Back,
    /// The insets, the settings or the languages are different.
    Changed,
    Perform {
        node: i32,
        action: i32,
        argument: i32,
    },
    Write(i32, String),
    /// A touch began where there may be a view of Android.
    Choose {
        touch: i32,
        at: (f64, f64),
    },
}
/// What a finger does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Down,
    Move,
    Up,
    Cancel,
}

/// Space taken by the system, in pixels.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct SystemInsets {
    /// Left, top, right, bottom.
    pub bars: [i32; 4],
    /// Height of the on-screen keyboard.
    pub keyboard: i32,
}
/// What the user has chosen for the device.
#[derive(Clone, Default)]
struct Settings {
    dark: bool,
    accessibility: AccessibilitySettings,
    twelve_hours: bool,
    languages: String,
}

static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
static INSETS: Mutex<SystemInsets> = Mutex::new(SystemInsets { bars: [0; 4], keyboard: 0 });
static SETTINGS: Mutex<Option<Settings>> = Mutex::new(None);
/// What to give the system when it saves the screen, as text in TOML.
static SCENE: Mutex<String> = Mutex::new(String::new());
thread_local! {
    static GOES_BACK: Cell<bool> = const { Cell::new(false) };
    static FOLDER: RefCell<Option<std::path::PathBuf>> = const { RefCell::new(None) };
}

fn lock<T>(what: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|e| e.into_inner())
}
/// Leaves an event for the main thread, and wakes it.
fn send(event: Event) {
    let was_empty = {
        let mut events = lock(&EVENTS);
        events.push(event);
        events.len() == 1
    };
    if was_empty {
        task::wake_main();
    }
}
/// What has happened since the last call.
pub fn take_events() -> Vec<Event> {
    std::mem::take(&mut *lock(&EVENTS))
}

/// Prepares the services that apps use, before there are views.
pub fn prepare(app: &AndroidApp) {
    // SAFETY: android-activity guarantees valid pointers for as long as the app
    // runs.
    unsafe { rustui_core::android_kit::connect(app.vm_as_ptr(), app.activity_as_ptr()) };
    let folder = app.internal_data_path();
    let restored = with_activity(|env, activity| {
        let state = env.call_method(activity, jni_str!("restored"), jni_sig!("()[B"), &[])?.l()?;
        if state.is_null() {
            return Ok(None);
        }
        let state = env.cast_local::<JByteArray>(state)?;
        Ok(Some(env.convert_byte_array(&state)?))
    });
    let scene = restored.flatten().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
    lock(&SCENE).clone_from(&scene);
    crate::files::connect_android(folder.clone(), &scene, |text| *lock(&SCENE) = text);
    FOLDER.set(folder);
    services::connect();
}
/// Where Android wants what can be made again. It empties this when space is short.
pub fn cache_directory() -> Option<std::path::PathBuf> {
    static FOLDER: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    let find = || {
        with_activity(|env, activity| {
            let folder = env.call_method(activity, jni_str!("getCacheDir"), jni_sig!("()Ljava/io/File;"), &[])?.l()?;
            Ok(text(env, folder)?.into())
        })
    };
    FOLDER.get_or_init(find).clone()
}
/// The app's own folder on the device.
pub fn data_directory() -> Option<std::path::PathBuf> {
    FOLDER.with_borrow(Clone::clone)
}
/// Has Java begin to tell what happens. Call it once the main thread can be woken.
pub fn listen() {
    const METHODS: [NativeMethod; 18] = [
        native_method! { static fn touch(phase: jint, finger: jint, x: jfloat, y: jfloat, age: jlong), fn = heard::touch },
        native_method! { static fn hover(x: jfloat, y: jfloat, inside: jboolean), fn = heard::hover },
        native_method! { static fn wheel(x: jfloat, y: jfloat, dx: jfloat, dy: jfloat), fn = heard::wheel },
        native_method! { static fn key(code: jint, character: jint, plain: jint, modifiers: jint), fn = heard::key },
        native_method! { static fn choose(touch: jint, x: jfloat, y: jfloat), fn = heard::choose },
        native_method! {
            static fn edited(field: jint, serial: jint, text: JString, start: jint, end: jint, marked_start: jint, marked_end: jint), fn = heard::edited
        },
        native_method! { static fn dismissed(), fn = heard::dismissed },
        native_method! { static fn submit(), fn = heard::submit },
        native_method! { static fn command(which: jint), fn = heard::command },
        native_method! { static fn insets(left: jint, top: jint, right: jint, bottom: jint, keyboard: jint), fn = heard::insets },
        native_method! { static fn settings(flags: jint, font_scale: jfloat, languages: JString), fn = heard::settings },
        native_method! { static fn phase(phase: jint), fn = heard::phase },
        native_method! { static fn url(url: JString), fn = heard::url },
        native_method! { static fn back(phase: jint, progress: jfloat), fn = heard::back },
        native_method! { static fn state() -> jbyte[], fn = heard::state },
        native_method! { static fn listening(on: jboolean), fn = heard::listening },
        native_method! { static fn perform(node: jint, action: jint, argument: jint), fn = heard::perform },
        native_method! { static fn write(node: jint, text: JString), fn = heard::write },
    ];
    let ready = with_activity(|env, _| {
        let class = class(env, "dev.rustui.Native")?;
        // SAFETY: the class has these static methods, whose types the macro checks.
        unsafe { env.register_native_methods(&class, &METHODS) }
    });
    ready.expect("the app contains the Java of rustui-shell; build it with cargo rustui");
    on_ui_thread(|env, activity| {
        env.call_method(activity, jni_str!("connect"), jni_sig!("()V"), &[])?;
        Ok(())
    });
}

pub fn insets() -> SystemInsets {
    *lock(&INSETS)
}
pub fn color_scheme() -> ColorScheme {
    if lock(&SETTINGS).as_ref().is_some_and(|s| s.dark) { ColorScheme::Dark } else { ColorScheme::Light }
}
pub fn accessibility_settings() -> AccessibilitySettings {
    lock(&SETTINGS).as_ref().map(|s| s.accessibility).unwrap_or_default()
}
/// The languages chosen in the system's settings, best first.
pub fn languages() -> Vec<Locale> {
    let Some(settings) = lock(&SETTINGS).clone() else { return Vec::new() };
    let tags = settings.languages.split(',').filter(|t| !t.is_empty());
    tags.map(|t| Locale(t).with_twelve_hours(settings.twelve_hours)).collect()
}
/// Whether the app was started with `cargo rustui android --stats`.
pub fn wants_stats() -> bool {
    let wanted = with_activity(|env, activity| {
        let intent = env.call_method(activity, jni_str!("getIntent"), jni_sig!("()Landroid/content/Intent;"), &[])?.l()?;
        let name = env.new_string("dev.rustui.stats")?;
        env.call_method(&intent, jni_str!("getBooleanExtra"), jni_sig!("(Ljava/lang/String;Z)Z"), &[JValue::Object(&name), JValue::Bool(false)])?.z()
    });
    wanted.unwrap_or(false)
}

/// Makes the symbols in the system's bars readable over a light or dark app.
pub fn show_bars(scheme: ColorScheme) {
    on_ui_thread(move |env, activity| {
        env.call_method(activity, jni_str!("showBars"), jni_sig!("(Z)V"), &[JValue::Bool(scheme == ColorScheme::Light)])?;
        Ok(())
    });
}
/// Lets the system leave the app when there is nothing in it to go back from.
pub fn set_goes_back(on: bool) {
    if GOES_BACK.replace(on) != on {
        on_ui_thread(move |env, activity| {
            env.call_method(activity, jni_str!("setGoesBack"), jni_sig!("(Z)V"), &[JValue::Bool(on)])?;
            Ok(())
        });
    }
}

/// The text size of iOS that is nearest to a font scale of Android, by the size of
/// body text.
fn type_size(scale: f32) -> DynamicTypeSize {
    const BODY: [f32; 12] = [14.0, 15.0, 16.0, 17.0, 19.0, 21.0, 23.0, 28.0, 33.0, 40.0, 47.0, 53.0];
    let distance = |i: &usize| (BODY[*i] - scale * 17.0).abs();
    let nearest = (0..BODY.len()).min_by(|a, b| distance(a).total_cmp(&distance(b))).unwrap_or(3);
    DynamicTypeSize::ALL[nearest]
}

/// What `dev.rustui.Native` calls, on the UI thread.
mod heard {
    use super::*;

    type Class<'l> = JClass<'l>;

    pub fn touch<'l>(_: &mut Env<'l>, _: Class<'l>, phase: jint, finger: jint, x: jfloat, y: jfloat, age: jlong) -> Result<()> {
        let phase = [Touch::Down, Touch::Move, Touch::Up, Touch::Cancel][phase.clamp(0, 3) as usize];
        send(Event::Touch { phase, finger: finger as u64, at: (x.into(), y.into()), age: age.clamp(0, 100) as f64 / 1000.0 });
        Ok(())
    }
    pub fn hover<'l>(_: &mut Env<'l>, _: Class<'l>, x: jfloat, y: jfloat, inside: jboolean) -> Result<()> {
        send(Event::Hover(inside.then_some((x.into(), y.into()))));
        Ok(())
    }
    pub fn wheel<'l>(_: &mut Env<'l>, _: Class<'l>, x: jfloat, y: jfloat, dx: jfloat, dy: jfloat) -> Result<()> {
        send(Event::Wheel { at: (x.into(), y.into()), by: (dx.into(), dy.into()) });
        Ok(())
    }
    pub fn key<'l>(_: &mut Env<'l>, _: Class<'l>, code: jint, character: jint, plain: jint, modifiers: jint) -> Result<()> {
        let letter = |c: jint| char::from_u32(c as u32).filter(|c| !c.is_control());
        send(Event::Key(input::Key { code, character: letter(character), plain: letter(plain), modifiers }));
        Ok(())
    }
    pub fn choose<'l>(_: &mut Env<'l>, _: Class<'l>, touch: jint, x: jfloat, y: jfloat) -> Result<()> {
        send(Event::Choose { touch, at: (x.into(), y.into()) });
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn edited<'l>(
        env: &mut Env<'l>,
        _: Class<'l>,
        field: jint,
        serial: jint,
        text: JString<'l>,
        start: jint,
        end: jint,
        marked_start: jint,
        marked_end: jint,
    ) -> Result<()> {
        let text = text.try_to_string(env)?;
        let bytes = |a: jint, b: jint| -> Range<usize> { input::to_bytes(&text, a.min(b))..input::to_bytes(&text, a.max(b)) };
        let (selection, marked) = (bytes(start, end), (marked_start >= 0 && marked_end != marked_start).then(|| bytes(marked_start, marked_end)));
        send(Event::Edited(input::Edit { field, serial, selection, marked, text }));
        Ok(())
    }
    pub fn dismissed<'l>(_: &mut Env<'l>, _: Class<'l>) -> Result<()> {
        send(Event::Dismissed);
        Ok(())
    }
    pub fn submit<'l>(_: &mut Env<'l>, _: Class<'l>) -> Result<()> {
        send(Event::Submit);
        Ok(())
    }
    pub fn command<'l>(_: &mut Env<'l>, _: Class<'l>, which: jint) -> Result<()> {
        use EditCommand::*;
        if let Some(command) = [Cut, Copy, Paste, SelectAll, Undo, Redo].get(which as usize) {
            send(Event::Command(*command));
        }
        Ok(())
    }
    pub fn insets<'l>(_: &mut Env<'l>, _: Class<'l>, left: jint, top: jint, right: jint, bottom: jint, keyboard: jint) -> Result<()> {
        let new = SystemInsets { bars: [left, top, right, bottom], keyboard };
        if std::mem::replace(&mut *lock(&INSETS), new) != new {
            send(Event::Changed);
        }
        Ok(())
    }
    pub fn settings<'l>(env: &mut Env<'l>, _: Class<'l>, flags: jint, font_scale: jfloat, languages: JString<'l>) -> Result<()> {
        let is = |bit: i32| flags & bit != 0;
        let accessibility = AccessibilitySettings {
            dynamic_type_size: type_size(font_scale),
            reduce_motion: is(2),
            reduce_transparency: false,
            increase_contrast: is(8),
            bold_text: is(4),
            voice_over: is(16),
        };
        let languages = languages.try_to_string(env)?;
        *lock(&SETTINGS) = Some(Settings { dark: is(1), accessibility, twelve_hours: !is(32), languages });
        send(Event::Changed);
        Ok(())
    }
    pub fn phase<'l>(_: &mut Env<'l>, _: Class<'l>, phase: jint) -> Result<()> {
        send(Event::Phase([ScenePhase::Active, ScenePhase::Inactive, ScenePhase::Background][phase.clamp(0, 2) as usize]));
        Ok(())
    }
    pub fn url<'l>(env: &mut Env<'l>, _: Class<'l>, url: JString<'l>) -> Result<()> {
        send(Event::Url(url.try_to_string(env)?));
        Ok(())
    }
    pub fn back<'l>(_: &mut Env<'l>, _: Class<'l>, phase: jint, progress: jfloat) -> Result<()> {
        send(match phase {
            0 | 1 => Event::PreviewBack(Some(progress.into())),
            2 => Event::PreviewBack(None),
            _ => Event::Back,
        });
        Ok(())
    }
    pub fn state<'l>(env: &mut Env<'l>, _: Class<'l>) -> Result<JByteArray<'l>> {
        let text = lock(&SCENE).clone();
        env.byte_array_from_slice(text.as_bytes())
    }
    pub fn listening<'l>(_: &mut Env<'l>, _: Class<'l>, on: jboolean) -> Result<()> {
        accessibility::set_listening(on);
        send(Event::Changed);
        Ok(())
    }
    pub fn perform<'l>(_: &mut Env<'l>, _: Class<'l>, node: jint, action: jint, argument: jint) -> Result<()> {
        send(Event::Perform { node, action, argument });
        Ok(())
    }
    pub fn write<'l>(env: &mut Env<'l>, _: Class<'l>, node: jint, text: JString<'l>) -> Result<()> {
        send(Event::Write(node, text.try_to_string(env)?));
        Ok(())
    }
}
