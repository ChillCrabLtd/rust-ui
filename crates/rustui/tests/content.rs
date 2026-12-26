//! Styled text, pictures from the network, stored values, charts and what else
//! fills a screen, checked against SwiftUI.

use rustui::Snapshot;
use rustui::accessibility::{AccessibilityAction, AccessibilityTraits};
use rustui::geometry::{KurboShape, Point, Rect};
use rustui::host::{Host, NextFrame};
use rustui::prelude::*;
use rustui::scene::DrawOp;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct App {
    host: Host,
    time: f64,
}
#[allow(dead_code)]
impl App {
    fn new<V: View>(root: impl Fn() -> V + 'static) -> Self {
        Self::on(Snapshot::default(), root)
    }
    fn on<V: View>(device: Snapshot, root: impl Fn() -> V + 'static) -> Self {
        let mut app = App { host: device.host(root), time: 0.0 };
        app.settle();
        app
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
    fn hold(&mut self, x: f64, y: f64, seconds: f64) {
        self.host.pointer_down(Point::new(x, y), self.time);
        self.wait(seconds);
        self.host.pointer_up(Point::new(x, y), self.time);
        self.settle();
    }
    fn ops(&mut self) -> Vec<DrawOp> {
        self.host.frame(self.time).0.ops.clone()
    }
    #[track_caller]
    fn frame_of(&mut self, name: &str) -> Rect {
        let tree = self.host.accessibility();
        tree.element(name).unwrap_or_else(|| panic!("there is no {name:?} in\n{tree:?}")).frame
    }
    fn has(&mut self, name: &str) -> bool {
        self.host.accessibility().element(name).is_some()
    }
    #[track_caller]
    fn activate(&mut self, name: &str) {
        let id = self.host.accessibility().element(name).unwrap_or_else(|| panic!("there is no {name:?}")).id;
        self.host.perform(id, AccessibilityAction::Activate, self.time);
        self.settle();
    }
    #[track_caller]
    fn press(&mut self, name: &str) {
        let at = self.frame_of(name).center();
        self.tap(at.x, at.y);
    }
}
/// The size a view takes when nothing limits it.
fn size_of<V: View>(view: impl Fn() -> V + 'static) -> Size {
    let size = Rc::new(Cell::new(Size::ZERO));
    let out = size.clone();
    App::new(move || {
        let out = out.clone();
        view().on_geometry_change(|g| g.size, move |s| out.set(s))
    });
    size.get()
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.2
}

// Text

#[test]
fn lines_and_letters_have_the_space_they_are_given() {
    // The same sums as on iOS 27.3: each line, and the space between them. What the
    // app asks for takes the place of the space that is there anyway.
    let one = size_of(|| Text("A")).height;
    assert!(near(one, 22.333) && near(size_of(|| Text("A\nB\nC")).height, 70.333));
    for (spacing, height) in [(1, 70.333), (2, 71.0), (5, 77.0), (10, 87.0)] {
        assert!(near(size_of(move || ui! { Text("A\nB\nC").lineSpacing(spacing) }).height, height), "{spacing}");
    }
    assert!(near(size_of(|| ui! { Text("A").lineSpacing(10) }).height, one));
    let word = || Text("Hamburg".to_string());
    let plain = size_of(word);
    assert!(near(size_of(move || word().kerning(4)).width, plain.width + 28.0));
    assert!(near(size_of(move || ui! { VStack { word().tracking(4) }.kerning(9) }).width, plain.width + 28.0));
    // Moving text up or down makes its line taller.
    for offset in [10, -10] {
        assert!(near(size_of(move || word().baseline_offset(offset)).height, plain.height + 10.0), "{offset}");
        assert!(near(size_of(move || word() + word().baseline_offset(offset)).height, plain.height + 10.0), "{offset}");
    }
    let reserved = size_of(|| ui! { Text("A").lineLimit(3, reservesSpace: true) });
    assert!(near(reserved.height, 70.333));
}

#[test]
fn text_shrinks_before_it_is_cut() {
    let text = "A long text that does not fit";
    let width = 150.0;
    let sized = move |factor: f64| size_of(move || ui! { Text(text).lineLimit(1).minimumScaleFactor(factor).frame(maxWidth: width, alignment: .leading) });
    let (full, small, least) = (sized(1.0), sized(0.5), size_of(move || Text(text)));
    assert!(small.height < full.height && small.height > full.height * width / least.width * 0.95, "{small:?} {full:?}");
    // The dots only come when even the smallest letters are too large.
    let glyphs = |factor: f64| {
        let mut app = App::new(move || ui! { Text(text).lineLimit(1).minimumScaleFactor(factor).frame(width: 150) });
        app.ops().iter().map(|op| if let DrawOp::Glyphs { run, .. } = op { run.glyphs.len() } else { 0 }).sum::<usize>()
    };
    assert_eq!(glyphs(0.5), text.len());
    assert!(glyphs(0.95) < text.len());
}

#[test]
fn dots_go_where_they_are_wanted() {
    let text = "The quick brown fox jumps over the lazy dog again";
    let shown = |mode: TruncationMode| {
        let mut app = App::new(move || ui! { Text(text).lineLimit(1).truncationMode(mode).frame(width: 200) });
        let line = |ops: Vec<DrawOp>| -> Vec<u32> {
            ops.iter().flat_map(|op| if let DrawOp::Glyphs { run, .. } = op { run.glyphs.iter().map(|g| g.id).collect() } else { vec![] }).collect()
        };
        line(app.ops())
    };
    let ids = |t: &'static str| {
        let mut app = App::new(move || Text(t));
        app.ops()
            .iter()
            .flat_map(|op| if let DrawOp::Glyphs { run, .. } = op { run.glyphs.iter().map(|g| g.id).collect() } else { vec![] })
            .collect::<Vec<u32>>()
    };
    let (all, dots) = (ids(text), ids("…")[0]);
    let (head, middle, tail) = (shown(TruncationMode::Head), shown(TruncationMode::Middle), shown(TruncationMode::Tail));
    assert_eq!((head[0], tail[tail.len() - 1]), (dots, dots));
    assert!(all.ends_with(&head[2..]) && all.starts_with(&tail[..tail.len() - 1]));
    let at = middle.iter().position(|g| *g == dots).unwrap();
    assert!(all.starts_with(&middle[..at]) && all.ends_with(&middle[at + 2..]) && at.abs_diff(middle.len() - at) < 4, "{at} of {}", middle.len());
}

