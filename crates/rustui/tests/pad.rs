//! iPads, folding phones and windows of any size, and what apps keep when they
//! change or end.

use rustui::Snapshot;
use rustui::accessibility::AccessibilityTraits;
use rustui::geometry::{Insets, Point, Rect, Size, Vec2};
use rustui::host::{Host, NextFrame};
use rustui::prelude::*;
use rustui::scene::DrawOp;

struct App {
    host: Host,
    time: f64,
}
const PORTRAIT: (f64, f64) = (1032.0, 1376.0);
const LANDSCAPE: (f64, f64) = (1376.0, 1032.0);
const PHONE: (f64, f64) = (402.0, 874.0);
fn insets(width: f64) -> Insets {
    if width < 600.0 { Insets::new(0.0, 62.0, 0.0, 34.0) } else { Insets::new(0.0, 32.0, 0.0, 20.0) }
}
#[allow(dead_code)]
impl App {
    fn new<V: View>((width, height): (f64, f64), root: impl Fn() -> V + 'static) -> Self {
        let device = Snapshot { size: Size::new(width, height), safe_area: insets(width), ..Snapshot::default() };
        let mut app = App { host: device.host(root), time: 0.0 };
        app.settle();
        app
    }
    fn resize(&mut self, (width, height): (f64, f64)) {
        self.host.resize(Size::new(width, height), insets(width));
        self.settle();
    }
    fn frame(&mut self) -> NextFrame {
        self.time += 1.0 / 60.0;
        self.host.frame(self.time).1
    }
    fn settle(&mut self) {
        for _ in 0..600 {
            if self.frame() != NextFrame::Now {
                return;
            }
        }
        panic!("the app never came to rest");
    }
    fn wait(&mut self, seconds: f64) {
        let end = self.time + seconds;
        while self.time < end {
            self.frame();
        }
    }
    fn tap(&mut self, x: f64, y: f64) {
        self.host.pointer_down(Point::new(x, y), self.time);
        self.frame();
        self.host.pointer_up(Point::new(x, y), self.time);
        self.settle();
    }
    fn drag(&mut self, from: (f64, f64), by: (f64, f64)) {
        self.host.pointer_down(from.into(), self.time);
        for i in 1..=20 {
            self.frame();
            self.host.pointer_move(Point::from(from) + Vec2::from(by) * f64::from(i) / 20.0, self.time);
        }
        self.wait(0.2);
        self.host.pointer_up(Point::from(from) + Vec2::from(by), self.time);
        self.settle();
    }
    fn has(&mut self, name: &str) -> bool {
        self.host.accessibility().element(name).is_some()
    }
    #[track_caller]
    fn frame_of(&mut self, name: &str) -> Rect {
        let tree = self.host.accessibility();
        tree.element(name).unwrap_or_else(|| panic!("there is no {name:?} in\n{tree:?}")).frame
    }
    /// Taps the middle of the element, as a finger would.
    #[track_caller]
    fn press(&mut self, name: &str) {
        let c = self.frame_of(name).center();
        self.tap(c.x, c.y);
    }
    #[track_caller]
    fn is_selected(&mut self, name: &str) -> bool {
        self.host.accessibility().element(name).unwrap_or_else(|| panic!("there is no {name:?}")).traits.contains(AccessibilityTraits::IS_SELECTED)
    }
}

#[view]
struct Room {
    #[environment(HorizontalSizeClass)]
    across: UserInterfaceSizeClass,
    #[environment(VerticalSizeClass)]
    down: UserInterfaceSizeClass,
}
impl View for Room {
    fn body(self) -> impl View {
        let wide = *self.across == UserInterfaceSizeClass::Regular;
        let high = *self.down == UserInterfaceSizeClass::Regular;
        Text(format!("{} {}", if wide { "wide" } else { "narrow" }, if high { "high" } else { "low" }))
    }
}

#[test]
fn views_know_how_much_room_there_is() {
    let mut app = App::new(PHONE, Room);
    assert!(app.has("narrow high"));
    for (size, expected) in
        [((874.0, 402.0), "narrow low"), ((956.0, 440.0), "wide low"), (PORTRAIT, "wide high"), ((678.0, 1032.0), "wide high"), ((590.0, 834.0), "narrow high")]
    {
        app.resize(size);
        assert!(app.has(expected), "{size:?}: {:?}", app.host.accessibility());
    }
    // An app can decide for a part of itself.
    let mut app = App::new(PORTRAIT, || ui! { Room().environment(HorizontalSizeClass, .compact) });
    assert!(app.has("narrow high"));
    // Content of a sheet has the room of a phone.
    let mut app = App::new(LANDSCAPE, || ui! { Text("Page").sheet(isPresented: Binding::constant(true)) { Room() } });
    assert!(app.has("narrow high"));
}

