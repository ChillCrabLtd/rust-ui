//! Calling Java on Android, for the crates that connect apps to the system.
//!
//! Two threads matter. Java's views and most of its objects belong to the UI
//! thread, see [`on_ui_thread`]; everything of RustUI, such as its state, belongs
//! to the main thread of the app, see [`on_main_thread`]. Values that go from one
//! to the other have to be `Send`.

use crate::geometry::{Proposal, Size};
use crate::task::with_checked_continuation;
use crate::view::View;
use crate::views::{Native, NativeEnv, NativeHandle, NativeView};
use jni::errors::Result;
use jni::objects::{JClass, JClassLoader, JIntArray, JObject, JObjectArray, JString, JThrowable, JValue};
use jni::refs::Global;
use jni::strings::JNIString;
use jni::{Env, JavaVM, NativeMethod, jni_sig, jni_str, native_method};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub use jni;

/// What the shell knows about the app.
struct App {
    vm: JavaVM,
    activity: Global<JObject<'static>>,
    loader: Global<JClassLoader<'static>>,
}
static APP: OnceLock<App> = OnceLock::new();

/// Remembers the activity, and lets closures be called from Java.
///
/// # Safety
/// With the pointers of the running app to its Java machine and its activity.
#[doc(hidden)]
pub unsafe fn connect(vm: *mut std::ffi::c_void, activity: *mut std::ffi::c_void) {
    // SAFETY: as the caller says.
    let vm = unsafe { JavaVM::from_raw(vm.cast()) };
    let machine = vm.clone();
    let made = machine.attach_current_thread(|env| -> Result<()> {
        // SAFETY: a reference that the caller keeps. It is not deleted here, as
        // `JObject` does nothing when it is dropped.
        let activity = unsafe { JObject::from_raw(env, activity.cast()) };
        let activity = env.new_global_ref(&activity)?;
        let own = env.get_object_class(&activity)?;
        let loader = env.call_method(&own, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?.l()?;
        let loader = env.cast_local::<JClassLoader>(loader)?;
        let loader = env.new_global_ref(&loader)?;
        let _ = APP.set(App { vm, activity, loader });
        const METHODS: [NativeMethod; 2] = [
            native_method! { static fn call(closure: jlong, method: JString, arguments: JObject[]) -> JObject, fn = closures::call },
            native_method! { static fn free(closure: jlong), fn = closures::free },
        ];
        let class = class(env, "dev.rustui.Native")?;
        // SAFETY: the class has these static methods, whose types the macro checks.
        unsafe { env.register_native_methods(&class, &METHODS) }
    });
    made.expect("the app contains the Java of rustui-shell; build it with cargo rustui");
}

/// Calls Java from any thread, with the activity of the app. If that throws, the
/// error is printed, and there is no result.
pub fn with_activity<R>(f: impl FnOnce(&mut Env, &JObject) -> Result<R>) -> Option<R> {
    APP.get()?;
    try_with_activity(f).inspect_err(|why| eprintln!("rustui: Java failed: {why}")).ok()
}
/// The same for those who tell the user what went wrong, in the words of the
/// exception.
pub fn try_with_activity<R>(f: impl FnOnce(&mut Env, &JObject) -> Result<R>) -> std::result::Result<R, String> {
    let app = APP.get().ok_or("The app has no window")?;
    let result = app.vm.attach_current_thread(|env| -> Result<std::result::Result<R, String>> {
        let result = f(env, app.activity.as_ref());
        Ok(result.map_err(|e| reason(env, &e)))
    });
    result.unwrap_or_else(|e| Err(e.to_string()))
}
/// Prints what went wrong, and lets Java go on.
fn report<R>(env: &mut Env, result: Result<R>) -> Option<R> {
    result.map_err(|e| eprintln!("rustui: Java failed: {}", reason(env, &e))).ok()
}
/// What was thrown, which Java forgets with this.
fn reason(env: &mut Env, error: &jni::errors::Error) -> String {
    let Some(thrown) = env.exception_occurred() else { return error.to_string() };
    env.exception_clear();
    let words = describe(env, &thrown).unwrap_or_else(|_| error.to_string());
    env.exception_clear();
    words
}
fn describe(env: &mut Env, thrown: &JThrowable) -> Result<String> {
    let words = env.call_method(thrown, jni_str!("getLocalizedMessage"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
    if !words.is_null() {
        return text(env, words);
    }
    let words = env.call_method(thrown, jni_str!("toString"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
    text(env, words)
}

/// Runs something on the thread that Java's views live on, soon. Do not wait for it
/// on the main thread: Android has the UI thread wait for that one at times.
pub fn on_ui_thread(f: impl FnOnce(&mut Env, &JObject) -> Result<()> + Send + 'static) {
    let f = Mutex::new(Some(f));
    with_activity(|env, activity| {
        let run = closure(env, move |env, _, _| {
            let f = f.lock().ok().and_then(|mut f| f.take());
            if let (Some(f), Some(app)) = (f, APP.get()) {
                f(env, app.activity.as_ref())?;
            }
            Ok(JObject::null())
        })?;
        env.call_method(activity, jni_str!("runOnUiThread"), jni_sig!("(Ljava/lang/Runnable;)V"), &[JValue::Object(&run)])?;
        Ok(())
    });
}
/// Runs something on the main thread of the app, where its state lives, soon.
pub fn on_main_thread(f: impl FnOnce() + Send + 'static) {
    crate::task::run_on_main(f);
}
/// Something that belongs to the main thread, such as state, for closures that run
/// on another one: they can carry it, and have the main thread do something with it.
///
/// ```ignore
/// let place = OnMain::new(self.place.clone());
/// let listener = implement(env, "..", move |env, _, arguments| {
///     let new = read(env, &arguments[0])?;
///     place.with(move |place| place.set(new));
///     Ok(JObject::null())
/// })?;
/// ```
pub struct OnMain<T: 'static>(Arc<Kept>, std::marker::PhantomData<fn(T)>);
/// The number of a value, which is dropped on the main thread after the last copy.
struct Kept(u64);
thread_local! {
    static KEPT: RefCell<HashMap<u64, Rc<dyn Any>>> = RefCell::default();
}
impl<T> OnMain<T> {
    /// Call it from the main thread.
    pub fn new(value: T) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        KEPT.with_borrow_mut(|k| k.insert(id, Rc::new(value)));
        OnMain(Arc::new(Kept(id)), std::marker::PhantomData)
    }
    /// Has the main thread do something with the value, soon.
    pub fn with(&self, f: impl FnOnce(&T) + Send + 'static) {
        let kept = self.0.clone();
        on_main_thread(move || {
            let value = KEPT.with_borrow(|k| k.get(&kept.0).cloned());
            if let Some(value) = value.as_deref().and_then(<dyn Any>::downcast_ref) {
                f(value);
            }
        });
    }
}
impl<T> OnMain<Cell<Option<T>>> {
    /// Hands the value to `f` the first time, for closures that run once.
    pub fn take(&self, f: impl FnOnce(T) + Send + 'static) {
        self.with(|value| {
            if let Some(value) = value.take() {
                f(value);
            }
        });
    }
}
impl<T> Clone for OnMain<T> {
    fn clone(&self) -> Self {
        OnMain(self.0.clone(), std::marker::PhantomData)
    }
}
impl Drop for Kept {
    fn drop(&mut self) {
        let id = self.0;
        on_main_thread(move || {
            let gone = KEPT.with_borrow_mut(|k| k.remove(&id));
            drop(gone);
        });
    }
}
/// A class of the app or of Android, such as `"dev.rustui.Screen"`.
pub fn class<'l>(env: &mut Env<'l>, name: &str) -> Result<JClass<'l>> {
    let app = APP.get().ok_or(jni::errors::Error::NullPtr("the activity"))?;
    let name = env.new_string(name)?;
    let found = env.call_method(&app.loader, jni_str!("loadClass"), jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"), &[JValue::Object(&name)])?.l()?;
    env.cast_local::<JClass>(found)
}
/// The text of a `String`, or of anything else as `toString` writes it. Empty for
/// null.
pub fn text(env: &mut Env, object: JObject) -> Result<String> {
    if object.is_null() {
        return Ok(String::new());
    }
    let words = env.call_method(&object, jni_str!("toString"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
    env.cast_local::<JString>(words)?.try_to_string(env)
}
/// An array of texts.
pub fn strings<'l>(env: &mut Env<'l>, all: &[impl AsRef<str>]) -> Result<JObjectArray<'l, JString<'l>>> {
    let array = JObjectArray::<JString>::new(env, all.len(), JString::null())?;
    for (i, one) in all.iter().enumerate() {
        let one = env.new_string(one)?;
        array.set_element(env, i, &one)?;
        env.delete_local_ref(one);
    }
    Ok(array)
}
/// The texts in a `String[]`. Those that are null are empty.
pub fn read_strings(env: &mut Env, array: &JObject) -> Result<Vec<String>> {
    let array = env.new_local_ref(array)?;
    let array = env.cast_local::<JObjectArray<JString>>(array)?;
    let mut all = Vec::new();
    for i in 0..array.len(env)? {
        let one = array.get_element(env, i)?;
        all.push(text(env, one.into())?);
    }
    Ok(all)
}
/// Android's version, such as 36.
pub fn api_level() -> i32 {
    static LEVEL: OnceLock<i32> = OnceLock::new();
    *LEVEL.get_or_init(|| {
        with_activity(|env, _| {
            let class = env.find_class(jni_str!("android/os/Build$VERSION"))?;
            env.get_static_field(&class, jni_str!("SDK_INT"), jni_sig!("I"))?.i()
        })
        .unwrap_or(26)
    })
}

/// Something of the system that apps get by its name, such as `"vibrator"`.
pub fn system_service<'l>(env: &mut Env<'l>, activity: &JObject, name: &str) -> Result<JObject<'l>> {
    let name = env.new_string(name)?;
    env.call_method(activity, jni_str!("getSystemService"), jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"), &[JValue::Object(&name)])?.l()
}

/// An object that implements interfaces of Java, whose names have spaces between
/// them. The closure gets the name of the method that was called and its
/// arguments, with numbers and the like as objects.
///
/// ```ignore
/// let listener = implement(env, "android.location.LocationListener", |env, method, arguments| {
///     if method == "onLocationChanged" { .. }
///     Ok(JObject::null())
/// })?;
/// ```
pub fn implement<'l>(env: &mut Env<'l>, interfaces: &str, f: impl JavaClosure) -> Result<JObject<'l>> {
    let app = APP.get().ok_or(jni::errors::Error::NullPtr("the activity"))?;
    let made = closure(env, f)?;
    let names = env.new_string(interfaces)?;
    let class = class(env, "dev.rustui.Closure")?;
    let signature = jni_sig!("(Ldev/rustui/Closure;Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/Object;");
    env.call_static_method(&class, jni_str!("as"), signature, &[JValue::Object(&made), JValue::Object(&names), JValue::Object(&app.loader)])?.l()
}
/// A closure that Java can call, from any thread and more than once.
pub trait JavaClosure: for<'l> Fn(&mut Env<'l>, &str, &[JObject<'l>]) -> Result<JObject<'l>> + Send + Sync + 'static {}
impl<F: for<'l> Fn(&mut Env<'l>, &str, &[JObject<'l>]) -> Result<JObject<'l>> + Send + Sync + 'static> JavaClosure for F {}

/// A `dev.rustui.Closure`, which the Java of a crate can take and call.
pub fn closure<'l>(env: &mut Env<'l>, f: impl JavaClosure) -> Result<JObject<'l>> {
    let class = class(env, "dev.rustui.Closure")?;
    let pointer = closures::pointer(f);
    env.new_object(&class, jni_sig!("(J)V"), &[JValue::Long(pointer)])
}

mod closures {
    use super::*;
    use jni::sys::jlong;

    type Shared = Box<dyn JavaClosure>;

    pub fn pointer(f: impl JavaClosure) -> jlong {
        Box::into_raw(Box::new(Box::new(f) as Shared)) as jlong
    }
    pub fn call<'l>(env: &mut Env<'l>, _: JClass<'l>, closure: jlong, method: JString<'l>, arguments: JObjectArray<'l>) -> Result<JObject<'l>> {
        // SAFETY: the pointer is from `pointer`, and `free` comes after the last call.
        let f = unsafe { &*(closure as *const Shared) };
        let name = method.try_to_string(env)?;
        let mut all = Vec::new();
        if !arguments.is_null() {
            for i in 0..arguments.len(env)? {
                all.push(arguments.get_element(env, i)?);
            }
        }
        let result = f(env, &name, &all);
        Ok(report(env, result).unwrap_or(JObject::null()))
    }
    pub fn free<'l>(_: &mut Env<'l>, _: JClass<'l>, closure: jlong) -> Result<()> {
        // SAFETY: called once, when the object of Java that has the pointer is gone.
        drop(unsafe { Box::from_raw(closure as *mut Shared) });
        Ok(())
    }
}

