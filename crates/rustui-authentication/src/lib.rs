//! Makes sure that it is the owner who holds the device, like Apple's
//! LocalAuthentication.
//!
//! ```ignore
//! match authenticate("To open your notes", LocalAuthentication::Biometrics).await {
//!     Ok(()) => self.is_open.set(true),
//!     Err(AuthenticationError::Cancelled) => {}
//!     Err(e) => self.message.set(e.to_string()),
//! }
//! ```
//!
//! It only answers a question. Secrets belong in the `Keychain`.
//!
//! The app's `Cargo.toml` has to say what Face ID is for:
//!
//! ```toml
//! [package.metadata.rustui.info_plist]
//! NSFaceIDUsageDescription = "To open your notes"
//! ```

/// How to make sure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalAuthentication {
    /// Face ID or Touch ID, and nothing else.
    Biometrics,
    /// These, or the passcode of the device.
    DeviceOwner,
}
/// What the device can recognise its owner by. On Android too, fingerprints are
/// `TouchId`, faces `FaceId` and eyes `OpticId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiometryType {
    None,
    TouchId,
    FaceId,
    OpticId,
}
/// Why it is not certain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthenticationError {
    /// The user, the app or the system stopped it.
    Cancelled,
    /// It was somebody else.
    Failed,
    /// The user wants to type a password instead.
    Fallback,
    /// The device cannot do it, nothing is set up, or the user does not allow it.
    /// In the user's language.
    Unavailable(String),
}
impl std::fmt::Display for AuthenticationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Cancelled => "cancelled",
            Self::Failed => "not recognised",
            Self::Fallback => "another way was chosen",
            Self::Unavailable(why) => why,
        })
    }
}
impl std::error::Error for AuthenticationError {}

