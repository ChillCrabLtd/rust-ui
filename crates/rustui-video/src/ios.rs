//! AVFoundation's player in AVKit's view controller.

use crate::VideoPlayer;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{DefinedClass, Encode, Encoding, MainThreadMarker, MainThreadOnly, class, define_class, extern_class, msg_send, sel};
use objc2_foundation::{NSKeyValueObservingOptions, NSObjectNSKeyValueObserverRegistration, NSString, NSURL};
use objc2_ui_kit::{UIResponder, UIViewController};
use rustui::prelude::*;
use rustui::state::Observed;
use rustui::ui_kit::{Context, UIViewControllerRepresentable};
use std::cell::OnceCell;
use std::ffi::c_void;

/// `CMTime`: a value in parts of a second.
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}
// SAFETY: the struct as CoreMedia declares it.
unsafe impl Encode for Time {
    const ENCODING: Encoding = Encoding::Struct("?", &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING]);
}
impl Time {
    /// Whether it is a number, and not endless or unknown.
    fn seconds(self) -> Option<f64> {
        const VALID: u32 = 1;
        let (value, scale) = (self.value, self.scale);
        (self.flags & 0b11101 == VALID && scale > 0).then(|| value as f64 / f64::from(scale))
    }
    fn of(seconds: f64) -> Self {
        Time { value: (seconds * 600.0).round() as i64, scale: 600, flags: 1, epoch: 0 }
    }
}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}
#[link(name = "AVKit", kind = "framework")]
unsafe extern "C" {}

pub struct Player {
    player: Retained<NSObject>,
    observer: OnceCell<Retained<Observer>>,
}
const STATUS: &str = "timeControlStatus";
impl Player {
    pub fn new(url: &str) -> Self {
        let url = if url.contains("://") { NSURL::URLWithString(&NSString::from_str(url)) } else { Some(NSURL::fileURLWithPath(&NSString::from_str(url))) };
        if url.is_none() {
            eprintln!("rustui: a player got something that is not an address");
        }
        // SAFETY: AVPlayer's class methods and initializers, on the main thread.
        let player = unsafe {
            match url {
                Some(url) => msg_send![class!(AVPlayer), playerWithURL: &*url],
                None => msg_send![class!(AVPlayer), new],
            }
        };
        Player { player, observer: OnceCell::new() }
    }
    pub fn watch(&self, is_playing: &Observed<bool>) {
        let mtm = MainThreadMarker::new().expect("players are made on the main thread");
        let observer = Observer::alloc(mtm).set_ivars(is_playing.clone());
        // SAFETY: NSObject's initializer. `Drop` removes the observer.
        unsafe {
            let observer: Retained<Observer> = msg_send![super(observer), init];
            let options = NSKeyValueObservingOptions::empty();
            self.player.addObserver_forKeyPath_options_context(&observer, &NSString::from_str(STATUS), options, std::ptr::null_mut());
            let _ = self.observer.set(observer);
        }
    }
    pub fn play(&self) {
        // SAFETY: a method of AVPlayer without arguments.
        unsafe { msg_send![&*self.player, play] }
    }
    pub fn pause(&self) {
        // SAFETY: a method of AVPlayer without arguments.
        unsafe { msg_send![&*self.player, pause] }
    }
    pub fn seek(&self, seconds: f64) {
        // SAFETY: takes a CMTime, which `Time` is.
        unsafe { msg_send![&*self.player, seekToTime: Time::of(seconds)] }
    }
    pub fn current_time(&self) -> f64 {
        // SAFETY: returns a CMTime, which `Time` is.
        let time: Time = unsafe { msg_send![&*self.player, currentTime] };
        time.seconds().unwrap_or(0.0)
    }
    pub fn duration(&self) -> Option<f64> {
        // SAFETY: the player may have no item, and an item has a CMTime.
        unsafe {
            let item: Option<Retained<AnyObject>> = msg_send![&*self.player, currentItem];
            let time: Time = msg_send![&*item?, duration];
            time.seconds()
        }
    }
    pub fn set_muted(&self, muted: bool) {
        // SAFETY: a property that is a BOOL.
        unsafe { msg_send![&*self.player, setMuted: muted] }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        if let Some(observer) = self.observer.get() {
            // SAFETY: it was added once.
            unsafe { self.player.removeObserver_forKeyPath(observer, &NSString::from_str(STATUS)) };
        }
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUIPlayerObserver"]
    #[ivars = Observed<bool>]
    pub struct Observer;

    unsafe impl NSObjectProtocol for Observer {}

    impl Observer {
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn changed(&self, _: Option<&NSString>, player: Option<&AnyObject>, _: Option<&AnyObject>, _: *mut c_void) {
            // AVFoundation says that it calls this on the main thread. If it ever did
            // not, the field, which belongs there, would be touched by two threads.
            // SAFETY: a method of all objects, with one of this class that takes an
            // object. Both are kept until it has run.
            unsafe {
                if MainThreadMarker::new().is_some() {
                    self.tell(player);
                } else {
                    msg_send![self, performSelectorOnMainThread: sel!(refresh:), withObject: player, waitUntilDone: false]
                }
            }
        }
        #[unsafe(method(refresh:))]
        fn refresh(&self, player: Option<&AnyObject>) {
            self.tell(player);
        }
    }
);

impl Observer {
    fn tell(&self, player: Option<&AnyObject>) {
        // SAFETY: a property of the player.
        let status: isize = player.map_or(0, |p| unsafe { msg_send![p, timeControlStatus] });
        self.ivars().set(status != 0);
    }
}

extern_class!(
    #[unsafe(super(UIViewController, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    pub struct AVPlayerViewController;
);

#[view]
impl UIViewControllerRepresentable for VideoPlayer {
    type UIViewControllerType = AVPlayerViewController;
    fn make_ui_view_controller(&self, _: &Context<()>) -> Retained<AVPlayerViewController> {
        // SAFETY: called on the main thread.
        unsafe { msg_send![class!(AVPlayerViewController), new] }
    }
    fn update_ui_view_controller(&self, controller: &AVPlayerViewController, _: &Context<()>) {
        let player = &self.player.system.player;
        // SAFETY: a property that holds an AVPlayer.
        unsafe {
            let current: Option<Retained<NSObject>> = msg_send![controller, player];
            if current.as_ref() != Some(player) {
                let _: () = msg_send![controller, setPlayer: &**player];
            }
        }
    }
    /// Another view may show the player next.
    fn dismantle_ui_view_controller(controller: &AVPlayerViewController, _: &()) {
        // SAFETY: a property that can be null.
        unsafe { msg_send![controller, setPlayer: None::<&NSObject>] }
    }
}