#[test]
fn links_in_text_open() {
    let opened = Rc::new(RefCell::new(Vec::new()));
    let log = opened.clone();
    let mut app = App::new(move || {
        let log = log.clone();
        let open = OpenUrlAction::new(move |url| log.borrow_mut().push(url.to_string()));
        let name = "**Lan**".to_string();
        ui! {
            VStack {
                Text("Hello {name}, read [**this** page](https://a.b/{7}) or www.c.com.")
                Button("Row") {}
            }
            .environment(open)
        }
    });
    let label = "Hello **Lan**, read this page or www.c.com.";
    let link = app.frame_of("this page");
    assert!(app.frame_of(label).contains(link.center()));
    app.press("this page");
    // Beside the links there is nothing to open.
    let text = app.frame_of(label);
    app.tap(text.x0 + 5.0, text.center().y);
    let tree = app.host.accessibility();
    let second = tree.element("www.c.com").unwrap();
    assert_eq!((second.identifier.as_str(), second.traits), ("http://www.c.com", AccessibilityTraits::IS_LINK));
    app.host.perform(second.id, AccessibilityAction::Activate, app.time);
    assert_eq!(*opened.borrow(), ["https://a.b/7", "http://www.c.com"]);
}

#[test]
fn pieces_of_text_keep_their_looks() {
    let mut app = App::new(|| {
        let star = Image::system("star.fill");
        let red = Text("red").foreground_style(Color::RED);
        let mut attributed = AttributedString("plain and green");
        attributed.update(attributed.range_of("green").unwrap(), |a| (a.foreground_color, a.background_color) = (Some(Color::GREEN), Some(Color::YELLOW)));
        ui! {
            VStack {
                Text("One") + Text("Two").bold() + Text("Three").italic()
                Text("Rate {star} in {red}")
                Text(attributed)
                Text("Title").textCase(.uppercase).underline(pattern: .dash, color: .blue)
            }
            .foregroundStyle(.black)
        }
    });
    assert!(["OneTwoThree", "Rate  in red", "plain and green", "TITLE"].into_iter().all(|t| app.has(t)), "{:?}", app.host.accessibility());
    let ops = app.ops();
    let colors: Vec<[f32; 4]> = ops.iter().filter_map(|op| if let DrawOp::Glyphs { color, .. } = op { Some(*color) } else { None }).collect();
    let is = |c: Color| c.resolve(ColorScheme::Light);
    assert!([Color::RED, Color::GREEN, Color::BLACK].into_iter().all(|c| colors.contains(&is(c))));
    let rects = |c: Color| ops.iter().filter(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == is(c))).count();
    assert_eq!(rects(Color::YELLOW), 1);
    // Dashes of 10 with gaps of 5.
    assert!((3..6).contains(&rects(Color::BLUE)), "{}", rects(Color::BLUE));
    // The star has the colour of the text around it.
    assert_eq!(ops.iter().filter(|op| matches!(op, DrawOp::Fill { .. })).count(), 1);
}

