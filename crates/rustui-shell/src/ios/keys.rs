//! Attached keyboards, and the pointer of a trackpad or a mouse. winit tells about
//! neither on iOS.
//!
//! UIKit offers a key to what is typed in, and then to everything around that, up
//! to the window. Shortcuts with the command key are different: the system has some
//! of its own, such as one for a new window, which go first unless the app has told
//! it about its own before. So the window has a list of those, and gets the other
//! keys as they are pressed.

use crate::pasteboard::string;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Imp, NSObject, NSObjectProtocol, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send, sel};
use objc2_core_foundation::CGPoint;
use objc2_ui_kit::UIGestureRecognizerState;
use rustui_core::geometry::Point;
use rustui_core::host::Host;
use rustui_core::keys::{EventModifiers, KeyEquivalent, KeyPress};
use std::cell::{OnceCell, RefCell};
use std::ffi::CStr;
use std::rc::Rc;
use std::time::Instant;
use winit::window::Window;

pub struct Ivars {
    host: Rc<RefCell<Host>>,
    origin: Instant,
}
impl Ivars {
    /// Runs something with the host, unless that is busy.
    fn tell<R>(&self, f: impl FnOnce(&mut Host, f64) -> R) -> Option<R> {
        Some(f(&mut *self.host.try_borrow_mut().ok()?, self.origin.elapsed().as_secs_f64()))
    }
}
thread_local! {
    static LISTENER: OnceCell<Retained<Listener>> = const { OnceCell::new() };
}

define_class!(
    /// Told where the pointer is.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUIPointerListener"]
    #[ivars = Ivars]
    struct Listener;

    unsafe impl NSObjectProtocol for Listener {}

    impl Listener {
        #[unsafe(method(hovered:))]
        fn hovered(&self, recognizer: &AnyObject) {
            // SAFETY: UIKit passes the recognizer that this is the target of, on the
            // main thread.
            let (state, at): (UIGestureRecognizerState, CGPoint) = unsafe {
                let view: *mut AnyObject = msg_send![recognizer, view];
                (msg_send![recognizer, state], msg_send![recognizer, locationInView: view])
            };
            let is_there = matches!(state, UIGestureRecognizerState::Began | UIGestureRecognizerState::Changed);
            self.ivars().tell(|h, time| h.hover(is_there.then_some(Point::new(at.x, at.y)), time));
        }
    }
);

/// Listens to the keys and the pointer above winit's window.
pub fn attach(window: &Window, host: Rc<RefCell<Host>>, origin: Instant) {
    let ui_window = super::ui_window(window);
    let Some(mtm) = MainThreadMarker::new().filter(|_| !ui_window.is_null()) else { return };
    let this = Listener::alloc(mtm).set_ivars(Ivars { host, origin });
    // SAFETY: called on the main thread with a live window. The recognizer does not
    // retain its target, which the thread keeps. The function has the signature of
    // the method that it is added as, which is one of all responders; a class that
    // has its own already keeps it.
    unsafe {
        let this: Retained<Listener> = msg_send![super(this), init];
        let recognizer: Allocated<AnyObject> = msg_send![class!(UIHoverGestureRecognizer), alloc];
        let recognizer: Retained<AnyObject> = msg_send![recognizer, initWithTarget: &*this, action: sel!(hovered:)];
        let _: () = msg_send![ui_window, addGestureRecognizer: &*recognizer];
        LISTENER.with(|l| _ = l.set(this));
        type Began = extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, *mut AnyObject);
        type Commands = extern "C-unwind" fn(&AnyObject, Sel) -> *mut AnyObject;
        type Run = extern "C-unwind" fn(&AnyObject, Sel, &AnyObject);
        let class = std::ptr::from_ref((*ui_window).class()).cast_mut();
        let add = |name: Sel, function: Imp, types: &CStr| objc2::ffi::class_addMethod(class, name, function, types.as_ptr());
        add(sel!(pressesBegan:withEvent:), std::mem::transmute::<Began, Imp>(began), c"v@:@@");
        add(sel!(keyCommands), std::mem::transmute::<Commands, Imp>(commands), c"@@:");
        add(sel!(rustuiKeyCommand:), std::mem::transmute::<Run, Imp>(run), c"v@:@");
    }
}

/// `-[UIWindow keyCommands]`: the shortcuts on screen that the system may have a
/// use for itself.
extern "C-unwind" fn commands(_: &AnyObject, _: Sel) -> *mut AnyObject {
    let all = LISTENER.with(|l| l.get()?.ivars().tell(|h, _| h.keyboard_shortcuts())).unwrap_or_default();
    // SAFETY: class methods and properties with the types that UIKit declares, on
    // the main thread. The array is autoreleased, as the caller expects.
    unsafe {
        let list: *mut AnyObject = msg_send![class!(NSMutableArray), array];
        for (keys, title) in all.iter().filter(|(k, _)| k.modifiers.contains(EventModifiers::COMMAND) || k.modifiers.contains(EventModifiers::CONTROL)) {
            let flags: isize = FLAGS.iter().filter(|f| keys.modifiers.contains(f.1)).map(|f| f.0).sum();
            let (Some(input), Some(title)) = (input(keys.key), string(title)) else { continue };
            let command: *mut AnyObject = msg_send![class!(UIKeyCommand), keyCommandWithInput: &*input, modifierFlags: flags, action: sel!(rustuiKeyCommand:)];
            let _: () = msg_send![command, setDiscoverabilityTitle: &*title];
            let _: () = msg_send![command, setWantsPriorityOverSystemBehavior: true];
            let _: () = msg_send![list, addObject: command];
        }
        list
    }
}
/// `-[UIWindow rustuiKeyCommand:]`
extern "C-unwind" fn run(_: &AnyObject, _: Sel, command: &AnyObject) {
    // SAFETY: UIKit passes one of the commands above on the main thread.
    let (text, flags): (Option<String>, isize) = unsafe { (crate::pasteboard::text(msg_send![command, input]), msg_send![command, modifierFlags]) };
    let Some(key) = text.and_then(|t| KEYS.iter().find(|k| k.2 == t).map(|k| k.1).or_else(|| t.chars().next().map(KeyEquivalent::from))) else { return };
    LISTENER.with(|l| l.get()?.ivars().tell(|h, time| h.key_press(KeyPress { key, written: None, modifiers: modifiers(flags) }, time)));
}
/// What UIKit calls a key.
fn input(key: KeyEquivalent) -> Option<Retained<AnyObject>> {
    let own = key.character().to_string();
    string(KEYS.iter().find(|k| k.1 == key).map_or(&own, |k| k.2))
}

