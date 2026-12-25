//! Windows of any size, from phones to iPads, and what an app keeps when it is
//! closed.

use rustui::prelude::*;

/// Links to the screens below. Show it inside a `NavigationStack`.
#[view]
pub struct PadTour {
    #[environment(HorizontalSizeClass)]
    across: UserInterfaceSizeClass,
    #[state(false)]
    two: bool,
    #[state(false)]
    three: bool,
    #[state(false)]
    kept: bool,
}

impl View for PadTour {
    fn body(self) -> impl View {
        let wide = *self.across == UserInterfaceSizeClass::Regular;
        ui! {
            List {
                Section("Columns", footer: "Where there is less room they come one after the other, and keep what they show.") {
                    LabeledContent("This window is", value: if wide { "Wide" } else { "Narrow" })
                    Button("Two columns") { self.two = true }
                    Button("Three columns") { self.three = true }
                }
                Section("Where you left off") {
                    Button("Pages that are kept") { self.kept = true }
                }
                Section("Scrolling") {
                    NavigationLink("To an edge and back") { Edges() }
                    NavigationLink("Both ways at once") { Board() }
                    NavigationLink("Titles that stay") { Months() }
                }
                Section("Typing and holding") {
                    NavigationLink("On top of the keyboard") { Form3() }
                    NavigationLink("Hold to go on") { Holding() }
                }
            }
            .navigationTitle("Windows")
            .fullScreenCover(isPresented: $two) { MailApp() }
            .fullScreenCover(isPresented: $three) { Library() }
            .fullScreenCover(isPresented: $kept) { Kept() }
        }
    }
}

// Columns

const FOLDERS: [(&str, &str); 5] = [("Inbox", "tray"), ("Drafts", "doc.text"), ("Sent", "paperplane"), ("Archive", "folder"), ("Bin", "trash")];

#[view]
pub struct MailApp {
    #[state(None)]
    folder: Option<usize>,
    #[environment]
    dismiss: Dismiss,
}

impl View for MailApp {
    fn body(self) -> impl View {
        ui! {
            NavigationSplitView {
                List(selection: $folder) {
                    Section("Folders") {
                        ForEach(0..FOLDERS.len()) { |i| Label(FOLDERS[i].0, systemImage: FOLDERS[i].1).badge(i * 3) }
                    }
                }
                .navigationTitle("Post")
                .toolbar { Button("Close") { self.dismiss.call() } }
            } detail: {
                if let Some(i) = self.folder.get() {
                    FolderPage(i).id(i)
                } else {
                    ContentUnavailableView("Choose a folder", systemImage: "folder")
                }
            }
        }
    }
}

#[view]
struct FolderPage {
    folder: usize,
    #[state(0)]
    stars: i32,
}

impl View for FolderPage {
    fn body(self) -> impl View {
        ui! {
            List {
                Section(footer: "The stars stay when the window changes.") {
                    Stepper("{self.stars} stars", value: $stars, in: 0..=5)
                }
                ForEach(1..=self.folder * 3 + 1) { |i|
                    NavigationLink("Letter {i}") { Text("What letter {i} says").navigationTitle("Letter {i}") }
                }
            }
            .navigationTitle(FOLDERS[self.folder].0)
        }
    }
}

const SHELVES: [(&str, &[&str]); 3] =
    [("Fruit", &["Apple", "Mango", "Pear", "Plum"]), ("Colours", &["Red", "Green", "Blue"]), ("Seasons", &["Spring", "Summer", "Autumn", "Winter"])];

#[view]
struct Library {
    #[state(Some(0))]
    shelf: Option<usize>,
    #[state(None)]
    item: Option<&'static str>,
    #[state(NavigationSplitViewVisibility::Automatic)]
    columns: NavigationSplitViewVisibility,
    #[environment]
    dismiss: Dismiss,
}

impl View for Library {
    fn body(self) -> impl View {
        let shelf = self.shelf.get().unwrap_or_default();
        ui! {
            NavigationSplitView(columnVisibility: $columns) {
                List(selection: $shelf) {
                    ForEach(0..SHELVES.len()) { |i| Text(SHELVES[i].0) }
                }
                .navigationTitle("Shelves")
                .toolbar { Button("Close") { self.dismiss.call() } }
            } content: {
                List(selection: $item) {
                    ForEach(SHELVES[shelf].1.to_vec()) { |name| Text(name) }
                }
                .navigationTitle(SHELVES[shelf].0)
            } detail: {
                VStack(spacing: 16) {
                    if let Some(name) = self.item.get() {
                        Text(name).font(.largeTitle.bold())
                    } else {
                        Text("Nothing chosen").foregroundStyle(.secondary)
                    }
                    Button("Only this column") { with_animation(.default, || self.columns.set(NavigationSplitViewVisibility::DetailOnly)) }
                }
            }
        }
    }
}

// Where you left off

/// The pages of [`Kept`], as values that can be stored.
#[derive(Clone, PartialEq)]
enum Page {
    Trip(i32),
    Map,
}
impl AppStorageValue for Page {
    fn store(&self) -> Option<StoredValue> {
        match self {
            Page::Trip(day) => day.store(),
            Page::Map => "map".to_string().store(),
        }
    }
    fn restore(value: &StoredValue) -> Option<Self> {
        i32::restore(value).map(Page::Trip).or_else(|| (String::restore(value)? == "map").then_some(Page::Map))
    }
}

/// `rustui-showcase://day/2` opens the second day.
fn page_of(url: &str) -> Vec<Page> {
    let day = url.rsplit_once("day/").and_then(|(_, day)| day.parse().ok());
    day.map(Page::Trip).into_iter().collect()
}

#[view]
struct Kept {
    #[scene_storage("trip")]
    path: Vec<Page>,
    #[environment]
    dismiss: Dismiss,
}