#[test]
fn underlines_make_room_for_descenders() {
    let pieces = |text: &'static str| {
        let mut app = App::new(move || ui! { Text(text).font(.system(size: 34)).underline() });
        app.ops().iter().filter(|op| matches!(op, DrawOp::FillRect { rect, .. } if rect.height() < 5.0)).count()
    };
    assert_eq!((pieces("solid"), pieces("agrees")), (1, 2));
}

#[test]
fn fonts_are_found_by_family_or_full_name() {
    let font = include_bytes!("../../../examples/showcase/resources/fonts/Pacifico-Regular.ttf");
    let run = |font: Font| {
        let mut app = App::new(move || Text("Hamburg").font(font));
        app.ops().into_iter().find_map(|op| if let DrawOp::Glyphs { run, .. } = op { Some((run.font.data.id(), run.size, run.skew)) } else { None }).unwrap()
    };
    let inter = run(Font::system(17)).0;
    assert_eq!(run(Font::custom("Pacifico", 17)).0, inter);
    rustui::host::register_font(font.to_vec());
    let own = run(Font::custom("Pacifico", 17));
    assert_ne!(own.0, inter);
    assert_eq!(run(Font::custom("Pacifico-Regular", 17)), own);
    // The line is as high as the font says: 30 in SwiftUI.
    let size = size_of(|| ui! { Text("A\nB").font(.custom("Pacifico", fixedSize: 17)) });
    assert!((size.height - 60.0).abs() < 1.0, "{size:?}");
    if cfg!(target_os = "macos") {
        let designs = [FontDesign::Default, FontDesign::Serif, FontDesign::Rounded, FontDesign::Monospaced].map(|d| run(Font::BODY.design(d)).0);
        assert!((1..4).all(|i| !designs[..i].contains(&designs[i])), "{designs:?}");
        // The italic letters have a file of their own.
        let mono = Font::BODY.design(FontDesign::Monospaced);
        assert!(run(mono.italic()).0 != run(mono).0 && run(mono.italic()).2 == 0.0);
        let widths = [FontWidth::CONDENSED, FontWidth::EXPANDED].map(|w| size_of(move || Text("Hamburg").font_width(w)).width);
        assert!(widths[0] < widths[1] * 0.8, "{widths:?}");
    }
}

#[test]
fn selecting_text_copies_a_part_of_it() {
    let mut app = App::new(|| ui! { Text("Select **some** of these words").textSelection(.enabled) });
    let frame = app.frame_of("Select some of these words");
    app.hold(frame.center().x, frame.center().y, 0.7);
    let field = app.host.focused_field().expect("held text is selected");
    assert!(!app.host.wants_keyboard());
    let selected = field.selection();
    let word = "Select some of these words"[selected.clone()].to_string();
    assert!(["some", "of", "these"].contains(&word.as_str()), "{word:?}");
    // It is not to be changed.
    app.host.text_event(rustui::editing::TextEvent::Insert("x".into()), app.time);
    assert!(app.has("Select some of these words") && field.can(rustui::editing::EditCommand::Copy) && !field.can(rustui::editing::EditCommand::Paste));
    app.tap(200.0, 700.0);
    assert!(app.host.focused_field().is_none());
}

// Pictures

thread_local! {
    /// What was asked for, how to answer, and how often loading was stopped.
    static ASKED: RefCell<Vec<(UrlRequest, Option<rustui::platform::Answer>)>> = const { RefCell::new(Vec::new()) };
    static STOPPED: Cell<u32> = const { Cell::new(0) };
}
use rustui::platform::{UrlError, UrlErrorKind};
fn use_own_server() {
    rustui::platform::set_fetch(|request, answer| {
        ASKED.with_borrow_mut(|a| a.push((request.clone(), Some(answer))));
        Box::new(|| STOPPED.set(STOPPED.get() + 1))
    });
}
fn answer(with: Result<Vec<u8>, String>) {
    let answer = ASKED.with_borrow_mut(|a| a.last_mut().and_then(|a| a.1.take())).expect("something was asked for");
    let response = rustui::platform::UrlResponse { status_code: 200, ..Default::default() };
    answer(with.map(|data| (data, response)).map_err(|message| UrlError { kind: UrlErrorKind::Other, message }));
}
impl App {
    /// Waits for work on other threads.
    fn wait_for(&mut self, what: &str) {
        let start = std::time::Instant::now();
        while !self.has(what) {
            assert!(start.elapsed().as_secs() < 10, "{what} never came:\n{:?}", self.host.accessibility());
            std::thread::yield_now();
            self.frame();
        }
    }
    fn images(&mut self) -> Vec<(u32, Rect)> {
        self.ops().iter().filter_map(|op| if let DrawOp::Image { image, rect, .. } = op { Some((image.width, *rect)) } else { None }).collect()
    }
}
const BANNER: &[u8] = include_bytes!("../../../examples/showcase/resources/images/banner@3x.png");

