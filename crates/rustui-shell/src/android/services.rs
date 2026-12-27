//! What apps ask of Android now and then: links, sharing, the clipboard, haptics,
//! the network and pictures.

use jni::errors::Result;
use jni::objects::{JByteArray, JIntArray, JObject, JObjectArray, JString, JValue};
use jni::{Env, jni_sig, jni_str};
use rustui_core::android_kit::{class, closure, number, on_ui_thread, strings, text, with_activity};
use rustui_core::editing;
use rustui_core::picture::{Decoded, Frame, pixels};
use rustui_core::platform::{self, CachePolicy, ImpactWeight, SensoryFeedback, ShareItem, UrlError, UrlErrorKind, UrlRequest, UrlResponse};
use std::path::PathBuf;
use std::sync::Mutex;

/// The class with the Java side of this.
const SERVICES: &str = "dev.rustui.Services";

pub fn connect() {
    editing::set_pasteboard(Clipboard);
    platform::set_open_url(open);
    platform::set_share(share);
    platform::set_feedback(feedback);
    platform::set_fetch(fetch);
    platform::set_decode_image(decode);
}

fn open(url: &str) {
    let url = url.to_string();
    on_ui_thread(move |env, activity| {
        let (class, url) = (class(env, SERVICES)?, env.new_string(url)?);
        let signature = jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)V");
        env.call_static_method(&class, jni_str!("open"), signature, &[JValue::Object(activity), JValue::Object(&url)])?;
        Ok(())
    });
}

fn share(items: &[ShareItem]) {
    let (mut words, mut files) = (Vec::new(), Vec::new());
    for (i, item) in items.iter().enumerate() {
        match item {
            ShareItem::Text(text) => words.push(text.clone()),
            ShareItem::File(path) => files.push(path.clone()),
            ShareItem::Image(data) if data.is_empty() => {}
            ShareItem::Image(data) => files.extend(image_file(i, data)),
        }
    }
    if words.is_empty() && files.is_empty() {
        return;
    }
    on_ui_thread(move |env, activity| {
        let class = class(env, SERVICES)?;
        let words = env.new_string(words.join("\n"))?;
        let files: Vec<String> = files.iter().map(|f| f.to_string_lossy().into_owned()).collect();
        let files = strings(env, &files)?;
        let signature = jni_sig!("(Landroid/app/Activity;Ljava/lang/String;[Ljava/lang/String;)V");
        env.call_static_method(&class, jni_str!("share"), signature, &[JValue::Object(activity), JValue::Object(&words), JValue::Object(&files)])?;
        Ok(())
    });
}
/// A file for a picture that is only in memory.
fn image_file(number: usize, data: &[u8]) -> Option<PathBuf> {
    let ending = match data {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [b'G', b'I', b'F', ..] => "gif",
        [b'R', b'I', b'F', b'F', ..] => "webp",
        _ => "jpg",
    };
    let folder = super::cache_directory()?;
    let path = folder.join(format!("Image {}.{ending}", number + 1));
    std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, data)).ok()?;
    Some(path)
}

struct Clipboard;
impl editing::Pasteboard for Clipboard {
    fn read(&self) -> Option<String> {
        with_activity(|env, activity| {
            let class = class(env, SERVICES)?;
            let found =
                env.call_static_method(&class, jni_str!("paste"), jni_sig!("(Landroid/content/Context;)Ljava/lang/String;"), &[JValue::Object(activity)])?;
            let found = found.l()?;
            Ok(if found.is_null() { None } else { Some(text(env, found)?) })
        })
        .flatten()
    }
    fn write(&self, words: &str) {
        with_activity(|env, activity| {
            let (class, words) = (class(env, SERVICES)?, env.new_string(words)?);
            let signature = jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V");
            env.call_static_method(&class, jni_str!("copy"), signature, &[JValue::Object(activity), JValue::Object(&words)])?;
            Ok(())
        });
    }
    fn has_text(&self) -> bool {
        let has = with_activity(|env, activity| {
            let class = class(env, SERVICES)?;
            env.call_static_method(&class, jni_str!("hasText"), jni_sig!("(Landroid/content/Context;)Z"), &[JValue::Object(activity)])?.z()
        });
        has.unwrap_or(false)
    }
}

fn feedback(kind: SensoryFeedback) {
    let what = match kind {
        SensoryFeedback::Success => 0,
        SensoryFeedback::Warning | SensoryFeedback::Error => 1,
        SensoryFeedback::Impact(ImpactWeight::Light | ImpactWeight::Soft, _) => 3,
        SensoryFeedback::Impact(ImpactWeight::Heavy, _) => 5,
        SensoryFeedback::Impact(..) => 4,
        _ => 2,
    };
    on_ui_thread(move |env, activity| {
        env.call_method(activity, jni_str!("feel"), jni_sig!("(I)V"), &[JValue::Int(what)])?;
        Ok(())
    });
}

