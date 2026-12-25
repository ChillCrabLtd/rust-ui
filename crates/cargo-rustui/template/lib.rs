use rustui::prelude::*;

rustui::app!(App());
// Gives names to what is in the resources folder.
rustui::resources!();

#[view]
pub struct App {
    #[state(0)]
    count: i32,
}

impl View for App {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                VStack(spacing: 16) {
                    Image(systemName: "star.fill")
                        .font(.system(size: 60))
                        .foregroundStyle(.brand)
                    Text("Tapped {self.count} times").font(.title2.bold())
                    Button("Tap me") {
                        withAnimation(.bouncy) { self.count += 1 }
                    }
                    .buttonStyle(.borderedProminent)
                }
                .tint(.brand)
                .navigationTitle("{{title}}")
            }
        }
    }
}

// Shown by `cargo rustui preview`, in light and dark.
#[preview]
fn app() -> impl View {
    App()
}
