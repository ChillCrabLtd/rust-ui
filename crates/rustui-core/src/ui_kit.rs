//! Views and view controllers of UIKit in RustUI, as in SwiftUI.

use crate::geometry::{Proposal, Size};
use crate::view::View;
use crate::views::{Native, NativeEnv, NativeHandle, NativeView};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{MainThreadMarker, Message, class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use objc2_ui_kit::{UILayoutConstraintAxis, UIView, UIViewController, UIWindow};
use std::rc::Rc;

/// The window of the app.
pub fn key_window() -> Option<Retained<UIWindow>> {
    // UIKit is only there on the main thread.
    main_thread();
    // SAFETY: these are properties of the app and of its window scene.
    unsafe {
        let app: Retained<AnyObject> = msg_send![class!(UIApplication), sharedApplication];
        let scenes: Retained<AnyObject> = msg_send![&*app, connectedScenes];
        let scene: Option<Retained<AnyObject>> = msg_send![&*scenes, anyObject];
        msg_send![&*scene?, keyWindow]
    }
}
/// Shows a view controller over everything, also over one that is there already.
/// iPads show some as a popover, which points to the last touch.
pub fn present(controller: &UIViewController) {
    let Some(window) = key_window() else { return };
    let Some(mut top) = window.rootViewController() else { return };
    while let Some(next) = top.presentedViewController().filter(|c| !c.isBeingDismissed()) {
        top = next;
    }
    // SAFETY: properties of the popover, if it is one.
    unsafe {
        let popover: Option<Retained<AnyObject>> = msg_send![controller, popoverPresentationController];
        if let Some(popover) = popover {
            let at = crate::host::last_touch();
            let _: () = msg_send![&*popover, setSourceView: &*window];
            let _: () = msg_send![&*popover, setSourceRect: CGRect::new(CGPoint::new(at.x, at.y), CGSize::new(1.0, 1.0))];
        }
    }
    top.presentViewController_animated_completion(controller, true, None);
}
/// Keeps an object for as long as another one exists. UIKit does not keep
/// delegates. The owner can have several.
pub fn keep(owner: &AnyObject, kept: Retained<NSObject>) {
    // OBJC_ASSOCIATION_RETAIN_NONATOMIC
    const RETAIN: usize = 1;
    let object = Retained::as_ptr(&kept);
    // SAFETY: both are live objects. The key is only an address, that of the object
    // itself, which nothing else has for as long as it is kept.
    unsafe {
        objc2::ffi::objc_setAssociatedObject(std::ptr::from_ref(owner).cast_mut(), object.cast::<std::ffi::c_void>(), object.cast_mut().cast(), RETAIN);
    }
}
/// Loads a framework of the system when it is first needed, so that apps that do
/// not need it start without it. Its classes are found by name after that.
pub fn load_framework(name: &str) {
    let path = NSString::from_str(&format!("/System/Library/Frameworks/{name}.framework"));
    // SAFETY: a class method that takes a path, and one without arguments.
    let is_loaded = unsafe {
        let bundle: Option<Retained<AnyObject>> = msg_send![class!(NSBundle), bundleWithPath: &*path];
        bundle.is_some_and(|b| msg_send![&*b, load])
    };
    assert!(is_loaded, "iOS has no framework called {name}");
}

/// What a view of UIKit is made for and updated with.
pub struct Context<C> {
    coordinator: Rc<C>,
    env: NativeEnv,
}
impl<C> Context<C> {
    /// What `make_coordinator` returned, for as long as the view exists. Delegates
    /// and targets belong there, as UIKit does not keep them.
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
    /// Many of UIKit's constructors ask for this. Everything here runs on the
    /// main thread.
    pub fn main_thread(&self) -> MainThreadMarker {
        main_thread()
    }
}
fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("views live on the main thread")
}

