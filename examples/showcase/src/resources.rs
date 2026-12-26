//! What an app gets from its `resources` folder: images and colours for both
//! appearances, and text in several languages.

use crate::app_resources::*;
use rustui::prelude::*;

#[view]
pub struct ResourcesScreen {
    /// Replaces the system's language on this screen.
    #[state]
    language: Option<&'static str>,
    #[environment]
    locale: Locale,
    #[state]
    name: String,
    #[state(1)]
    guests: i32,
    #[state(false)]
    alert: bool,
}

impl View for ResourcesScreen {
    fn body(self) -> impl View {
        let locale = self.language.get().map_or((*self.locale).clone(), Locale);
        ui! {
            Form {
                Section("Light and dark", footer: "One view, shown in both appearances.") {
                    HStack(spacing: 12) {
                        Postcard().environment(ColorScheme::Light)
                        Postcard().environment(ColorScheme::Dark)
                    }
                }
                Section("Language") {
                    Picker(selection: $language, options: [(None, "Automatic"), (Some("en"), "British"), (Some("en-US"), "American")]).pickerStyle(.segmented)
                }
                Section("Text and numbers") {
                    TextField("Your name", text: $name)
                    if !self.name.get().is_empty() {
                        Text("Hello, {self.name}!")
                    }
                    Stepper("{self.guests} guests", value: $guests, in: 0..=4)
                    Text(.seatsLeft(4 - self.guests.get()))
                    Text("{self.guests} birds and {self.guests.get() + 1} cats")
                    Text("My favourite colour is grey")
                }
                Section("Built-in text") {
                    Button("Show an alert in Korean") { self.alert = true }
                        .background(KoreanAlert($alert).environment(Locale("ko")))
                }
            }
            .navigationTitle("Resources")
            .environment(locale)
        }
    }
}

/// Neither the image nor the colours need to know which appearance is in use.
#[view]
struct Postcard {}

impl View for Postcard {
    fn body(self) -> impl View {
        ui! {
            VStack(alignment: .leading, spacing: 10) {
                Image(.banner).resizable().scaledToFit().clipShape(RoundedRectangle(cornerRadius: 8))
                Text(.bannerTitle).font(.footnote.bold()).foregroundStyle(.crab)
                HStack(spacing: 6) {
                    Circle().fill(.crab).frame(width: 18, height: 18)
                    Circle().fill(.dusk).frame(width: 18, height: 18)
                    Circle().fill(Color(.dusk).opacity(0.4)).frame(width: 18, height: 18)
                }
            }
            .padding(10)
            .background(RoundedRectangle(cornerRadius: 14).fill(.card))
        }
    }
}

/// An alert without buttons gets one from the framework, in its language.
#[view]
struct KoreanAlert {
    #[binding]
    shown: bool,
}

impl View for KoreanAlert {
    fn body(self) -> impl View {
        ui! { Color.clear.alert("An alert", isPresented: $shown, message: "", buttons: []) }
    }
}
