//! What the apps in `examples` stumbled over when they were written.

use rustui::TestApp;
use rustui::prelude::*;

#[derive(Clone, PartialEq)]
struct Item {
    name: String,
    price: usize,
}
fn items() -> Vec<Item> {
    ["Apple", "Pear"].map(|n| Item { name: n.into(), price: 7 }).into()
}
fn pair(i: usize) -> (usize, usize) {
    (i, i * 100)
}

/// The actions here use the whole of `self`, and names from around them, more
/// than once.
#[view]
struct Basket {
    #[state(items())]
    items: Vec<Item>,
    #[state]
    last: Option<Item>,
}
impl Basket {
    fn remove(&self, name: &str) {
        self.items.update(|all| all.retain(|i| i.name != name));
    }
}
impl View for Basket {
    fn body(self) -> impl View {
        ui! {
            VStack {
                let count = self.items.with(Vec::len);
                ForEach(self.items.get(), id: |i| i.name.clone()) { |item|
                    Button("Eat {item.name}") { self.remove(&item.name) }
                    Button("Take {item.name}") { self.last = Some(item) }
                }
                for (i, item) in self.items.get().into_iter().enumerate() {
                    // The name is gone by the time that the action is made.
                    Text(item.name)
                    Button("Number {i}") { self.last = Some(Item { name: (item.price + pair(i).1).to_string(), price: 0 }) }
                }
                Text("Tap {Image(systemName: \"plus\")} for {count:03} more")
                if let Some(last) = self.last.get() {
                    Text("Took {last.name}")
                    Button("Put back") { self.last = None; self.items.update(|all| all.retain(|i| *i != last)) }
                    Button("Again") { self.last = Some(last) }
                }
                Button("How many?") { self.last = Some(Item { name: count.to_string(), price: 0 }) }
                Button("None") { self.items.update(Vec::clear) }
            }
        }
    }
}
#[test]
fn actions_can_share_what_they_use() {
    let mut app = TestApp::new(Basket);
    app.tap("Number 1");
    assert!(app.shows("Took 107") && app.shows("for 002 more"));
    app.tap("Take Pear");
    app.tap("Again");
    assert!(app.shows("Took Pear"));
    app.tap("Eat Apple");
    assert!(!app.shows("Eat Apple") && app.shows("Eat Pear"));
    app.tap("Put back");
    assert!(!app.shows("Eat Pear"));
    app.tap("How many?");
    assert!(app.shows("Took 0"));
}

#[view]
struct Folders {
    #[state]
    chosen: Option<u32>,
}
impl View for Folders {
    fn body(self) -> impl View {
        ui! {
            NavigationSplitView {
                List(selection: $chosen) {
                    ForEach(1..=3u32) { |i|
                        Text("Folder {i}").contextMenu {
                            Button("Open {i}") { self.chosen = Some(i) }
                        }
                    }
                }
                .toolbar { Button("New") { self.chosen = Some(9) } }
            } detail: {
                if let Some(i) = self.chosen.get() {
                    Text("Inside {i}").toolbar { Button("Throw away") { self.chosen = None } }
                }
            }
        }
    }
}
#[test]
fn a_selection_made_in_code_leads_to_the_next_column() {
    let mut app = TestApp::new(Folders);
    app.tap("New");
    assert!(app.shows("Inside 9") && !app.shows("Folder 1"));
    app.tap("Throw away");
    assert!(app.shows("Folder 1"));
    app.tap("Folder 2");
    assert!(app.shows("Inside 2"));
    app.go_back();
    assert!(app.shows("Folder 1") && !app.shows("Inside"));
}
#[test]
fn holding_a_row_beside_its_text_opens_its_menu() {
    let mut app = TestApp::new(Folders);
    // The middle of the row, which is empty.
    app.long_press("Folder 2", 1.0);
    app.tap("Open 2");
    assert!(app.shows("Inside 2"));
}