/// A `UIView` as a view, like SwiftUI's protocol of this name. Put `#[view]` on
/// the implementation too, which makes the struct a [`View`] on every platform:
///
/// ```ignore
/// #[view]
/// struct Spinner { #[binding] spins: bool }
///
/// #[view]
/// impl UIViewRepresentable for Spinner {
///     type UIViewType = UIActivityIndicatorView;
///     fn make_ui_view(&self, context: &Context<()>) -> Retained<UIActivityIndicatorView> {
///         UIActivityIndicatorView::new(context.main_thread())
///     }
///     fn update_ui_view(&self, view: &UIActivityIndicatorView, _: &Context<()>) {
///         if self.spins.get() { view.startAnimating() } else { view.stopAnimating() }
///     }
/// }
/// ```
pub trait UIViewRepresentable: Clone + 'static {
    type UIViewType: Message + AsRef<UIView>;
    /// `()` if there is none; `#[view]` adds that by itself.
    type Coordinator: 'static;
    fn make_coordinator(&self) -> Self::Coordinator;
    /// Makes the view, once.
    fn make_ui_view(&self, context: &Context<Self::Coordinator>) -> Retained<Self::UIViewType>;
    /// Called after that, and whenever the struct, state that it read here or the
    /// environment has changed.
    fn update_ui_view(&self, view: &Self::UIViewType, context: &Context<Self::Coordinator>);
    /// Called when the view is gone.
    #[allow(unused_variables)]
    fn dismantle_ui_view(view: &Self::UIViewType, coordinator: &Self::Coordinator) {}
    /// The size for a proposal. `None` leaves it to the view's intrinsic size and
    /// its priorities for hugging and resisting compression.
    #[allow(unused_variables)]
    fn size_that_fits(&self, proposal: Proposal, view: &Self::UIViewType, context: &Context<Self::Coordinator>) -> Option<Size> {
        None
    }
}

/// The same for a `UIViewController`, which becomes a child of the app's.
pub trait UIViewControllerRepresentable: Clone + 'static {
    type UIViewControllerType: Message + AsRef<UIViewController>;
    type Coordinator: 'static;
    fn make_coordinator(&self) -> Self::Coordinator;
    fn make_ui_view_controller(&self, context: &Context<Self::Coordinator>) -> Retained<Self::UIViewControllerType>;
    fn update_ui_view_controller(&self, controller: &Self::UIViewControllerType, context: &Context<Self::Coordinator>);
    #[allow(unused_variables)]
    fn dismantle_ui_view_controller(controller: &Self::UIViewControllerType, coordinator: &Self::Coordinator) {}
    #[allow(unused_variables)]
    fn size_that_fits(&self, proposal: Proposal, controller: &Self::UIViewControllerType, context: &Context<Self::Coordinator>) -> Option<Size> {
        None
    }
}

/// The object with what belongs to it.
#[doc(hidden)]
pub struct Handle<T, C> {
    object: Retained<T>,
    coordinator: Rc<C>,
}
impl<T, C> Handle<T, C> {
    fn context(&self, env: &NativeEnv) -> Context<C> {
        Context { coordinator: self.coordinator.clone(), env: env.clone() }
    }
}
#[doc(hidden)]
pub struct ViewHandle<V: UIViewRepresentable>(Handle<V::UIViewType, V::Coordinator>);
impl<V: UIViewRepresentable> NativeHandle for ViewHandle<V> {
    fn view(&self) -> Retained<UIView> {
        (*self.0.object).as_ref().retain()
    }
    fn controller(&self) -> Option<&UIViewController> {
        None
    }
}
#[doc(hidden)]
pub struct ControllerHandle<V: UIViewControllerRepresentable>(Handle<V::UIViewControllerType, V::Coordinator>);
impl<V: UIViewControllerRepresentable> NativeHandle for ControllerHandle<V> {
    fn view(&self) -> Retained<UIView> {
        (*self.0.object).as_ref().view().expect("a view controller has a view")
    }
    fn controller(&self) -> Option<&UIViewController> {
        Some((*self.0.object).as_ref())
    }
}

