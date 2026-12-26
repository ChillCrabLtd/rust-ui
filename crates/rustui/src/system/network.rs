//! Whether the device is online, and how.

use crate::observable;

/// What the device is connected with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetworkInterface {
    Wifi,
    Cellular,
    Wired,
    #[default]
    Other,
}

/// The network as it is now, like `NWPathMonitor`. Views that read a field run
/// again when it changes: `if !NetworkMonitor::shared().is_connected.get() { Offline() }`.
///
/// In tests its fields can be set. It is a hint. Whether a server can be reached only a request can tell.
#[observable]
#[derive(Debug)]
pub struct NetworkMonitor {
    /// True until the system says otherwise.
    pub is_connected: bool,
    /// How it is connected.
    pub interface: NetworkInterface,
    /// Over cellular or a hotspot, which can cost the user money.
    pub is_expensive: bool,
    /// The user wants to save data.
    pub is_constrained: bool,
}
impl NetworkMonitor {
    /// The only one, which starts when it is first asked for.
    pub fn shared() -> NetworkMonitor {
        thread_local! {
            static SHARED: std::cell::OnceCell<NetworkMonitor> = const { std::cell::OnceCell::new() };
        }
        SHARED.with(|s| {
            s.get_or_init(|| {
                let monitor = NetworkMonitor(true, NetworkInterface::Other, false, false);
                if crate::platform::is_live() {
                    #[cfg(target_vendor = "apple")]
                    apple::follow(&monitor);
                    #[cfg(not(target_vendor = "apple"))]
                    super::missing("The state of the network is");
                }
                monitor
            })
            .clone()
        })
    }
}

#[cfg(target_vendor = "apple")]
mod apple {
    use super::{NetworkInterface, NetworkMonitor};
    use block2::{Block, RcBlock};
    use std::ffi::c_void;

    #[repr(C)]
    struct Queue([u8; 0]);
    #[link(name = "Network", kind = "framework")]
    unsafe extern "C" {
        static _dispatch_main_q: Queue;
        fn nw_path_monitor_create() -> *mut c_void;
        fn nw_path_monitor_set_queue(monitor: *mut c_void, queue: *const Queue);
        fn nw_path_monitor_set_update_handler(monitor: *mut c_void, handler: &Block<dyn Fn(*mut c_void)>);
        fn nw_path_monitor_start(monitor: *mut c_void);
        fn nw_path_get_status(path: *mut c_void) -> i32;
        fn nw_path_uses_interface_type(path: *mut c_void, kind: i32) -> bool;
        fn nw_path_is_expensive(path: *mut c_void) -> bool;
        fn nw_path_is_constrained(path: *mut c_void) -> bool;
    }
    const SATISFIED: i32 = 1;

    pub fn follow(monitor: &NetworkMonitor) {
        let monitor = monitor.clone();
        let changed = RcBlock::new(move |path: *mut c_void| {
            // SAFETY: called on the main thread with the network's path.
            unsafe {
                let uses = |kind| nw_path_uses_interface_type(path, kind);
                let interface = match () {
                    () if uses(1) => NetworkInterface::Wifi,
                    () if uses(2) => NetworkInterface::Cellular,
                    () if uses(3) => NetworkInterface::Wired,
                    () => NetworkInterface::Other,
                };
                monitor.is_connected.set(nw_path_get_status(path) == SATISFIED);
                monitor.interface.set(interface);
                monitor.is_expensive.set(nw_path_is_expensive(path));
                monitor.is_constrained.set(nw_path_is_constrained(path));
            }
        });
        // SAFETY: the monitor keeps the block, and is never released.
        unsafe {
            let system = nw_path_monitor_create();
            nw_path_monitor_set_queue(system, &raw const _dispatch_main_q);
            nw_path_monitor_set_update_handler(system, &changed);
            nw_path_monitor_start(system);
        }
    }
}