#[view]
struct Folder {
    id: i32,
    #[state(0)]
    likes: i32,
}
impl View for Folder {
    fn body(self) -> impl View {
        ui! {
            VStack {
                Room()
                Text("Folder {self.id}")
                Button("Like") { self.likes += 1 }
                Text("{self.likes} likes")
                NavigationLink("Deeper") { Text("At the bottom").navigationTitle("Bottom") }
            }
            .navigationTitle("Detail")
        }
    }
}
#[view]
struct Mail {
    #[state(None)]
    folder: Option<i32>,
    #[state(NavigationSplitViewVisibility::Automatic)]
    columns: NavigationSplitViewVisibility,
}
impl View for Mail {
    fn body(self) -> impl View {
        ui! {
            NavigationSplitView(columnVisibility: $columns) {
                List(selection: $folder) {
                    ForEach(0..5) { |i| Text("Row {i}") }
                }
                .navigationTitle("Folders")
            } detail: {
                if let Some(id) = self.folder.get() { Folder(id).id(id) } else { Text("Choose a folder") }
            }
        }
    }
}

#[test]
fn two_columns_are_side_by_side_where_there_is_room() {
    let mut app = App::new(LANDSCAPE, Mail);
    // As measured: 320 points, rows 16 from the edge.
    let row = app.frame_of("Row 0");
    assert_eq!((row.x0, row.x1, row.height()), (16.0, 304.0, 54.0));
    assert!(app.has("wide high") || app.has("Choose a folder"));
    app.press("Row 2");
    assert!(app.has("Folder 2") && app.has("Row 0"));
    // The columns say how much room there is in them.
    assert!(app.has("wide high"));
    // The detail is in the middle of what is left.
    assert!((app.frame_of("Folder 2").center().x - (320.0 + 1376.0) / 2.0).abs() < 1.0);
    app.press("ToggleSidebar");
    assert!(!app.has("Row 0"));
    assert!((app.frame_of("Folder 2").center().x - 688.0).abs() < 1.0);
    assert_eq!(app.frame_of("ToggleSidebar").x0, 10.0);
    app.press("ToggleSidebar");
    assert!(app.has("Row 0"));
    assert_eq!(app.frame_of("ToggleSidebar").x1, 310.0);
}

#[test]
fn a_high_window_starts_with_the_detail_alone() {
    let mut app = App::new(PORTRAIT, Mail);
    assert!(app.has("Choose a folder") && !app.has("Row 0"));
    app.press("ToggleSidebar");
    assert!(app.has("Row 0") && app.has("Choose a folder"));
    // Turning it shows both, whatever the app started with.
    let mut app = App::new(PORTRAIT, Mail);
    app.resize(LANDSCAPE);
    assert!(app.has("Row 0"));
}

#[test]
fn columns_become_pages_and_keep_their_state() {
    let mut app = App::new(LANDSCAPE, Mail);
    app.press("Row 3");
    app.press("Like");
    app.press("Like");
    assert!(app.has("2 likes"));
    // The selection decides that the detail is in front.
    app.resize(PHONE);
    assert!(app.has("2 likes") && app.has("narrow high") && !app.has("Row 0"));
    app.resize(PORTRAIT);
    assert!(app.has("2 likes"));
    app.resize(PHONE);
    app.press("Deeper");
    assert!(app.has("At the bottom"));
    app.resize(LANDSCAPE);
    assert!(app.has("At the bottom") && app.is_selected("Row 3"));
    app.resize(PHONE);
    app.press("BackButton");
    assert!(app.has("2 likes"));
    // Back to the list, where nothing is selected any more.
    app.press("BackButton");
    assert!(app.has("Row 3") && !app.has("2 likes"));
    assert!(!app.is_selected("Row 3"));
    app.press("Row 1");
    assert!(app.has("Folder 1"));
    app.drag((5.0, 400.0), (300.0, 0.0));
    assert!(app.has("Row 1") && !app.has("Folder 1"));
    assert!(app.host.go_back(app.time) || !app.has("Folder 1"));
}

