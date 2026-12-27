//! Frames in step with the display, which can be of 60, 90 or 120 a second.

use rustui_core::task;
use std::cell::Cell;
use std::ffi::c_void;

/// `AChoreographer`.
#[repr(C)]
struct Choreographer([u8; 0]);
#[link(name = "android")]
unsafe extern "C" {
    fn AChoreographer_getInstance() -> *mut Choreographer;
    fn AChoreographer_postFrameCallback(choreographer: *mut Choreographer, callback: unsafe extern "C" fn(std::ffi::c_long, *mut c_void), data: *mut c_void);
}

thread_local! {
    static STATE: Cell<State> = const { Cell::new(State::Idle) };
}
#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    /// The display was asked to say when the next frame starts.
    Asked,
    /// It has.
    Started,
}

unsafe extern "C" fn started(_: std::ffi::c_long, _: *mut c_void) {
    STATE.set(State::Started);
    task::wake_main();
}

/// Asks to be woken when the display starts its next frame. Call it on the main
/// thread, whose looper the answer comes through.
pub fn ask() {
    if STATE.get() != State::Idle {
        return;
    }
    // SAFETY: the main thread has a looper, which android-activity made and winit
    // polls; the function of the callback has the right type and needs no data.
    unsafe {
        let choreographer = AChoreographer_getInstance();
        if !choreographer.is_null() {
            STATE.set(State::Asked);
            AChoreographer_postFrameCallback(choreographer, started, std::ptr::null_mut());
        }
    }
}
/// Whether a frame that was asked for has started since the last call.
pub fn has_started() -> bool {
    let started = STATE.get() == State::Started;
    if started {
        STATE.set(State::Idle);
    }
    started
}
