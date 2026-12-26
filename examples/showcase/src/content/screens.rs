//! Searching, bars that go away, and groups that open.

use rustui::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    All,
    Red,
    Yellow,
}
const FRUIT: [(&str, Scope); 8] = [
    ("Apple", Scope::Red),
    ("Banana", Scope::Yellow),
    ("Cherry", Scope::Red),
    ("Lemon", Scope::Yellow),
    ("Mango", Scope::Yellow),
    ("Peach", Scope::Red),
    ("Pineapple", Scope::Yellow),
    ("Strawberry", Scope::Red),
];

#[view]
pub struct Searching {
    #[state]
    query: String,
    #[state(Scope::All)]
    scope: Scope,
}

impl View for Searching {
    fn body(self) -> impl View {
        let query = self.query.get().to_lowercase();
        let (scope, wanted) = (self.scope.get(), query.clone());
        let found: Vec<&str> =
            FRUIT.into_iter().filter(|f| (scope == Scope::All || f.1 == scope) && f.0.to_lowercase().contains(&wanted)).map(|f| f.0).collect();
        ui! {
            List {
                if found.is_empty() {
                    ContentUnavailableView::search(self.query.get())
                }
                ForEach(found) { |name| Text(name) }
            }
            .navigationTitle("Search")
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $query, prompt: "Fruit")
            .searchScopes($scope) {
                Text("All").tag(Scope::All)
                Text("Red").tag(Scope::Red)
                Text("Yellow").tag(Scope::Yellow)
            }
            .searchSuggestions {
                if query.is_empty() {
                    Section("Try one of these") {
                        ForEach(["Berry", "Apple"]) { |name| Label(name, systemImage: "magnifyingglass").searchCompletion(name) }
                    }
                }
            }
        }
    }
}

#[view]
pub struct NoBars {
    #[state(false)]
    tabs: bool,
    #[state(false)]
    bar: bool,
    #[environment]
    dismiss: Dismiss,
}

impl View for NoBars {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Hide") {
                    Toggle("Tab bar", isOn: $tabs.animation(.snappy))
                    Toggle("Navigation bar", isOn: $bar)
                }
                Section {
                    Button("Go back") { self.dismiss.call() }
                }
                Section("Rows down to the edge") {
                    ForEach(1..=20) { |i| Text("Row {i}") }
                }
            }
            .toolbar(if self.tabs.get() { .hidden } else { .automatic }, for: .tabBar)
            .toolbar(if self.bar.get() { .hidden } else { .automatic }, for: .navigationBar)
            .navigationTitle("Bars that go away")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[derive(Clone, PartialEq)]
struct File {
    name: &'static str,
    /// `None` for what is not a folder.
    files: Option<Vec<File>>,
}
impl Identifiable for File {
    type Id = &'static str;
    fn id(&self) -> &'static str {
        self.name
    }
}
fn file(name: &'static str) -> File {
    File { name, files: None }
}
fn folder(name: &'static str, files: impl Into<Vec<File>>) -> File {
    File { name, files: Some(files.into()) }
}
fn files() -> Vec<File> {
    vec![
        folder("Trips", [folder("The lake", [file("Hotel.pdf"), file("Waterfall.jpg")]), folder("The old town", [file("Food.txt")]), file("Packing.txt")]),
        folder("Work", [file("Plan.txt"), file("Budget.xls")]),
        file("Readme.md"),
    ]
}

#[view]
pub struct Groups {
    #[state(true)]
    details: bool,
    #[state(true)]
    rows: bool,
    #[state(true)]
    news: bool,
}

impl View for Groups {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Groups") {
                    DisclosureGroup("Notifications", isExpanded: $details) {
                        Toggle("News", isOn: $news)
                        DisclosureGroup("More") {
                            Text("At night")
                            Text("On weekends")
                        }
                    }
                    DisclosureGroup { Text("Just a row") } label: { Label("With an icon", systemImage: "star") }
                }
                Section("A tree of files") {
                    OutlineGroup(files(), children: |f| f.files.clone()) { |f|
                        Label(f.name.to_string(), systemImage: if f.files.is_some() { "folder" } else { "doc" })
                    }
                }
                Section("A section that folds", isExpanded: $rows) {
                    Text("Row 1")
                    Text("Row 2")
                }
                Section {
                    Toggle("Unfolded", isOn: $rows.animation(.default))
                }
            }
            .navigationTitle("Groups that open")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
