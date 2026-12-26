//! Secrets, such as the token of a signed-in user.

use std::collections::BTreeMap;
use std::sync::Mutex;

/// Those of tests and snapshots, by service and name.
static MEMORY: Mutex<BTreeMap<(String, String), Vec<u8>>> = Mutex::new(BTreeMap::new());

/// Keeps short secrets where other apps cannot read them, encrypted by the system.
/// They stay when the app is deleted and installed again.
///
/// ```ignore
/// Keychain::shared().set("token", &token)?;
/// let token = Keychain::shared().get("token")?;
/// ```
#[derive(Clone, Debug)]
pub struct Keychain {
    service: String,
    accessible: KeychainAccessibility,
}
/// When a secret can be read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeychainAccessibility {
    /// While the device is unlocked.
    #[default]
    WhenUnlocked,
    /// From when it was unlocked once, for work in the background.
    AfterFirstUnlock,
    /// While it is unlocked, and never on another device.
    WhenUnlockedThisDeviceOnly,
    /// The same, and only while the device has a passcode. The secret is lost when
    /// that is turned off.
    WhenPasscodeSetThisDeviceOnly,
}
impl Keychain {
    /// The app's own.
    pub fn shared() -> Self {
        // On a Mac all apps share one keychain; on a phone each has its own.
        let program = std::env::current_exe().ok().filter(|_| cfg!(target_os = "macos"));
        let name = program.as_deref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
        Keychain::new(name.unwrap_or("rustui".into()))
    }
    /// Keeps secrets apart from those of other names.
    pub fn new(service: impl Into<String>) -> Self {
        Keychain { service: service.into(), accessible: KeychainAccessibility::default() }
    }
    /// For the secrets that this one keeps from now on.
    pub fn accessibility(mut self, accessible: KeychainAccessibility) -> Self {
        self.accessible = accessible;
        self
    }
    /// Keeps some text under a name.
    pub fn set(&self, name: &str, secret: &str) -> Result<(), String> {
        self.set_data(name, secret.as_bytes())
    }
    /// Keeps bytes under a name, instead of what was there.
    pub fn set_data(&self, name: &str, secret: &[u8]) -> Result<(), String> {
        if crate::platform::is_live() {
            return self.keep(name, secret);
        }
        MEMORY.lock().unwrap_or_else(|e| e.into_inner()).insert((self.service.clone(), name.into()), secret.into());
        Ok(())
    }
    /// The bytes that are kept under a name, or `None` if there are none.
    pub fn data(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        if crate::platform::is_live() {
            return self.find(name);
        }
        Ok(MEMORY.lock().unwrap_or_else(|e| e.into_inner()).get(&(self.service.clone(), name.into())).cloned())
    }
    /// Forgets a secret, if there is one.
    pub fn remove(&self, name: &str) -> Result<(), String> {
        if crate::platform::is_live() {
            return self.forget(name);
        }
        MEMORY.lock().unwrap_or_else(|e| e.into_inner()).remove(&(self.service.clone(), name.into()));
        Ok(())
    }
    /// `None` if there is nothing under this name.
    pub fn get(&self, name: &str) -> Result<Option<String>, String> {
        self.data(name)?.map(|d| String::from_utf8(d).map_err(|e| e.to_string())).transpose()
    }
}

#[cfg(not(target_vendor = "apple"))]
impl Keychain {
    fn keep(&self, _: &str, _: &[u8]) -> Result<(), String> {
        Err(super::missing("Keeping secrets is"))
    }
    fn find(&self, _: &str) -> Result<Option<Vec<u8>>, String> {
        Err(super::missing("Keeping secrets is"))
    }
    fn forget(&self, _: &str) -> Result<(), String> {
        Err(super::missing("Keeping secrets is"))
    }
}

