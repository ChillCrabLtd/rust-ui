//! Where the device is, in the style of Core Location.
//!
//! ```ignore
//! if Location.request().await.is_allowed() {
//!     let here = current_location().await?;
//! }
//! ```
//!
//! The app's `Cargo.toml` has to say what this is for:
//!
//! ```toml
//! [package.metadata.rustui.info_plist]
//! NSLocationWhenInUseUsageDescription = "To show what is near you"
//! ```

use rustui::prelude::*;

/// Leave to know where the device is while the app is in use. On Android the user
/// can allow only a rough place, which is `PermissionStatus::Limited`.
#[derive(Clone, Copy, Debug)]
pub struct Location;
impl Permission for Location {
    async fn status(&self) -> PermissionStatus {
        system::status()
    }
    async fn request(&self) -> PermissionStatus {
        system::request().await
    }
}

/// A place, and how sure it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocationReading {
    /// Where it is.
    pub coordinate: Coordinate,
    /// The place is within this many metres.
    pub horizontal_accuracy: f64,
    /// In metres above the sea, if it is known.
    pub altitude: Option<f64>,
    /// In metres per second, if it is known.
    pub speed: Option<f64>,
    /// Where to, in degrees from north, if it is known.
    pub course: Option<f64>,
}

/// Finds out once where the device is, to about a hundred metres, which takes a
/// few seconds.
pub async fn current_location() -> Result<LocationReading, String> {
    system::current_location().await
}

