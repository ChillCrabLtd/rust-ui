# Start

You need [Rust](https://rustup.rs) 1.96 or later. An app runs in a window on your computer, so you can start without a phone or a simulator.

```sh
cargo install --git https://github.com/ChillCrabLtd/rust-ui cargo-rustui
cargo rustui doctor
cargo rustui new notes
cd notes
cargo rustui run --hot
```

`doctor` says what is missing for iOS and Android, and how to get it. `--hot` puts what you save into the running app in about a second, without losing its state; it needs a Mac. Elsewhere use `--watch`, which starts the app again.

For a simulator or an emulator. iOS needs Xcode, and Android needs [Android Studio](https://developer.android.com/studio), which brings Java, with the NDK from its SDK Manager:

```sh
rustup target add aarch64-apple-ios-sim
cargo rustui ios --hot

rustup target add aarch64-linux-android
cargo rustui android
```

## A view

An app is made of views. A view is a struct with `#[view]`, and a `body` that says what it looks like:

```rust
use rustui::prelude::*;

#[view]
pub struct Counter {
    title: String,
    #[state(0)]
    count: i32,
}

impl View for Counter {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 12) {
                Text("{self.title}: {self.count}").font(.title)
                Button("Add one") { self.count += 1 }
                    .buttonStyle(.borderedProminent)
            }
        }
    }
}
```

- `title` is given by whoever uses the view: `Counter("Apples")`.
- `count` has `#[state]`, so it belongs to the view and starts at 0.
- Inside `ui!` you write as in SwiftUI. Views have no commas or semicolons between them. Modifiers such as `.font(.title)` go after a view and return a new one, so their order matters.
- When `count` changes, `body` runs again and the screen follows. You never update the screen yourself.

One view of the app is the first one. The macro `app!` makes the functions that start it:

```rust,ignore
rustui::app!(Counter("Apples"));
```

## What the macro does

`ui!` only translates syntax. Everything has a plain form, which you can use where you like it better:

```rust
use rustui::prelude::*;

fn title(text: &str) -> impl View {
    Text(text.to_string()).font(Font::TITLE).padding(16)
}
```

- `spacing: 12` is a method, `.spacing(12)`, and `camelCase` names are `snake_case` in Rust.
- `.title` is a constant of the type that is expected there, `Font::TITLE`.
- `$count` is a binding: something that can read `count` and change it.
- `if`, `match` and `for` have views in their braces.
- `{ some_function() }` puts any Rust expression that is a view in its place.

If something is wrong, the compiler says so at the word that is wrong, and what to write instead.

## See it without running it

A function with `#[preview]` returns a view with examples in it:

```rust
use rustui::prelude::*;

#[preview]
fn a_label() -> impl View {
    ui! { Label("Rain", systemImage: "cloud") }
}
```

`cargo rustui preview --watch` draws all of them, light and dark, each time you save. `cargo rustui preview label --window --hot` opens one in a window.

## Test it

```rust
use rustui::TestApp;
use rustui::prelude::*;

#[test]
fn tapping_counts() {
    let mut app = TestApp::new(|| ui! { Text("Hello") });
    assert!(app.shows("Hello"));
}
```

Tests need no window. [There is more about them here](testing.md).

## Go on

[State and data](state.md) is the next guide to read.