/// What the device has, whether it is set up or not.
pub fn biometry_type() -> BiometryType {
    system::biometry_type()
}
/// Whether [`authenticate`] would ask the user, instead of failing at once.
pub fn can_authenticate(how: LocalAuthentication) -> bool {
    system::can_authenticate(how).is_ok()
}
/// Asks for the owner of the device. `reason` is shown with Touch ID and the
/// passcode, and always on Android; Face ID shows the one in `Cargo.toml`.
pub async fn authenticate(reason: &str, how: LocalAuthentication) -> Result<(), AuthenticationError> {
    system::authenticate(reason, how).await
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod system {
    use super::*;
    fn missing() -> AuthenticationError {
        AuthenticationError::Unavailable("Recognising the owner is not available on this platform yet".into())
    }
    pub fn biometry_type() -> BiometryType {
        BiometryType::None
    }
    pub fn can_authenticate(_: LocalAuthentication) -> Result<(), AuthenticationError> {
        Err(missing())
    }
    pub async fn authenticate(_: &str, _: LocalAuthentication) -> Result<(), AuthenticationError> {
        Err(missing())
    }
}

#[cfg(target_os = "android")]
mod system {
    use super::*;
    use jni::objects::{JObject, JValue};
    use jni::refs::Global;
    use jni::{jni_sig, jni_str};
    use rustui::android_kit::{api_level, class, closure, number, on_ui_thread, start_activity, text, with_activity};
    use rustui::task::{Continuation, with_checked_continuation};
    use std::sync::{Arc, Mutex};

    /// The class with the Java side of this.
    const OWNER: &str = "dev.rustui.authentication.Owner";
    /// The first version of Android whose dialog takes the passcode as well.
    const PASSCODE_IN_DIALOG: i32 = 29;

    pub fn biometry_type() -> BiometryType {
        let kind = with_activity(|env, activity| {
            let class = class(env, OWNER)?;
            env.call_static_method(&class, jni_str!("kind"), jni_sig!("(Landroid/content/Context;)I"), &[JValue::Object(activity)])?.i()
        });
        match kind {
            Some(1) => BiometryType::TouchId,
            Some(2) => BiometryType::FaceId,
            Some(4) => BiometryType::OpticId,
            _ => BiometryType::None,
        }
    }
    pub fn can_authenticate(how: LocalAuthentication) -> Result<(), AuthenticationError> {
        let problem = with_activity(|env, activity| {
            let class = class(env, OWNER)?;
            let arguments = [JValue::Object(activity), JValue::Bool(how == LocalAuthentication::DeviceOwner)];
            let problem = env.call_static_method(&class, jni_str!("problem"), jni_sig!("(Landroid/content/Context;Z)Ljava/lang/String;"), &arguments)?.l()?;
            if problem.is_null() { Ok(None) } else { text(env, problem).map(Some) }
        });
        problem.unwrap_or(Some(String::new())).map_or(Ok(()), |why| Err(AuthenticationError::Unavailable(why)))
    }

    /// The dialog, which is closed when nobody waits for its answer any more.
    #[derive(Clone, Default)]
    struct Dialog(Arc<Mutex<Option<Global<JObject<'static>>>>>);
    impl Drop for Asking {
        fn drop(&mut self) {
            let dialog = self.0.clone();
            on_ui_thread(move |env, _| {
                if let Some(stop) = dialog.0.lock().ok().and_then(|mut d| d.take()) {
                    env.call_method(&stop, jni_str!("cancel"), jni_sig!("()V"), &[])?;
                }
                Ok(())
            });
        }
    }
    struct Asking(Dialog);

    pub async fn authenticate(reason: &str, how: LocalAuthentication) -> Result<(), AuthenticationError> {
        can_authenticate(how)?;
        let (reason, asking) = (reason.to_string(), Asking(Dialog::default()));
        let dialog = asking.0.clone();
        let passcode = how == LocalAuthentication::DeviceOwner;
        let result = with_checked_continuation(|done| {
            if passcode && api_level() < PASSCODE_IN_DIALOG { ask_with_screen(reason, done) } else { ask(reason, passcode, dialog, done) }
        });
        result.await
    }
    fn ask(reason: String, passcode: bool, dialog: Dialog, done: Continuation<Result<(), AuthenticationError>>) {
        on_ui_thread(move |env, activity| {
            let answer = closure(env, move |env, _, arguments| {
                let (kind, words) = (number(env, &arguments[0])? as i32, env.new_local_ref(&arguments[1])?);
                let words = text(env, words)?;
                done.resume(match kind {
                    0 => Ok(()),
                    1 => Err(AuthenticationError::Cancelled),
                    _ => Err(AuthenticationError::Unavailable(words)),
                });
                Ok(JObject::null())
            })?;
            let (class, reason) = (class(env, OWNER)?, env.new_string(reason)?);
            let signature = jni_sig!("(Landroid/app/Activity;Ljava/lang/String;ZLdev/rustui/Closure;)Landroid/os/CancellationSignal;");
            let arguments = [JValue::Object(activity), JValue::Object(&reason), JValue::Bool(passcode), JValue::Object(&answer)];
            let stop = env.call_static_method(&class, jni_str!("ask"), signature, &arguments)?.l()?;
            let stop = env.new_global_ref(&stop)?;
            *dialog.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop);
            Ok(())
        });
    }
    fn ask_with_screen(reason: String, done: Continuation<Result<(), AuthenticationError>>) {
        const OK: i32 = -1;
        start_activity(
            move |env, activity| {
                let (class, reason) = (class(env, OWNER)?, env.new_string(reason)?);
                let signature = jni_sig!("(Landroid/content/Context;Ljava/lang/String;)Landroid/content/Intent;");
                env.call_static_method(&class, jni_str!("screen"), signature, &[JValue::Object(activity), JValue::Object(&reason)])?.l()
            },
            move |_, code, _| {
                done.resume(if code == OK { Ok(()) } else { Err(AuthenticationError::Cancelled) });
                Ok(())
            },
        );
    }
}

#[cfg(target_os = "ios")]
mod system {
    use super::*;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, NSObject};
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;
    use rustui::task::with_checked_continuation;

    #[link(name = "LocalAuthentication", kind = "framework")]
    unsafe extern "C" {}

    fn context() -> Retained<NSObject> {
        // SAFETY: NSObject's plain initializer.
        unsafe { msg_send![class!(LAContext), new] }
    }
    fn policy(how: LocalAuthentication) -> isize {
        if how == LocalAuthentication::Biometrics { 1 } else { 2 }
    }
    /// # Safety
    /// With an NSError.
    unsafe fn error(e: &AnyObject) -> AuthenticationError {
        // SAFETY: as the caller says, and all errors have these.
        let (code, words): (isize, Retained<NSString>) = unsafe { (msg_send![e, code], msg_send![e, localizedDescription]) };
        match code {
            -1 => AuthenticationError::Failed,
            -2 | -4 | -9 => AuthenticationError::Cancelled,
            -3 => AuthenticationError::Fallback,
            _ => AuthenticationError::Unavailable(words.to_string()),
        }
    }
    fn check(context: &NSObject, how: LocalAuthentication) -> Result<(), AuthenticationError> {
        let mut why: *mut AnyObject = std::ptr::null_mut();
        // SAFETY: a method of LAContext, which writes an error or nothing to `why`.
        unsafe {
            let can: bool = msg_send![context, canEvaluatePolicy: policy(how), error: &raw mut why];
            match why.as_ref() {
                _ if can => Ok(()),
                Some(e) => Err(error(e)),
                None => Err(AuthenticationError::Unavailable(String::new())),
            }
        }
    }
    pub fn biometry_type() -> BiometryType {
        let context = context();
        let _ = check(&context, LocalAuthentication::Biometrics);
        // SAFETY: a property of LAContext.
        let kind: isize = unsafe { msg_send![&*context, biometryType] };
        match kind {
            1 => BiometryType::TouchId,
            2 => BiometryType::FaceId,
            4 => BiometryType::OpticId,
            _ => BiometryType::None,
        }
    }
    pub fn can_authenticate(how: LocalAuthentication) -> Result<(), AuthenticationError> {
        check(&context(), how)
    }
    pub async fn authenticate(reason: &str, how: LocalAuthentication) -> Result<(), AuthenticationError> {
        let context = context();
        check(&context, how)?;
        let result = with_checked_continuation(|done| {
            let answer = RcBlock::new(move |is_owner: Bool, e: *mut AnyObject| {
                // SAFETY: called with an error or null, on any thread.
                let why = unsafe { e.as_ref().map(|e| error(e)) };
                done.resume(if is_owner.as_bool() { Ok(()) } else { Err(why.unwrap_or(AuthenticationError::Failed)) });
            });
            let reason = NSString::from_str(if reason.trim().is_empty() { "…" } else { reason });
            // SAFETY: a method of LAContext, which copies the block and calls it once.
            let _: () = unsafe { msg_send![&*context, evaluatePolicy: policy(how), localizedReason: &*reason, reply: &*answer] };
        })
        .await;
        drop(context);
        result
    }
}