#[view]
struct Three {
    #[state(None)]
    folder: Option<i32>,
    #[state(None)]
    message: Option<&'static str>,
}
impl View for Three {
    fn body(self) -> impl View {
        ui! {
            NavigationSplitView {
                List(selection: $folder) { ForEach(0..3) { |i| NavigationLink("Row {i}", value: i) } }.navigationTitle("Folders")
            } content: {
                List(selection: $message) { ForEach(["Hello", "Goodbye"]) { |m| Text(m) } }.navigationTitle("Messages")
            } detail: {
                Text("{self.folder.get().unwrap_or(-1)} {self.message.get().unwrap_or(\"nothing\")}")
            }
        }
    }
}
#[test]
fn three_columns_come_one_after_the_other() {
    let mut app = App::new(LANDSCAPE, Three);
    // Two of them, as measured: 340 points and a line.
    assert!(!app.has("Row 0") && app.has("Hello") && app.has("-1 nothing"));
    assert!((app.frame_of("-1 nothing").center().x - (341.0 + 1376.0) / 2.0).abs() < 1.0);
    app.press("ToggleSidebar");
    assert_eq!(app.frame_of("Hello").x0, 280.0);
    app.press("Row 1");
    app.press("Goodbye");
    assert!(app.has("1 Goodbye"));
    // In a high window the first one covers the others until they are touched.
    app.resize(PORTRAIT);
    assert!(app.has("Row 1") && !app.has("Hello"));
    app.tap(900.0, 700.0);
    assert!(!app.has("Row 1") && app.has("Hello") && app.has("1 Goodbye"));
    // Where there is room for one, the last selection leads.
    app.resize(PHONE);
    assert!(app.has("1 Goodbye") && !app.has("Hello"));
    app.press("BackButton");
    assert!(app.has("Hello") && !app.is_selected("Goodbye"));
    app.press("BackButton");
    assert!(app.has("Row 1") && !app.has("Hello"));
    app.press("Row 2");
    app.press("Hello");
    assert!(app.has("2 Hello"));
}

#[view]
struct Links {}
impl View for Links {
    fn body(self) -> impl View {
        ui! {
            NavigationSplitView {
                List {
                    NavigationLink("By view") { Text("A view") }
                    NavigationLink("By value", value: 7)
                }
                .navigationDestination(for: i32) { |n| Text("Number {n}") }
            } detail: {
                Text("Nothing yet")
            }
        }
    }
}
#[test]
fn links_in_one_column_show_in_the_next() {
    let mut app = App::new(LANDSCAPE, Links);
    app.press("By view");
    assert!(app.has("A view") && app.has("By value") && !app.has("Nothing yet"));
    app.press("By value");
    assert!(app.has("Number 7") && app.has("By view"));
    app.resize(PHONE);
    assert!(app.has("Number 7") && !app.has("By view"));
    app.press("BackButton");
    assert!(app.has("By view"));
    app.press("By view");
    assert!(app.has("A view"));
}

#[view]
struct Counter {
    name: &'static str,
    #[state(0)]
    count: i32,
}
impl View for Counter {
    fn body(self) -> impl View {
        let name = self.name;
        ui! {
            NavigationStack {
                VStack { Button("Add") { self.count += 1 }; Text("{name} {self.count}") }.navigationTitle(name)
            }
        }
    }
}
fn tabs(style: TabViewStyle) -> impl View {
    ui! {
        TabView {
            Tab("Home", systemImage: "house") { Counter("Home") }
            Tab("Music", systemImage: "music.note") { Counter("Music") }.badge(3)
            TabSection("Library") {
                Tab("Albums", systemImage: "star") { Counter("Albums") }
                Tab("Artists", systemImage: "person") { Counter("Artists") }
            }
        }
        .tabViewStyle(style)
    }
}
#[test]
fn tabs_are_at_the_top_of_an_ipad() {
    let mut app = App::new(PORTRAIT, || tabs(TabViewStyle::AUTOMATIC));
    // As measured: 46 high, from one point above the safe area.
    let music = app.frame_of("Music");
    assert_eq!((music.y0, music.y1), (35.0, 73.0));
    app.press("Music");
    app.press("Add");
    assert!(app.has("Music 1"));
    // A section is one tab there.
    assert!(!app.has("Artists"));
    app.press("Library");
    assert!(app.has("Albums 0"));
    // At the bottom of a phone every tab has its place.
    app.resize(PHONE);
    assert!(app.frame_of("Artists").y0 > 700.0 && app.has("Albums 0"));
    app.press("Music");
    assert!(app.has("Music 1"));
}
#[test]
fn the_sidebar_of_tabs_turns_into_a_bar_and_back() {
    let mut app = App::new(LANDSCAPE, || tabs(TabViewStyle::SIDEBAR_ADAPTABLE));
    let row = app.frame_of("Artists");
    assert_eq!((row.x0, row.width(), row.height()), (20.0, 244.0, 48.0));
    app.press("Artists");
    app.press("Add");
    assert!(app.has("Artists 1") && app.is_selected("Artists"));
    assert!((app.frame_of("Artists 1").center().x - (280.0 + 1376.0) / 2.0).abs() < 1.0);
    // The title of a section opens and closes it.
    app.press("Library");
    assert!(!app.has("Albums"));
    app.press("ToggleSidebar");
    assert!(app.is_selected("Library") && app.has("Artists 1") && app.frame_of("Library").y0 == 35.0);
    // It stays the tab it was, also for a tap on the section.
    app.press("Library");
    assert!(app.has("Artists 1"));
    app.press("ToggleSidebar");
    assert!(app.frame_of("Home").x0 == 20.0);
    // In a high window it starts as a bar.
    let mut app = App::new(PORTRAIT, || tabs(TabViewStyle::SIDEBAR_ADAPTABLE));
    assert!(app.has("ToggleSidebar") && app.frame_of("Home").y0 == 35.0);
}

