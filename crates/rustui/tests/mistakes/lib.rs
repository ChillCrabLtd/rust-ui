//! Every mistake here gives exactly one error, at the word before `=>`, with
//! the text after it. `mistakes.rs` compares that with the compiler.
#![allow(dead_code)]

use rustui::prelude::*;

#[view]
struct Card {
    title: String,
    subtitle: String,
}
impl View for Card {
    fn body(self) -> impl View {
        ui! { Text("{self.title} {self.subtitle}") }
    }
}

#[view]
struct Screen {
    #[state]
    count: i32,
    #[state]
    on: bool,
    #[state]
    name: String,
    items: Vec<i32>,
}
impl View for Screen {
    fn body(self) -> impl View {
        ui! { Text("{self.name}") }
    }
}

impl Screen {
    // Arguments

    fn missing_colon(self) -> impl View {
        ui! { VStack(spacing 16) { Text("a").font(.title) } } //~ spacing => `spacing` needs a colon: `spacing: 16`
    }
    fn missing_colon_before_a_name(self) -> impl View {
        ui! { VStack(alignment .leading, spacing: 4) { Text("a") } } //~ alignment => `alignment` needs a colon: `alignment: .leading`
    }
    fn equals_for_a_colon(self) -> impl View {
        ui! { VStack(spacing = 16) { Text("a") } } //~ spacing => `spacing` needs a colon: `spacing: 16`
    }
    fn missing_colon_in_a_modifier(self) -> impl View {
        ui! { Text("a").frame(width 16, height: 20) } //~ width => `width` needs a colon: `width: 16`
    }
    fn missing_colon_in_a_font(self) -> impl View {
        ui! { Text("a").font(.system(size 16)) } //~ size => `size` needs a colon: `size: 16`
    }
    fn missing_comma(self) -> impl View {
        ui! { VStack(alignment: .leading spacing: 8) { Text("a") } } //~ spacing => a comma is missing before `spacing:`
    }
    fn missing_value(self) -> impl View {
        ui! { VStack(spacing: ) { Text("a") } } //~ spacing => `spacing:` needs a value
    }
    fn misspelt_label(self) -> impl View {
        ui! { VStack(spacng: 16) { Text("a") } } //~ spacng => `VStack` has no `spacng:`; did you mean `spacing:`?
    }
    fn misspelt_label_of_a_modifier(self) -> impl View {
        ui! { Text("a").frame(widht: 16) } //~ widht => `.frame` has no `widht:`; did you mean `width:`?
    }
    fn unknown_label(self) -> impl View {
        ui! { HStack(padding: 16) { Text("a") } } //~ padding => `HStack` has no `padding:`; it is written `HStack(alignment:spacing:)`
    }
    fn label_where_none_belongs(self) -> impl View {
        ui! { Label(title: "a", systemImage: "star") } //~ title => this value has no label; write `Label("a")`
    }
    fn label_of_a_modifier_where_none_belongs(self) -> impl View {
        ui! { Text("a").foregroundStyle(color: .red) } //~ color => this value has no label; write `.foregroundStyle(.red)`
    }
    fn value_without_its_label(self) -> impl View {
        ui! { VStack(16) { Text("a") } } //~ 16 => this value needs a label, as in `VStack(alignment:spacing:)`
    }
    fn nothing_belongs_in_parentheses(self) -> impl View {
        ui! { VStack { Divider(4) } } //~ 4 => `Divider` takes nothing in parentheses
    }
    fn wrong_order(self) -> impl View {
        ui! { VStack(spacing: 16, alignment: .leading) { Text("a") } } //~ alignment => `alignment:` goes before `spacing:`, as in `VStack(alignment:spacing:)`
    }
    fn wrong_order_that_changes_the_meaning(self) -> impl View {
        ui! { Toggle(isOn: $on, "Lamp") } //~ "Lamp" => the value without a label goes before `isOn:`
    }
    fn label_twice(self) -> impl View {
        ui! { VStack(spacing: 1, spacing: 2) { Text("a") } } //~ spacing: 2 => `spacing:` is here twice
    }

    // Views of the app

    fn misspelt_label_of_an_own_view(self) -> impl View {
        ui! { Card(titel: "a", subtitle: "b") } //~ titel => no field `titel` on type `&CardLabels`
    }
    fn wrong_order_of_an_own_view(self) -> impl View {
        ui! { Card(subtitle: "a", "b") } //~ subtitle => this label is in the wrong place
    }
    fn missing_argument(self) -> impl View {
        ui! { Card("a") } //~ Card => this function takes 2 arguments but 1 argument was supplied
    }

    // Names