/// The number in an `Integer`, a `Double` and the like.
pub fn number(env: &mut Env, object: &JObject) -> Result<f64> {
    if object.is_null() {
        return Ok(0.0);
    }
    env.call_method(object, jni_str!("doubleValue"), jni_sig!("()D"), &[])?.d()
}
/// What is in a `Boolean`.
pub fn truth(env: &mut Env, object: &JObject) -> Result<bool> {
    if object.is_null() {
        return Ok(false);
    }
    env.call_method(object, jni_str!("booleanValue"), jni_sig!("()Z"), &[])?.z()
}

/// Shows another activity. `make` returns the intent for it, on the UI thread;
/// `done` gets the result code, which is -1 if all went well, and the intent with
/// the result, which may be null. If the intent cannot be made or nothing on the
/// device can handle it, `done` gets 0. What this returns can close the activity.
pub fn start_activity(
    make: impl for<'l> FnOnce(&mut Env<'l>, &JObject) -> Result<JObject<'l>> + Send + 'static,
    done: impl Fn(&mut Env, i32, &JObject) -> Result<()> + Send + Sync + 'static,
) -> StartedActivity {
    let done = Arc::new(done);
    let started = StartedActivity(Arc::new(AtomicI32::new(0)));
    let request = started.0.clone();
    on_ui_thread(move |env, activity| {
        let after = done.clone();
        let result = make(env, activity).and_then(|intent| {
            let done = closure(env, move |env, _, arguments| {
                let code = number(env, &arguments[0])? as i32;
                after(env, code, &arguments[1])?;
                Ok(JObject::null())
            })?;
            let signature = jni_sig!("(Landroid/content/Intent;Ldev/rustui/Closure;)I");
            let number = env.call_method(activity, jni_str!("start"), signature, &[JValue::Object(&intent), JValue::Object(&done)])?.i()?;
            request.store(number, Ordering::Relaxed);
            Ok(())
        });
        if report(env, result).is_none() {
            done(env, 0, &JObject::null())?;
        }
        Ok(())
    });
    started
}
/// An activity that [`start_activity`] shows.
#[derive(Clone, Debug)]
pub struct StartedActivity(Arc<AtomicI32>);
impl StartedActivity {
    /// Closes it, soon, if the user has not. Whoever waits for its result gets 0.
    pub fn close(&self) {
        let request = self.0.clone();
        on_ui_thread(move |env, activity| {
            env.call_method(activity, jni_str!("finishActivity"), jni_sig!("(I)V"), &[JValue::Int(request.load(Ordering::Relaxed))])?;
            Ok(())
        });
    }
}

