# RustUI

Build iOS and Android apps from one Rust codebase, with syntax in the style of SwiftUI and the same interface on both platforms.

<p class="picture apps"><img class="light" src="pictures/app-notes.png" alt="A list of notes"><img class="dark" src="pictures/app-notes-dark.png" alt="A list of notes"><img class="light" src="pictures/app-news.png" alt="Articles with pictures"><img class="dark" src="pictures/app-news-dark.png" alt="Articles with pictures"><img class="light" src="pictures/app-chat.png" alt="A chat"><img class="dark" src="pictures/app-chat-dark.png" alt="A chat"></p>

```rust
#[view]
struct Counter {
    title: String,
    #[state(0)]
    count: i32,
}

impl View for Counter {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 12) {
                Text("{self.title}: {self.count}").font(.title.bold())
                Button("Add one") {
                    withAnimation(.snappy) { self.count += 1 }
                }
                .buttonStyle(.borderedProminent)
            }
            .padding()
        }
    }
}
```

When `count` changes, the interface updates to match. RustUI draws every pixel itself on the GPU, which is why the app looks the same on iOS and Android.

RustUI is at version 0.1 and not ready for production: it has not been tried on physical phones yet. The [project page](https://github.com/ChillCrabLtd/rust-ui#status) says what is missing.

## Guides

Begin with [Start](guide/start.md), also in [Vietnamese](guide/start.vi.md). The others stand on their own.

| Guide | About |
| --- | --- |
| [Start](guide/start.md) | Install the tools, make an app, change it while it runs |
| [State and data](guide/state.md) | What a view remembers, what views share, what runs again |
| [Layout](guide/layout.md) | Stacks, frames, grids, large screens |
| [Lists and navigation](guide/lists.md) | Rows, sections, pages, columns, tabs, sheets |
| [Text and input](guide/text.md) | Styled text, fields, the keyboard, focus |
| [Resources and languages](guide/resources.md) | Pictures, colours, icons, fonts, translations |
| [Animation and gestures](guide/animation.md) | Springs, transitions, dragging, pinching |
| [Network and storage](guide/network.md) | Requests, tasks, pictures, files, settings, secrets |
| [Calling iOS from Rust](native.md) | Views and functions of the system |
| [Testing](guide/testing.md) | Using an app in a test, comparing pictures |
| [Shipping](guide/shipping.md) | Name, icon, permissions, builds |

If you know SwiftUI, [this table](swiftui.md) says what is the same, what is different and what is missing. [Components in pictures](components.md) shows what there is.

Complete apps are in [examples](https://github.com/ChillCrabLtd/rust-ui/tree/main/examples): [notes](https://github.com/ChillCrabLtd/rust-ui/tree/main/examples/notes), [news](https://github.com/ChillCrabLtd/rust-ui/tree/main/examples/news), [a chat](https://github.com/ChillCrabLtd/rust-ui/tree/main/examples/chat), and [a tour of everything](https://github.com/ChillCrabLtd/rust-ui/tree/main/examples/showcase).