#[view]
struct Remote {
    #[state("https://a.b/1")]
    url: String,
    #[state(true)]
    shown: bool,
}
impl View for Remote {
    fn body(self) -> impl View {
        ui! {
            VStack {
                if self.shown.get() {
                    AsyncImage(url: self.url.get(), scale: 3) { |phase|
                        match phase {
                            AsyncImagePhase::Success(image) => image.resizable().scaledToFit().frame(width: 95).accessibilityLabel("Loaded")
                            AsyncImagePhase::Failure(e) => Text("Error: {e}")
                            AsyncImagePhase::Empty => Text("Loading")
                        }
                    }
                }
                Button("Next") { self.url = "https://a.b/2" }
                Button("Back") { self.url = "https://a.b/1" }
                Button("Hide") { self.shown.toggle() }
            }
        }
    }
}

#[test]
fn pictures_load_fail_and_are_kept() {
    use_own_server();
    let mut app = App::new(Remote);
    assert!(app.has("Loading") && ASKED.with_borrow(|a| a[0].0 == UrlRequest("https://a.b/1")));
    answer(Ok(BANNER.to_vec()));
    app.wait_for("Loaded");
    // 95 points at 2 pixels each: a quarter of the file is enough.
    let frame = app.frame_of("Loaded");
    assert!(near(frame.height(), 35.0), "{frame:?}");
    while app.images()[0].0 != 285 {
        app.frame();
        std::thread::yield_now();
    }
    app.press("Next");
    assert!(app.has("Loading"));
    answer(Err("offline".into()));
    app.wait_for("Error: offline");
    // The first one is still there, and nobody is asked again.
    app.press("Back");
    assert!(app.has("Loaded") && ASKED.with_borrow(Vec::len) == 2);
    // Data that is no picture is an error too.
    app.press("Next");
    answer(Ok(b"<html>".to_vec()));
    let failed = std::time::Instant::now();
    while app.has("Loading") && failed.elapsed().as_secs() < 10 {
        app.frame();
    }
    assert!(!app.has("Loading") && !app.has("Loaded"));
}

#[test]
fn loading_stops_when_the_view_goes_away() {
    use_own_server();
    let mut app = App::new(Remote);
    app.press("Hide");
    assert_eq!((STOPPED.get(), ASKED.with_borrow(Vec::len)), (1, 1));
}

#[test]
fn a_placeholder_gives_way_to_the_picture() {
    use_own_server();
    let mut app = App::new(|| {
        ui! { AsyncImage(request: UrlRequest(url: "https://a.b/3", cachePolicy: .reloadIgnoringLocalCacheData)) { |image| image.accessibilityLabel("Loaded") } placeholder: { Text("Wait") } }
    });
    assert!(app.has("Wait"));
    answer(Ok(BANNER.to_vec()));
    app.wait_for("Loaded");
    assert_eq!(app.frame_of("Loaded").width(), 1140.0);
}

// Values

thread_local! {
    static RUNS: Cell<u32> = const { Cell::new(0) };
}
fn runs() -> u32 {
    RUNS.replace(0)
}

/// Cannot be compared.
#[derive(Clone)]
struct Opaque;

#[view]
struct Same {
    #[state(1)]
    number: i32,
    #[state(vec![1])]
    list: Vec<i32>,
    #[state(Opaque)]
    opaque: Opaque,
}
impl View for Same {
    fn body(self) -> impl View {
        RUNS.set(RUNS.get() + 1);
        self.opaque.with(|_| ());
        ui! {
            VStack {
                Text("{self.number} {self.list.get().len()}")
                Button("Same number") { self.number = 1 }
                Button("Same list") { self.list = vec![1] }
                Button("Other list") { self.list = vec![1, 2] }
                Button("Opaque") { self.opaque.set(Opaque) }
                Stepper("Through a binding", value: $number, in: 0..=1)
            }
        }
    }
}