#[cfg(target_vendor = "apple")]
mod apple {
    use super::{Keychain, KeychainAccessibility};
    use crate::system::apple::text;
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSData, NSMutableDictionary, NSNumber, NSString};
    use std::ptr::null_mut;

    // CFString and CFDictionary are NSString and NSDictionary.
    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        static kSecClass: &'static NSString;
        static kSecClassGenericPassword: &'static NSString;
        static kSecAttrService: &'static NSString;
        static kSecAttrAccount: &'static NSString;
        static kSecAttrAccessible: &'static NSString;
        static kSecAttrAccessibleWhenUnlocked: &'static NSString;
        static kSecAttrAccessibleAfterFirstUnlock: &'static NSString;
        static kSecAttrAccessibleWhenUnlockedThisDeviceOnly: &'static NSString;
        static kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly: &'static NSString;
        static kSecValueData: &'static NSString;
        static kSecReturnData: &'static NSString;
        fn SecItemAdd(attributes: *const AnyObject, result: *mut *mut AnyObject) -> i32;
        fn SecItemUpdate(query: *const AnyObject, changes: *const AnyObject) -> i32;
        fn SecItemCopyMatching(query: *const AnyObject, result: *mut *mut AnyObject) -> i32;
        fn SecItemDelete(query: *const AnyObject) -> i32;
        fn SecCopyErrorMessageString(status: i32, reserved: *mut AnyObject) -> *mut NSString;
    }
    const NOT_FOUND: i32 = -25300;

    type Dictionary = Retained<NSMutableDictionary<NSString, AnyObject>>;
    fn put(d: &Dictionary, key: &NSString, value: &AnyObject) {
        // SAFETY: a string is a key that can be copied, and the value an object.
        unsafe { msg_send![&**d, setObject: value, forKey: key] }
    }
    fn checked(status: i32) -> Result<(), String> {
        if status == 0 {
            return Ok(());
        }
        // SAFETY: returns a string that belongs to the caller, or null.
        let words = unsafe { Retained::from_raw(SecCopyErrorMessageString(status, null_mut())) };
        Err(words.map_or_else(|| format!("The keychain failed with {status}"), |w| w.to_string()))
    }

    impl Keychain {
        fn query(&self, name: &str) -> Dictionary {
            let d: Dictionary = NSMutableDictionary::new();
            // SAFETY: constants of the Security framework.
            unsafe {
                put(&d, kSecClass, kSecClassGenericPassword);
                put(&d, kSecAttrService, &text(&self.service));
                put(&d, kSecAttrAccount, &text(name));
            }
            d
        }
        pub(super) fn keep(&self, name: &str, secret: &[u8]) -> Result<(), String> {
            let new: Dictionary = NSMutableDictionary::new();
            // SAFETY: as above; the functions read the dictionaries.
            unsafe {
                let accessible = match self.accessible {
                    KeychainAccessibility::WhenUnlocked => kSecAttrAccessibleWhenUnlocked,
                    KeychainAccessibility::AfterFirstUnlock => kSecAttrAccessibleAfterFirstUnlock,
                    KeychainAccessibility::WhenUnlockedThisDeviceOnly => kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
                    KeychainAccessibility::WhenPasscodeSetThisDeviceOnly => kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly,
                };
                put(&new, kSecValueData, &NSData::with_bytes(secret));
                put(&new, kSecAttrAccessible, accessible);
                let query = self.query(name);
                let status = SecItemUpdate(Retained::as_ptr(&query).cast(), Retained::as_ptr(&new).cast());
                if status != NOT_FOUND {
                    return checked(status);
                }
                put(&query, kSecValueData, &NSData::with_bytes(secret));
                put(&query, kSecAttrAccessible, accessible);
                checked(SecItemAdd(Retained::as_ptr(&query).cast(), null_mut()))
            }
        }
        pub(super) fn find(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
            let query = self.query(name);
            let mut found = null_mut::<AnyObject>();
            // SAFETY: asks for data, which then belongs to the caller.
            unsafe {
                put(&query, kSecReturnData, &NSNumber::new_bool(true));
                let status = SecItemCopyMatching(Retained::as_ptr(&query).cast(), &raw mut found);
                if status == NOT_FOUND {
                    return Ok(None);
                }
                checked(status)?;
                Ok(Retained::from_raw(found.cast::<NSData>()).map(|d| d.to_vec()))
            }
        }
        pub(super) fn forget(&self, name: &str) -> Result<(), String> {
            // SAFETY: reads the dictionary.
            let status = unsafe { SecItemDelete(Retained::as_ptr(&self.query(name)).cast()) };
            if status == NOT_FOUND { Ok(()) } else { checked(status) }
        }
    }
}
