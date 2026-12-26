# Testing

A `TestApp` runs an app without a window. You use it as a person does, and look at what it shows:

```rust
use rustui::TestApp;
use rustui::prelude::*;

#[view]
pub struct Names {
    #[state]
    name: String,
    #[state]
    names: Vec<String>,
}
impl View for Names {
    fn body(self) -> impl View {
        ui! {
            List {
                TextField("Name", text: $name).onSubmit { self.names.update(|n| n.push(self.name.get())) }
                ForEach(self.names.get(), id: |n| n.clone()) { |name| Text(name) }
            }
        }
    }
}

#[test]
fn a_name_is_added() {
    let mut app = TestApp::new(Names);
    app.tap("Name");
    app.type_text("Ada\n");
    assert!(app.shows("Ada"));
}
```

- Views go by what VoiceOver says about them, or by their `.accessibilityIdentifier`. If a view is hard to find for a test, it is hard to use for some people too.
- `tap`, `long_press`, `drag`, `scroll`, `scroll_to`, `type_text` and `go_back` wait until nothing moves any more. The clock of a test runs as fast as it can, so animations and `sleep` take no time.
- A step that fails prints everything that is on screen. `println!("{:?}", app.tree())` does so at any time.
- `app.wait_for("Loaded")` is for work on other threads, which takes real time.
- Give your first view what it needs from outside, such as a folder, and the tests can give it something else.

## Devices, languages, text sizes

```rust
use rustui::prelude::*;
use rustui::{Snapshot, TestApp};

#[test]
fn it_fits_an_ipad_in_vietnamese() {
    let device = Snapshot { size: Size::new(820.0, 1180.0), color_scheme: ColorScheme::Dark, locale: Locale("vi"), ..Snapshot::default() };
    let mut app = TestApp::on(device, || ui! { Text("Hello") });
    assert!(app.host.accessibility_audit().is_empty());
}
```

`accessibility_audit` finds views without a label, text with too little contrast, and buttons that are too small to hit.

## Pictures

`app.assert_picture("tests/pictures/home.png")` compares the app with a picture that you have approved. `RUSTUI_UPDATE=1 cargo test` makes the pictures, or replaces them. Graphics cards draw edges a little differently, which is allowed; a letter that is gone is not. `app.save("home.png")` only writes one.

## Keys and pointers

`app.press_keys("s")` presses command and S on an attached keyboard, for a button with `.keyboardShortcut("s")`. `app.hover("Save")` moves the pointer of a trackpad above something, and `app.hover(None)` takes it away.

## The network and the system

Nothing in a test reaches the system. Pickers close again, and secrets are kept in memory. Answer in their place:

```rust
use rustui::platform::{Answer, UrlResponse, set_fetch};
use rustui::prelude::*;

/// Every address has the same data. The function that it returns stops a request.
fn server(request: &UrlRequest, answer: Answer) -> Box<dyn FnOnce()> {
    let response = UrlResponse { url: request.url.clone(), status_code: 200, headers: Vec::new() };
    answer(Ok((br#"{ "text": "Hello" }"#.to_vec(), response)));
    Box::new(|| {})
}
fn before_a_test() {
    set_fetch(server);
}
```

`rustui::system::set_picker` does the same for photos and files. [The tests of the news app](https://github.com/ChillCrabLtd/rust-ui/blob/main/examples/news/tests/app.rs) show a server that fails, and a device without a connection.

## From the command line

```sh
cargo rustui snapshot --do 'tap "Add"; type "Milk"; return' --size iphone,ipad --scheme light,dark --tree
```

draws the app after these steps, and prints what is on screen. It ends with an error if a step does not work, so it can be used in CI.