#[test]
fn an_equal_value_runs_nothing_again() {
    let mut app = App::new(Same);
    runs();
    for (button, expected) in [("Same number", 0), ("Same list", 0), ("Other list", 1), ("Other list", 0), ("Opaque", 1)] {
        app.press(button);
        assert_eq!(runs(), expected, "{button}");
    }
    assert!(app.has("1 2"));
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Theme {
    Sea,
    Sand,
}
impl AppStorageValue for Theme {
    fn store(&self) -> Option<StoredValue> {
        Some(StoredValue::Int(*self as i64))
    }
    fn restore(value: &StoredValue) -> Option<Self> {
        Some(if *value == StoredValue::Int(1) { Theme::Sand } else { Theme::Sea })
    }
}

#[view]
struct Settings {
    #[app_storage("name", "Nobody")]
    name: String,
    #[app_storage("count")]
    count: i32,
    #[app_storage("theme", Theme::Sea)]
    theme: Theme,
    #[scene_storage("tab", 3)]
    tab: i64,
    #[app_storage("goal")]
    goal: Option<f64>,
}
impl View for Settings {
    fn body(self) -> impl View {
        ui! {
            VStack {
                Text("{self.name} {self.count} {self.theme.get():?} {self.tab} {self.goal.get():?}")
                TextField("Name", text: $name)
                Button("Change") {
                    self.count += 2;
                    self.theme = Theme::Sand;
                    self.tab = 4;
                    self.goal = Some(1.5);
                }
                CountOnly()
            }
        }
    }
}
/// Another view with the same key.
#[view]
struct CountOnly {
    #[app_storage("count", 7)]
    count: i32,
}
impl View for CountOnly {
    fn body(self) -> impl View {
        RUNS.set(RUNS.get() + 1);
        ui! { Text("Count: {self.count}") }
    }
}

#[test]
fn stored_values_are_shared_and_kept() {
    let mut app = App::new(Settings);
    assert!(app.has("Nobody 0 Sea 3 None") && app.has("Count: 7"), "{:?}", app.host.accessibility());
    runs();
    app.press("Change");
    assert!(app.has("Nobody 2 Sand 4 Some(1.5)") && app.has("Count: 2"));
    assert_eq!(runs(), 1);
    app.press("Name");
    app.host.text_event(rustui::editing::TextEvent::Insert("!".into()), app.time);
    app.settle();
    assert!(app.has("Nobody! 2 Sand 4 Some(1.5)"));
    // A new window reads what the last one wrote.
    drop(app);
    assert!(App::new(Settings).has("Nobody! 2 Sand 4 Some(1.5)"));
}

#[view]
struct Phases {
    #[environment]
    phase: ScenePhase,
    #[state]
    seen: Vec<ScenePhase>,
}
impl View for Phases {
    fn body(self) -> impl View {
        RUNS.set(RUNS.get() + 1);
        let phase = *self.phase;
        ui! {
            Text("{self.seen.get():?}").onChange(of: phase) { |_, phase| self.seen.update(|s| s.push(phase)) }
        }
    }
}

#[test]
fn the_phase_of_the_scene_is_told_at_once() {
    let mut app = App::new(|| (Phases(), CountOnly()));
    runs();
    app.host.set_scene_phase(ScenePhase::Inactive);
    app.host.set_scene_phase(ScenePhase::Background);
    // Without another frame, and without running views that do not ask.
    assert!(app.has("[Inactive, Background]"));
    assert_eq!(runs(), 4);
}

#[view]
struct Amounts {
    #[state(1234.5)]
    number: f64,
    #[state(9.5)]
    price: f64,
    #[state(7)]
    whole: i32,
    #[state]
    optional: Option<f64>,
    #[state(Date(2026, 12, 25))]
    date: Date,
}
impl View for Amounts {
    fn body(self) -> impl View {
        let date = self.date.get();
        ui! {
            VStack {
                Text("{self.number.get():?} {self.price.get():?} {self.whole.get():?} {self.optional.get():?} {date.month()}")
                TextField("Number", value: $number, format: .number)
                TextField("Price", value: $price, format: .currency(code: "USD"))
                TextField("Whole", value: $whole, format: .number)
                TextField("Optional", value: $optional, format: .number)
                TextField("Date", value: $date, format: .dateTime(date: .numeric, time: .omitted))
            }
        }
    }
}

#[test]
fn fields_edit_numbers_and_dates() {
    use rustui::editing::{EditCommand, TextEvent};
    // What happened on iOS 27.3 with the same keys.
    let mut app = App::new(Amounts);
    let value = |app: &mut App, name: &str| app.host.accessibility().element(name).unwrap().value.clone();
    fn write(app: &mut App, name: &str, all: bool, text: &str) {
        app.press(name);
        if all {
            app.host.text_event(TextEvent::Command(EditCommand::SelectAll), app.time);
        } else {
            app.host.text_event(TextEvent::Move(rustui::editing::Motion::End), app.time);
        }
        app.host.text_event(TextEvent::Insert(text.into()), app.time);
        app.settle();
    }
    assert_eq!(["Number", "Price", "Whole", "Optional", "Date"].map(|n| value(&mut app, n)), ["1,234.5", "$9.50", "7", "", "12/25/2026"]);
    write(&mut app, "Number", false, "7");
    assert!(app.has("1,234.57 9.5 7 None 12"), "{:?}", app.host.accessibility());
    write(&mut app, "Number", false, "x");
    assert_eq!(value(&mut app, "Number"), "1,234.57x");
    write(&mut app, "Whole", true, "42.7");
    // The field that lost focus is in order again.
    assert_eq!(value(&mut app, "Number"), "1,234.57");
    assert!(app.has("1,234.57 9.5 42 None 12"));
    write(&mut app, "Price", true, "3.505");
    assert!(app.has("1,234.57 3.505 42 None 12"));
    write(&mut app, "Optional", true, "5");
    assert!(app.has("1,234.57 3.5 42 Some(5.0) 12"), "{:?}", app.host.accessibility());
    app.host.text_event(TextEvent::Delete(rustui::editing::Motion::Left), app.time);
    app.settle();
    assert!(app.has("1,234.57 3.5 42 None 12"));
    write(&mut app, "Date", true, "3/1/2027");
    assert!(app.has("1,234.57 3.5 42 None 3"));
}

// Search, bars and groups

#[view]
struct Finder {
    #[state]
    query: String,
    #[state(false)]
    searching: bool,
    #[state(0)]
    scope: i32,
}
impl View for Finder {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                List {
                    Text("Query {self.query} in {self.scope}, {self.searching.get()}")
                    Button("Begin") { self.searching = true }
                }
                .navigationTitle("Fruit")
                .searchable(text: $query, isPresented: $searching)
                .searchScopes($scope) {
                    Text("All").tag(0)
                    Text("Red").tag(1)
                }
                .searchSuggestions {
                    if self.query.get().len() < 3 {
                        Text("Apple pie").searchCompletion("apple")
                        Section("More") { Label("Cherry", systemImage: "star").searchCompletion("cherry") }
                    }
                }
            }
        }
    }
}

