# Network and storage

## Load something

```rust
use rustui::platform::UrlError;
use rustui::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Quote {
    text: String,
}

async fn load() -> Result<Quote, String> {
    let request = UrlRequest("https://example.com/quote.json").timeout(std::time::Duration::from_secs(10));
    let (data, response) = UrlSession::shared().data(request).await.map_err(|e: UrlError| e.message)?;
    if !response.is_success() {
        return Err(format!("The server answered with {}", response.status_code));
    }
    serde_json::from_slice(&data).map_err(|e| e.to_string())
}

#[view]
pub struct QuoteView {
    #[state]
    quote: Option<Result<Quote, String>>,
}
impl View for QuoteView {
    fn body(self) -> impl View {
        ui! {
            VStack {
                match self.quote.get() {
                    None => ProgressView()
                    Some(Ok(quote)) => Text(quote.text)
                    Some(Err(why)) => ContentUnavailableView("Nothing came", systemImage: "wifi", description: why)
                }
            }
            .task { self.quote = Some(load().await) }
            .refreshable { self.quote = Some(load().await) }
        }
    }
}
```

- `.task` starts when the view appears and stops when it goes away. `.task(id: x)` starts again when `x` changes, which makes a search as you type.
- It runs on the main thread, between frames, so it can write to state. `detached(|| ..).await` does heavy work on another thread.
- `Task::new(async move { .. })` starts work from an action. It goes on when the view is gone.
- No crate for JSON comes with RustUI; `serde_json` works well. Crates that need Tokio work after one call of `rustui::task::set_context`.
- `NetworkMonitor::shared().is_connected` says whether the device is online. Views that read it run again when that changes.

On iOS and on a Mac requests go through the system, with its cache, its proxies and its certificates. On Android, Linux and Windows an app has to bring a way to load for now: `rustui::platform::set_fetch(..)`.

## Pictures

<!-- view: -->
```rust
AsyncImage(url: "https://example.com/crab.jpg") { |image| image.resizable().scaledToFill() } placeholder: { ProgressView() }
    .frame(width: 120, height: 120)
    .clipShape(Circle())
```

They are decoded on another thread at about the size they are shown, and kept in memory for a while.

## Keep something

| For | Use |
| --- | --- |
| Settings, small values | `#[app_storage("key", default)]` |
| What a window showed | `#[scene_storage("key")]` |
| What the user made | Files in `documents_directory()` |
| What the app needs, such as a database | Files in `application_support_directory()` |
| What can be loaded again | Files in `caches_directory()` |
| Passwords and tokens | `Keychain` |

```rust
use rustui::prelude::*;
use rustui::system::application_support_directory;

fn save(text: &str) -> std::io::Result<()> {
    std::fs::write(application_support_directory().join("draft.txt"), text)
}
fn remember(token: &str) -> Result<(), String> {
    Keychain::new("com.example.notes").set("token", token)
}
```

Files are plain `std::fs`. [The notes app](https://github.com/ChillCrabLtd/rust-ui/tree/main/examples/notes) keeps each note in a file, and saves when typing pauses and when the app goes to the background.

`#[app_storage]` also takes a type of your own that implements `AppStorageValue`. On Android these values are forgotten when the app ends, for now.