#[view]
struct Menus {
    #[state("nothing")]
    chosen: &'static str,
    #[state(false)]
    pop: bool,
}
impl View for Menus {
    fn body(self) -> impl View {
        ui! {
            VStack {
                Spacer()
                Text(self.chosen)
                Menu("Open") {
                    Button("First") { self.chosen = "first" }
                    Button("Second") { self.chosen = "second" }
                    Button("Third") { self.chosen = "third" }
                }
                Menu("Tall") { ForEach(0..60) { |i| Button("Item {i}") { self.chosen = "an item" } } }
                Text("Hold me").contextMenu {
                    Button("Copy") { self.chosen = "copy" }
                } preview: {
                    Text("A closer look").padding(40)
                }
            }
        }
    }
}
#[test]
fn a_finger_can_slide_to_a_row_of_a_menu() {
    for size in [PHONE, PORTRAIT] {
        let mut app = App::new(size, Menus);
        let button = app.frame_of("Open").center();
        app.host.pointer_down(button, app.time);
        app.wait(0.8);
        // It opens upwards, so the first row is next to the finger.
        let (first, second) = (app.frame_of("First").center(), app.frame_of("Second").center());
        assert!(first.y > second.y, "{size:?}: {first:?} {second:?}");
        app.host.pointer_move(first, app.time);
        app.wait(0.1);
        app.host.pointer_move(second, app.time);
        app.wait(0.1);
        app.host.pointer_up(second, app.time);
        app.settle();
        assert!(app.has("second") && !app.has("First"), "{size:?}");
        // A tap leaves it open, and another finger can slide in it.
        app.press("Open");
        let third = app.frame_of("Third").center();
        app.host.pointer_down(first, app.time);
        app.wait(0.1);
        app.host.pointer_move(third, app.time);
        app.wait(0.1);
        app.host.pointer_up(third, app.time);
        app.settle();
        assert!(app.has("third"));
        // Lifted beside it, nothing is chosen and the menu goes away on a tap.
        app.press("Open");
        app.tap(20.0, 100.0);
        assert!(app.has("third") && !app.has("First"));
        app.press("Open");
        app.press("First");
        assert!(app.has("first"));
    }
}
#[test]
fn a_menu_that_is_taller_than_the_screen_scrolls() {
    for size in [PHONE, LANDSCAPE] {
        let mut app = App::new(size, Menus);
        app.press("Tall");
        let first = app.frame_of("Item 0");
        assert!(first.y1 <= size.1 && first.y0 > size.1 / 2.0, "{size:?}: {first:?}");
        app.drag((first.center().x, first.y0 - 300.0), (0.0, 250.0));
        assert!(app.frame_of("Item 0").y0 > first.y0 + 200.0);
        app.press("Item 12");
        assert!(app.has("an item") && !app.has("Item 0"));
    }
}
#[test]
fn a_context_menu_can_show_a_preview() {
    let mut app = App::new(PHONE, Menus);
    let c = app.frame_of("Hold me").center();
    app.host.pointer_down(c, app.time);
    app.wait(1.0);
    app.host.pointer_up(c, app.time);
    app.settle();
    assert!(app.has("A closer look") && app.has("Copy"));
    assert!(app.frame_of("Copy").y1 < app.frame_of("A closer look").y0);
    app.press("Copy");
    assert!(app.has("copy") && !app.has("A closer look"));
}

