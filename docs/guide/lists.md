# Lists and navigation

## A list

```rust
use rustui::prelude::*;

#[derive(Clone, PartialEq)]
pub struct Task {
    pub id: u32,
    pub name: String,
    pub is_done: bool,
}
impl Identifiable for Task {
    type Id = u32;
    fn id(&self) -> u32 {
        self.id
    }
}

#[view]
pub struct TaskList {
    #[state(vec![Task { id: 1, name: "Milk".into(), is_done: false }])]
    tasks: Vec<Task>,
}
impl View for TaskList {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Today", footer: "Swipe a row to delete it.") {
                    ForEach(self.tasks.get()) { |task|
                        Label(task.name, systemImage: if task.is_done { "checkmark.circle.fill" } else { "circle" })
                            .swipeActions(edge: .leading) {
                                Button("Done", systemImage: "checkmark") { self.finish(task.id) }.tint(.green)
                            }
                    }
                    .onDelete { |at| self.tasks.update(|tasks| tasks.remove_at(&at)) }
                }
            }
            .refreshable { sleep(std::time::Duration::from_secs(1)).await }
        }
    }
}
impl TaskList {
    fn finish(&self, id: u32) {
        with_animation(Animation::DEFAULT, || {
            self.tasks.update(|tasks| tasks.iter_mut().filter(|t| t.id == id).for_each(|t| t.is_done = true));
        });
    }
}
```

- `ForEach` needs to know which item is which, so that rows keep their state and move instead of changing. Implement `Identifiable`, or write `ForEach(items, id: |item| item.id)`.
- Only the rows near the screen are made, so 100 000 of them are no problem.
- `.listStyle(.plain)` and others change the look, `.listRowBackground(..)` and `.badge(3)` change one row.
- `.listRowSpacing(10)` makes every row a card of its own, and `.listSectionSpacing(.compact)` puts sections closer together. `.scrollContentBackground(.hidden)` lets the `.background(..)` of the list be seen.
- `.redacted(reason: .placeholder)` on rows shows shapes instead of their text while the real ones are loaded.
- `List(selection: $chosen)` with `.tag(..)` on rows, or with the ids of a `ForEach`, remembers which row is chosen.
- `.searchable(text: $query)` puts a search field on the page. Filtering is up to you.

## Pages

A `NavigationStack` has a page, and links lead to others:

```rust
use rustui::prelude::*;

#[derive(Clone, PartialEq)]
pub enum Route {
    City(String),
    Map,
}

#[view]
pub struct Trip {
    #[state]
    path: Vec<Route>,
}
impl View for Trip {
    fn body(self) -> impl View {
        ui! {
            NavigationStack(path: $path) {
                List {
                    NavigationLink("About") { Text("A page without a value") }
                    NavigationLink("Hanoi", value: Route::City("Hanoi".into()))
                    Button("Straight to the map") { self.path = vec![Route::City("Hanoi".into()), Route::Map] }
                }
                .navigationTitle("Trip")
                .toolbar { Button("Add", systemImage: "plus") {} }
                .navigationDestination(for: Route) { |route|
                    match route {
                        Route::City(name) => NavigationLink("Map of {name}", value: Route::Map).navigationTitle(name)
                        Route::Map => Text("The map")
                    }
                }
            }
        }
    }
}
```

`path` says which pages are open. Change it from code to go anywhere, or keep it with `#[scene_storage("path")]` so that the pages are still there after the app was closed.

## Columns

On an iPad there is room for a list and its content side by side. A `NavigationSplitView` does that, and turns into pages on a phone:

<!-- view: #[state] chosen: Option<i32> -->
```rust
NavigationSplitView {
    List(selection: $chosen) {
        ForEach(1..=3) { |i| Text("Letter {i}") }
    }
    .navigationTitle("Letters")
} detail: {
    if let Some(i) = self.chosen.get() {
        Text("What letter {i} says")
    } else {
        ContentUnavailableView("No letter selected", systemImage: "envelope")
    }
}
```

Setting `chosen` from code opens the page on a phone, and `None` closes it.

## Tabs

```rust
use rustui::prelude::*;

#[derive(Clone, PartialEq)]
pub enum Place {
    Home,
    Settings,
}

#[view]
pub struct Main {
    #[state(Place::Home)]
    place: Place,
}
impl View for Main {
    fn body(self) -> impl View {
        ui! {
            TabView(selection: $place) {
                Tab("Home", systemImage: "house", value: Place::Home) { Text("Home") }
                Tab("Settings", systemImage: "gearshape", value: Place::Settings) { Text("Settings") }.badge(2)
            }
            .tabViewStyle(.sidebarAdaptable)
        }
    }
}
```

Each tab keeps its state and its pages while another one is showing. `.tabViewStyle(.page)` swipes between them instead.

## Sheets, alerts and menus

<!-- view: #[state(false)] adding: bool, #[state(false)] asking: bool, #[state] name: String -->
```rust
Button("New") { self.adding = true }
    .sheet(isPresented: $adding) {
        Form { TextField("Name", text: $name) }.presentationDetents([.medium, .large])
    }
Button("Delete", role: .destructive) { self.asking = true }
    .alert("Delete it?", isPresented: $asking) {
        Button("Delete", role: .destructive) { self.name = "" }
        Button("Cancel", role: .cancel) {}
    } message: {
        Text("You cannot take this back.")
    }
Menu("More", systemImage: "ellipsis") {
    Button("Share", systemImage: "square.and.arrow.up") {}
}
```

- A sheet closes when its state becomes false, when it is pulled down, or with `self.dismiss.call()` in a view that has `#[environment] dismiss: Dismiss`.
- `.sheet(item: $item) { |item| .. }` shows a sheet while there is an item.
- `.fullScreenCover`, `.popover`, `.confirmationDialog` and `.contextMenu` work alike.