/// Whether the app has a permission, such as `"android.permission.CAMERA"`.
pub fn has_permission(permission: &str) -> bool {
    let granted = with_activity(|env, activity| {
        let name = env.new_string(permission)?;
        env.call_method(activity, jni_str!("checkSelfPermission"), jni_sig!("(Ljava/lang/String;)I"), &[JValue::Object(&name)])?.i()
    });
    granted == Some(0)
}
/// Whether the user has been asked for a permission before.
pub fn has_asked_for(permission: &str) -> bool {
    let asked = with_activity(|env, activity| {
        let name = env.new_string(permission)?;
        env.call_method(activity, jni_str!("hasAskedFor"), jni_sig!("(Ljava/lang/String;)Z"), &[JValue::Object(&name)])?.z()
    });
    asked == Some(true)
}
/// Asks the user for permissions, and returns for each whether the app has it now.
/// The app has to declare them: see `permissions` in its `Cargo.toml`.
pub async fn request_permissions(permissions: &[&str]) -> Vec<bool> {
    let names: Vec<String> = permissions.iter().map(|p| p.to_string()).collect();
    let count = names.len();
    let answer = with_checked_continuation(|done| {
        let done = Mutex::new(Some(done));
        on_ui_thread(move |env, activity| {
            let done = closure(env, move |env, _, arguments| {
                let results = env.new_local_ref(&arguments[1])?;
                let results = env.cast_local::<JIntArray>(results)?;
                let mut codes = vec![0; results.len(env)?];
                results.get_region(env, 0, &mut codes)?;
                if let Some(done) = done.lock().ok().and_then(|mut d| d.take()) {
                    done.resume(codes.iter().map(|c| *c == 0).collect::<Vec<_>>());
                }
                Ok(JObject::null())
            })?;
            let names = strings(env, &names)?;
            env.call_method(
                activity,
                jni_str!("ask"),
                jni_sig!("([Ljava/lang/String;Ldev/rustui/Closure;)V"),
                &[JValue::Object(&names), JValue::Object(&done)],
            )?;
            Ok(())
        });
    });
    let mut answer = answer.await;
    answer.resize(count, false);
    answer
}
/// A name for a method or a class that is only known at run time.
pub fn name(name: &str) -> JNIString {
    JNIString::from(name)
}