/// Its model is made from another field.
#[view]
struct Greeting {
    name: std::path::PathBuf,
    #[state_object(name.display().to_string().len())]
    length: usize,
    #[state(true)]
    shown: bool,
}
impl View for Greeting {
    fn body(self) -> impl View {
        let reason = String::from("There is no room.");
        ui! {
            Text("{self.name.display()} has {*self.length}")
                .alert("Not saved", isPresented: $shown, message: reason) {
                    Button("Try again") {}
                }
        }
    }
}
#[test]
fn an_alert_takes_its_message_among_the_arguments() {
    let mut app = TestApp::new(|| Greeting("abc".into()));
    assert!(app.shows("There is no room.") && app.shows("Try again"));
    app.tap("Try again");
    assert!(app.shows("abc has 3"));
}

#[view]
struct Offline {
    #[state(true)]
    offline: bool,
    #[state(false)]
    wide: bool,
}
impl View for Offline {
    fn body(self) -> impl View {
        let layout = if self.wide.get() { AnyLayout(HStackLayout()) } else { AnyLayout(VStackLayout()) };
        let names = [String::from("a"), String::from("b")];
        ui! {
            layout {
                Text("One")
                Text("Two")
            }
            // Items that are borrowed for as long as it takes to go through them.
            ForEach(names.iter().cloned().enumerate(), id: |(i, _)| *i) { |(i, name)| Text("{name}{i}") }
            if self.offline.get() {
                ContentUnavailableView {
                    Label("You are offline", systemImage: "wifi")
                } description: {
                    Text("Try later.")
                } actions: {
                    Button("Try again") { self.offline = false; self.wide = true }
                }
                .background(Color.systemGroupedBackground.ignoresSafeArea())
            }
        }
    }
}
#[test]
fn views_with_a_label_of_their_own_and_layouts_in_a_variable() {
    let mut app = TestApp::new(Offline);
    assert!(app.shows("You are offline") && app.shows("Try later.") && app.shows("a0"));
    let place = |app: &mut TestApp, name: &str| app.find(name).unwrap().frame.center();
    let (one, two) = (place(&mut app, "One"), place(&mut app, "Two"));
    assert!(two.y > one.y && (two.x - one.x).abs() < 5.0);
    app.tap("Try again");
    let (one, two) = (place(&mut app, "One"), place(&mut app, "Two"));
    assert!((two.y - one.y).abs() < 1.0 && two.x > one.x);
}

#[test]
fn bars_look_like_the_page_behind_them() {
    let page = || {
        ui! {
            NavigationStack {
                ScrollView {
                    ForEach(0..60) { |i| Text("Row {i}").frame(height: 40) }
                }
                .background(Color.red.ignoresSafeArea())
                .navigationTitle("Red")
            }
        }
    };
    let mut app = TestApp::new(page);
    app.scroll(Edge::BOTTOM);
    let (width, _, pixels) = app.pixels();
    // Beside the clock, where the bar covers what has been scrolled away.
    let at = (20 * width as usize + 20) * 4;
    let [r, g, b, _] = pixels[at..at + 4] else { unreachable!() };
    assert!(r > 200 && g < 120 && b < 120, "{:?}", (r, g, b));
}

#[test]
fn cells_can_be_as_high_as_the_highest_of_their_row() {
    let grid = || {
        ui! {
            LazyVGrid(columns: [GridItem::Flexible, GridItem::Flexible]) {
                Color.red.frame(height: 90).accessibilityLabel("high")
                Text("low").frame(maxHeight: .infinity, alignment: .top).accessibilityElement(children: .combine)
            }
        }
    };
    let mut app = TestApp::new(grid);
    assert_eq!(app.find("low").unwrap().frame.height(), 90.0, "{:?}", app.tree());
}

