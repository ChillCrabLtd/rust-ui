//! Values that outlive the app: settings, and what a screen looked like.

use crate::state::{Binding, Observed};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// What can be kept.
#[derive(Clone, Debug, PartialEq)]
pub enum StoredValue {
    Bool(bool),
    Int(i64),
    Double(f64),
    String(String),
    Data(Vec<u8>),
    List(Vec<StoredValue>),
}

/// A type that `#[app_storage]` and `#[scene_storage]` can keep: `bool`, whole
/// numbers, `f64`, `String`, an `Option` or a `Vec` of these, and your own:
///
/// ```ignore
/// impl AppStorageValue for Theme {
///     fn store(&self) -> Option<StoredValue> { Some(StoredValue::Int(*self as i64)) }
///     fn restore(value: &StoredValue) -> Option<Self> { i64::restore(value).and_then(Theme::from_number) }
/// }
/// ```
pub trait AppStorageValue: Clone + 'static {
    /// `None` keeps nothing, so that the default is used next time.
    fn store(&self) -> Option<StoredValue>;
    /// `None` for what cannot be such a value.
    fn restore(value: &StoredValue) -> Option<Self>;
    /// How a `Vec` is kept. Bytes are not a list of numbers.
    #[doc(hidden)]
    fn store_all(all: &[Self]) -> Option<StoredValue> {
        all.iter().map(Self::store).collect::<Option<_>>().map(StoredValue::List)
    }
    /// All of them, or none if one cannot be read: a path with a gap leads
    /// somewhere else.
    #[doc(hidden)]
    fn restore_all(value: &StoredValue) -> Option<Vec<Self>> {
        if let StoredValue::List(all) = value { all.iter().map(Self::restore).collect() } else { None }
    }
}
macro_rules! stored {
    ($($ty:ty: $this:ident => $to:expr, $($from:pat => $out:expr),+;)*) => {$(
        impl AppStorageValue for $ty {
            fn store(&self) -> Option<StoredValue> {
                let $this = self;
                Some($to)
            }
            fn restore(value: &StoredValue) -> Option<Self> {
                match value {
                    $($from => $out,)+
                    #[allow(unreachable_patterns)]
                    _ => None,
                }
            }
        }
    )*};
}
macro_rules! stored_numbers {
    ($($ty:ty),*) => {
        stored! {$(
            $ty: v => StoredValue::Int(*v as i64), StoredValue::Int(v) => (*v).try_into().ok(), StoredValue::Double(v) => (v.fract() == 0.0).then_some(*v as $ty);
        )*}
    };
}
stored_numbers!(i8, i16, i32, i64, isize, u16, u32, u64, usize);
impl AppStorageValue for u8 {
    fn store(&self) -> Option<StoredValue> {
        Some(StoredValue::Int((*self).into()))
    }
    fn restore(value: &StoredValue) -> Option<Self> {
        i64::restore(value)?.try_into().ok()
    }
    fn store_all(all: &[u8]) -> Option<StoredValue> {
        Some(StoredValue::Data(all.into()))
    }
    fn restore_all(value: &StoredValue) -> Option<Vec<u8>> {
        match value {
            StoredValue::Data(all) => Some(all.clone()),
            StoredValue::List(all) => all.iter().map(u8::restore).collect(),
            _ => None,
        }
    }
}
impl<T: AppStorageValue> AppStorageValue for Vec<T> {
    fn store(&self) -> Option<StoredValue> {
        T::store_all(self)
    }
    fn restore(value: &StoredValue) -> Option<Self> {
        T::restore_all(value)
    }
}
stored! {
    bool: v => StoredValue::Bool(*v), StoredValue::Bool(v) => Some(*v), StoredValue::Int(v) => Some(*v != 0);
    f64: v => StoredValue::Double(*v), StoredValue::Double(v) => Some(*v), StoredValue::Int(v) => Some(*v as f64);
    f32: v => StoredValue::Double(f64::from(*v)), StoredValue::Double(v) => Some(*v as f32), StoredValue::Int(v) => Some(*v as f32);
    String: v => StoredValue::String(v.clone()), StoredValue::String(v) => Some(v.clone());
}
impl<T: AppStorageValue> AppStorageValue for Option<T> {
    fn store(&self) -> Option<StoredValue> {
        self.as_ref().and_then(T::store)
    }
    fn restore(value: &StoredValue) -> Option<Self> {
        T::restore(value).map(Some)
    }
}

