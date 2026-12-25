//! The look of RustUI itself, so that it does not change by accident. After a
//! change on purpose: `RUSTUI_UPDATE=1 cargo test -p rustui --test pictures`,
//! and look at what is new in `tests/pictures`.

use rustui::prelude::*;
use rustui::{Snapshot, TestApp};

/// One pixel for each point is enough, and keeps the files small.
fn device(width: f64, height: f64, color_scheme: ColorScheme) -> Snapshot {
    Snapshot { size: Size::new(width, height), safe_area: Insets::ZERO, scale: 1.0, color_scheme, ..Snapshot::default() }
}
#[track_caller]
fn check<V: View>(name: &str, height: f64, root: impl Fn() -> V + Clone + 'static) {
    for (scheme, suffix) in [(ColorScheme::Light, "light"), (ColorScheme::Dark, "dark")] {
        let mut app = TestApp::on(device(320.0, height, scheme), root.clone());
        app.assert_picture(format!("tests/pictures/{name}-{suffix}.png"));
    }
}

#[test]
fn text_and_shapes() {
    check("text", 360.0, || {
        ui! {
            VStack(alignment: .leading, spacing: 10) {
                Text("Large title").font(.largeTitle.bold())
                Text("A headline").font(.headline)
                Text("Body text that is long enough to go on in a second line, and says nothing.")
                Text("Secondary").font(.footnote).foregroundStyle(.secondary)
                HStack(spacing: 12) {
                    Circle().fill(.orange).frame(width: 44, height: 44)
                    RoundedRectangle(cornerRadius: 12).stroke(.blue, lineWidth: 3).frame(width: 60, height: 44)
                    Capsule().fill(LinearGradient(colors: [.pink, .purple], startPoint: .leading, endPoint: .trailing)).frame(width: 80, height: 44)
                    Image(systemName: "star.fill").font(.title).foregroundStyle(.yellow)
                }
                Divider()
                Text("A shadow").padding(12).background(.green, in: .rect(cornerRadius: 10)).shadow(color: .black.opacity(0.3), radius: 6, y: 3)
            }
            .padding(20)
        }
    });
}

#[test]
fn controls() {
    check("controls", 420.0, || {
        ui! {
            VStack(spacing: 16) {
                Button("Prominent") {}.buttonStyle(.borderedProminent)
                Button("Bordered") {}.buttonStyle(.bordered)
                Toggle("Toggle", isOn: .constant(true))
                Slider(value: .constant(0.4), in: 0.0..=1.0)
                Stepper("Stepper", value: .constant(3), in: 0..=9)
                Picker("Picker", selection: .constant(1)) { Text("One").tag(1) Text("Two").tag(2) }.pickerStyle(.segmented)
                ProgressView(value: 0.7)
                TextField("Text field", text: .constant(String::new())).textFieldStyle(.roundedBorder)
            }
            .padding(20)
        }
    });
}

#[test]
fn a_list_with_bars() {
    check("list", 560.0, || {
        ui! {
            TabView {
                Tab("Notes", systemImage: "house") {
                    NavigationStack {
                        List {
                            Section("Today") {
                                for name in ["Milk", "Bread", "Eggs"] { NavigationLink("{name}") { Text("{name}") } }
                            }
                            Section("Later", footer: "A footer") { LabeledContent("Price", value: "4 €") }
                        }
                        .navigationTitle("Notes")
                    }
                }
                Tab("More", systemImage: "star") { Text("More") }
            }
        }
    });
}
