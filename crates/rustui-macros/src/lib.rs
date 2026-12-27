//! Procedural macros for rustui. Use them through the `rustui` crate.

mod animatable;
mod builder;
mod check;
#[cfg(test)]
mod fuzz;
mod layout;
mod observable;
mod preview;
mod resources;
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
///     #[focus_state] typing: bool,      // whether the field with `.focused($typing)` has focus
///     #[accessibility_focus_state] heard: bool, // the same for VoiceOver and `.accessibilityFocused($heard)`
///     #[environment] dismiss: Dismiss,  // supplied by an ancestor
///     #[environment(Density)] scale: f64, // the same, for an `EnvironmentKey`
///     #[gesture_state(1.0)] zoom: f64,  // goes back to 1.0 when the gesture ends
///     #[scaled_metric(16)] gap: f64,    // grows with the text size
///     #[namespace] space: Namespace,    // for `.matchedGeometryEffect(id: .., in: self.space)`
///     #[app_storage("name", "")] name: String, // kept on the device under this key
///     #[scene_storage("tab")] tab: i64, // kept until the window is closed
///     #[state_object] cart: Cart,       // an `#[observable]` model of its own
/// }
/// ```
///
/// It also defines a function named after the struct that takes the plain and
/// bound fields in order: `Counter("Apples", is_on.binding())`.
///
/// On an `impl UIViewRepresentable for ..` or `impl UIViewControllerRepresentable
/// for ..` it makes the struct a view that shows something of UIKit, and on an
/// `impl AndroidViewRepresentable for ..` one that shows a view of Android. On
/// other systems the implementation is left out, and the view says that it is
/// missing. A struct with both needs a `cfg` before each, as only one of them can
/// make it a view:
///
/// ```ignore
/// #[cfg(target_os = "ios")]
/// #[view]
/// impl UIViewRepresentable for Stars { .. }
///
/// #[cfg(not(target_os = "ios"))]
/// #[view]
/// impl AndroidViewRepresentable for Stars { .. }
/// ```
#[proc_macro_attribute]
pub fn view(attribute: TokenStream, item: TokenStream) -> TokenStream {
    or_as_it_was(view::expand(attribute.into(), item.clone().into()), item)
}

/// After a mistake the struct is still there, so that nothing else complains
/// that it is missing.
fn or_as_it_was(made: syn::Result<proc_macro2::TokenStream>, item: TokenStream) -> TokenStream {
    made.map(Into::into).unwrap_or_else(|e| TokenStream::from_iter([check::beside(Some(e)).into(), item]))
}

/// Has the numbers in a shape or a view follow the animation when they change,
/// like SwiftUI's `@Animatable`.
///
/// ```ignore
/// #[animatable]
/// struct Wedge {
///     end: f64,
///     #[animatable_ignored]
///     clockwise: bool,
/// }
/// impl Shape for Wedge { .. }
///
/// #[animatable]
/// #[view]
/// struct Amount { value: f64 }
/// ```
///
/// It also defines a function named after a shape that takes its fields in
/// order: `Wedge(90.0, true)`. Numbers, points, sizes and colours can animate. The `body` of a view runs
/// for every frame of the animation, with the values in between.
#[proc_macro_attribute]
pub fn animatable(_: TokenStream, item: TokenStream) -> TokenStream {
    or_as_it_was(animatable::expand(item.clone().into()), item)
}

/// Lets a layout of your own take views in braces, like a stack.
///
/// ```ignore
/// #[layout]
/// struct Flow { spacing: f64 }
/// impl Layout for Flow { .. }
///
/// ui! { Flow(spacing: 8) { Text("A"); Text("B") } }
/// ```
///
/// It defines a function named after the struct that takes its fields and then the
/// views: `Flow(8, (Text("A"), Text("B")))`. The layout by itself, for `AnyLayout`,
/// is `Flow { spacing: 8.0 }`.
#[proc_macro_attribute]
pub fn layout(_: TokenStream, item: TokenStream) -> TokenStream {
    or_as_it_was(layout::expand(item.clone().into()), item)
}