/// The body of a [`UIViewRepresentable`].
#[doc(hidden)]
pub fn represent_view<V: UIViewRepresentable>(view: V) -> impl View {
    Native(OfView(view))
}
#[derive(Clone)]
struct OfView<V>(V);
impl<V: UIViewRepresentable> NativeView for OfView<V> {
    type Handle = ViewHandle<V>;
    fn make(&self, env: &NativeEnv) -> Self::Handle {
        let context = Context { coordinator: Rc::new(self.0.make_coordinator()), env: env.clone() };
        ViewHandle(Handle { object: self.0.make_ui_view(&context), coordinator: context.coordinator })
    }
    fn update(&self, handle: &Self::Handle, env: &NativeEnv) {
        self.0.update_ui_view(&handle.0.object, &handle.0.context(env));
    }
    fn dismantle(handle: &Self::Handle) {
        V::dismantle_ui_view(&handle.0.object, &handle.0.coordinator);
        remove(&handle.view());
    }
    fn measure(&self, handle: &Self::Handle, offer: Proposal, env: &NativeEnv) -> Size {
        let own = self.0.size_that_fits(offer, &handle.0.object, &handle.0.context(env));
        own.unwrap_or_else(|| measure(&handle.view(), offer))
    }
}

/// The body of a [`UIViewControllerRepresentable`].
#[doc(hidden)]
pub fn represent_controller<V: UIViewControllerRepresentable>(controller: V) -> impl View {
    Native(OfController(controller))
}
#[derive(Clone)]
struct OfController<V>(V);
impl<V: UIViewControllerRepresentable> NativeView for OfController<V> {
    type Handle = ControllerHandle<V>;
    fn make(&self, env: &NativeEnv) -> Self::Handle {
        let context = Context { coordinator: Rc::new(self.0.make_coordinator()), env: env.clone() };
        ControllerHandle(Handle { object: self.0.make_ui_view_controller(&context), coordinator: context.coordinator })
    }
    fn update(&self, handle: &Self::Handle, env: &NativeEnv) {
        self.0.update_ui_view_controller(&handle.0.object, &handle.0.context(env));
    }
    fn dismantle(handle: &Self::Handle) {
        V::dismantle_ui_view_controller(&handle.0.object, &handle.0.coordinator);
        let controller = (*handle.0.object).as_ref();
        controller.willMoveToParentViewController(None);
        remove(&handle.view());
        controller.removeFromParentViewController();
    }
    fn measure(&self, handle: &Self::Handle, offer: Proposal, env: &NativeEnv) -> Size {
        let own = self.0.size_that_fits(offer, &handle.0.object, &handle.0.context(env));
        own.unwrap_or_else(|| measure(&handle.view(), offer))
    }
}

fn remove(view: &UIView) {
    // A keyboard for something in it would stay.
    // SAFETY: a method of all views, on the main thread.
    let _: bool = unsafe { msg_send![view, endEditing: true] };
    view.removeFromSuperview();
}
/// What a view takes of an offer, as in SwiftUI: at least its intrinsic size if
/// it resists compression with a high priority, and no more than that if it hugs
/// its content with one.
fn measure(view: &UIView, offer: Proposal) -> Size {
    const HIGH: f32 = 750.0;
    let own = view.intrinsicContentSize();
    let side = |own: f64, offer: Option<f64>, axis: UILayoutConstraintAxis| {
        // UIView.noIntrinsicMetric
        if own < 0.0 {
            return offer.unwrap_or(0.0);
        }
        let least = if view.contentCompressionResistancePriorityForAxis(axis) >= HIGH { own } else { 0.0 };
        let most = if view.contentHuggingPriorityForAxis(axis) >= HIGH { own } else { f64::INFINITY };
        offer.unwrap_or(own).max(least).min(most)
    };
    Size::new(side(own.width, offer.width, UILayoutConstraintAxis::Horizontal), side(own.height, offer.height, UILayoutConstraintAxis::Vertical))
}