#[test]
fn a_search_has_suggestions_and_scopes() {
    use rustui::editing::TextEvent;
    let mut app = App::new(Finder);
    assert!(!app.has("Apple pie") && app.has("Fruit"));
    app.press("Search");
    // They take the place of the page, and the bar at the top goes.
    assert!(app.has("Apple pie") && app.has("More") && !app.has("Begin") && !app.has("Fruit") && !app.has("Red"));
    let type_in = |app: &mut App, text: &str| {
        app.host.text_event(TextEvent::Insert(text.into()), app.time);
        app.settle();
    };
    type_in(&mut app, "c");
    // Scopes come with the first letter.
    assert!(app.has("Red") && app.has("Cherry"));
    app.press("Red");
    app.press("Cherry");
    assert!(app.has("Query cherry in 1, true") && !app.has("Cherry") && app.has("Clear text"), "{:?}", app.host.accessibility());
    app.press("Clear text");
    assert!(app.has("Apple pie") && !app.has("Clear text"));
    app.press("Close");
    assert!(app.has("Query  in 1, false") && app.has("Fruit"), "{:?}", app.host.accessibility());
    // The app begins a search with the keyboard up.
    app.press("Begin");
    assert!(app.has("Apple pie") && app.host.wants_keyboard());
}

#[view]
struct Hiding {
    #[state(false)]
    hide: bool,
}
impl View for Hiding {
    fn body(self) -> impl View {
        ui! {
            TabView {
                Tab("One", systemImage: "star") {
                    NavigationStack {
                        List {
                            Toggle("Hide", isOn: $hide)
                            NavigationLink("Without tabs") { Page().toolbar(.hidden, for: .tabBar) }
                            NavigationLink("Without a bar") { Page().toolbar(.hidden, for: .navigationBar) }
                        }
                        .navigationTitle("Start")
                        .toolbar(if self.hide.get() { .hidden } else { .automatic }, for: .tabBar)
                    }
                }
                Tab("Two", systemImage: "globe") { Text("Second") }
            }
        }
    }
}
#[view]
struct Page {
    #[environment]
    dismiss: Dismiss,
}
impl View for Page {
    fn body(self) -> impl View {
        ui! {
            VStack {
                Text("Top")
                Spacer()
                Button("Leave") { self.dismiss.call() }
            }
            .navigationTitle("Page")
        }
    }
}

#[test]
fn pages_hide_bars() {
    let mut app = App::new(Hiding);
    assert!(app.has("Two") && app.has("Start"));
    app.press("Without tabs");
    assert!(!app.has("Two") && app.has("Page"));
    // The page reaches down to the edge of the screen's safe area.
    assert!(near(app.frame_of("Leave").y1, 874.0 - 34.0), "{:?}", app.frame_of("Leave"));
    app.press("Leave");
    assert!(app.has("Two") && app.has("Start"));
    app.press("Without a bar");
    assert!(app.has("Two") && !app.has("Page") && near(app.frame_of("Top").y0, 62.0));
    app.press("Leave");
    app.activate("Hide");
    assert!(!app.has("Two"));
    // A page that says nothing has the bar.
    app.press("Without a bar");
    assert!(app.has("Two"));
    app.press("Leave");
    assert!(!app.has("Two"));
    app.activate("Hide");
    assert!(app.has("Two"));
}