/// Turns a struct into a model that views can share, like SwiftUI's
/// `@Observable`.
///
/// ```ignore
/// #[observable]
/// #[derive(Default)]
/// struct Cart {
///     items: Vec<Item>,
///     coupon: String,
///     #[observation_ignored] log: Log,  // changes to it run no view
/// }
/// impl Cart {
///     fn add(&self, item: Item) {
///         self.items.update(|i| i.push(item));
///     }
/// }
/// ```
///
/// Copies of a model share its values. Each field becomes an `Observed` value,
/// with the methods of `State`: a view that reads `cart.items` runs again when
/// the items change, but not when the coupon does. In `ui!`, `$cart.coupon` is
/// a binding, and `self.cart.coupon = x` works in actions.
///
/// It also defines a function named after the struct that takes the fields in
/// order: `Cart(vec![], "")`.
#[proc_macro_attribute]
pub fn observable(_: TokenStream, item: TokenStream) -> TokenStream {
    or_as_it_was(observable::expand(item.clone().into()), item)
}

/// Shows what a function returns with `cargo rustui preview`, like SwiftUI's
/// `#Preview`. It is left out of release builds.
///
/// ```ignore
/// #[preview]
/// fn empty_list() -> impl View {
///     NoteList(vec![])
/// }
/// #[preview("A long title")]
/// fn long_title() -> impl View { .. }
/// ```
#[proc_macro_attribute]
pub fn preview(attribute: TokenStream, item: TokenStream) -> TokenStream {
    or_as_it_was(preview::expand(attribute.into(), item.clone().into()), item)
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
/// - `$name` becomes `self.name.binding()`, and `$model.name` a binding to a field
/// - `"{self.name}"` becomes `format!(..)`, or text to translate where text is shown
/// - `self.name = x` in an action becomes `self.name.set(x)`
/// - closures clone the fields of `self` they mention
/// - `{ expression }` in place of a view inserts Rust code unchanged
#[proc_macro]
pub fn ui(input: TokenStream) -> TokenStream {
    builder::expand(input.into()).into()
}

/// Gives names to the files in the app's `resources` folder.
///
/// Write it once, at the top of the app's library crate:
///
/// ```ignore
/// rustui::resources!();
/// ```
///
/// | In `resources/` | In code |
/// | --- | --- |
/// | `images/logo.png`, `logo@2x.png`, `logo.dark.png` | `Image(.logo)` |
/// | `images/map.svg`, sharp at any size | `Image(.map)` |
/// | `icons/crab.svg`, with the size and colour of text | `Image(.crab)`, `Label("Crab", image: .crab)` |
/// | `fonts/Pacifico.ttf` | `.font(.custom("Pacifico", size: 20))` |
/// | `colors.toml`: `brand = { light = "#FF6600", dark = "#0066FF" }` | `.foregroundStyle(.brand)`, `Color(.brand)` |
/// | `strings/en.toml`: `greeting = "Hello"` | `Text(.greeting)` |
/// | `strings/en-US.toml`: `"Hello {name}" = "Hi {name}"` | `Text("Hello {name}")` |
///
/// Images and colours follow light and dark appearance, and strings follow the
/// language, without any code. A text that depends on a number has a form for
/// each case of its language: `{ one = "{n} guest", other = "{n} guests" }`.
///
/// Outside `ui!` the names are constants: `Color::BRAND`, `ImageResource::LOGO`,
/// `LocalizedStringResource::GREETING`. Other modules see them after
/// `use crate::app_resources::*;`.
///
/// Everything is part of the program itself, which is built again when a file
/// changes. A new file is noticed the next time the crate is compiled.
///
/// A string is given as the path when the folder is not `resources`.
#[proc_macro]
pub fn resources(input: TokenStream) -> TokenStream {
    resources::expand(input.into()).unwrap_or_else(|e| e.to_compile_error()).into()
}