/// UIKeyModifierFlags.
const FLAGS: [(isize, EventModifiers); 4] =
    [(1 << 20, EventModifiers::COMMAND), (1 << 17, EventModifiers::SHIFT), (1 << 19, EventModifiers::OPTION), (1 << 18, EventModifiers::CONTROL)];
fn modifiers(flags: isize) -> EventModifiers {
    FLAGS.iter().filter(|f| flags & f.0 != 0).map(|f| f.1).collect()
}
/// Where the keys without a letter are on every keyboard, as a
/// UIKeyboardHIDUsage, and the strings that stand for them.
const KEYS: [(isize, KeyEquivalent, &str); 14] = [
    (0x28, KeyEquivalent::RETURN, "\r"),
    (0x29, KeyEquivalent::ESCAPE, "UIKeyInputEscape"),
    (0x2A, KeyEquivalent::DELETE, "\u{8}"),
    (0x2B, KeyEquivalent::TAB, "\t"),
    (0x2C, KeyEquivalent::SPACE, " "),
    (0x4A, KeyEquivalent::HOME, "UIKeyInputHome"),
    (0x4B, KeyEquivalent::PAGE_UP, "UIKeyInputPageUp"),
    (0x4C, KeyEquivalent::DELETE_FORWARD, "UIKeyInputDelete"),
    (0x4D, KeyEquivalent::END, "UIKeyInputEnd"),
    (0x4E, KeyEquivalent::PAGE_DOWN, "UIKeyInputPageDown"),
    (0x4F, KeyEquivalent::RIGHT_ARROW, "UIKeyInputRightArrow"),
    (0x50, KeyEquivalent::LEFT_ARROW, "UIKeyInputLeftArrow"),
    (0x51, KeyEquivalent::DOWN_ARROW, "UIKeyInputDownArrow"),
    (0x52, KeyEquivalent::UP_ARROW, "UIKeyInputUpArrow"),
];

/// `-[UIWindow pressesBegan:withEvent:]`
extern "C-unwind" fn began(this: &AnyObject, _: Sel, presses: &AnyObject, event: *mut AnyObject) {
    // SAFETY: UIKit passes a set of UIPress on the main thread.
    let press = unsafe { key_press(msg_send![presses, anyObject]) };
    let used = press.is_some_and(|p| LISTENER.with(|l| l.get()?.ivars().tell(|h, time| h.key_press(p, time))) == Some(true));
    if !used {
        // SAFETY: what the window would have done without this.
        unsafe { msg_send![super(this, class!(UIWindow)), pressesBegan: presses, withEvent: event] }
    }
}

/// What was pressed, unless it is for a text field of UIKit.
///
/// # Safety
/// With a UIPress or null.
unsafe fn key_press(press: *mut AnyObject) -> Option<KeyPress> {
    // SAFETY: as the caller says. Only keys of a keyboard have a UIKey.
    let (code, flags, plain, written, types) = unsafe {
        let key: *mut AnyObject = msg_send![press.as_ref()?, key];
        let key = key.as_ref()?;
        let code: isize = msg_send![key, keyCode];
        let flags: isize = msg_send![key, modifierFlags];
        let plain = crate::pasteboard::text(msg_send![key, charactersIgnoringModifiers]);
        let written = crate::pasteboard::text(msg_send![key, characters]);
        let responder: *mut AnyObject = msg_send![press, responder];
        let types = responder.as_ref().is_some_and(|r| msg_send![r, respondsToSelector: sel!(insertText:)]);
        (code, flags, plain, written, types)
    };
    let modifiers = modifiers(flags);
    // The one next to the digits does the same.
    let code = if code == 0x58 { 0x28 } else { code };
    let named = KEYS.iter().find(|k| k.0 == code).map(|k| k.1);
    let is_command = modifiers.contains(EventModifiers::COMMAND) || modifiers.contains(EventModifiers::CONTROL);
    if types && !is_command && named != Some(KeyEquivalent::ESCAPE) {
        return None;
    }
    let first = |text: Option<String>| text.and_then(|t| t.chars().next());
    // Keys such as shift write nothing.
    let key = named.or(first(plain).map(KeyEquivalent::from))?;
    Some(KeyPress { key, written: first(written).filter(|_| named.is_none()), modifiers })
}