/// Where values are kept by name. The shell brings those of the system.
pub trait KeyValueStore {
    /// The value that is kept under a key.
    fn get(&self, key: &str) -> Option<StoredValue>;
    /// Keeps a value, or forgets the key.
    fn set(&self, key: &str, value: Option<&StoredValue>);
}
/// Used until there is another one, and in tests: forgets everything in the end.
#[derive(Default)]
pub struct MemoryStore(RefCell<BTreeMap<String, StoredValue>>);
impl KeyValueStore for MemoryStore {
    /// The value that is kept under a key.
    fn get(&self, key: &str) -> Option<StoredValue> {
        self.0.borrow().get(key).cloned()
    }
    fn set(&self, key: &str, value: Option<&StoredValue>) {
        match value {
            Some(value) => self.0.borrow_mut().insert(key.into(), value.clone()),
            None => self.0.borrow_mut().remove(key),
        };
    }
}

/// Who a value belongs to.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    /// The app, on this device.
    App,
    /// The window it is in, until that is closed.
    Scene,
}
type Slot = Observed<Option<StoredValue>>;
struct Stores {
    app: Rc<dyn KeyValueStore>,
    scene: Rc<dyn KeyValueStore>,
    /// Values that views use, which share them.
    known: BTreeMap<(Place, Rc<str>), Slot>,
}
impl Stores {
    fn at(&self, place: Place) -> Rc<dyn KeyValueStore> {
        if place == Place::App { self.app.clone() } else { self.scene.clone() }
    }
}
thread_local! {
    static STORES: RefCell<Stores> = RefCell::new(Stores { app: Rc::<MemoryStore>::default(), scene: Rc::<MemoryStore>::default(), known: BTreeMap::new() });
}
/// Sets where `#[app_storage]` keeps values. Call it from the main thread, before
/// there are views.
pub fn set_app_store(store: impl KeyValueStore + 'static) {
    STORES.with_borrow_mut(|s| s.app = Rc::new(store));
}
/// The same for `#[scene_storage]`.
pub fn set_scene_store(store: impl KeyValueStore + 'static) {
    STORES.with_borrow_mut(|s| s.scene = Rc::new(store));
}
/// Reads everything again, as someone else may have changed it.
pub fn reload() {
    let known: Vec<_> = STORES.with_borrow(|s| s.known.iter().map(|((place, key), slot)| (s.at(*place), key.clone(), slot.clone())).collect());
    for (store, key, slot) in known {
        slot.set(store.get(&key));
    }
}

/// A value kept under a key, like SwiftUI's `@AppStorage` and `@SceneStorage`.
/// Views that use the same key share it.
///
/// Declare it with `#[app_storage("name", "Nobody")] name: String`, and use it
/// like state. Without a default it is what `Default` says.
pub struct AppStorage<T: 'static> {
    place: Place,
    key: Rc<str>,
    default: T,
    slot: Slot,
}
impl<T: Clone> Clone for AppStorage<T> {
    fn clone(&self) -> Self {
        AppStorage { place: self.place, key: self.key.clone(), default: self.default.clone(), slot: self.slot.clone() }
    }
}
impl<T: AppStorageValue> AppStorage<T> {
    #[doc(hidden)]
    pub fn new(place: Place, key: &str, default: T) -> Self {
        let key: Rc<str> = key.into();
        let slot = STORES.with_borrow_mut(|s| {
            let store = s.at(place);
            s.known.entry((place, key.clone())).or_insert_with(|| Observed::comparing(store.get(&key), Some(PartialEq::eq))).clone()
        });
        AppStorage { place, key, default, slot }
    }
    /// The value, or the default if none is kept.
    pub fn get(&self) -> T {
        self.slot.with(|v| v.as_ref().and_then(T::restore)).unwrap_or_else(|| self.default.clone())
    }
    /// Reads the value in place.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.get())
    }
    /// Keeps another value, and runs the views that read it again.
    pub fn set(&self, value: impl Into<T>) {
        let value = value.into().store();
        if self.slot.peek(|v| *v != value) {
            STORES.with_borrow(|s| s.at(self.place)).set(&self.key, value.as_ref());
            self.slot.set(value);
        }
    }
    /// Changes the value in place, and keeps it.
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let mut value = self.get();
        let result = f(&mut value);
        self.set(value);
        result
    }
    /// A two-way connection to this value, equivalent to `$value`.
    pub fn binding(&self) -> Binding<T> {
        let (read, write) = (self.clone(), self.clone());
        Binding::new(move || read.get(), move |v| write.set(v)).leading_to(&("stored", self.place, &self.key))
    }
    #[doc(hidden)]
    pub fn __field<U: Clone + 'static>(&self, get: fn(&T) -> &U, get_mut: fn(&mut T) -> &mut U) -> Binding<U> {
        self.binding().__field(get, get_mut)
    }
}
impl AppStorage<bool> {
    /// Turns true into false and back.
    pub fn toggle(&self) {
        self.update(|v| *v = !*v);
    }
}
impl<T: AppStorageValue> From<AppStorage<T>> for Binding<T> {
    fn from(value: AppStorage<T>) -> Self {
        value.binding()
    }
}
