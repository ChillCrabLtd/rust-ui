//! Values that are kept, and fields for numbers and dates.

use rustui::prelude::*;

#[view]
pub struct Kept {
    #[app_storage("content.name", "")]
    name: String,
    #[app_storage("content.opened", 0)]
    opened: i32,
    #[app_storage("content.sound", true)]
    sound: bool,
    #[scene_storage("content.draft", "")]
    draft: String,
    #[environment]
    phase: ScenePhase,
    #[state]
    phases: Vec<&'static str>,
}

impl View for Kept {
    fn body(self) -> impl View {
        let count = self.opened.get();
        ui! {
            List {
                Section("For the app", footer: "Still there after the app was closed.") {
                    TextField("Your name", text: $name)
                    Toggle("Sound", isOn: $sound)
                    LabeledContent("This page was opened") { Text("{count} times") }
                }
                Section("For this window", footer: "The system brings it back if it had to end the app, but not if you closed it.") {
                    TextField("A draft", text: $draft, axis: .vertical).lineLimit(2..=4)
                }
                Section("The app itself", footer: "Go to the Home Screen and come back.") {
                    LabeledContent("Seen so far") {
                        if self.phases.get().is_empty() { Text("Nothing yet") } else { Text(self.phases.get().join(", ")) }
                    }
                }
            }
            .onAppear { self.opened += 1 }
            .onChange(of: *self.phase) { |_, phase|
                let name = match phase {
                    ScenePhase::Active => "active",
                    ScenePhase::Inactive => "inactive",
                    ScenePhase::Background => "background",
                };
                self.phases.update(|p| p.push(name));
            }
            .navigationTitle("Kept values")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
pub struct Amounts {
    #[state(1234.5)]
    number: f64,
    #[state(0.25)]
    share: f64,
    #[state(9.5)]
    price: f64,
    #[state]
    guests: Option<i32>,
    #[state(Date(2026, 12, 25))]
    day: Date,
}

impl View for Amounts {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section("Type a value", footer: "It changes as you type, and is put in order when you leave the field.") {
                    LabeledContent("Number") { TextField("Number", value: $number, format: .number).multilineTextAlignment(.trailing) }
                    LabeledContent("Percent") { TextField("Percent", value: $share, format: .percent).multilineTextAlignment(.trailing) }
                    LabeledContent("Price") { TextField("Price", value: $price, format: .currency(code: "EUR")).multilineTextAlignment(.trailing) }
                    LabeledContent("Guests") { TextField("How many?", value: $guests, format: .number).multilineTextAlignment(.trailing) }
                    LabeledContent("Day") { TextField("Day", value: $day, format: .dateTime(date: .numeric, time: .omitted)).multilineTextAlignment(.trailing) }
                }
                Section("What the app gets") {
                    LabeledContent("Number", value: "{self.number}")
                    LabeledContent("Percent", value: "{self.share}")
                    LabeledContent("Price", value: "{self.price}")
                    LabeledContent("Guests", value: self.guests.get().map_or("–".to_string(), |g| g.to_string()))
                    LabeledContent("Day") { Text(self.day, format: .dateTime(date: .complete, time: .omitted)) }
                }
            }
            .navigationTitle("Numbers to type")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
