//! The platform-independent core of rustui.
//!
//! - [`view`]: the `View` trait and composition
//! - [`state`]: `State`, `Binding`, `Environment`
//! - [`views`]: built-in views and modifiers
//! - [`editing`]: what the system's keyboard and pasteboard talk to
//! - [`resource`]: translated strings and images shipped with the app
//! - [`host`]: runs a view tree headlessly, turning input into display lists

pub mod animation;
mod built_in;
mod component;
pub mod date;
pub mod editing;
mod element;
mod env;
pub mod geometry;
pub mod host;
pub mod platform;
pub mod resource;
pub mod scene;
pub mod state;
pub mod style;
pub mod task;
pub mod text;
pub mod view;
pub mod views;

#[cfg(test)]
mod tests;

pub use element::{BindCx, BuildCx, DragValue};
pub use env::{Dismiss, EnvironmentKey};
pub use kurbo;
pub use peniko;