#[view]
struct Busy {
    busy: State<bool>,
}
impl View for Busy {
    fn body(self) -> impl View {
        ui! {
            HStack { if self.busy.get() { Text("Behind") } else { Text("Quiet") } }
        }
    }
}
#[test]
fn what_goes_away_behind_a_page_is_not_seen() {
    let busy = State::new(true);
    let front = move || {
        ui! {
            NavigationStack {
                List {
                    NavigationLink("Open") { Text("In front") }
                    Busy(busy)
                }
            }
        }
    };
    let mut app = TestApp::new(front);
    app.tap("Open");
    let mut words = |time: f64| {
        let glyphs = |op: &&rustui::scene::DrawOp| matches!(op, rustui::scene::DrawOp::Glyphs { .. });
        app.host.frame(time).0.ops.iter().filter(glyphs).count()
    };
    let before = words(1000.0);
    with_animation(Animation::linear(10.0), || busy.set(false));
    words(1000.1);
    assert_eq!(words(1001.0), before);
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Settings,
}
#[view]
struct Tabs {
    #[state(Page::Settings)]
    page: Page,
    #[state(2)]
    day: i32,
}
impl View for Tabs {
    fn body(self) -> impl View {
        ui! {
            TabView(selection: $page) {
                Tab("Home", systemImage: "house", value: Page::Home) { Text("At home") }
                Tab("Settings", systemImage: "gearshape", value: Page::Settings) {
                    TabView(selection: $day) {
                        ForEach(1..=3) { |day| Text("Day {day}").tag(day) }
                    }
                    .tabViewStyle(.page)
                    Button("Go home") { self.page = Page::Home }
                    Text("Shows {self.day}")
                }
            }
        }
    }
}
#[test]
fn tabs_can_be_chosen_by_any_value() {
    let mut app = TestApp::new(Tabs);
    assert!(app.shows("Day 2") && app.shows("Shows 2"));
    app.drag(Point::new(350.0, 380.0), Point::new(50.0, 380.0));
    assert!(app.shows("Shows 3"), "{:?}", app.tree());
    app.tap("Go home");
    assert!(app.shows("At home"));
    app.tap("Settings");
    assert!(app.shows("Go home"));
}

#[test]
fn a_prompt_is_not_the_name_of_a_field() {
    let text = State::new(String::new());
    let mut app = TestApp::new(move || TextField("Name", text).prompt("Ada"));
    assert!(app.find("Name").is_some() && app.find("Ada").is_none());
}

#[test]
fn a_view_is_touched_where_its_shape_is() {
    let taps = State::new(0);
    let mut app = TestApp::new(move || {
        ui! { Color.red.frame(width: 100, height: 100).contentShape(Circle()).onTapGesture { taps.update(|t| *t += 1) }.accessibilityLabel("Ball") }
    });
    let ball = app.find("Ball").unwrap().frame;
    app.tap_at(ball.origin() + Vec2::new(5.0, 5.0));
    assert_eq!(taps.get(), 0);
    app.tap_at(ball.center());
    assert_eq!(taps.get(), 1);
}

#[test]
fn scrolling_can_be_turned_off() {
    let off = State::new(true);
    let mut app = TestApp::new(move || ScrollView(ForEach(0..60, |i| Text(format!("Row {i}.")))).scroll_disabled(off.get()));
    app.scroll(Edge::BOTTOM);
    assert!(app.find("Row 0.").unwrap().frame.y0 > 0.0);
    off.set(false);
    app.settle();
    app.scroll(Edge::BOTTOM);
    assert!(app.find("Row 0.").unwrap().frame.y0 < 0.0);
}

#[test]
fn an_audit_is_not_fooled_by_an_animation() {
    let on = State::new(false);
    let mut app = TestApp::new(move || ui! { Text("Some words").foregroundStyle(.secondary).opacity(if on.get() { 1.0 } else { 0.99 }) });
    with_animation(Animation::linear(10.0), || on.set(true));
    assert_eq!(app.host.accessibility_audit(), []);
}