#[test]
fn sheets_and_dialogs_are_as_large_as_on_an_ipad() {
    let root = || {
        ui! {
            Text("Page").sheet(isPresented: Binding::constant(true)) {
                Color::RED.accessibilityElement(children: .ignore).accessibilityLabel("Sheet").ignoresSafeArea()
            }
        }
    };
    let mut app = App::new(LANDSCAPE, root);
    assert_eq!(app.frame_of("Sheet"), Rect::new(398.0, 186.0, 978.0, 846.0));
    app.resize(PORTRAIT);
    assert_eq!(app.frame_of("Sheet"), Rect::new(226.0, 358.0, 806.0, 1018.0));
    // The keyboard pushes it up.
    app.host.set_keyboard_height(500.0);
    app.settle();
    assert!(app.frame_of("Sheet").y1 <= 876.0);
}

#[derive(Clone, Debug, PartialEq)]
enum Route {
    Mail(i32),
    Settings,
}
impl AppStorageValue for Route {
    fn store(&self) -> Option<StoredValue> {
        match self {
            Route::Mail(id) => id.store(),
            Route::Settings => "settings".to_string().store(),
        }
    }
    fn restore(value: &StoredValue) -> Option<Self> {
        i32::restore(value).map(Route::Mail).or_else(|| (String::restore(value)? == "settings").then_some(Route::Settings))
    }
}
#[view]
struct Kept {
    #[scene_storage("path")]
    path: Vec<Route>,
}
impl View for Kept {
    fn body(self) -> impl View {
        ui! {
            NavigationStack(path: $path) {
                NavigationLink("Open mail", value: Route::Mail(7))
                    .navigationDestination(for: Route) { |route|
                        match route {
                            Route::Mail(id) => NavigationLink("Mail {id}", value: Route::Settings)
                            Route::Settings => Text("The settings")
                        }
                    }
            }
            .onOpenURL { |url| self.path = url.strip_prefix("mail://").and_then(|id| id.parse::<i32>().ok()).map(Route::Mail).into_iter().collect::<Vec<_>>() }
        }
    }
}
#[test]
fn pages_are_open_again_after_a_restart() {
    let mut app = App::new(PHONE, Kept);
    app.press("Open mail");
    app.press("Mail 7");
    assert!(app.has("The settings"));
    // The system ended the app, and starts it again.
    let mut app = App::new(PHONE, Kept);
    assert!(app.has("The settings"));
    app.press("BackButton");
    assert!(app.has("Mail 7"));
    // Something that cannot be read any more is not half a path.
    rustui::storage::AppStorage::new(rustui::storage::Place::Scene, "path", Vec::<String>::new()).set(vec!["settings".to_string(), "gone".to_string()]);
    assert!(App::new(PHONE, Kept).has("Open mail"));
}
#[test]
fn links_open_pages() {
    let mut app = App::new(PHONE, Kept);
    app.host.open_url("mail://12");
    app.settle();
    assert!(app.has("Mail 12"));
    // One that comes before there are views waits for them.
    let mut host = Snapshot::default().host(Kept);
    host.open_url("mail://3");
    host.frame(0.0);
    host.frame(1.0);
    assert!(host.accessibility().element("Mail 3").is_some());
}

