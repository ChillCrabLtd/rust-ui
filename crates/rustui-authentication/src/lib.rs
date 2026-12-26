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
/// What the device can recognise its owner by.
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
/// passcode; Face ID shows the one in `Cargo.toml`.
pub async fn authenticate(reason: &str, how: LocalAuthentication) -> Result<(), AuthenticationError> {
    system::authenticate(reason, how).await
}

#[cfg(not(target_os = "ios"))]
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
        // Known once it was checked.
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
        // It takes the question back when it is dropped, so it has to stay.
        let context = context();
        check(&context, how)?;
        let result = with_checked_continuation(|done| {
            let answer = RcBlock::new(move |is_owner: Bool, e: *mut AnyObject| {
                // SAFETY: called with an error or null, on any thread.
                let why = unsafe { e.as_ref().map(|e| error(e)) };
                done.resume(if is_owner.as_bool() { Ok(()) } else { Err(why.unwrap_or(AuthenticationError::Failed)) });
            });
            // iOS throws an exception for an empty reason.
            let reason = NSString::from_str(if reason.trim().is_empty() { "…" } else { reason });
            // SAFETY: a method of LAContext, which copies the block and calls it once.
            let _: () = unsafe { msg_send![&*context, evaluatePolicy: policy(how), localizedReason: &*reason, reply: &*answer] };
        })
        .await;
        drop(context);
        result
    }
}
