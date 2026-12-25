//! Keeps values where iOS apps do: settings in NSUserDefaults, and what a screen
//! looked like in the activity that the system saves with a scene.

use crate::pasteboard::{string, text};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use rustui_core::storage::{self, KeyValueStore, StoredValue};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::{CStr, c_char, c_void};
use std::ptr::null_mut;

struct Defaults;
fn defaults() -> *mut AnyObject {
    // SAFETY: a class method without arguments.
    unsafe { msg_send![class!(NSUserDefaults), standardUserDefaults] }
}
impl KeyValueStore for Defaults {
    fn get(&self, key: &str) -> Option<StoredValue> {
        // SAFETY: the key is an NSString, and the result an object or null.
        unsafe { from_object(msg_send![defaults(), objectForKey: string(key).as_deref()]) }
    }
    fn set(&self, key: &str, value: Option<&StoredValue>) {
        // SAFETY: values are of types that defaults can hold; null removes them.
        unsafe { msg_send![defaults(), setObject: value.and_then(to_object).as_deref(), forKey: string(key).as_deref()] }
    }
}

fn to_object(value: &StoredValue) -> Option<Retained<AnyObject>> {
    // SAFETY: class methods with the arguments that Foundation declares.
    unsafe {
        match value {
            StoredValue::Bool(v) => msg_send![class!(NSNumber), numberWithBool: *v],
            StoredValue::Int(v) => msg_send![class!(NSNumber), numberWithLongLong: *v],
            StoredValue::Double(v) => msg_send![class!(NSNumber), numberWithDouble: *v],
            StoredValue::String(v) => string(v),
            StoredValue::Data(v) => msg_send![class!(NSData), dataWithBytes: v.as_ptr().cast::<c_void>(), length: v.len()],
            StoredValue::List(v) => {
                let list: Retained<AnyObject> = msg_send![class!(NSMutableArray), array];
                for item in v.iter().filter_map(to_object) {
                    let _: () = msg_send![&*list, addObject: &*item];
                }
                Some(list)
            }
        }
    }
}
/// # Safety
/// With an object or null.
unsafe fn from_object(object: *mut AnyObject) -> Option<StoredValue> {
    if object.is_null() {
        return None;
    }
    // SAFETY: every object can be asked for its class, and is only sent what
    // that class understands.
    unsafe {
        let is = |class: &objc2::runtime::AnyClass| -> bool { msg_send![object, isKindOfClass: class] };
        if is(class!(NSString)) {
            return text(object).map(StoredValue::String);
        }
        if is(class!(NSNumber)) {
            let kind: *const c_char = msg_send![object, objCType];
            return Some(match CStr::from_ptr(kind).to_bytes() {
                b"c" | b"B" => StoredValue::Bool(msg_send![object, boolValue]),
                b"f" | b"d" => StoredValue::Double(msg_send![object, doubleValue]),
                _ => StoredValue::Int(msg_send![object, longLongValue]),
            });
        }
        if is(class!(NSData)) {
            let (bytes, length): (*const c_void, usize) = (msg_send![object, bytes], msg_send![object, length]);
            let data = if bytes.is_null() { Vec::new() } else { std::slice::from_raw_parts(bytes.cast::<u8>(), length).to_vec() };
            return Some(StoredValue::Data(data));
        }
        if is(class!(NSArray)) {
            let count: usize = msg_send![object, count];
            return (0..count).map(|i| from_object(msg_send![object, objectAtIndex: i])).collect::<Option<_>>().map(StoredValue::List);
        }
        None
    }
}

thread_local! {
    static SCENE: RefCell<BTreeMap<String, StoredValue>> = const { RefCell::new(BTreeMap::new()) };
}
struct Scene;
impl KeyValueStore for Scene {
    fn get(&self, key: &str) -> Option<StoredValue> {
        SCENE.with_borrow(|s| s.get(key).cloned())
    }
    fn set(&self, key: &str, value: Option<&StoredValue>) {
        SCENE.with_borrow_mut(|s| match value {
            Some(v) => s.insert(key.into(), v.clone()),
            None => s.remove(key),
        });
    }
}

pub fn connect() {
    storage::set_app_store(Defaults);
    storage::set_scene_store(Scene);
}

/// What the system saves when the app goes to the background.
pub fn scene_activity() -> Option<Retained<AnyObject>> {
    let values = SCENE.with_borrow(Clone::clone);
    if values.is_empty() {
        return None;
    }
    // SAFETY: the types are those that Foundation declares, and the dictionary
    // only holds what an activity can.
    unsafe {
        let own: *mut AnyObject = msg_send![class!(NSMutableDictionary), dictionary];
        for (key, value) in &values {
            let _: () = msg_send![own, setValue: to_object(value).as_deref(), forKey: string(key).as_deref()];
        }
        let activity: *mut AnyObject = msg_send![class!(NSUserActivity), alloc];
        let activity: *mut AnyObject = msg_send![activity, initWithActivityType: string("dev.rustui.scene").as_deref()];
        let activity = Retained::from_raw(activity)?;
        let _: () = msg_send![&*activity, addUserInfoEntriesFromDictionary: own];
        Some(activity)
    }
}
/// Reads what was saved, before there are views.
///
/// # Safety
/// With a UIScene or null.
pub unsafe fn restore_scene(scene: *mut AnyObject) {
    // SAFETY: the types are those that UIKit and Foundation declare. Debug
    // builds do not allow messages to null.
    unsafe {
        if let Some(scene) = scene.as_ref() {
            let session: *mut AnyObject = msg_send![scene, session];
            let activity: *mut AnyObject = session.as_ref().map_or(null_mut(), |s| msg_send![s, stateRestorationActivity]);
            let info: *mut AnyObject = activity.as_ref().map_or(null_mut(), |a| msg_send![a, userInfo]);
            if let Some(info) = info.as_ref() {
                let keys: Retained<AnyObject> = msg_send![info, allKeys];
                let count: usize = msg_send![&*keys, count];
                for i in 0..count {
                    let key: *mut AnyObject = msg_send![&*keys, objectAtIndex: i];
                    if let (Some(name), Some(value)) = (text(key), from_object(msg_send![info, objectForKey: key])) {
                        SCENE.with_borrow_mut(|s| s.insert(name, value));
                    }
                }
            }
        }
    }
    storage::reload();
}