#[derive(Clone, PartialEq)]
struct File(&'static str, Option<Vec<File>>);
impl Identifiable for File {
    type Id = &'static str;
    fn id(&self) -> &'static str {
        self.0
    }
}
fn files() -> Vec<File> {
    let work = File("Work", Some(vec![File("Plan", None), File("Budget", None)]));
    vec![File("Documents", Some(vec![work, File("Letter", None)])), File("Readme", None)]
}

#[view]
struct Groups {
    #[state(false)]
    open: bool,
}
impl View for Groups {
    fn body(self) -> impl View {
        ui! {
            List {
                DisclosureGroup("Details", isExpanded: $open) {
                    Text("Inside")
                    DisclosureGroup("Nested") { Text("Deep") }
                }
                Text("After")
                OutlineGroup(files(), children: |f| f.1.clone()) { |f| Text(f.0) }
                Section("Folding", isExpanded: $open) { Text("Folded") }
            }
        }
    }
}

#[test]
fn groups_open_into_rows() {
    let mut app = App::new(Groups);
    let (details, after) = (app.frame_of("Details"), app.frame_of("After"));
    assert!(!app.has("Inside") && !app.has("Folded") && app.has("Folding"));
    app.press("Details");
    let (inside, nested) = (app.frame_of("Inside"), app.frame_of("Nested"));
    // Each is a row of 54, as on iOS.
    assert_eq!((inside.y0 - details.y0, nested.y0 - inside.y0, app.frame_of("After").y0 - after.y0), (54.0, 54.0, 108.0));
    assert!(app.has("Folded") && !app.has("Deep"));
    app.press("Nested");
    app.press("Documents");
    app.press("Work");
    assert!(["Deep", "Work", "Plan", "Budget", "Letter", "Readme"].into_iter().all(|n| app.has(n)));
    // What was open inside is open again.
    app.press("Details");
    assert!(!app.has("Deep") && !app.has("Folded"));
    app.press("Details");
    assert!(app.has("Deep"));
}

#[test]
fn groups_stand_alone_too() {
    let mut app = App::new(|| {
        ui! {
            VStack {
                DisclosureGroup("Open me") { Text("Inside") }.accessibilityIdentifier("group")
                DisclosureGroup { Text("Other") } label: { Label("With an icon", systemImage: "star") }
            }
        }
    });
    let closed = app.frame_of("Open me");
    app.press("Open me");
    assert!(app.has("Inside") && near(app.frame_of("Inside").y0, app.frame_of("Open me").y1) && near(closed.height(), 30.333));
}

const CUPS: [(&str, f64); 3] = [("Mon", 3.0), ("Tue", 5.0), ("Wed", 2.0)];

/// What is filled with a colour, from left to right.
fn filled(app: &mut App, color: Color) -> Vec<Rect> {
    let want = color.resolve(ColorScheme::Light);
    let mut found = Vec::new();
    for op in app.ops() {
        match op {
            DrawOp::Fill { path, brush: rustui::peniko::Brush::Solid(c), transform } if c.components == want => {
                found.push(transform.transform_rect_bbox(path.bounding_box()))
            }
            _ => {}
        }
    }
    found.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    found
}

#[test]
fn bars_stand_side_by_side_on_a_line() {
    let mut app = App::new(|| {
        ui! {
            Chart(CUPS) { |(day, cups)| BarMark(x: .value("Day", day), y: .value("Cups", cups)) }
                .frame(width: 300, height: 200)
        }
    });
    let bars = filled(&mut app, Color::BLUE);
    assert_eq!(bars.len(), 3);
    let unit = bars[2].height() / 2.0;
    assert!(near(bars[0].height(), 3.0 * unit) && near(bars[1].height(), 5.0 * unit), "{bars:?}");
    assert!(bars.iter().all(|b| near(b.y1, bars[0].y1)));
    // They take 70% of their share.
    let step = bars[1].x0 - bars[0].x0;
    assert!(near(bars[0].width(), step * 0.7) && near(bars[2].x0 - bars[1].x0, step), "{bars:?}");
    // Every bar can be found by its name, over the full height.
    let tree = app.host.accessibility();
    let tuesday = tree.element("Tue").unwrap();
    assert_eq!(tuesday.value, "5");
    assert!(tuesday.frame.x0 <= bars[1].x0 && tuesday.frame.x1 >= bars[1].x1 && tuesday.frame.height() > 150.0);
}