/// Follows the device for as long as somebody has it, like
/// `CLLocationUpdate.liveUpdates()`:
///
/// ```ignore
/// #[state_object]
/// place: LocationUpdates,
/// // in body
/// if let Some(here) = self.place.location.get() { .. }
/// ```
///
/// This uses the battery. Ask for [`Location`] first.
#[observable]
pub struct LocationUpdates {
    pub location: Option<LocationReading>,
    /// Why there is none, in the user's language.
    pub error: Option<String>,
    #[observation_ignored]
    system: system::Updates,
}
impl Default for LocationUpdates {
    fn default() -> Self {
        let updates = LocationUpdates(None, None, system::Updates::new());
        updates.system.start(&updates.location, &updates.error);
        updates
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod system {
    use super::*;
    use rustui::state::Observed;

    const MISSING: &str = "Finding places is not available on this platform yet";
    pub struct Updates;
    impl Updates {
        pub fn new() -> Self {
            Updates
        }
        pub fn start(&self, _: &Observed<Option<LocationReading>>, error: &Observed<Option<String>>) {
            error.set(Some(MISSING.into()));
        }
    }
    pub fn status() -> PermissionStatus {
        PermissionStatus::Unavailable
    }
    pub async fn request() -> PermissionStatus {
        eprintln!("rustui: {MISSING}");
        PermissionStatus::Unavailable
    }
    pub async fn current_location() -> Result<LocationReading, String> {
        Err(MISSING.into())
    }
}

#[cfg(target_os = "android")]
mod system {
    use super::*;
    use jni::Env;
    use jni::objects::{JDoubleArray, JObject, JValue};
    use jni::refs::Global;
    use jni::strings::JNIStr;
    use jni::{jni_sig, jni_str};
    use rustui::android_kit::{OnMain, class, closure, has_permission, text, with_activity};
    use rustui::state::Observed;
    use rustui::system::{android_permission_status, request_android_permissions};
    use std::cell::OnceCell;

    const EXACT: &str = "android.permission.ACCESS_FINE_LOCATION";
    const ROUGH: &str = "android.permission.ACCESS_COARSE_LOCATION";

    pub fn status() -> PermissionStatus {
        match android_permission_status(EXACT) {
            PermissionStatus::Denied | PermissionStatus::NotDetermined if has_permission(ROUGH) => PermissionStatus::Limited,
            other => other,
        }
    }
    pub async fn request() -> PermissionStatus {
        if !status().is_allowed() {
            request_android_permissions(&[EXACT, ROUGH]).await;
        }
        status()
    }

    /// Looks for the device until it is dropped.
    struct Search(Global<JObject<'static>>);
    impl Search {
        /// `start` is the method of `Places` that begins.
        fn new(start: &'static JNIStr, hear: impl Fn(Result<LocationReading, String>) + Send + Sync + 'static) -> Option<Self> {
            with_activity(|env, activity| {
                let hear = closure(env, move |env, method, arguments| {
                    hear(if method == "found" { Ok(read(env, &arguments[0])?) } else { Err(words(env, &arguments[0])?) });
                    Ok(JObject::null())
                })?;
                let class = class(env, "dev.rustui.location.Places")?;
                let signature = jni_sig!("(Landroid/content/Context;Ldev/rustui/Closure;)Ljava/lang/Runnable;");
                let stop = env.call_static_method(&class, start, signature, &[JValue::Object(activity), JValue::Object(&hear)])?.l()?;
                Ok(Search(env.new_global_ref(&stop)?))
            })
        }
    }
    impl Drop for Search {
        fn drop(&mut self) {
            with_activity(|env, _| {
                env.call_method(&self.0, jni_str!("run"), jni_sig!("()V"), &[])?;
                Ok(())
            });
        }
    }
    fn words(env: &mut Env, object: &JObject) -> jni::errors::Result<String> {
        let object = env.new_local_ref(object)?;
        text(env, object)
    }
    /// The six numbers that `Places` tells, of which those that are not known are
    /// not numbers.
    fn read(env: &mut Env, numbers: &JObject) -> jni::errors::Result<LocationReading> {
        let numbers = env.new_local_ref(numbers)?;
        let numbers = env.cast_local::<JDoubleArray>(numbers)?;
        let mut six = [0.0; 6];
        numbers.get_region(env, 0, &mut six)?;
        let [latitude, longitude, horizontal_accuracy, altitude, speed, course] = six;
        let known = |v: f64| Some(v).filter(|v| !v.is_nan());
        Ok(LocationReading {
            coordinate: Coordinate(latitude, longitude),
            horizontal_accuracy,
            altitude: known(altitude),
            speed: known(speed),
            course: known(course),
        })
    }

    const REFUSED: &str = "The app may not know where this device is";
    pub async fn current_location() -> Result<LocationReading, String> {
        if !status().is_allowed() {
            return Err(REFUSED.into());
        }
        let mut search = None;
        let result = with_checked_continuation(|done| {
            let failed = done.clone();
            search = Search::new(jni_str!("once"), move |news| done.resume(news));
            if search.is_none() {
                failed.resume(Err("The place could not be found".into()));
            }
        });
        let result = result.await;
        drop(search);
        result
    }

    pub struct Updates(OnceCell<Search>);
    impl Updates {
        pub fn new() -> Self {
            Updates(OnceCell::new())
        }
        pub fn start(&self, location: &Observed<Option<LocationReading>>, error: &Observed<Option<String>>) {
            if !status().is_allowed() {
                return error.set(Some(REFUSED.into()));
            }
            let fields = OnMain::new((location.clone(), error.clone()));
            let search = Search::new(jni_str!("follow"), move |news| {
                fields.with(move |(location, error)| match news {
                    Ok(place) => {
                        location.set(Some(place));
                        error.set(None);
                    }
                    Err(why) => error.set(Some(why)),
                });
            });
            if let Some(search) = search {
                let _ = self.0.set(search);
            }
        }
    }
}

#[cfg(target_os = "ios")]
mod system {
    use super::*;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
    use objc2::{DefinedClass, Encode, Encoding, MainThreadMarker, MainThreadOnly, class, define_class, msg_send};
    use objc2_foundation::{NSArray, NSString};
    use rustui::state::Observed;
    use rustui::task::Continuation;
    use std::cell::{OnceCell, RefCell};

    #[link(name = "CoreLocation", kind = "framework")]
    unsafe extern "C" {}

    /// `CLLocationCoordinate2D`
    #[repr(C)]
    struct Spot {
        latitude: f64,
        longitude: f64,
    }
    // SAFETY: the struct as CoreLocation declares it.
    unsafe impl Encode for Spot {
        const ENCODING: Encoding = Encoding::Struct("CLLocationCoordinate2D", &[f64::ENCODING, f64::ENCODING]);
    }

    /// A CLLocationManager, and who hears from it.
    struct Manager {
        system: Retained<NSObject>,
        _delegate: Retained<Delegate>,
    }
    type Hear = Box<dyn Fn(News)>;
    enum News {
        Place(LocationReading),
        Failed(String),
        Allowed(PermissionStatus),
    }
    impl Manager {
        fn new(hear: impl Fn(News) + 'static) -> Self {
            let mtm = MainThreadMarker::new().expect("places are found from the main thread");
            // SAFETY: called on the main thread. The manager does not keep its delegate,
            // which lives as long as this does.
            unsafe {
                let system: Retained<NSObject> = msg_send![class!(CLLocationManager), new];
                let delegate = Delegate::alloc(mtm).set_ivars(Box::new(hear));
                let delegate: Retained<Delegate> = msg_send![super(delegate), init];
                let _: () = msg_send![&*system, setDelegate: &*delegate];
                Manager { system, _delegate: delegate }
            }
        }
        fn status(&self) -> PermissionStatus {
            // SAFETY: a property of the manager.
            let status: i32 = unsafe { msg_send![&*self.system, authorizationStatus] };
            match status {
                0 => PermissionStatus::NotDetermined,
                1 => PermissionStatus::Restricted,
                2 => PermissionStatus::Denied,
                _ => PermissionStatus::Authorized,
            }
        }
    }
    impl Drop for Manager {
        fn drop(&mut self) {
            // SAFETY: a method without arguments, and a property that can be null.
            unsafe {
                let _: () = msg_send![&*self.system, stopUpdatingLocation];
                let _: () = msg_send![&*self.system, setDelegate: None::<&NSObject>];
            }
        }
    }

    pub fn status() -> PermissionStatus {
        Manager::new(|_| {}).status()
    }
    pub async fn request() -> PermissionStatus {
        let waiting: std::rc::Rc<RefCell<Option<Continuation<PermissionStatus>>>> = Default::default();
        let asked = waiting.clone();
        let manager = Manager::new(move |news| {
            if let News::Allowed(status) = news
                && status != PermissionStatus::NotDetermined
                && let Some(done) = asked.borrow().as_ref()
            {
                done.resume(status);
            }
        });
        let known = manager.status();
        if known != PermissionStatus::NotDetermined {
            return known;
        }
        with_checked_continuation(|done| {
            waiting.replace(Some(done));
            // SAFETY: a method without arguments.
            unsafe { msg_send![&*manager.system, requestWhenInUseAuthorization] }
        })
        .await
    }
    pub async fn current_location() -> Result<LocationReading, String> {
        let manager = OnceCell::new();
        let result = with_checked_continuation(|done| {
            let new = Manager::new(move |news| match news {
                News::Place(place) => done.resume(Ok(place)),
                News::Failed(why) => done.resume(Err(why)),
                News::Allowed(_) => {}
            });
            const HUNDRED_METERS: f64 = 100.0;
            // SAFETY: a property that is a double, and a method without arguments.
            unsafe {
                let _: () = msg_send![&*new.system, setDesiredAccuracy: HUNDRED_METERS];
                let _: () = msg_send![&*new.system, requestLocation];
            }
            let _ = manager.set(new);
        });
        result.await
    }

    pub struct Updates(OnceCell<Manager>);
    impl Updates {
        pub fn new() -> Self {
            Updates(OnceCell::new())
        }
        pub fn start(&self, location: &Observed<Option<LocationReading>>, error: &Observed<Option<String>>) {
            let (location, error) = (location.clone(), error.clone());
            let manager = Manager::new(move |news| match news {
                News::Place(place) => {
                    location.set(Some(place));
                    error.set(None);
                }
                News::Failed(why) => error.set(Some(why)),
                News::Allowed(_) => {}
            });
            // SAFETY: a method without arguments.
            unsafe { msg_send![&*manager.system, startUpdatingLocation] }
            let _ = self.0.set(manager);
        }
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RustUILocationDelegate"]
        #[ivars = Hear]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        impl Delegate {
            #[unsafe(method(locationManager:didUpdateLocations:))]
            fn found(&self, _: &AnyObject, places: &NSArray<AnyObject>) {
                if let Some(place) = places.lastObject() {
                    self.ivars()(News::Place(read(&place)));
                }
            }
            #[unsafe(method(locationManager:didFailWithError:))]
            fn failed(&self, _: &AnyObject, error: &AnyObject) {
                // SAFETY: called with an NSError, and all of those have these.
                let (code, words): (isize, Retained<NSString>) = unsafe { (msg_send![error, code], msg_send![error, localizedDescription]) };
                if code != 0 {
                    self.ivars()(News::Failed(words.to_string()));
                }
            }
            #[unsafe(method(locationManagerDidChangeAuthorization:))]
            fn allowed(&self, manager: &AnyObject) {
                // SAFETY: called with the manager.
                let status: i32 = unsafe { msg_send![manager, authorizationStatus] };
                self.ivars()(News::Allowed(match status {
                    0 => PermissionStatus::NotDetermined,
                    1 => PermissionStatus::Restricted,
                    2 => PermissionStatus::Denied,
                    _ => PermissionStatus::Authorized,
                }));
            }
        }
    );
    /// What a CLLocation says. Numbers below zero mean that it does not know.
    fn read(place: &AnyObject) -> LocationReading {
        let known = |v: f64| (v >= 0.0).then_some(v);
        // SAFETY: called with a CLLocation, which has these.
        unsafe {
            let at: Spot = msg_send![place, coordinate];
            let vertical: f64 = msg_send![place, verticalAccuracy];
            let altitude: f64 = msg_send![place, altitude];
            LocationReading {
                coordinate: Coordinate(at.latitude, at.longitude),
                horizontal_accuracy: msg_send![place, horizontalAccuracy],
                altitude: (vertical > 0.0).then_some(altitude),
                speed: known(msg_send![place, speed]),
                course: known(msg_send![place, course]),
            }
        }
    }
}
