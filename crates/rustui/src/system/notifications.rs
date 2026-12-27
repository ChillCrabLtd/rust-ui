//! Notifications that the app shows, now or later, in the style of
//! UserNotifications.

use super::{Permission, PermissionStatus};
use crate::prelude::*;
use crate::state::StateObject;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

/// What a notification says and does.
///
/// ```ignore
/// let content = NotificationContent("Tea").body("It has had four minutes.").sound().url("tea-app://timer");
/// let request = NotificationRequest("tea", content, NotificationTrigger::time_interval(240.0, false));
/// UserNotificationCenter::current().add(request).await?;
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NotificationContent {
    /// The first line, in bold.
    pub title: String,
    /// The second line.
    pub subtitle: String,
    /// The text.
    pub body: String,
    /// The number on the app's icon; 0 removes it, and `None` leaves it.
    pub badge: Option<u32>,
    /// Whether it can be heard.
    pub plays_sound: bool,
    /// Notifications with the same thread are shown as a group.
    pub thread_identifier: String,
    /// Which of the categories with buttons this belongs to.
    pub category_identifier: String,
    /// Given to `.onOpenURL` when the user taps the notification.
    pub url: Option<String>,
    /// Anything else that the app wants to know then.
    pub user_info: Vec<(String, String)>,
}
/// The title is not translated: the app may be in another language when the
/// notification appears. Use `LocalizedStringResource::string` for that.
#[allow(non_snake_case)]
pub fn NotificationContent(title: impl Into<String>) -> NotificationContent {
    NotificationContent { title: title.into(), ..Default::default() }
}
impl NotificationContent {
    /// The second line.
    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.subtitle = text.into();
        self
    }
    /// The text.
    pub fn body(mut self, text: impl Into<String>) -> Self {
        self.body = text.into();
        self
    }
    /// The number on the icon of the app; 0 takes it away.
    pub fn badge(mut self, count: u32) -> Self {
        self.badge = Some(count);
        self
    }
    /// Plays the usual sound.
    pub fn sound(mut self) -> Self {
        self.plays_sound = true;
        self
    }
    /// Notifications with the same thread are shown as a group.
    pub fn thread(mut self, identifier: impl Into<String>) -> Self {
        self.thread_identifier = identifier.into();
        self
    }
    /// The [`NotificationCategory`](struct@NotificationCategory) whose buttons it has.
    pub fn category(mut self, identifier: impl Into<String>) -> Self {
        self.category_identifier = identifier.into();
        self
    }
    /// An address that `.onOpenURL` gets when it is tapped.
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }
    /// Something for the app, which the response has as well.
    pub fn user_info(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.user_info.push((key.into(), value.into()));
        self
    }
}

/// Parts of a date. Those that are missing can be anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateComponents {
    /// `None` for every year.
    pub year: Option<i32>,
    /// `None` for every month.
    pub month: Option<u32>,
    /// `None` for every day.
    pub day: Option<u32>,
    /// From 1, which is Sunday.
    pub weekday: Option<u32>,
    /// `None` for every hour.
    pub hour: Option<u32>,
    /// `None` for every minute.
    pub minute: Option<u32>,
    /// `None` for the start of the minute.
    pub second: Option<u32>,
}

/// When a notification appears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NotificationTrigger {
    /// Right away.
    Now,
    /// After so many seconds. iOS repeats it no faster than every minute.
    TimeInterval {
        /// From now.
        seconds: f64,
        /// Again after as long, until it is taken back.
        repeats: bool,
    },
    /// Whenever the clock and the calendar say this, or only the next time.
    DateMatching {
        /// What the clock and the calendar have to show.
        components: DateComponents,
        /// Every time that they do.
        repeats: bool,
    },
}
impl NotificationTrigger {
    /// In so many seconds, once or again and again. To repeat, it takes at least 60.
    pub fn time_interval(seconds: f64, repeats: bool) -> Self {
        Self::TimeInterval { seconds, repeats }
    }
    /// Every day at nine:
    /// `NotificationTrigger::date_matching(DateComponents { hour: Some(9), ..Default::default() }, true)`.
    pub fn date_matching(components: DateComponents, repeats: bool) -> Self {
        Self::DateMatching { components, repeats }
    }
}

/// A notification with a name, by which it can be replaced or taken back.
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationRequest {
    /// A name of your own.
    pub identifier: String,
    /// What it says.
    pub content: NotificationContent,
    /// When it comes.
    pub trigger: NotificationTrigger,
}
/// A notification by a name of your own; a new one with the same name replaces it.
#[allow(non_snake_case)]
pub fn NotificationRequest(identifier: impl Into<String>, content: NotificationContent, trigger: NotificationTrigger) -> NotificationRequest {
    NotificationRequest { identifier: identifier.into(), content, trigger }
}

