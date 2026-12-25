//! Procedural macros for rustui. Use them through the `rustui` crate.

mod builder;
mod view;

use proc_macro::TokenStream;

/// Turns a struct into a view with SwiftUI-style property wrappers.
///
/// ```ignore
/// #[view]
/// struct Counter {
///     title: String,                    // passed in by the parent
///     #[state(0)] count: i32,           // owned and persisted; default is Default::default()
///     #[binding] is_on: bool,           // shared with the parent
///     #[environment] dismiss: Dismiss,  // supplied by an ancestor
/// }
/// ```
///
/// It also defines a function named after the struct that takes the plain and
/// bound fields in order: `Counter("Apples", is_on.binding())`.
#[proc_macro_attribute]
pub fn view(_: TokenStream, item: TokenStream) -> TokenStream {
    view::expand(item.into()).unwrap_or_else(|e| e.to_compile_error()).into()
}

/// Builds views with SwiftUI's syntax.
///
/// ```ignore
/// ui! {
///     VStack(alignment: .leading, spacing: 12) {
///         Text("Count: {self.count}").font(.title)
///         if self.count > 3 { Text("Many").foregroundStyle(.red) }
///         Button("Add") { self.count += 1 }
///     }
///     .padding(.horizontal, 16)
/// }
/// ```
///
/// Everything has a plain Rust equivalent; the macro only translates:
///
/// - `camelCase` names become `snake_case`
/// - `.leading` becomes the constant of the type the position expects
/// - `$name` becomes `self.name.binding()`
/// - `"{self.name}"` becomes `format!(..)`
/// - `self.name = x` in an action becomes `self.name.set(x)`
/// - closures clone the fields of `self` they mention
/// - `{ expression }` in place of a view inserts Rust code unchanged
#[proc_macro]
pub fn ui(input: TokenStream) -> TokenStream {
    builder::expand(input.into()).unwrap_or_else(|e| e.to_compile_error()).into()
}