/// A view of Android. It is made on the UI thread, a moment after the view tree
/// asks for it, and everything that is done to it happens there, in order.
#[derive(Clone, Default)]
pub struct AndroidView(Arc<Mutex<Option<Global<JObject<'static>>>>>);
impl AndroidView {
    /// Has the UI thread make a view that lives on its own, soon. A struct that
    /// shows it returns [`shared`](Self::shared) from `make_android_view`.
    pub fn new(make: MakeView) -> Self {
        let view = AndroidView::default();
        let made = view.clone();
        on_ui_thread(move |env, activity| {
            let new = make(env, activity)?;
            let new = env.new_global_ref(&new)?;
            *made.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(new);
            Ok(())
        });
        view
    }
    /// What makes nothing new, and shows this view.
    pub fn shared(&self) -> MakeView {
        let this = self.clone();
        Box::new(move |env, _| {
            let view = this.0.lock().unwrap_or_else(|e| e.into_inner());
            env.new_local_ref(view.as_ref().ok_or(jni::errors::Error::NullPtr("the view"))?)
        })
    }
    /// Changes the view, soon.
    pub fn update(&self, f: impl FnOnce(&mut Env, &JObject) -> Result<()> + Send + 'static) {
        let this = self.clone();
        on_ui_thread(move |env, _| this.with(env, f).transpose().map(drop));
    }
    /// Calls something with the view, if it exists. Only on the UI thread.
    #[doc(hidden)]
    pub fn with<R>(&self, env: &mut Env, f: impl FnOnce(&mut Env, &JObject) -> R) -> Option<R> {
        let view = self.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|v| env.new_local_ref(v));
        let view = view?.ok()?;
        Some(f(env, &view))
    }
    #[doc(hidden)]
    pub fn is_made(&self) -> bool {
        self.0.lock().is_ok_and(|v| v.is_some())
    }
}