#[test]
fn bars_of_one_place_are_on_top_of_each_other_or_side_by_side() {
    const ALL: [(&str, &str, f64); 4] = [("Mon", "Tea", 3.0), ("Mon", "Coffee", 1.0), ("Tue", "Tea", 2.0), ("Tue", "Coffee", 2.0)];
    let grouped = State::new(false);
    let mut app = App::new(move || {
        let bar = move |(day, kind, cups): (&'static str, &'static str, f64)| {
            let mark = ui! { BarMark(x: .value("Day", day), y: .value("Cups", cups)).foregroundStyle(by: .value("Kind", kind)) };
            if grouped.get() {
                ui! { mark.position(by: .value("Kind", kind)) }
            } else {
                mark
            }
        };
        ui! { Chart(ALL) { |c| bar(c) }.chartLegend(.hidden).frame(width: 300, height: 200) }
    });
    let (tea, coffee) = (filled(&mut app, Color::BLUE), filled(&mut app, Color::GREEN));
    assert_eq!((tea.len(), coffee.len()), (2, 2));
    assert!(tea.iter().zip(&coffee).all(|(t, c)| near(t.y0, c.y1) && near(t.x0, c.x0)), "{tea:?} {coffee:?}");
    let value = |app: &mut App| app.host.accessibility().element("Mon").unwrap().value.clone();
    assert_eq!(value(&mut app), "Tea: 3, Coffee: 1");
    grouped.set(true);
    app.settle();
    let (tea, coffee) = (filled(&mut app, Color::BLUE), filled(&mut app, Color::GREEN));
    assert!(tea.iter().zip(&coffee).all(|(t, c)| near(t.y1, c.y1) && t.x1 <= c.x0), "{tea:?} {coffee:?}");
}

#[test]
fn charts_say_what_is_under_the_finger() {
    let day = State::new(None::<String>);
    let mut app = App::new(move || {
        ui! {
            Chart(CUPS) { |(day, cups)| BarMark(x: .value("Day", day), y: .value("Cups", cups)) }
                .chartXSelection(value: day)
                .frame(width: 300, height: 200)
        }
    });
    let bars = filled(&mut app, Color::BLUE);
    let (from, to) = (bars[0].center(), bars[2].center());
    app.host.pointer_down(from, app.time);
    app.wait(0.05);
    assert_eq!(day.get(), None);
    app.wait(0.6);
    assert_eq!(day.get().as_deref(), Some("Mon"));
    app.host.pointer_move(to, app.time);
    app.frame();
    assert_eq!(day.get().as_deref(), Some("Wed"));
    app.host.pointer_up(to, app.time);
    app.settle();
    assert_eq!(day.get(), None);
}

#[test]
fn slices_share_a_circle() {
    let angle = State::new(None::<f64>);
    let mut app = App::new(move || {
        ui! {
            Chart([("A", 1.0), ("B", 3.0)]) { |(name, part)|
                SectorMark(angle: .value("Part", part)).foregroundStyle(by: .value("Name", name))
            }
            .chartLegend(.hidden)
            .chartAngleSelection(value: angle)
            .frame(width: 200, height: 200)
        }
    });
    // A quarter from the top, clockwise.
    let (a, b) = (filled(&mut app, Color::BLUE)[0], filled(&mut app, Color::GREEN)[0]);
    assert!(near(a.width(), b.width() / 2.0) && near(a.x1, b.x1) && near(a.y0, b.y0), "{a:?} {b:?}");
    app.host.pointer_down(a.center(), app.time);
    app.wait(0.7);
    assert!((0.4..0.6).contains(&angle.get().unwrap()), "{:?}", angle.get());
    app.host.pointer_up(a.center(), app.time);
}

#[test]
fn values_choose_their_axes_and_move_to_new_places() {
    let most = State::new(8.0);
    let mut app = App::new(move || {
        ui! {
            Chart {
                BarMark(x: .value("Day", "Mon"), y: .value("Cups", most.get()))
            }
            .chartYScale(domain: 0..=10)
            .chartXAxis(.hidden)
            .chartYAxis(.hidden)
            .frame(width: 300, height: 200)
        }
    });
    assert!(!app.ops().iter().any(|op| matches!(op, DrawOp::Glyphs { .. })));
    // Without axes, the marks have all the room.
    assert!(near(filled(&mut app, Color::BLUE)[0].height(), 160.0));
    with_animation(Animation::linear(1.0), || most.set(4.0));
    app.frame();
    app.wait(0.5);
    let height = filled(&mut app, Color::BLUE)[0].height();
    assert!((100.0..140.0).contains(&height), "{height}");
    app.settle();
    assert!(near(filled(&mut app, Color::BLUE)[0].height(), 80.0));
}