    fn misspelt_view(self) -> impl View {
        ui! { VStak(spacing: 16) { Text("a").font(.title) } } //~ VStak => cannot find function, tuple struct or tuple variant `VStak`
    }
    fn misspelt_modifier(self) -> impl View {
        ui! { Text("a").pading(16).font(.title) } //~ pading => no method named `pading` found for struct
    }
    fn misspelt_modifier_with_a_name(self) -> impl View {
        ui! { Text("a").foregroundStyel(.red) } //~ foregroundStyel => there is no modifier `.foregroundStyel`; did you mean `.foregroundStyle`?
    }
    fn misspelt_colour(self) -> impl View {
        ui! { Text("a").foregroundStyle(.redd) } //~ redd => named `REDD` found for struct
    }
    fn misspelt_font(self) -> impl View {
        ui! { Text("a").font(.titel) } //~ titel => named `TITEL` found for struct
    }
    fn unknown_field_in_text(self) -> impl View {
        ui! { Text("{self.conut} times") } //~ "{self => no field `conut` on type `Screen`
    }
    fn unknown_field_in_an_action(self) -> impl View {
        ui! { Button("a") { self.conut += 1 } } //~ conut => no field `conut` on type `Screen`
    }
    fn unknown_field_of_a_binding(self) -> impl View {
        ui! { Toggle("a", isOn: $onn) } //~ onn => no field `onn` on type `Screen`
    }

    // Braces and dots

    fn views_without_braces(self) -> impl View {
        ui! { VStack(spacing: 16) } //~ VStack => the views of `VStack` go in braces: `VStack { .. }`
    }
    fn label_without_icon(self) -> impl View {
        ui! { Label { Text("a") } } //~ Label => a label with views needs an icon too
    }
    fn if_without_braces(self) -> impl View {
        ui! { VStack { if self.on.get() Text("a") Text("b") } } //~ Text("a") => the views of `if` go in braces: `if .. { .. }`
    }
    fn else_without_braces(self) -> impl View {
        ui! { VStack { if self.on.get() { Text("a") } else Text("b") } } //~ Text("b") => the views of `else` go in braces
    }
    fn for_without_braces(self) -> impl View {
        ui! { VStack { for i in 0..3 Text("{i}") } } //~ Text => the views of `for` go in braces: `for .. { .. }`
    }
    fn dot_without_a_modifier(self) -> impl View {
        ui! { VStack { Text("a"). Text("b") } } //~ . Text => expected a modifier after this dot
    }
    fn unclosed_placeholder(self) -> impl View {
        ui! { Text("{self.count times") } //~ "{self => this `{` is never closed; write `{{` for a brace
    }
    fn let_without_a_semicolon(self) -> impl View {
        ui! {
            let n = self.count.get() + 1 //~ let => this `let` needs a `;` at its end
            Text("{n}").font(.title)
        }
    }

    // Values

    fn number_for_a_view(self) -> impl View {
        ui! { VStack { 5 Text("a") } } //~ 5 => this is not a view; `Text("5")` shows it
    }
    fn string_for_a_view(self) -> impl View {
        ui! { VStack { "Hello" } } //~ "Hello" => text is shown with a view: `Text("Hello")`
    }
    fn list_for_a_view(self) -> impl View {
        ui! { VStack { self.items } } //~ self => `Vec<i32>` is not a view
    }
    fn text_of_a_list(self) -> impl View {
        ui! { Text(self.items) } //~ self => `Vec<i32>` cannot be shown as text
    }
    fn list_for_a_label(self) -> impl View {
        ui! { Button(self.items) {} } //~ self => `Vec<i32>` cannot be a label
    }
    fn list_in_text(self) -> impl View {
        ui! { Text("{self.items}") } //~ "{self => `Vec<i32>` doesn't implement `std::fmt::Display`
    }
    fn text_for_a_number(self) -> impl View {
        ui! { VStack(spacing: "a") { Text("b") } } //~ "a" => the trait bound `f64: From<&str>` is not satisfied
    }
    fn value_for_a_binding(self) -> impl View {
        ui! { Toggle("a", isOn: true) } //~ true => `isOn:` needs a binding, such as `$name`
    }

    // One mistake does not hide another

    fn three_mistakes(self) -> impl View {
        ui! {
            VStack(spacng: 8) { //~ spacng => did you mean `spacing:`?
                Text("a").pading(4) //~ pading => no method named `pading`
                Text("{self.conut}") //~ "{self => no field `conut`
            }
        }
    }
}

// Attributes

#[view]
struct Misspelt {
    #[stat(0)] //~ stat => there is no `#[stat]`; did you mean `#[state]`?
    count: i32,
}
impl View for Misspelt {
    fn body(self) -> impl View {
        ui! { Button("{self.count}") { self.count += 1 } }
    }
}
#[view]
struct Twice {
    #[state]
    #[binding] //~ # => a field can only have one property wrapper
    count: i32,
}
#[view]
struct Unnamed(String); //~ ( => #[view] needs fields with names
#[view] //~ # => #[view] goes on a struct
enum Choice {
    One,
}
#[view]
struct Wrapped;
#[view]
impl Drop for Wrapped { //~ Drop => #[view] goes on a struct, or on an implementation of UIViewRepresentable
    fn drop(&mut self) {}
}
#[observable]
#[derive(Hash)] //~ Hash => an observable model is shared, and can only derive `Default` and `Debug`
struct Model {
    name: String,
}

#[view]
struct NoBody;
fn a_view_without_a_body() -> impl View {
    ui! { NoBody() } //~ NoBody => `NoBody` is not a view
}