fn fetch(request: &UrlRequest, answer: platform::Answer) -> Box<dyn FnOnce()> {
    let answer = Mutex::new(Some(answer));
    let request = request.clone();
    let task = with_activity(move |env, activity| {
        let class = class(env, SERVICES)?;
        let done = closure(env, move |env, method, arguments| {
            let result = read_answer(env, method, arguments)?;
            if let Some(answer) = answer.lock().ok().and_then(|mut a| a.take()) {
                answer(result);
            }
            Ok(JObject::null())
        })?;
        let cache = match request.cache_policy {
            CachePolicy::UseProtocolCachePolicy => "",
            CachePolicy::ReloadIgnoringLocalCacheData => "no-cache",
            CachePolicy::ReturnCacheDataElseLoad => "max-stale=2419200",
            CachePolicy::ReturnCacheDataDontLoad => "only-if-cached, max-stale=2419200",
        };
        let headers: Vec<&String> = request.headers.iter().flat_map(|(n, v)| [n, v]).collect();
        let (url, method, headers, cache) = (env.new_string(&request.url)?, env.new_string(&request.method)?, strings(env, &headers)?, env.new_string(cache)?);
        let body = match &request.body {
            Some(body) => JObject::from(env.byte_array_from_slice(body)?),
            None => JObject::null(),
        };
        let signature = jni_sig!(
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;[BILjava/lang/String;Ldev/rustui/Closure;)Ljava/util/concurrent/Future;"
        );
        let arguments = [
            JValue::Object(activity),
            JValue::Object(&url),
            JValue::Object(&method),
            JValue::Object(&headers),
            JValue::Object(&body),
            JValue::Int(request.timeout.as_millis().min(i32::MAX as u128) as i32),
            JValue::Object(&cache),
            JValue::Object(&done),
        ];
        let task = env.call_static_method(&class, jni_str!("fetch"), signature, &arguments)?.l()?;
        env.new_global_ref(&task)
    });
    Box::new(move || {
        let Some(task) = task else { return };
        with_activity(|env, _| {
            env.call_method(&task, jni_str!("cancel"), jni_sig!("(Z)Z"), &[JValue::Bool(true)])?;
            Ok(())
        });
    })
}
type Answered = std::result::Result<(Vec<u8>, UrlResponse), UrlError>;
fn read_answer(env: &mut Env, method: &str, arguments: &[JObject]) -> Result<Answered> {
    let first = number(env, &arguments[0])? as i32;
    let second = env.new_local_ref(&arguments[1])?;
    let second = text(env, second)?;
    if method == "failed" {
        let kind = match first {
            1 => UrlErrorKind::BadUrl,
            2 => UrlErrorKind::NotConnectedToInternet,
            3 => UrlErrorKind::TimedOut,
            _ => UrlErrorKind::Other,
        };
        return Ok(Err(UrlError { kind, message: second }));
    }
    let fields = env.new_local_ref(&arguments[2])?;
    let fields = env.cast_local::<JObjectArray<JString>>(fields)?;
    let mut headers = Vec::new();
    for i in (0..fields.len(env)?).step_by(2) {
        let mut one = |i| fields.get_element(env, i)?.try_to_string(env);
        headers.push((one(i)?, one(i + 1)?));
    }
    let data = env.new_local_ref(&arguments[3])?;
    let data = env.cast_local::<JByteArray>(data)?;
    Ok(Ok((env.convert_byte_array(&data)?, UrlResponse { url: second, status_code: first as u16, headers })))
}

/// Decodes what the core does not know: HEIC and AVIF.
fn decode(bytes: &[u8], limit: u32) -> Option<std::result::Result<Decoded, String>> {
    if bytes.get(4..8) != Some(b"ftyp") {
        return None;
    }
    let decoded = with_activity(|env, _| {
        let class = class(env, SERVICES)?;
        let file = env.byte_array_from_slice(bytes)?;
        let arguments = [JValue::Object(&file), JValue::Int(limit.min(i32::MAX as u32) as i32)];
        let found = env.call_static_method(&class, jni_str!("decode"), jni_sig!("([BI)[Ljava/lang/Object;"), &arguments)?.l()?;
        if found.is_null() {
            return Ok(None);
        }
        let found = env.cast_local::<JObjectArray>(found)?;
        let (sizes, data) = (found.get_element(env, 0)?, found.get_element(env, 1)?);
        let sizes = env.cast_local::<JIntArray>(sizes)?;
        let mut four = [0; 4];
        sizes.get_region(env, 0, &mut four)?;
        let data = env.cast_local::<JByteArray>(data)?;
        let [w, h, width, height] = four.map(|v| v as u32);
        let image = pixels(env.convert_byte_array(&data)?, (width, height), true);
        Ok(Some(Decoded { natural: (w, h), frames: vec![Frame { image, delay: 0.0 }] }))
    });
    Some(decoded.flatten().ok_or_else(|| "this version of Android cannot read the picture".into()))
}
