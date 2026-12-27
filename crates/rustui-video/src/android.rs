//! Android's media player, in a view with controls.

use crate::VideoPlayer;
use jni::objects::{JObject, JValue};
use jni::refs::Global;
use jni::{Env, jni_sig, jni_str};
use rustui::android_kit::{AndroidView, AndroidViewRepresentable, Context, MakeView, OnMain, class, closure, on_ui_thread, truth, with_activity};
use rustui::prelude::*;
use rustui::state::Observed;
use std::sync::{Arc, Mutex};

/// A `dev.rustui.video.Player`, once the UI thread has made it.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Option<Global<JObject<'static>>>>>);
impl Shared {
    fn get<'l>(&self, env: &mut Env<'l>) -> jni::errors::Result<Option<JObject<'l>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|player| env.new_local_ref(player)).transpose()
    }
    /// Has the UI thread do something with it, soon and in order.
    fn with(&self, f: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<()> + Send + 'static) {
        let this = self.clone();
        on_ui_thread(move |env, _| match this.get(env)? {
            Some(player) => f(env, &player),
            None => Ok(()),
        });
    }
}

pub struct Player {
    url: String,
    shared: Shared,
}
impl Player {
    pub fn new(url: &str) -> Self {
        Player { url: url.into(), shared: Shared::default() }
    }
    pub fn watch(&self, is_playing: &Observed<bool>) {
        let (url, shared, field) = (self.url.clone(), self.shared.clone(), OnMain::new(is_playing.clone()));
        on_ui_thread(move |env, activity| {
            let playing = closure(env, move |env, _, arguments| {
                let plays = truth(env, &arguments[0])?;
                field.with(move |field| field.set(plays));
                Ok(JObject::null())
            })?;
            let (class, url) = (class(env, "dev.rustui.video.Player")?, env.new_string(url)?);
            let signature = jni_sig!("(Landroid/app/Activity;Ljava/lang/String;Ldev/rustui/Closure;)V");
            let player = env.new_object(&class, signature, &[JValue::Object(activity), JValue::Object(&url), JValue::Object(&playing)])?;
            let player = env.new_global_ref(&player)?;
            *shared.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(player);
            Ok(())
        });
    }
    pub fn play(&self) {
        self.shared.with(|env, player| env.call_method(player, jni_str!("play"), jni_sig!("()V"), &[]).map(drop));
    }
    pub fn pause(&self) {
        self.shared.with(|env, player| env.call_method(player, jni_str!("pause"), jni_sig!("()V"), &[]).map(drop));
    }
    pub fn seek(&self, seconds: f64) {
        self.shared.with(move |env, player| env.call_method(player, jni_str!("seek"), jni_sig!("(D)V"), &[JValue::Double(seconds)]).map(drop));
    }
    pub fn current_time(&self) -> f64 {
        let time = with_activity(|env, _| match self.shared.get(env)? {
            Some(player) => env.call_method(&player, jni_str!("time"), jni_sig!("()D"), &[])?.d(),
            None => Ok(0.0),
        });
        time.unwrap_or(0.0)
    }
    pub fn duration(&self) -> Option<f64> {
        let length = with_activity(|env, _| match self.shared.get(env)? {
            Some(player) => env.call_method(&player, jni_str!("length"), jni_sig!("()D"), &[])?.d(),
            None => Ok(-1.0),
        });
        length.filter(|l| *l > 0.0)
    }
    pub fn set_muted(&self, muted: bool) {
        self.shared.with(move |env, player| env.call_method(player, jni_str!("setMuted"), jni_sig!("(Z)V"), &[JValue::Bool(muted)]).map(drop));
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.shared.with(|env, player| env.call_method(player, jni_str!("release"), jni_sig!("()V"), &[]).map(drop));
    }
}

#[view]
impl AndroidViewRepresentable for VideoPlayer {
    fn make_android_view(&self, _: &Context<()>) -> MakeView {
        let shared = self.player.system.shared.clone();
        Box::new(move |env, activity| {
            let player = shared.get(env)?.ok_or(jni::errors::Error::NullPtr("the player"))?;
            let class = class(env, "dev.rustui.video.Screen")?;
            let signature = jni_sig!("(Landroid/content/Context;Ldev/rustui/video/Player;)V");
            env.new_object(&class, signature, &[JValue::Object(activity), JValue::Object(&player)])
        })
    }
    fn update_android_view(&self, screen: &AndroidView, _: &Context<()>) {
        let shared = self.player.system.shared.clone();
        screen.update(move |env, screen| {
            if let Some(player) = shared.get(env)? {
                env.call_method(screen, jni_str!("setPlayer"), jni_sig!("(Ldev/rustui/video/Player;)V"), &[JValue::Object(&player)])?;
            }
            Ok(())
        });
    }
    /// Another view may show the player next.
    fn dismantle_android_view(screen: &AndroidView, _: &()) {
        screen.update(|env, screen| env.call_method(screen, jni_str!("end"), jni_sig!("()V"), &[]).map(drop));
    }
}