/// A button of a notification, or a field to answer in.
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationAction {
    /// A name of your own.
    pub identifier: String,
    /// The first line, in bold.
    pub title: String,
    /// Whether it is red.
    pub is_destructive: bool,
    /// Opens the app, instead of telling it in the background.
    pub opens_app: bool,
    /// Lets the user type, and shows this until they do.
    pub placeholder: Option<String>,
}
/// A button below a notification.
#[allow(non_snake_case)]
pub fn NotificationAction(identifier: impl Into<String>, title: impl Into<String>) -> NotificationAction {
    NotificationAction { identifier: identifier.into(), title: title.into(), is_destructive: false, opens_app: false, placeholder: None }
}
impl NotificationAction {
    /// Makes it red, for what cannot be taken back.
    pub fn destructive(mut self) -> Self {
        self.is_destructive = true;
        self
    }
    /// Opens the app when it is tapped.
    pub fn foreground(mut self) -> Self {
        self.opens_app = true;
        self
    }
    /// Lets the user type an answer.
    pub fn text_input(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }
}
/// The buttons of notifications whose content has this category.
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationCategory {
    /// A name of your own.
    pub identifier: String,
    /// The buttons.
    pub actions: Vec<NotificationAction>,
}
/// A kind of notification with these buttons.
#[allow(non_snake_case)]
pub fn NotificationCategory(identifier: impl Into<String>, actions: impl Into<Vec<NotificationAction>>) -> NotificationCategory {
    NotificationCategory { identifier: identifier.into(), actions: actions.into() }
}

/// What the user did with a notification.
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationResponse {
    /// Which notification it was.
    pub identifier: String,
    /// The button, or `None` for a tap on the notification itself.
    pub action_identifier: Option<String>,
    /// What the user typed, if the button asks for that.
    pub user_text: Option<String>,
    /// The address that the notification had.
    pub url: Option<String>,
    /// What the notification had for the app.
    pub user_info: Vec<(String, String)>,
}

/// The app's place for notifications, like `UNUserNotificationCenter`.
///
/// iOS shows nothing while the app is in front, unless
/// [`set_shows_in_foreground`](Self::set_shows_in_foreground) says so. An app
/// whose notifications open something needs `.onNotificationResponse` on its
/// first screen, or has to call `current` when it starts, so that taps arrive.
/// The same goes for notifications from a server, whose `"url"` beside `"aps"` is
/// opened, and whose other text is in `user_info`.
///
/// Android shows no more either while the app is in front. The app hears of a
/// button without [`foreground`](NotificationAction::foreground) when the user next
/// comes back to it. If the app is not running, notifications can come late, by up
/// to an hour the next day, unless it has `android.permission.SCHEDULE_EXACT_ALARM`
/// among its `permissions` and the user allows that.
#[derive(Clone, Copy, Debug)]
pub struct UserNotificationCenter(());
impl UserNotificationCenter {
    /// The notifications of this app.
    pub fn current() -> Self {
        system::connect();
        UserNotificationCenter(())
    }
    /// Shows a notification, now or later, instead of one with the same name.
    pub async fn add(&self, request: NotificationRequest) -> Result<(), String> {
        system::add(&request).await
    }
    /// The names of those that are still to appear.
    pub async fn pending_requests(&self) -> Vec<String> {
        system::pending().await
    }
    /// Takes back notifications that have not come yet, by their names.
    pub fn remove_pending_requests(&self, identifiers: &[&str]) {
        system::remove_pending(identifiers);
    }
    /// Takes back all notifications that have not come yet.
    pub fn remove_all_pending_requests(&self) {
        system::remove_all_pending();
    }
    /// Takes all that have appeared out of Notification Center.
    pub fn remove_all_delivered(&self) {
        system::remove_all_delivered();
    }
    /// Sets the number on the app's icon. Android counts by itself, and ignores this.
    pub fn set_badge_count(&self, count: u32) {
        system::set_badge(count);
    }
    /// Says which buttons there are. Do this when the app starts.
    pub fn set_categories(&self, categories: impl Into<Vec<NotificationCategory>>) {
        system::set_categories(&categories.into());
    }
    /// Asks Apple for the token with which a server can notify this device. The app
    /// needs `aps-environment` in `[package.metadata.rustui.entitlements]`. The
    /// token can be another one each time the app starts.
    pub async fn register_for_remote_notifications(&self) -> Result<Vec<u8>, String> {
        system::register().await
    }
    /// Whether notifications also appear, and make a sound, while the app is in
    /// front.
    pub fn set_shows_in_foreground(&self, shows: bool) {
        system::set_shows_in_foreground(shows);
    }
}