/// What a view of Android is made for and updated with.
pub struct Context<C> {
    coordinator: Rc<C>,
    env: NativeEnv,
}
impl<C> Context<C> {
    /// What `make_coordinator` returned, for as long as the view exists.
    pub fn coordinator(&self) -> &Rc<C> {
        &self.coordinator
    }
    /// A value of the environment, such as `context.environment::<ColorScheme>()`.
    /// The view is updated when it changes.
    pub fn environment<T: Clone + 'static>(&self) -> Option<T> {
        self.env.get()
    }
    /// False inside `.disabled(true)`.
    pub fn is_enabled(&self) -> bool {
        self.env.is_enabled()
    }
}

/// Makes a view, given the activity.
pub type MakeView = Box<dyn for<'l> FnOnce(&mut Env<'l>, &JObject) -> Result<JObject<'l>> + Send>;

/// An `android.view.View` as a view of RustUI, like `UIViewRepresentable` on iOS.
/// Put `#[view]` on the implementation too, which has other platforms say that the
/// view is missing there. If the struct has a view of UIKit as well, put
/// `#[cfg(target_os = "ios")]` before that one and `#[cfg(not(target_os = "ios"))]`
/// before this:
///
/// ```ignore
/// #[view]
/// struct Spinner {}
///
/// #[view]
/// impl AndroidViewRepresentable for Spinner {
///     fn make_android_view(&self, _: &Context<()>) -> MakeView {
///         Box::new(|env, activity| {
///             let class = android_kit::class(env, "android.widget.ProgressBar")?;
///             env.new_object(&class, jni_sig!("(Landroid/content/Context;)V"), &[JValue::Object(activity)])
///         })
///     }
/// }
/// ```
pub trait AndroidViewRepresentable: Clone + 'static {
    /// `()` if there is none; `#[view]` adds that by itself.
    type Coordinator: 'static;
    fn make_coordinator(&self) -> Self::Coordinator;
    /// Returns what makes the view, once, on the UI thread.
    fn make_android_view(&self, context: &Context<Self::Coordinator>) -> MakeView;
    /// Called after that, and whenever the struct, state that it read here or the
    /// environment has changed.
    #[allow(unused_variables)]
    fn update_android_view(&self, view: &AndroidView, context: &Context<Self::Coordinator>) {}
    /// Called when the view is gone.
    #[allow(unused_variables)]
    fn dismantle_android_view(view: &AndroidView, coordinator: &Self::Coordinator) {}
    /// The size for a proposal. `None` takes all that is offered.
    #[allow(unused_variables)]
    fn size_that_fits(&self, proposal: Proposal, context: &Context<Self::Coordinator>) -> Option<Size> {
        None
    }
}

