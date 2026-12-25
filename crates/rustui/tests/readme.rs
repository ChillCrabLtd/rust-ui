//! The example in the README, kept compiling.

use rustui::prelude::*;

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
                if self.count > 5 {
                    Text("That's plenty").foregroundStyle(.secondary)
                }
                Button("Add one") {
                    withAnimation(.snappy) { self.count += 1 }
                }
                .buttonStyle(.borderedProminent)
            }
            .padding()
        }
    }
}

#[test]
fn the_readme_example_runs() {
    let readme = include_str!("../../../README.md");
    let source = include_str!("readme.rs");
    let example = &source[source.find("#[view]").unwrap()..source.find("#[test]").unwrap()];
    assert!(readme.contains(example.trim_end()), "update the README to match this file");

    let device = rustui::Snapshot::default();
    let mut host = device.host(|| Counter("Apples"));
    assert!(!host.frame(0.0).0.ops.is_empty());
}