#[view]
struct Holding {
    #[state(0)]
    count: i32,
    #[state(0)]
    steps: i32,
    #[scaled_metric(16)]
    space: f64,
    #[scaled_metric(16, relativeTo: .largeTitle)]
    title_space: f64,
    #[scaled_metric(16, relativeTo: .caption)]
    small_space: f64,
}
impl View for Holding {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: self.space) {
                Button("More") { self.count += 1 }.buttonRepeatBehavior(.enabled)
                Button("Once") { self.count += 1 }.buttonStyle(.bordered).buttonBorderShape(.roundedRectangle(radius: 4))
                Button("Plus", systemImage: "plus") {}.labelStyle(.iconOnly).buttonStyle(.bordered).buttonBorderShape(.circle)
                Stepper("Steps", value: $steps)
                Text("{self.count} and {self.steps}")
                Text("{*self.space:.2} {*self.title_space:.2} {*self.small_space:.2}")
            }
        }
    }
}
#[test]
fn a_held_button_repeats() {
    let mut app = App::new(PHONE, Holding);
    let mut hold = |name: &str, seconds: f64| {
        let at = app.frame_of(name).center();
        app.host.pointer_down(at, app.time);
        app.wait(seconds);
        app.host.pointer_up(at, app.time);
        app.settle();
        app.host.accessibility().elements().iter().find_map(|e| e.label.contains(" and ").then(|| e.label.clone())).unwrap()
    };
    assert_eq!(hold("More", 0.2), "1 and 0");
    // After half a second, and once more; lifting the finger adds nothing.
    assert_eq!(hold("More", 1.2), "3 and 0");
    // Five slow ones take 2.5 seconds, then there are ten in each.
    assert_eq!(hold("More", 3.12), "13 and 0");
    assert_eq!(hold("Once", 2.0), "14 and 0");
    assert_eq!(hold("Increment", 1.2), "14 and 2");
}
#[test]
fn numbers_grow_with_the_text() {
    let at = |size: DynamicTypeSize| {
        let settings = rustui::accessibility::AccessibilitySettings { dynamic_type_size: size, ..Default::default() };
        let mut host = Snapshot { accessibility: settings, scale: 3.0, ..Snapshot::default() }.host(Holding);
        host.frame(0.0);
        host.accessibility().elements().iter().find_map(|e| e.label.contains('.').then(|| e.label.clone())).unwrap()
    };
    // As measured in SwiftUI.
    assert_eq!(at(DynamicTypeSize::Large), "16.00 16.00 16.00");
    assert_eq!(at(DynamicTypeSize::XSmall), "13.67 14.67 13.00");
    assert_eq!(at(DynamicTypeSize::XxxLarge), "21.00 18.67 23.00");
    assert_eq!(at(DynamicTypeSize::Accessibility5), "45.00 27.33 51.00");
}
#[test]
fn an_icon_can_have_a_round_button() {
    let mut app = App::new(PHONE, Holding);
    let r = app.frame_of("Plus");
    assert!((r.width() - 31.0).abs() < 0.6 && (r.height() - 31.0).abs() < 0.6, "{r:?}");
}

#[view]
struct Positions {
    #[state(ScrollPosition::at_edge(Edge::BOTTOM))]
    position: ScrollPosition,
}
impl View for Positions {
    fn body(self) -> impl View {
        ui! {
            VStack {
                ScrollView {
                    LazyVStack(spacing: 0) {
                        ForEach(0..100) { |i| Text("Row {i}").frame(height: if i % 3 == 0 { 90 } else { 50 }) }
                    }
                }
                .scrollPosition($position)
                Button("Top") { with_animation(.default, || self.position.update(|p| p.scroll_to_edge(Edge::TOP))) }
                Button("Middle") { self.position.update(|p| p.scroll_to_id(50, Alignment::CENTER)) }
                Button("Y") { self.position.update(|p| p.scroll_to_y(1000)) }
                Text(format!("{:?} {:?} {}", self.position.with(|p| p.edge()), self.position.with(|p| p.view_id::<i32>()), self.position.with(|p| p.is_positioned_by_user())))
            }
        }
    }
}
#[test]
fn code_and_fingers_scroll() {
    let mut app = App::new(PHONE, Positions);
    assert!(app.has("Row 99") && !app.has("Row 0"), "it starts at the end");
    app.press("Top");
    assert!(app.has("Row 0") && app.has("Some(Edge(1)) None false"));
    app.press("Middle");
    let row = app.frame_of("Row 50").center().y;
    assert!((250.0..480.0).contains(&row) && app.has("None Some(50) false"), "{row}");
    // The same again, after a finger has scrolled away.
    app.drag((200.0, 400.0), (0.0, -200.0));
    assert!(app.has("None None true"));
    app.press("Middle");
    assert!((app.frame_of("Row 50").center().y - row).abs() < 1.0);
    app.press("Y");
    // Rows of 90, 50 and 50: 15 whole groups and 50 points more.
    assert!((app.frame_of("Row 15").center().y - (62.0 + 950.0 + 45.0 - 1000.0)).abs() < 1.0, "{:?}", app.frame_of("Row 15"));
}

#[test]
fn a_board_scrolls_both_ways_at_once() {
    let board = || {
        ui! {
            ScrollView([.horizontal, .vertical]) {
                VStack(spacing: 0) {
                    ForEach(0..30) { |y| HStack(spacing: 0) { ForEach(0..30) { |x| Text("{x},{y}").frame(width: 80, height: 60) } } }
                }
            }
        }
    };
    let mut app = App::new(PHONE, board);
    let (x, y) = app.frame_of("5,5").center().into();
    app.drag((300.0, 600.0), (-120.0, -160.0));
    let c = app.frame_of("5,5").center();
    assert!((c.x - (x - 120.0)).abs() < 12.0 && (c.y - (y - 160.0)).abs() < 12.0, "{c:?}");
    // Small things stay in the corner.
    let mut app = App::new(PHONE, || ui! { ScrollView([.horizontal, .vertical]) { Text("Small").frame(width: 100, height: 100) } });
    let c = app.frame_of("Small").center();
    assert!((c.x - 50.0).abs() < 1.0 && (c.y - 112.0).abs() < 1.0, "{c:?}");
}

