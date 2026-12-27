//! Puts views of Android where RustUI's layout wants them: behind the picture that
//! RustUI draws, which has holes for them.

use jni::objects::{JObject, JObjectArray, JValue};
use jni::{jni_sig, jni_str};
use rustui_core::android_kit::{AndroidView, on_ui_thread};
use rustui_core::scene::{DrawOp, Scene};
use rustui_core::views::native_handle;
use std::cell::{Cell, RefCell};

thread_local! {
    /// The number of the last touch on a view of Android that the page may still want.
    static FOLLOWED: Cell<Option<i32>> = const { Cell::new(None) };
    /// The views of the last frame by number, and their places.
    static PLACED: RefCell<(Vec<u64>, Vec<f32>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

/// Moves the views to where they are in this frame, and hides the others.
pub fn place(scene: &Scene, scale: f64) {
    let (mut ids, mut places, mut views): (Vec<u64>, Vec<f32>, Vec<AndroidView>) = Default::default();
    for op in &scene.ops {
        let DrawOp::Native { id, size, transform, .. } = op else { continue };
        let Some(handle) = native_handle(*id).filter(|_| !ids.contains(id)) else { continue };
        let [a, b, c, d, x, y] = transform.as_coeffs();
        ids.push(*id);
        views.push(handle.view());
        places.extend([size.width * scale, size.height * scale, a, b, c, d, x * scale, y * scale].map(|v| v as f32));
    }
    let new = (ids, places.clone());
    if PLACED.with_borrow(|p| *p == new) {
        return;
    }
    PLACED.set(new);
    on_ui_thread(move |env, activity| {
        let kind = env.find_class(jni_str!("android/view/View"))?;
        let there: Vec<usize> = (0..views.len()).filter(|i| views[*i].is_made()).collect();
        let array: JObjectArray = env.new_object_array(there.len() as i32, &kind, JObject::null())?;
        let mut numbers = Vec::new();
        for (at, i) in there.into_iter().enumerate() {
            views[i].with(env, |env, view| array.set_element(env, at, view)).transpose()?;
            numbers.extend_from_slice(&places[8 * i..8 * i + 8]);
        }
        let floats = env.new_float_array(numbers.len())?;
        floats.set_region(env, 0, &numbers)?;
        env.call_method(activity, jni_str!("place"), jni_sig!("([Landroid/view/View;[F)V"), &[JValue::Object(&array), JValue::Object(&floats)])?;
        Ok(())
    });
}

/// Says whether a touch is for a view of Android.
pub fn decide(touch: i32, android: bool) {
    FOLLOWED.set(android.then_some(touch));
    on_ui_thread(move |env, activity| {
        env.call_method(activity, jni_str!("decide"), jni_sig!("(IZ)V"), &[JValue::Int(touch), JValue::Bool(android)])?;
        Ok(())
    });
}
/// Takes such a touch away from the view, as something around it moves with the finger.
pub fn steal() {
    let Some(touch) = FOLLOWED.take() else { return };
    on_ui_thread(move |env, activity| {
        env.call_method(activity, jni_str!("steal"), jni_sig!("(I)V"), &[JValue::Int(touch)])?;
        Ok(())
    });
}
