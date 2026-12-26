//! Puts views of UIKit where RustUI's layout wants them: behind the picture that
//! RustUI draws, which has holes for them.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send};
use objc2_core_foundation::{CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_foundation::NSSet;
use objc2_ui_kit::*;
use rustui_core::geometry::Point;
use rustui_core::host::Host;
use rustui_core::scene::{DrawOp, Scene};
use rustui_core::views::{has_native_views, native_handle};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::time::Instant;
use winit::window::Window;

thread_local! {
    static CONTAINER: OnceCell<Retained<Container>> = const { OnceCell::new() };
}

/// The view of UIKit with this number, for the accessibility tree.
pub fn view(id: u64) -> Option<Retained<UIView>> {
    native_handle(id).map(|h| h.view())
}

/// Moves the views to where they are in this frame, and hides the others. Returns
/// whether there are any, so that the picture has to have holes. Call it right
/// before the frame is shown.
pub fn place(window: &Window, scene: &Scene, host: &Rc<RefCell<Host>>, origin: Instant) -> bool {
    if CONTAINER.with(|c| c.get().is_some()) {
        let winit = super::ui_view(window);
        // When a view that was typed in goes away, UIKit passes the keyboard on to
        // winit's, which has no use for it.
        // SAFETY: called on the main thread with the live view of winit.
        unsafe {
            let has_keyboard: bool = msg_send![winit, isFirstResponder];
            if has_keyboard {
                let _: bool = msg_send![winit, resignFirstResponder];
            }
        }
    }
    if !has_native_views() {
        return false;
    }
    let container = CONTAINER.with(|c| c.get_or_init(|| Container::below(window, host.clone(), origin)).clone());
    let mut seen: Vec<Retained<UIView>> = Vec::new();
    for op in &scene.ops {
        let DrawOp::Native { id, size, transform, .. } = op else { continue };
        let Some(handle) = native_handle(*id) else { continue };
        let view = handle.view();
        // A page that grows out of a view can show it twice.
        if seen.contains(&view) {
            continue;
        }
        if view.superview().is_none_or(|s| !std::ptr::eq(&*s, &**container)) {
            let parent = handle.controller().and_then(|c| Some((c, container.window()?.rootViewController()?)));
            if let Some((controller, parent)) = &parent {
                parent.addChildViewController(controller);
            }
            // It would keep its size if Auto Layout had a say.
            view.setTranslatesAutoresizingMaskIntoConstraints(true);
            container.addSubview(&view);
            if let Some((controller, parent)) = &parent {
                controller.didMoveToParentViewController(Some(parent));
            }
        }
        // In the order they are drawn.
        let at = seen.len();
        if container.subviews().iter().nth(at).is_none_or(|v| v != view) {
            container.insertSubview_atIndex(&view, at as isize);
        }
        let [a, b, c, d, ..] = transform.as_coeffs();
        let middle = *transform * (size.to_vec2() * 0.5).to_point();
        let turned = CGAffineTransform { a, b, c, d, tx: 0.0, ty: 0.0 };
        let bounds = CGSize::new(size.width, size.height);
        let center = CGPoint::new(middle.x, middle.y);
        if view.transform() != turned {
            view.setTransform(turned);
        }
        // Scroll views keep their place in the origin.
        let old = view.bounds();
        if old.size != bounds {
            view.setBounds(CGRect::new(old.origin, bounds));
        }
        if view.center() != center {
            view.setCenter(center);
        }
        view.setHidden(false);
        seen.push(view);
    }
    for view in container.subviews().iter().filter(|v| !v.isHidden() && !seen.contains(v)) {
        // SAFETY: a method of all views, on the main thread.
        let _: bool = unsafe { msg_send![&*view, endEditing: true] };
        view.setHidden(true);
    }
    true
}

/// Has the picture be seen through, and appear together with what UIKit moves.
pub fn see_through(window: &Window, on: bool) {
    // SAFETY: called on the main thread with the live view of winit, whose layer
    // has the one that wgpu draws to.
    unsafe {
        let layer: *mut AnyObject = msg_send![super::ui_view(window), layer];
        let layers: *mut AnyObject = msg_send![layer, sublayers];
        let count: usize = msg_send![layers, count];
        for i in 0..count {
            let l: *mut AnyObject = msg_send![layers, objectAtIndex: i];
            let is_metal: bool = msg_send![l, isKindOfClass: class!(CAMetalLayer)];
            if is_metal {
                let _: () = msg_send![l, setPresentsWithTransaction: on];
                let _: () = msg_send![l, setZPosition: 1.0f64];
                let clear: *mut AnyObject = msg_send![class!(UIColor), clearColor];
                let color: *mut super::accessibility::CgColor = msg_send![clear, CGColor];
                let _: () = msg_send![l, setBackgroundColor: color];
            }
        }
    }
}

define_class!(
    /// Holds the views. It is in front of winit's view for touches, and its
    /// layer is behind the picture.
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUINativeViews"]
    #[ivars = Rc<RefCell<Host>>]
    struct Container;

    unsafe impl NSObjectProtocol for Container {}

    impl Container {
        /// Only what RustUI has nothing in front of is touched.
        #[unsafe(method_id(hitTest:withEvent:))]
        fn hit_test(&self, at: CGPoint, event: Option<&UIEvent>) -> Option<Retained<UIView>> {
            self.touched(at, event)
        }
        // What a view has no use for would go on to winit's view.
        #[unsafe(method(touchesBegan:withEvent:))]
        fn began(&self, _: &NSSet<UITouch>, _: Option<&UIEvent>) {}
        #[unsafe(method(touchesMoved:withEvent:))]
        fn moved(&self, _: &NSSet<UITouch>, _: Option<&UIEvent>) {}
        #[unsafe(method(touchesEnded:withEvent:))]
        fn ended(&self, _: &NSSet<UITouch>, _: Option<&UIEvent>) {}
        #[unsafe(method(touchesCancelled:withEvent:))]
        fn cancelled(&self, _: &NSSet<UITouch>, _: Option<&UIEvent>) {}
    }
);
impl Container {
    fn touched(&self, at: CGPoint, event: Option<&UIEvent>) -> Option<Retained<UIView>> {
        let id = self.ivars().try_borrow().ok()?.native_at(Point::new(at.x, at.y))?;
        let view = view(id)?;
        view.hitTest_withEvent(self.convertPoint_toView(at, Some(&view)), event)
    }
    fn below(window: &Window, host: Rc<RefCell<Host>>, origin: Instant) -> Retained<Self> {
        let mtm = MainThreadMarker::new().expect("windows are drawn on the main thread");
        let this = Self::alloc(mtm).set_ivars(host.clone());
        // SAFETY: called on the main thread with a live view, which the new one
        // covers so that both have the same coordinates.
        unsafe {
            let parent = super::ui_view(window);
            let bounds: CGRect = msg_send![parent, bounds];
            let this: Retained<Self> = msg_send![super(this), initWithFrame: bounds];
            this.setAutoresizingMask(UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight);
            this.addGestureRecognizer(&Follower::new(mtm, host, origin));
            let _: () = msg_send![parent, addSubview: &*this];
            this
        }
    }
}

struct Follow {
    host: Rc<RefCell<Host>>,
    origin: Instant,
    /// The finger that is followed, as a number, where it went down, and whether
    /// RustUI knows of its movement.
    finger: Cell<Option<(u64, Point, bool)>>,
}

define_class!(
    /// Lets a finger on a view of UIKit scroll what the view is in, unless the
    /// view has a use for the movement itself.
    #[unsafe(super(UIGestureRecognizer, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUIFollower"]
    #[ivars = Follow]
    struct Follower;

    unsafe impl NSObjectProtocol for Follower {}

    impl Follower {
        #[unsafe(method(touchesBegan:withEvent:))]
        fn began(&self, touches: &NSSet<UITouch>, _: Option<&UIEvent>) {
            let Some(touch) = touches.anyObject() else { return };
            if self.ivars().finger.get().is_some() {
                // Two fingers do something else.
                return self.set(UIGestureRecognizerState::Failed);
            }
            let (finger, at) = (number(&touch), self.place(&touch));
            self.ivars().finger.set(Some((finger, at, false)));
            self.tell(|h, time| h.touch_down(finger, at, time));
        }
        #[unsafe(method(touchesMoved:withEvent:))]
        fn moved(&self, touches: &NSSet<UITouch>, _: Option<&UIEvent>) {
            let Some((finger, start, known)) = self.ivars().finger.get() else { return };
            let Some(touch) = touches.iter().find(|t| number(t) == finger) else { return };
            let at = self.place(&touch);
            if !known {
                match own_movement(&touch) {
                    Movement::Used => return self.set(UIGestureRecognizerState::Failed),
                    Movement::Undecided if (at - start).hypot() < 24.0 => return,
                    _ => self.ivars().finger.set(Some((finger, start, true))),
                }
            }
            self.tell(|h, time| h.touch_move(finger, at, time));
            if self.state() != UIGestureRecognizerState::Possible {
                self.set(UIGestureRecognizerState::Changed);
            } else if self.ivars().host.try_borrow().is_ok_and(|h| h.is_dragging(finger)) {
                self.set(UIGestureRecognizerState::Began);
            }
        }
        #[unsafe(method(touchesEnded:withEvent:))]
        fn ended(&self, touches: &NSSet<UITouch>, _: Option<&UIEvent>) {
            let Some((finger, ..)) = self.ivars().finger.get() else { return };
            let Some(touch) = touches.iter().find(|t| number(t) == finger) else { return };
            let at = self.place(&touch);
            self.ivars().finger.set(None);
            self.tell(|h, time| h.touch_up(finger, at, time));
            let moved = self.state() != UIGestureRecognizerState::Possible;
            self.set(if moved { UIGestureRecognizerState::Ended } else { UIGestureRecognizerState::Failed });
        }
        #[unsafe(method(touchesCancelled:withEvent:))]
        fn cancelled(&self, _: &NSSet<UITouch>, _: Option<&UIEvent>) {
            self.set(UIGestureRecognizerState::Cancelled);
        }
        /// Also called when a gesture of the view has won.
        #[unsafe(method(reset))]
        fn reset(&self) {
            if let Some((finger, ..)) = self.ivars().finger.take() {
                self.tell(|h, _| h.touch_cancel(finger));
            }
            // SAFETY: what UIKit asks of overrides.
            unsafe { msg_send![super(self), reset] }
        }
    }
);
impl Follower {
    fn new(mtm: MainThreadMarker, host: Rc<RefCell<Host>>, origin: Instant) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Follow { host, origin, finger: Cell::new(None) });
        // SAFETY: the designated initializer, without a target.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithTarget: std::ptr::null::<AnyObject>(), action: None::<objc2::runtime::Sel>] };
        // Buttons light up at once.
        this.setDelaysTouchesEnded(false);
        this
    }
    fn set(&self, state: UIGestureRecognizerState) {
        // SAFETY: subclasses set their state on the main thread.
        unsafe { msg_send![self, setState: state] }
    }
    fn place(&self, touch: &UITouch) -> Point {
        let at = touch.locationInView(self.view().as_deref());
        Point::new(at.x, at.y)
    }
    fn tell(&self, f: impl FnOnce(&mut Host, f64)) {
        if let Ok(mut host) = self.ivars().host.try_borrow_mut() {
            f(&mut host, self.ivars().origin.elapsed().as_secs_f64());
        }
    }
}
fn number(touch: &UITouch) -> u64 {
    std::ptr::from_ref(touch) as u64
}

enum Movement {
    Used,
    Unused,
    /// It takes more to tell.
    Undecided,
}
/// Whether a view of UIKit follows the finger, such as a map or a scroll view.
fn own_movement(touch: &UITouch) -> Movement {
    let Some(all) = touch.gestureRecognizers() else { return Movement::Unused };
    let mut movement = Movement::Unused;
    for r in all.iter() {
        let Some(pan) = r.downcast_ref::<UIPanGestureRecognizer>() else { continue };
        if pan.minimumNumberOfTouches() > 1 || !pan.isEnabled() {
            continue;
        }
        match pan.state() {
            UIGestureRecognizerState::Began | UIGestureRecognizerState::Changed => return Movement::Used,
            UIGestureRecognizerState::Possible => movement = Movement::Undecided,
            _ => {}
        }
    }
    movement
}
