# State and data

The screen follows from data. You change the data, and the views that read it run again.

## What a view remembers

```rust
use rustui::prelude::*;

#[view]
pub struct Lamp {
    #[state(false)]
    is_on: bool,
    #[state]
    name: String,
}

impl View for Lamp {
    fn body(self) -> impl View {
        ui! {
            VStack {
                Image(systemName: if self.is_on.get() { "sun.max.fill" } else { "moon" })
                Toggle("On", isOn: $is_on)
                TextField("Name", text: $name)
                Button("Off") { self.is_on = false }
            }
        }
    }
}
```

- `#[state(false)]` gives the first value. Without one it is the default of the type.
- Read a state with `self.is_on.get()`. In text `"{self.name}"` is enough.
- Change it with `self.is_on = false` or `self.count += 1` inside `ui!`, and with `self.is_on.set(false)` elsewhere. `self.items.update(|items| items.push(x))` changes it in place.
- A state lives as long as its view is there. Setting the value that it already has does nothing.

## Give a state to another view

`$name` makes a binding. The other view takes it with `#[binding]`, and both work with the same value:

```rust
use rustui::prelude::*;

#[view]
pub struct Volume {
    #[binding]
    level: f64,
}
impl View for Volume {
    fn body(self) -> impl View {
        ui! { Slider(value: $level, in: 0.0..=1.0) }
    }
}

#[view]
pub struct Player {
    #[state(0.5)]
    level: f64,
}
impl View for Player {
    fn body(self) -> impl View {
        ui! {
            Volume($level)
            Button("Quiet") { self.level = 0.0 }
        }
    }
}
```

`$user.name` is a binding to a field of a value. `Binding::new(read, write)` makes one of two functions.

## Share a model

Data that several views use goes into an `#[observable]` struct. Its copies all share the same values, and every field knows who reads it: a view that shows the coupon does not run again when an item is added.

```rust
use rustui::prelude::*;

#[observable]
#[derive(Default)]
pub struct Cart {
    pub items: Vec<String>,
    pub coupon: String,
}
impl Cart {
    fn add(&self, item: &str) {
        self.items.update(|items| items.push(item.into()));
    }
}

#[view]
pub struct Shop {
    /// Made when the view appears, and kept with it.
    #[state_object]
    cart: Cart,
}
impl View for Shop {
    fn body(self) -> impl View {
        ui! {
            VStack {
                Button("Add an apple") { self.cart.add("Apple") }
                CartView()
            }
            .environment((*self.cart).clone())
        }
    }
}

#[view]
pub struct CartView {
    /// From a view further up.
    #[environment]
    cart: Cart,
}
impl View for CartView {
    fn body(self) -> impl View {
        let count = self.cart.items.with(Vec::len);
        ui! {
            Text("{count} items")
            TextField("Coupon", text: $cart.coupon)
        }
    }
}
```

- `#[state_object(Cart::load(folder))]` makes the model with an expression, which can use the plain fields of the view.
- `.environment(value)` gives a value to everything inside. `#[environment]` reads it by its type.
- The system has values there too: `locale: Locale`, `dismiss: Dismiss`, `phase: ScenePhase`, and `#[environment(HorizontalSizeClass)] across: UserInterfaceSizeClass`.

## Keep a value on the device

```rust
use rustui::prelude::*;

#[view]
pub struct Settings {
    #[app_storage("name", "Nobody")]
    name: String,
    /// Kept for this window until it is closed.
    #[scene_storage("tab")]
    tab: i32,
}
impl View for Settings {
    fn body(self) -> impl View {
        ui! { TextField("Name", text: $name) }
    }
}
```

For files, see [Network and storage](network.md).

## What runs again

A `body` runs again when something changes that it has read, or when its parent passes it other values. Values are compared with `==`; what has none, such as a closure, counts as changed. Small views are therefore better than large ones: each runs only for its own data. `cargo rustui snapshot --views` prints how often each has run.

A `body` can run at any time, so it should only read. Do work in actions and in `.task`:

<!-- view: #[state] text: String, #[state] found: Vec<String> -->
```rust
TextField("Search", text: $text)
    .onChange(of: self.text.get()) { |old, new| println!("{old} is now {new}") }
Text("{self.found.get().len()} found")
    .task(id: self.text.get()) {
        // Starts again with each new text, and ends with the view.
        sleep(std::time::Duration::from_millis(300)).await;
        self.found = vec![self.text.get()];
    }
```

## When Rust complains that something was moved

Actions keep what they use. `ui!` gives each its own copy of the fields of `self`, of `self` itself, and of everything that `ui!` has given a name: the item of a `ForEach`, and what `if let`, `match` and `let` inside `ui!` bind. So this works, though three actions use the same item:

<!-- view: #[state(vec!["a".to_string()])] names: Vec<String>, #[state] chosen: Option<String> -->
```rust
ForEach(self.names.get(), id: |n| n.clone()) { |name|
    let length = name.len();
    Button("Choose {name}, which has {length} letters") { self.chosen = Some(name) }
    Button("Remove {name}") { self.names.update(|all| all.retain(|n| *n != name)) }
    Button("Remove all but {name}") { self.names = vec![name] }
}
```

A variable from before `ui!` moves into the first action that uses it. Clone it, or move its `let` into `ui!`.
