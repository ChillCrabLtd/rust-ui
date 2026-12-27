//! Views of the system between those that RustUI draws.
//!
//! They lie behind the picture that RustUI draws, which has a hole where one of
//! them is to be seen. So whatever comes after them in the view tree is in front
//! of them, and what clips the hole clips them.

use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::scene::DrawOp;
use crate::view::{Dynamic, View, component};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

/// How a kind of system makes its views. Apps use the traits named after that,
/// such as `UIViewRepresentable`.
#[doc(hidden)]
pub trait NativeView: Clone + 'static {
    /// The view, and what belongs to it.
    type Handle: NativeHandle;
    fn make(&self, env: &NativeEnv) -> Self::Handle;
    fn update(&self, handle: &Self::Handle, env: &NativeEnv);
    fn dismantle(handle: &Self::Handle);
    fn measure(&self, handle: &Self::Handle, offer: Proposal, env: &NativeEnv) -> Size;
}

/// What the shell puts in place.
#[doc(hidden)]
pub trait NativeHandle: 'static {
    #[cfg(target_os = "ios")]
    fn view(&self) -> objc2::rc::Retained<objc2_ui_kit::UIView>;
    #[cfg(target_os = "ios")]
    fn controller(&self) -> Option<&objc2_ui_kit::UIViewController>;
    #[cfg(target_os = "android")]
    fn view(&self) -> crate::android_kit::AndroidView;
}

/// What is around a view of the system.
#[doc(hidden)]
#[derive(Clone)]
pub struct NativeEnv(Rc<Env>);
impl NativeEnv {
    /// A value of the environment, such as `Locale` or one of the app.
    pub fn get<T: Clone + 'static>(&self) -> Option<T> {
        self.0.custom::<T>().map(|v| (*v).clone())
    }
    pub fn is_enabled(&self) -> bool {
        !self.0.disabled
    }
}

thread_local! {
    /// The views that exist, by number.
    static HANDLES: RefCell<BTreeMap<u64, Rc<dyn NativeHandle>>> = const { RefCell::new(BTreeMap::new()) };
    static NEXT: Cell<u64> = const { Cell::new(1) };
}
/// The view that a [`DrawOp::Native`] is about, for the shell to put in place.
#[doc(hidden)]
pub fn native_handle(id: u64) -> Option<Rc<dyn NativeHandle>> {
    HANDLES.with_borrow(|h| h.get(&id).cloned())
}
/// Whether there are any, on screen or not.
#[doc(hidden)]
pub fn has_native_views() -> bool {
    HANDLES.with_borrow(|h| !h.is_empty())
}

struct Made<V: NativeView> {
    id: u64,
    handle: Rc<V::Handle>,
}
impl<V: NativeView> Drop for Made<V> {
    fn drop(&mut self) {
        let known = HANDLES.try_with(|h| h.borrow_mut().remove(&self.id));
        if known.is_ok_and(|k| k.is_some()) {
            V::dismantle(&self.handle);
        }
    }
}

/// Shows a view of the system.
#[doc(hidden)]
#[derive(Clone)]
pub struct Native<V>(pub V);
component!([V: NativeView] Native<V>, |this, cx| {
    let env = NativeEnv(cx.env.clone());
    let made = cx.local(|| {
        let id = NEXT.replace(NEXT.get() + 1);
        let handle = Rc::new(this.0.make(&env));
        HANDLES.with_borrow_mut(|h| h.insert(id, handle.clone() as Rc<dyn NativeHandle>));
        Made::<V> { id, handle }
    });
    this.0.update(&made.handle, &env);
    let (enabled, backdrop) = (!cx.env.disabled, cx.env.backdrop.resolve(cx.env.look()));
    let measured = made.clone();
    let measure = Box::new(move |offer| this.0.measure(&measured.handle, offer, &env));
    cx.push(NativeEl { id: made.id, measure, enabled, backdrop }, vec![]);
});

struct NativeEl {
    id: u64,
    measure: Box<dyn Fn(Proposal) -> Size>,
    enabled: bool,
    /// What glass in front of it shows, which cannot see the view itself.
    backdrop: [f32; 4],
}
impl Element for NativeEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        (self.measure)(p)
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        cx.scene.ops.push(DrawOp::Native { id: self.id, size: cx.size, transform: cx.transform, backdrop: self.backdrop });
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        self.enabled.then(|| Gesture { native: Some(self.id), ..Gesture::default() })
    }
    fn access(&self, n: &Node, cx: &mut crate::accessibility::AccessCx) {
        let mut e = cx.element(n);
        e.native = Some(self.id);
        cx.push(e);
    }
}

/// Stands where a view would be that this system does not have.
#[doc(hidden)]
#[derive(Clone)]
pub struct Unavailable(pub &'static str);
impl Dynamic for Unavailable {}
impl View for Unavailable {
    fn body(self) -> impl View {
        use super::ViewExt as _;
        use crate::style::{Color, Font};
        let words = super::Text(format!("{} is not available on this platform yet", self.0));
        let words = words.font(Font::FOOTNOTE).foreground_style(Color::SECONDARY).multiline_text_alignment(crate::style::TextAlignment::Center);
        words.padding(8.0).frame(super::Frame::new().max_width(f64::INFINITY).max_height(f64::INFINITY)).background(Color::TERTIARY_SYSTEM_FILL)
    }
}