impl View for Kept {
    fn body(self) -> impl View {
        ui! {
            NavigationStack(path: $path) {
                List {
                    Section(footer: "Open a page and close the app. It is there again when the app comes back.") {
                        ForEach(1..=5) { |day| NavigationLink("Day {day}", value: Page::Trip(day)) }
                    }
                }
                .navigationTitle("A trip")
                .toolbar { Button("Close") { self.dismiss.call() } }
                .navigationDestination(for: Page) { |page|
                    match page {
                        Page::Trip(day) => List { NavigationLink("The map", value: Page::Map) }.navigationTitle("Day {day}")
                        Page::Map => ContentUnavailableView("The map", systemImage: "map")
                    }
                }
            }
            .onOpenURL { |url| self.path = page_of(&url) }
        }
    }
}

// Scrolling

#[view]
struct Edges {
    #[state(ScrollPosition::default())]
    position: ScrollPosition,
}

impl View for Edges {
    fn body(self) -> impl View {
        let go = move |to: fn(&mut ScrollPosition)| with_animation(Animation::DEFAULT, || self.position.update(to));
        ui! {
            ScrollView {
                LazyVStack(spacing: 12) {
                    ForEach(1..=200) { |i|
                        Text("Row {i}")
                            .frame(maxWidth: .infinity)
                            .padding(16)
                            .background(RoundedRectangle(cornerRadius: 12).fill(.gray.opacity(0.12)))
                    }
                }
                .padding(16)
            }
            .scrollPosition($position)
            .navigationTitle("To an edge and back")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .bottomBar) { Button("Start") { go(|p| p.scroll_to_edge(Edge::TOP)) } }
                ToolbarItem(placement: .bottomBar) { Button("Row 100") { go(|p| p.scroll_to_id(100, Alignment::CENTER)) } }
                ToolbarItem(placement: .bottomBar) { Button("End") { go(|p| p.scroll_to_edge(Edge::BOTTOM)) } }
            }
        }
    }
}

#[view]
struct Board {}

impl View for Board {
    fn body(self) -> impl View {
        ui! {
            ScrollView([.horizontal, .vertical]) {
                VStack(spacing: 0) {
                    ForEach(1..=20) { |y|
                        HStack(spacing: 0) {
                            ForEach(1..=20) { |x|
                                Text("{x} × {y}")
                                    .font(.caption)
                                    .frame(width: 80, height: 60)
                                    .background(Color::TEAL.opacity(if (x + y) % 2 == 0 { 0.25 } else { 0.05 }))
                            }
                        }
                    }
                }
            }
            .navigationTitle("Both ways at once")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct Months {}

impl View for Months {
    fn body(self) -> impl View {
        ui! {
            ScrollView {
                LazyVStack(spacing: 8, pinnedViews: [.sectionHeaders, .sectionFooters]) {
                    ForEach(1..=12) { |month|
                        Section {
                            ForEach(1..=10) { |day| Text("{day}/{month}").frame(maxWidth: .infinity).padding(.vertical, 8) }
                        } header: {
                            Text("Month {month}").font(.headline).frame(maxWidth: .infinity).padding(8).background(.regularMaterial)
                        } footer: {
                            Text("10 days of month {month}").font(.footnote).frame(maxWidth: .infinity).padding(8).background(.regularMaterial)
                        }
                    }
                }
            }
            .navigationTitle("Titles that stay")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

// Typing and holding

#[view]
struct Form3 {
    #[state(String::new())]
    name: String,
    #[state(String::new())]
    town: String,
    #[state(String::new())]
    note: String,
    #[focus_state]
    field: Option<u8>,
}

impl View for Form3 {
    fn body(self) -> impl View {
        ui! {
            Form {
                TextField("Name", text: $name).focused($field, equals: 0)
                TextField("Town", text: $town).focused($field, equals: 1)
                TextField("Note", text: $note).focused($field, equals: 2)
            }
            .navigationTitle("On top of the keyboard")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .keyboard) {
                    Button("Previous field", systemImage: "chevron.up") { self.field.set(self.field.get().map(|f| f.saturating_sub(1))) }
                        .labelStyle(.iconOnly)
                }
                ToolbarItem(placement: .keyboard) {
                    Button("Next field", systemImage: "chevron.down") { self.field.set(self.field.get().map(|f| (f + 1).min(2))) }
                        .labelStyle(.iconOnly)
                }
                ToolbarSpacer(.flexible, placement: .keyboard)
                ToolbarItem(placement: .keyboard) { Button("Done") { self.field.set(None) } }
            }
        }
    }
}

#[view]
struct Holding {
    #[state(0)]
    count: i32,
    #[scaled_metric(28, relativeTo: .title)]
    side: f64,
}

impl View for Holding {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 24) {
                Text("{self.count}").font(.system(size: 64, weight: .bold).monospacedDigit()).contentTransition(.numericText())
                Button("Hold me") { self.count += 1 }.buttonStyle(.borderedProminent).controlSize(.large).buttonRepeatBehavior(.enabled)
                HStack(spacing: 12) {
                    Button("Zero") { self.count = 0 }.buttonBorderShape(.capsule)
                    Button("Ten") { self.count = 10 }.buttonBorderShape(.roundedRectangle)
                    Button("One more", systemImage: "plus") { self.count += 1 }.labelStyle(.iconOnly).buttonBorderShape(.circle).controlSize(.large)
                }
                .buttonStyle(.bordered)
                HStack {
                    Image(systemName: "star.fill").resizable().foregroundStyle(.yellow).frame(width: self.side, height: self.side)
                    Text("As large as the text").font(.title3)
                }
            }
            .padding(20)
            .navigationTitle("Hold to go on")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