/// Notifications with a sound and a number on the icon, as a [`Permission`].
#[derive(Clone, Copy, Debug)]
pub struct Notifications;
impl Permission for Notifications {
    async fn status(&self) -> PermissionStatus {
        system::status().await
    }
    async fn request(&self) -> PermissionStatus {
        system::request().await
    }
}

type Handler = Rc<dyn Fn(NotificationResponse)>;
type Slot = RefCell<Option<Handler>>;
thread_local! {
    static HANDLERS: RefCell<Vec<Weak<Slot>>> = const { RefCell::new(Vec::new()) };
    /// Those that came before anybody listened.
    static WAITING: RefCell<Vec<NotificationResponse>> = const { RefCell::new(Vec::new()) };
}
/// Tells the app what the user did, as the system does. Tests can call it.
pub fn deliver_notification_response(response: NotificationResponse) {
    if let Some(url) = response.url.clone().filter(|_| response.action_identifier.is_none()) {
        crate::platform::deliver_url(url);
    }
    let handlers: Vec<Handler> = HANDLERS.with_borrow_mut(|all| {
        all.retain(|h| h.strong_count() > 0);
        all.iter().filter_map(|h| h.upgrade()?.borrow().clone()).collect()
    });
    if handlers.is_empty() {
        WAITING.with_borrow_mut(|w| w.push(response));
    } else {
        handlers.iter().for_each(|h| h(response.clone()));
    }
}

/// Listens for as long as the view exists.
#[derive(Clone)]
pub(super) struct Answering<V> {
    pub content: V,
    pub action: Handler,
}
impl<V> crate::view::Dynamic for Answering<V> {}
impl<V: View> View for Answering<V> {
    fn body(self) -> impl View {
        Listening { content: self.content, action: self.action, slot: StateObject::new(Rc::<Slot>::default) }
    }
}
#[derive(Clone)]
struct Listening<V> {
    content: V,
    action: Handler,
    slot: StateObject<Rc<Slot>>,
}
impl<V> crate::view::Dynamic for Listening<V> {
    fn bind(&mut self, cx: &mut crate::BindCx) {
        cx.state_object(&mut self.slot);
    }
}
impl<V: View> View for Listening<V> {
    fn body(self) -> impl View {
        let slot = (*self.slot).clone();
        if slot.replace(Some(self.action)).is_none() {
            HANDLERS.with_borrow_mut(|h| h.push(Rc::downgrade(&slot)));
        }
        self.content.on_appear(|| {
            system::connect();
            WAITING.take().into_iter().for_each(deliver_notification_response);
        })
    }
}

#[cfg(target_os = "android")]
use android as system;
#[cfg(target_os = "ios")]
use ios as system;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod system {
    use super::super::missing;
    use super::*;
    const WHAT: &str = "Notifications are";
    pub fn connect() {}
    pub async fn add(_: &NotificationRequest) -> Result<(), String> {
        Err(missing(WHAT))
    }
    pub async fn pending() -> Vec<String> {
        Vec::new()
    }
    pub async fn register() -> Result<Vec<u8>, String> {
        Err(missing(WHAT))
    }
    pub fn remove_pending(_: &[&str]) {}
    /// Takes back all notifications that have not come yet.
    pub fn remove_all_pending() {}
    pub fn remove_all_delivered() {}
    pub fn set_badge(_: u32) {}
    pub fn set_categories(_: &[NotificationCategory]) {}
    pub fn set_shows_in_foreground(_: bool) {}
    pub async fn status() -> PermissionStatus {
        PermissionStatus::Unavailable
    }
    pub async fn request() -> PermissionStatus {
        missing(WHAT);
        PermissionStatus::Unavailable
    }
}

#[cfg(target_os = "android")]
mod android {
    use super::*;
    use crate::android_kit::{
        api_level, class, closure, on_main_thread, on_ui_thread, read_strings, request_permissions, strings, try_with_activity, with_activity,
    };
    use crate::system::android_permission_status;
    use jni::Env;
    use jni::errors::Result as JavaResult;
    use jni::objects::{JClass, JObject, JObjectArray, JString, JValue};
    use jni::{jni_sig, jni_str};
    use std::cell::Cell;

    /// The class with the Java side of this.
    const NOTICES: &str = "dev.rustui.system.Notices";
    const POST: &str = "android.permission.POST_NOTIFICATIONS";
    /// The version of Android that asks before an app may notify.
    const ASKS: i32 = 33;

