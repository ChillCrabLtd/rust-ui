//! The platform-independent core of rustui.
//!
//! - [`view`]: the `View` trait and composition
//! - [`state`]: `State`, `Binding`, `Environment`
//! - [`views`]: built-in views and modifiers
//! - [`editing`]: what the system's keyboard and pasteboard talk to
//! - [`keys`]: shortcuts on attached keyboards
//! - [`resource`]: translated strings and images shipped with the app
//! - [`accessibility`]: what screen readers and UI tests find on screen
//! - [`audit`]: checks a screen for what makes it hard to use
//! - [`host`]: runs a view tree headlessly, turning input into display lists

pub mod accessibility;
#[cfg(target_os = "android")]
pub mod android_kit;
pub mod animation;
pub mod attributed;
pub mod audit;
mod built_in;
mod component;
mod contest;
pub mod date;
pub mod editing;
mod element;
mod env;
pub mod format;
pub mod geometry;
pub mod gesture;
pub mod host;
#[cfg(debug_assertions)]
mod hot;
#[cfg(debug_assertions)]
pub mod inspect;
pub mod keys;
pub mod picture;
pub mod platform;
pub mod preview;
pub mod resource;
pub mod scene;
pub mod state;
pub mod storage;
pub mod style;
mod symbol_metrics;
pub mod task;
pub mod text;
mod type_metrics;
#[cfg(target_os = "ios")]
pub mod ui_kit;
pub mod view;
pub mod views;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_access;

pub use element::{BindCx, BuildCx, DragValue};
pub use env::{
    AccessibilityReduceMotion, AccessibilityReduceTransparency, AccessibilityVoiceOverEnabled, Dismiss, EnvironmentKey, HorizontalSizeClass, RedactionReasons,
    ScenePhase, SizeClasses, UserInterfaceSizeClass, VerticalSizeClass,
};
pub use kurbo;
pub use peniko;
