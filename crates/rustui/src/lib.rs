//! Apps for iOS and Android in Rust, with the syntax and the behaviour of SwiftUI.
//! One renderer draws the interface, so it is the same on both.
//!
//! ```
//! use rustui::prelude::*;
//!
//! #[view]
//! struct Counter {
//!     #[state(0)]
//!     count: i32,
//! }
//!
//! impl View for Counter {
//!     fn body(self) -> impl View {
//!         ui! {
//!             VStack(spacing: 12) {
//!                 Text("Count: {self.count}").font(.title)
//!                 Button("Add") { self.count += 1 }
//!                     .buttonStyle(.borderedProminent)
//!             }
//!         }
//!     }
//! }
//! # let mut host = rustui::Snapshot::default().host(|| Counter());
//! # host.frame(0.0);
//! ```
//!
//! # Start
//!
//! ```sh
//! cargo install --git https://github.com/ChillCrabLtd/rust-ui cargo-rustui
//! cargo rustui new notes
//! cd notes && cargo rustui run --hot
//! ```
//!
//! The [guides] go on from here, and [a table][swiftui] compares RustUI with
//! SwiftUI. There are [complete apps][examples] to read and to try.
//!
//! # What is where
//!
//! | | |
//! | --- | --- |
//! | [`prelude`] | Everything an app usually needs, in one `use` |
//! | [`view`](macro@view), [`ui!`], [`observable`], [`preview`](macro@preview), [`resources!`], [`app!`] | The macros |
//! | [`views`] | Views: text, controls, stacks, lists, navigation, charts |
//! | [`views::ViewExt`] | Modifiers, which every view has |
//! | [`state`] | State, bindings, the environment, `withAnimation` |
//! | [`gesture`], [`accessibility`], [`format`](mod@format), [`resource`], [`storage`], [`task`] | One subject each |
//! | [`system`] | Pickers, notifications, the keychain, folders, the network |
//! | [`TestApp`], [`Snapshot`] | Apps without a window, for tests and pictures |
//! | [`platform`], [`host`], [`shell`], [`render`] | What brings RustUI to a system. Apps rarely need them |
//!
//! # How to read these pages
//!
//! They show names as Rust writes them. Inside [`ui!`] you write those of SwiftUI:
//!
//! | In `ui!` | Here |
//! | --- | --- |
//! | `.lineLimit(2)` | [`line_limit`](views::ViewExt::line_limit) |
//! | `.font(.title)` | `.font(Font::TITLE)`: every `.name` is a constant, and those of an enum are its variants in capitals |
//! | `VStack(spacing: 8) { .. }` | `VStack(content).spacing(8)` |
//! | `$name` | `self.name.binding()` |
//!
//! [guides]: https://github.com/ChillCrabLtd/rust-ui/blob/main/docs/guide/README.md
//! [swiftui]: https://github.com/ChillCrabLtd/rust-ui/blob/main/docs/swiftui.md
//! [examples]: https://github.com/ChillCrabLtd/rust-ui/tree/main/examples

#[cfg(target_os = "ios")]
pub use rustui_core::ui_kit;
pub use rustui_core::{
    BindCx, SizeClasses, accessibility, attributed, audit, editing, format, geometry, gesture, host, keys, kurbo, peniko, picture, platform, preview, resource,
    scene, state, storage, style, task, view, views,
};
pub use rustui_macros::{animatable, layout, observable, preview, resources, ui, view};
pub use rustui_render as render;
pub use rustui_render::Snapshot;
pub use rustui_render::testing::{self, TestApp};
pub use rustui_shell as shell;

pub mod system;

// Lets the macros refer to this crate as `::rustui` from its own code.
extern crate self as rustui;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use rustui_core::inspect;

/// Everything an app usually needs.
pub mod prelude {
    pub use crate::system::{
        Coordinate, DateComponents, Keychain, KeychainAccessibility, NetworkInterface, NetworkMonitor, NotificationAction, NotificationCategory,
        NotificationContent, NotificationRequest, NotificationResponse, NotificationTrigger, Notifications, Permission, PermissionStatus, PhotosPicker,
        PhotosPickerFilter, PhotosPickerItem, SystemExt, UTType, UserNotificationCenter,
    };
    pub use crate::{animatable, layout, observable, preview, ui, view};
    pub use rustui_core::animation::{Animation, Transition};
    pub use rustui_core::attributed::{AttributeContainer, AttributedString, LinePattern, LineStyle};
    pub use rustui_core::format::{DateStyle, FormatStyle, Formatted, TimeStyle};
    pub use rustui_core::geometry::{
        Affine, Alignment, Angle, BezPath, Edge, HorizontalAlignment, Insets, Point, Proposal, Rect, Size, UnitPoint, Vec2, VerticalAlignment,
    };
    pub use rustui_core::gesture::{
        CoordinateSpace, DragGesture, DragValue, ExclusiveValue, Gesture, GestureState, LongPressGesture, MagnifyGesture, MagnifyValue, RotateGesture,
        RotateValue, SequenceValue, SimultaneousValue, SpatialTapGesture, SpatialTapValue, TapGesture, Transaction,
    };
    pub use rustui_core::keys::{EventModifiers, KeyEquivalent, KeyboardShortcut};
    pub use rustui_core::platform::{CachePolicy, ImpactWeight, SensoryFeedback, UrlRequest, UrlSession};
    pub use rustui_core::resource::{ImageResource, Locale, LocalizedStringResource};
    pub use rustui_core::state::{AppStorage, Binding, Environment, State, with_animation, with_animation_completion};
    pub use rustui_core::storage::{AppStorageValue, StoredValue};
    pub use rustui_core::style::{
        Axis, Color, ColorScheme, ColorSchemeContrast, ControlSize, DynamicTypeSize, Font, FontDesign, FontWeight, FontWidth, LayoutDirection,
        LegibilityWeight, TextAlignment, TextCase, TruncationMode,
    };
    pub use rustui_core::task::{Task, detached, run_on_main, sleep, spawn, with_checked_continuation};
    pub use rustui_core::view::{AnyView, Either, Group, Identifiable, IndexSet, IntoLabel, RemoveAndMove, View};
    pub use rustui_core::views::*;
    pub use rustui_core::{
        AccessibilityReduceMotion, AccessibilityReduceTransparency, AccessibilityVoiceOverEnabled, Dismiss, EnvironmentKey, HorizontalSizeClass,
        RedactionReasons, ScenePhase, UserInterfaceSizeClass, VerticalSizeClass,
    };
}

/// Defines the entry points of an app whose root view is `$root`.
///
/// Use it once, in the library crate of the app. It creates `run()` for `main`
/// on desktop and iOS, and `android_main` on Android.
#[macro_export]
macro_rules! app {
    ($root:expr) => {
        /// Runs the app; does not return on iOS.
        pub fn run() {
            $crate::shell::run(|| $root);
        }
        /// Found by name in new versions of the code while the app runs.
        #[cfg(debug_assertions)]
        #[doc(hidden)]
        pub fn __rustui_root() -> $crate::view::AnyView {
            $crate::view::AnyView::new($root)
        }
        #[cfg(target_os = "android")]
        #[unsafe(no_mangle)]
        fn android_main(app: $crate::shell::AndroidApp) {
            $crate::shell::run_android(app, || $root);
        }
    };
}