    /// Has the system tell this app what users do with its notifications.
    pub fn connect() {
        thread_local! {
            static CONNECTED: Cell<bool> = const { Cell::new(false) };
        }
        if CONNECTED.replace(true) {
            return;
        }
        on_ui_thread(|env, activity| {
            let hear = closure(env, |env, method, arguments| {
                let answer = if method == "onIntent" { in_intent(env, &arguments[0])? } else { Some(read_strings(env, &arguments[0])?) };
                if let Some(answer) = answer {
                    on_main_thread(move || deliver_notification_response(response(answer)));
                }
                Ok(JObject::null())
            })?;
            env.call_method(activity, jni_str!("followIntents"), jni_sig!("(Ldev/rustui/Closure;)V"), &[JValue::Object(&hear)])?;
            let class = class(env, NOTICES)?;
            let signature = jni_sig!("(Landroid/content/Context;Ldev/rustui/Closure;)V");
            env.call_static_method(&class, jni_str!("follow"), signature, &[JValue::Object(activity), JValue::Object(&hear)])?;
            Ok(())
        });
    }
    /// What the user did, if they did it by tapping a notification.
    fn in_intent(env: &mut Env, intent: &JObject) -> JavaResult<Option<Vec<String>>> {
        let found = with_activity(|env, activity| {
            let class = class(env, NOTICES)?;
            let signature = jni_sig!("(Landroid/content/Context;Landroid/content/Intent;)[Ljava/lang/String;");
            let found = env.call_static_method(&class, jni_str!("read"), signature, &[JValue::Object(activity), JValue::Object(intent)])?.l()?;
            if found.is_null() { Ok(None) } else { read_strings(env, &found).map(Some) }
        });
        let _ = env;
        Ok(found.flatten())
    }
    /// From names and values that take turns, as `Notices.read` returns them.
    fn response(answer: Vec<String>) -> NotificationResponse {
        let mut made = NotificationResponse { identifier: String::new(), action_identifier: None, user_text: None, url: None, user_info: Vec::new() };
        let mut answer = answer.into_iter();
        while let (Some(name), Some(value)) = (answer.next(), answer.next()) {
            match &*name {
                "id" => made.identifier = value,
                "url" => made.url = Some(value),
                "button" => made.action_identifier = Some(value),
                "typed" => made.user_text = Some(value),
                _ => made.user_info.push((name.trim_start_matches('+').into(), value)),
            }
        }
        made
    }

