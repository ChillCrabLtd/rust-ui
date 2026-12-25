//! What fills an app: styled text, pictures, kept values, search and charts, with
//! one screen for each.

mod charts;
mod pictures;
mod screens;
mod text;
mod values;

use rustui::prelude::*;

/// Links to the screens below. Show it inside a `NavigationStack`.
#[view]
pub struct ContentTour {}

impl View for ContentTour {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Text") {
                    NavigationLink("Styled text") { text::Styled() }
                    NavigationLink("Fonts") { text::Fonts() }
                    NavigationLink("Text that fits") { text::Fitting() }
                }
                Section("Pictures") {
                    NavigationLink("From the web") { pictures::FromTheWeb() }
                    NavigationLink("Drawings and icons") { pictures::Drawings() }
                }
                Section("Charts") {
                    NavigationLink("Bar charts") { charts::Bars() }
                    NavigationLink("Lines and areas") { charts::Lines() }
                    NavigationLink("Pies") { charts::Pies() }
                }
                Section("Values") {
                    NavigationLink("Kept values") { values::Kept() }
                    NavigationLink("Numbers to type") { values::Amounts() }
                }
                Section("Screens") {
                    NavigationLink("Search") { screens::Searching() }
                    NavigationLink("Bars that go away") { screens::NoBars() }
                    NavigationLink("Groups that open") { screens::Groups() }
                }
            }
            .navigationTitle("Content")
        }
    }
}