/// The view with what belongs to it.
#[doc(hidden)]
pub struct Handle<C> {
    view: AndroidView,
    coordinator: Rc<C>,
}
impl<C: 'static> NativeHandle for Handle<C> {
    fn view(&self) -> AndroidView {
        self.view.clone()
    }
}
/// The body of an [`AndroidViewRepresentable`].
#[doc(hidden)]
pub fn represent_view<V: AndroidViewRepresentable>(view: V) -> impl View {
    Native(OfView(view))
}
#[derive(Clone)]
struct OfView<V>(V);
impl<V: AndroidViewRepresentable> OfView<V> {
    fn context(&self, handle: &Handle<V::Coordinator>, env: &NativeEnv) -> Context<V::Coordinator> {
        Context { coordinator: handle.coordinator.clone(), env: env.clone() }
    }
}
impl<V: AndroidViewRepresentable> NativeView for OfView<V> {
    type Handle = Handle<V::Coordinator>;
    fn make(&self, env: &NativeEnv) -> Self::Handle {
        let context = Context { coordinator: Rc::new(self.0.make_coordinator()), env: env.clone() };
        let view = AndroidView::new(self.0.make_android_view(&context));
        Handle { view, coordinator: context.coordinator }
    }
    fn update(&self, handle: &Self::Handle, env: &NativeEnv) {
        self.0.update_android_view(&handle.view, &self.context(handle, env));
    }
    fn dismantle(handle: &Self::Handle) {
        V::dismantle_android_view(&handle.view, &handle.coordinator);
        let view = handle.view.clone();
        on_ui_thread(move |env, activity| {
            view.with(env, |env, v| -> Result<()> {
                env.call_method(activity, jni_str!("removeView"), jni_sig!("(Landroid/view/View;)V"), &[JValue::Object(v)])?;
                Ok(())
            })
            .transpose()?;
            view.0.lock().unwrap_or_else(|e| e.into_inner()).take();
            Ok(())
        });
    }
    fn measure(&self, handle: &Self::Handle, offer: Proposal, env: &NativeEnv) -> Size {
        let own = self.0.size_that_fits(offer, &self.context(handle, env));
        own.unwrap_or_else(|| Size::new(offer.width.unwrap_or(0.0), offer.height.unwrap_or(0.0)))
    }
}