    pub async fn add(request: &NotificationRequest) -> Result<(), String> {
        connect();
        let NotificationRequest { identifier, content: c, trigger } = request;
        let (kind, millis, parts, repeats) = match trigger {
            NotificationTrigger::Now => (0, 0, DateComponents::default(), false),
            NotificationTrigger::TimeInterval { seconds, repeats } => {
                (1, (seconds.max(if *repeats { 60.0 } else { 0.0 }) * 1000.0) as i64, DateComponents::default(), *repeats)
            }
            NotificationTrigger::DateMatching { components, repeats } => (2, 0, *components, *repeats),
        };
        let part = |p: Option<u32>| p.map_or(-1, |p| p as i32);
        let parts =
            [parts.year.unwrap_or(-1), part(parts.month), part(parts.day), part(parts.weekday), part(parts.hour), part(parts.minute), part(parts.second)];
        try_with_activity(|env, activity| {
            let class = class(env, NOTICES)?;
            let words = strings(env, &[identifier, &c.title, &c.subtitle, &c.body, &c.thread_identifier, &c.category_identifier])?;
            let url = match &c.url {
                Some(url) => env.new_string(url)?,
                None => JString::null(),
            };
            let info: Vec<&String> = c.user_info.iter().flat_map(|(k, v)| [k, v]).collect();
            let info = strings(env, &info)?;
            let numbers = env.new_int_array(parts.len())?;
            numbers.set_region(env, 0, &parts)?;
            let signature = jni_sig!("(Landroid/content/Context;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;IZIJ[IZ)V");
            let arguments = [
                JValue::Object(activity),
                JValue::Object(&words),
                JValue::Object(&url),
                JValue::Object(&info),
                JValue::Int(c.badge.map_or(-1, |b| b as i32)),
                JValue::Bool(c.plays_sound),
                JValue::Int(kind),
                JValue::Long(millis),
                JValue::Object(&numbers),
                JValue::Bool(repeats),
            ];
            env.call_static_method(&class, jni_str!("add"), signature, &arguments)?;
            Ok(())
        })
    }
    pub async fn pending() -> Vec<String> {
        let all = with_activity(|env, activity| {
            let class = class(env, NOTICES)?;
            let signature = jni_sig!("(Landroid/content/Context;)[Ljava/lang/String;");
            let all = env.call_static_method(&class, jni_str!("pending"), signature, &[JValue::Object(activity)])?.l()?;
            read_strings(env, &all)
        });
        all.unwrap_or_default()
    }
    pub async fn register() -> Result<Vec<u8>, String> {
        Err("Notifications from a server need Firebase on Android, which RustUI does not connect to yet".into())
    }
    pub fn remove_pending(identifiers: &[&str]) {
        with_activity(|env, activity| {
            let class = class(env, NOTICES)?;
            for identifier in identifiers {
                let identifier = env.new_string(identifier)?;
                let signature = jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V");
                env.call_static_method(&class, jni_str!("remove"), signature, &[JValue::Object(activity), JValue::Object(&identifier)])?;
            }
            Ok(())
        });
    }
    /// Takes back all notifications that have not come yet.
    pub fn remove_all_pending() {
        with_activity(|env, activity| {
            let class = class(env, NOTICES)?;
            env.call_static_method(&class, jni_str!("removeAll"), jni_sig!("(Landroid/content/Context;)V"), &[JValue::Object(activity)])?;
            Ok(())
        });
    }
    pub fn remove_all_delivered() {
        with_activity(|env, activity| {
            let class = class(env, NOTICES)?;
            env.call_static_method(&class, jni_str!("removeShown"), jni_sig!("(Landroid/content/Context;)V"), &[JValue::Object(activity)])?;
            Ok(())
        });
    }
    /// Android counts the notifications that are shown by itself.
    pub fn set_badge(_: u32) {}
    pub fn set_shows_in_foreground(shows: bool) {
        with_activity(|env, _| {
            let class = class(env, NOTICES)?;
            env.call_static_method(&class, jni_str!("showInFront"), jni_sig!("(Z)V"), &[JValue::Bool(shows)])?;
            Ok(())
        });
    }
    pub fn set_categories(all: &[NotificationCategory]) {
        with_activity(|env, activity| {
            let class = class(env, NOTICES)?;
            let kind: JClass = env.find_class(jni_str!("[Ljava/lang/String;"))?;
            let actions: Vec<_> = all.iter().flat_map(|c| c.actions.iter().map(|a| (&c.identifier, a))).collect();
            let array: JObjectArray = env.new_object_array(actions.len() as i32, &kind, JObject::null())?;
            for (i, (category, action)) in actions.into_iter().enumerate() {
                let flags = format!("{}{}", if action.opens_app { "opens " } else { "" }, if action.is_destructive { "destructive" } else { "" });
                let words = strings(env, &[category, &action.identifier, &action.title, "", &flags])?;
                match &action.placeholder {
                    Some(placeholder) => {
                        let placeholder = env.new_string(placeholder)?;
                        words.set_element(env, 3, &placeholder)?;
                    }
                    None => words.set_element(env, 3, JString::null())?,
                }
                array.set_element(env, i, &words)?;
            }
            let signature = jni_sig!("(Landroid/content/Context;[[Ljava/lang/String;)V");
            env.call_static_method(&class, jni_str!("setCategories"), signature, &[JValue::Object(activity), JValue::Object(&array)])?;
            Ok(())
        });
    }

    pub async fn status() -> PermissionStatus {
        let allowed = with_activity(|env, activity| {
            let class = class(env, NOTICES)?;
            env.call_static_method(&class, jni_str!("areAllowed"), jni_sig!("(Landroid/content/Context;)Z"), &[JValue::Object(activity)])?.z()
        });
        match allowed {
            Some(true) => PermissionStatus::Authorized,
            _ if api_level() < ASKS => PermissionStatus::Denied,
            _ => match android_permission_status(POST) {
                PermissionStatus::Authorized => PermissionStatus::Denied,
                other => other,
            },
        }
    }
    pub async fn request() -> PermissionStatus {
        connect();
        if api_level() >= ASKS && status().await != PermissionStatus::Authorized {
            request_permissions(&[POST]).await;
        }
        status().await
    }
}

