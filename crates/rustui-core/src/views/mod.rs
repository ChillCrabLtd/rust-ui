//! The built-in views.

mod controls;
mod field;
mod glass;
mod image;
mod list;
mod modifiers;
mod navigation;
mod presentation;
mod reader;
mod scroll;
mod shapes;
mod stacks;
mod tabs;
mod text;

pub use controls::*;
pub use field::*;
pub use glass::*;
pub use image::*;
pub use list::*;
pub use modifiers::*;
pub use navigation::*;
pub use presentation::*;
pub use reader::*;
pub use scroll::*;
pub use shapes::*;
pub use stacks::*;
pub use tabs::*;
pub use text::*;

pub use crate::view::{ForEach, ForEachBy};