#[view]
struct Pinned {
    #[state(0)]
    taps: i32,
}
impl View for Pinned {
    fn body(self) -> impl View {
        ui! {
            ScrollView {
                LazyVStack(spacing: 10, pinnedViews: [.sectionHeaders, .sectionFooters]) {
                    ForEach(0..5) { |s|
                        Section {
                            ForEach(0..12) { |i| Text("Row {s} {i}").frame(height: 40) }
                        } header: {
                            Button("Header {s} {self.taps}") { self.taps += 1 }.frame(height: 22)
                        } footer: {
                            Text("Footer {s}").frame(height: 22)
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn headers_and_footers_stay_in_sight() {
    let mut app = App::new(PHONE, Pinned);
    let (top, bottom) = (62.0, 840.0);
    // A section is 22 + 10 + 12 × 50 + 22 + 10 high, so the first footer waits below.
    assert_eq!(app.frame_of("Header 0 0").y0.round(), top);
    assert_eq!(app.frame_of("Footer 0").y1.round(), 716.0);
    // The first ten points of a drag do not scroll.
    app.drag((200.0, 600.0), (0.0, -310.0));
    assert_eq!((app.frame_of("Header 0 0").y0.round(), app.frame_of("Footer 1").y1.round()), (top, bottom));
    app.press("Header 0 0");
    assert!(app.has("Header 0 1"), "it can be touched where it is");
    // Its footer pushes it out, one spacing ahead.
    app.drag((200.0, 600.0), (0.0, -322.0));
    let (header, footer) = (app.frame_of("Header 0 1"), app.frame_of("Footer 0"));
    assert!(header.y0 < top && (footer.y0 - header.y1 - 10.0).abs() < 0.4, "{header:?} {footer:?}");
}

#[view]
struct Typing {
    #[state(String::new())]
    name: String,
    #[focus_state]
    typing: bool,
}
impl View for Typing {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                VStack {
                    TextField("Name", text: $name).focused($typing)
                    Spacer()
                    Text("Bottom")
                }
                .navigationTitle("Typing")
                .toolbar {
                    ToolbarItem(placement: .bottomBar) { Button("Below") {} }
                    ToolbarItem(placement: .keyboard) { Button("Done") { self.typing = false } }
                }
            }
        }
    }
}
/// Where the lowest piece of glass is drawn.
fn lowest_glass(app: &mut App) -> Rect {
    let (scene, _) = app.host.frame(app.time);
    let shapes = scene.ops.iter().filter_map(|op| if let DrawOp::Glass(glass) = op { Some(&glass.shapes) } else { None }).flatten();
    shapes.map(|s| s.transform.transform_rect_bbox(s.rect)).max_by(|a, b| a.y0.total_cmp(&b.y0)).unwrap()
}
#[test]
fn a_bar_sits_on_the_keyboard() {
    let mut app = App::new(PHONE, Typing);
    assert!(app.has("Below") && !app.has("Done"));
    app.press("Name");
    app.host.set_keyboard_height(336.0);
    // It comes up with the keyboard, and does not grow or move sideways.
    app.wait(0.1);
    let rising = lowest_glass(&mut app);
    app.settle();
    assert!(!app.has("Below"));
    let there = lowest_glass(&mut app);
    assert_eq!((rising.x0, rising.size()), (there.x0, there.size()));
    assert!(rising.y0 > there.y0 && rising.y0 < 874.0, "{rising:?}");
    let (done, bottom) = (app.frame_of("Done"), app.frame_of("Bottom"));
    // As measured: 48 points high, right on the keyboard, and the page ends above it.
    assert_eq!((done.x0, done.y0, done.y1), (20.0, 874.0 - 336.0 - 48.0, 874.0 - 336.0));
    assert!(bottom.y1 <= done.y0);
    app.press("Done");
    app.host.set_keyboard_height(0.0);
    app.settle();
    assert!(app.host.focused_field().is_none() && app.has("Below") && !app.has("Done"));
}

#[test]
fn guides_reach_through_stacks() {
    enum Mine {}
    let mine = HorizontalAlignment::custom::<Mine>(0.5);
    let mut app = App::new(PHONE, move || {
        ui! {
            VStack(alignment: mine) {
                HStack { Text("Label"); Text("Value").alignmentGuide(mine) { |_| 0.0 } }
                HStack { Text("A longer label"); Text("V").padding(.leading, 5).alignmentGuide(mine) { |_| 5.0 } }.padding(10)
                VStack { Text("Title").alignmentGuide(mine) { |_| 0.0 }; Text("wide wide wide").alignmentGuide(mine) { |_| 0.0 } }
                Text("x")
            }
        }
    });
    let value = app.frame_of("Value").x0;
    assert!((app.frame_of("V").x0 - value).abs() < 0.01, "{value} {:?}", app.frame_of("V"));
    // In the middle of what the views of a stack say.
    let mean = (app.frame_of("Title").x0 + app.frame_of("wide wide wide").x0) / 2.0;
    assert!((mean - value).abs() < 0.01 && (app.frame_of("x").center().x - value).abs() < 0.01);
    // The usual alignments go by the stack itself.
    let mut app = App::new(PHONE, || {
        ui! {
            VStack(alignment: .leading) {
                HStack { Text("AB").alignmentGuide(.leading) { |d| d.width }; Text("second") }
                Text("Plain")
            }
        }
    });
    assert_eq!(app.frame_of("AB").x0, app.frame_of("Plain").x0);
}

#[test]
fn a_folding_iphone_has_its_bars_beside_the_page() {
    let mut app = App::new(PHONE, || {
        ui! {
            TabView {
                Tab("Home", systemImage: "house.fill") {
                    NavigationStack {
                        List {
                            ForEach(0..40) { |i| NavigationLink("Row {i}") { Text("Deep").navigationTitle("Deep") } }
                        }
                        .navigationTitle("Home")
                        .toolbar { Button("Add", systemImage: "plus") {} }
                    }
                }
                Tab("Music", systemImage: "music.note") { Text("Songs") }
                Tab("Radio", systemImage: "bell") { Text("Stations") }
                Tab("Files", systemImage: "folder") { Text("Papers") }
            }
        }
    });
    app.host.resize(Size::new(951.0, 669.0), Insets::new(0.0, 0.0, 84.0, 34.0));
    app.settle();
    // As measured, unfolded: the button below the clock, the tabs in the corner.
    let add = app.frame_of("Add");
    assert_eq!((add.x0, add.y0, add.x1, add.y1), (879.0, 124.0, 927.0, 172.0));
    let (first, last) = (app.host.accessibility().elements().iter().find(|e| e.label == "Home" && e.frame.x0 > 850.0).unwrap().frame, app.frame_of("Files"));
    assert_eq!((first.x0, first.y0, last.y1), (879.0, 439.0, 639.0));
    assert_eq!((app.frame_of("Row 0").x0, app.frame_of("Row 0").y0, app.frame_of("Row 0").x1), (20.0, 82.0, 867.0));
    app.press("Radio");
    assert!(app.has("Stations"));
    app.press("Files");
    assert!(app.has("Papers"));
    let home = first.center();
    app.tap(home.x, home.y);
    // A page behind another has a way back, and its title beside that.
    app.press("Row 1");
    assert!(app.frame_of("BackButton").x0 < 30.0 && app.has("Deep"));
    // Folded, and turned to a window like that of any iPhone.
    app.host.resize(Size::new(466.0, 678.0), Insets::new(0.0, 0.0, 84.0, 34.0));
    app.settle();
    let bar = app.frame_of("Files");
    app.host.set_keyboard_height(300.0);
    app.settle();
    assert_eq!(app.frame_of("Files"), bar, "the keyboard covers it");
    app.host.set_keyboard_height(0.0);
    app.settle();
    // Folded it is where buttons are.
    let back = app.frame_of("BackButton");
    assert_eq!((back.x0, back.y0, back.width()), (394.0, 174.0, 48.0));
    app.press("BackButton");
    assert_eq!((app.frame_of("Add").x0, app.frame_of("Add").y0, app.frame_of("Files").y1), (394.0, 174.0, 648.0));
    // UIKit says that this is no iPad, though it is as large.
    app.host.set_size_classes(rustui::SizeClasses::of(Size::new(669.0, 951.0)), false);
    app.host.resize(Size::new(669.0, 951.0), Insets::new(0.0, 82.0, 0.0, 34.0));
    app.settle();
    assert!(app.frame_of("Files").y0 > 860.0 && app.frame_of("Add").y0 < 100.0);
}