#[cfg(target_os = "ios")]
mod ios {
    use super::super::apple::{reason, text};
    use super::super::load_framework;
    use super::*;
    use crate::task::Continuation;
    use block2::{Block, RcBlock};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol};
    use objc2::{MainThreadMarker, MainThreadOnly, class, define_class, msg_send};
    use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};
    use std::cell::{Cell, OnceCell};

    /// The key in `userInfo` for the address, which a server can use too.
    const URL: &str = "url";

    thread_local! {
        static DELEGATE: RefCell<Option<Retained<Delegate>>> = const { RefCell::new(None) };
        static IN_FRONT: Cell<bool> = const { Cell::new(false) };
    }
    fn center() -> Retained<AnyObject> {
        // SAFETY: a class method; `connect` loads the class first.
        unsafe { msg_send![class!(UNUserNotificationCenter), currentNotificationCenter] }
    }
    /// Has the system tell this app what users do with its notifications.
    pub fn connect() {
        if DELEGATE.with_borrow(Option::is_some) {
            return;
        }
        load_framework("UserNotifications");
        let mtm = MainThreadMarker::new().expect("notifications are used on the main thread");
        // SAFETY: NSObject's initializer, and a property that does not keep the
        // delegate, which stays in `DELEGATE`.
        unsafe {
            let delegate = Delegate::alloc(mtm).set_ivars(());
            let delegate: Retained<Delegate> = msg_send![super(delegate), init];
            let _: () = msg_send![&*center(), setDelegate: &*delegate];
            DELEGATE.set(Some(delegate));
        }
        if let Some(response) = crate::shell::take_launch_notification() {
            deliver_notification_response(read(&response));
        }
    }

    pub async fn add(request: &NotificationRequest) -> Result<(), String> {
        with_checked_continuation(|done| {
            let answer = RcBlock::new(move |error: *mut AnyObject| {
                // SAFETY: called with an error or null.
                done.resume(unsafe { reason(error) }.map_or(Ok(()), Err));
            });
            // SAFETY: the arguments are of the types that UserNotifications declares.
            unsafe {
                let request: Retained<AnyObject> = msg_send![
                    class!(UNNotificationRequest),
                    requestWithIdentifier: &*text(&request.identifier),
                    content: &*content(&request.content),
                    trigger: trigger(&request.trigger).as_deref(),
                ];
                let _: () = msg_send![&*center(), addNotificationRequest: &*request, withCompletionHandler: &*answer];
            }
        })
        .await
    }
    fn content(c: &NotificationContent) -> Retained<AnyObject> {
        // SAFETY: properties of UNMutableNotificationContent.
        unsafe {
            let new: Retained<AnyObject> = msg_send![class!(UNMutableNotificationContent), new];
            let _: () = msg_send![&*new, setTitle: &*text(&c.title)];
            let _: () = msg_send![&*new, setSubtitle: &*text(&c.subtitle)];
            let _: () = msg_send![&*new, setBody: &*text(&c.body)];
            let _: () = msg_send![&*new, setThreadIdentifier: &*text(&c.thread_identifier)];
            let _: () = msg_send![&*new, setCategoryIdentifier: &*text(&c.category_identifier)];
            if let Some(badge) = c.badge {
                let _: () = msg_send![&*new, setBadge: &*number(badge.into())];
            }
            if c.plays_sound {
                let sound: Retained<AnyObject> = msg_send![class!(UNNotificationSound), defaultSound];
                let _: () = msg_send![&*new, setSound: &*sound];
            }
            let all = c.user_info.iter().map(|(k, v)| (k.as_str(), v.as_str())).chain(c.url.as_deref().map(|u| (URL, u)));
            let (keys, values): (Vec<_>, Vec<_>) = all.map(|(k, v)| (text(k), text(v))).unzip();
            let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
            let info: Retained<NSDictionary<NSString, NSString>> = NSDictionary::from_retained_objects(&keys, &values);
            let _: () = msg_send![&*new, setUserInfo: &*info];
            new
        }
    }
    fn number(n: i64) -> Retained<AnyObject> {
        // SAFETY: a class method of NSNumber.
        unsafe { msg_send![class!(NSNumber), numberWithLongLong: n] }
    }
    fn trigger(t: &NotificationTrigger) -> Option<Retained<AnyObject>> {
        // SAFETY: class methods with the arguments that UserNotifications declares.
        unsafe {
            match t {
                NotificationTrigger::Now => None,
                NotificationTrigger::TimeInterval { seconds, repeats } => {
                    let seconds = seconds.max(if *repeats { 60.0 } else { 0.01 });
                    msg_send![class!(UNTimeIntervalNotificationTrigger), triggerWithTimeInterval: seconds, repeats: *repeats]
                }
                NotificationTrigger::DateMatching { components: c, repeats } => {
                    let parts: Retained<AnyObject> = msg_send![class!(NSDateComponents), new];
                    macro_rules! set {
                        ($($part:expr => $set:ident),*) => {$(
                            if let Some(v) = $part {
                                let _: () = msg_send![&*parts, $set: v as isize];
                            }
                        )*};
                    }
                    set!(c.year => setYear, c.month => setMonth, c.day => setDay, c.weekday => setWeekday, c.hour => setHour, c.minute => setMinute, c.second => setSecond);
                    msg_send![class!(UNCalendarNotificationTrigger), triggerWithDateMatchingComponents: &*parts, repeats: *repeats]
                }
            }
        }
    }

    pub async fn pending() -> Vec<String> {
        with_checked_continuation(|done| {
            let answer = RcBlock::new(move |all: *mut NSArray<AnyObject>| {
                // SAFETY: called with an array of requests, each of which has a name.
                done.resume(unsafe {
                    let name = |r: Retained<AnyObject>| -> Retained<NSString> { msg_send![&*r, identifier] };
                    all.as_ref().map_or(Vec::new(), |all| all.iter().map(|r| name(r).to_string()).collect())
                });
            });
            // SAFETY: it copies the block, and calls it once, on any thread.
            unsafe { msg_send![&*center(), getPendingNotificationRequestsWithCompletionHandler: &*answer] }
        })
        .await
    }
    type Waiting = RefCell<Vec<Continuation<Result<Vec<u8>, String>>>>;
    thread_local! {
        static REGISTERING: Waiting = const { RefCell::new(Vec::new()) };
    }
    pub async fn register() -> Result<Vec<u8>, String> {
        thread_local! {
            /// UIKit does not keep it.
            static APP: OnceCell<Retained<AppDelegate>> = const { OnceCell::new() };
        }
        let mtm = MainThreadMarker::new().expect("notifications are used on the main thread");
        with_checked_continuation(|done| {
            REGISTERING.with_borrow_mut(|r| r.push(done));
            // SAFETY: called on the main thread. Winit and the shell use the app's
            // scene and need no delegate of the app.
            unsafe {
                let app: Retained<AnyObject> = msg_send![class!(UIApplication), sharedApplication];
                APP.with(|d| {
                    let delegate = d.get_or_init(|| msg_send![super(AppDelegate::alloc(mtm).set_ivars(())), init]);
                    let _: () = msg_send![&*app, setDelegate: &**delegate];
                });
                let _: () = msg_send![&*app, registerForRemoteNotifications];
            }
        })
        .await
    }
    fn registered(result: Result<Vec<u8>, String>) {
        REGISTERING.take().iter().for_each(|done| done.resume(result.clone()));
    }
    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RustUIApplicationDelegate"]
        struct AppDelegate;

        unsafe impl NSObjectProtocol for AppDelegate {}

        impl AppDelegate {
            #[unsafe(method(application:didRegisterForRemoteNotificationsWithDeviceToken:))]
            fn registered(&self, _: &AnyObject, token: &NSData) {
                registered(Ok(token.to_vec()));
            }
            #[unsafe(method(application:didFailToRegisterForRemoteNotificationsWithError:))]
            fn failed(&self, _: &AnyObject, error: &NSObject) {
                // SAFETY: called with an NSError.
                registered(Err(unsafe { reason(std::ptr::from_ref(error).cast_mut().cast()) }.unwrap_or_default()));
            }
        }
    );
    pub fn remove_pending(identifiers: &[&str]) {
        let names: Vec<_> = identifiers.iter().map(|i| text(i)).collect();
        // SAFETY: takes a list of strings.
        unsafe { msg_send![&*center(), removePendingNotificationRequestsWithIdentifiers: &*NSArray::from_retained_slice(&names)] }
    }
    /// Takes back all notifications that have not come yet.
    pub fn remove_all_pending() {
        // SAFETY: a method without arguments.
        unsafe { msg_send![&*center(), removeAllPendingNotificationRequests] }
    }
    pub fn remove_all_delivered() {
        // SAFETY: a method without arguments.
        unsafe { msg_send![&*center(), removeAllDeliveredNotifications] }
    }
    pub fn set_badge(count: u32) {
        let nothing = RcBlock::new(|_: *mut AnyObject| {});
        // SAFETY: takes a number and a block, which it copies.
        unsafe { msg_send![&*center(), setBadgeCount: count as isize, withCompletionHandler: &*nothing] }
    }
    pub fn set_shows_in_foreground(shows: bool) {
        IN_FRONT.set(shows);
    }
    pub fn set_categories(all: &[NotificationCategory]) {
        // SAFETY: class methods with the arguments that UserNotifications declares.
        unsafe {
            let action = |a: &NotificationAction| -> Retained<AnyObject> {
                let options = usize::from(a.is_destructive) << 1 | usize::from(a.opens_app) << 2;
                match &a.placeholder {
                    None => msg_send![class!(UNNotificationAction), actionWithIdentifier: &*text(&a.identifier), title: &*text(&a.title), options: options],
                    Some(placeholder) => msg_send![
                        class!(UNTextInputNotificationAction),
                        actionWithIdentifier: &*text(&a.identifier),
                        title: &*text(&a.title),
                        options: options,
                        textInputButtonTitle: &*text(&a.title),
                        textInputPlaceholder: &*text(placeholder),
                    ],
                }
            };
            let category = |c: &NotificationCategory| -> Retained<AnyObject> {
                let actions: Vec<_> = c.actions.iter().map(action).collect();
                msg_send![
                    class!(UNNotificationCategory),
                    categoryWithIdentifier: &*text(&c.identifier),
                    actions: &*NSArray::from_retained_slice(&actions),
                    intentIdentifiers: &*NSArray::<NSString>::new(),
                    options: 0usize,
                ]
            };
            let all: Vec<_> = all.iter().map(category).collect();
            let set: Retained<AnyObject> = msg_send![class!(NSSet), setWithArray: &*NSArray::from_retained_slice(&all)];
            let _: () = msg_send![&*center(), setNotificationCategories: &*set];
        }
    }

    pub async fn status() -> PermissionStatus {
        connect();
        with_checked_continuation(|done| {
            let answer = RcBlock::new(move |settings: *mut AnyObject| {
                // SAFETY: called with UNNotificationSettings.
                let status: isize = unsafe { msg_send![settings, authorizationStatus] };
                done.resume(match status {
                    0 => PermissionStatus::NotDetermined,
                    1 => PermissionStatus::Denied,
                    2 => PermissionStatus::Authorized,
                    _ => PermissionStatus::Limited,
                });
            });
            // SAFETY: it copies the block, and calls it once, on any thread.
            unsafe { msg_send![&*center(), getNotificationSettingsWithCompletionHandler: &*answer] }
        })
        .await
    }
    pub async fn request() -> PermissionStatus {
        connect();
        /// Badge, sound and alert.
        const ALL: usize = 1 | 2 | 4;
        with_checked_continuation(|done| {
            let answer = RcBlock::new(move |_: Bool, _: *mut AnyObject| done.resume(()));
            // SAFETY: it copies the block, and calls it once, on any thread.
            unsafe { msg_send![&*center(), requestAuthorizationWithOptions: ALL, completionHandler: &*answer] }
        })
        .await;
        status().await
    }

    /// What a UNNotificationResponse says.
    fn read(response: &AnyObject) -> NotificationResponse {
        // SAFETY: properties of the response, its notification and their content.
        unsafe {
            let notification: Retained<AnyObject> = msg_send![response, notification];
            let request: Retained<AnyObject> = msg_send![&*notification, request];
            let content: Retained<AnyObject> = msg_send![&*request, content];
            let info: Retained<NSDictionary<AnyObject, AnyObject>> = msg_send![&*content, userInfo];
            let mut user_info = Vec::new();
            for key in info.allKeys().iter() {
                let value = info.objectForKey(&key);
                let words = |o: &AnyObject| o.downcast_ref::<NSString>().map(ToString::to_string);
                user_info.extend(words(&key).zip(value.and_then(|v| words(&v))));
            }
            let action: Retained<NSString> = msg_send![response, actionIdentifier];
            let is_text: bool = msg_send![response, isKindOfClass: class!(UNTextInputNotificationResponse)];
            let typed: Option<Retained<NSString>> = if is_text { msg_send![response, userText] } else { None };
            let identifier: Retained<NSString> = msg_send![&*request, identifier];
            let url = user_info.iter().position(|(k, _)| k == URL).map(|i| user_info.remove(i).1);
            NotificationResponse {
                identifier: identifier.to_string(),
                action_identifier: Some(action.to_string()).filter(|a| a != "com.apple.UNNotificationDefaultActionIdentifier"),
                user_text: typed.map(|t| t.to_string()),
                url,
                user_info,
            }
        }
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RustUINotificationDelegate"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        impl Delegate {
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(&self, _: &AnyObject, _: &AnyObject, done: &Block<dyn Fn(usize)>) {
                done.call((if IN_FRONT.get() { 1 | 2 | 8 | 16 } else { 0 },));
            }
            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn received(&self, _: &AnyObject, response: &AnyObject, done: &Block<dyn Fn()>) {
                deliver_notification_response(read(response));
                done.call(());
            }
        }
    );
}
