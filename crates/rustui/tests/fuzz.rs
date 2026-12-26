//! Random layouts, typing and touches. Each run is made of a number, which is
//! in the message when something fails, and is the same every time.
//!
//! `RUSTUI_FUZZ=100000 cargo test --release -p rustui --test fuzz` takes longer.

use rustui::Snapshot;
use rustui::accessibility::AccessibilityNode;
use rustui::editing::{EditCommand, Motion, TextEvent};
use rustui::host::Host;
use rustui::prelude::*;
use rustui::view::AnyView;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Small random numbers (xorshift).
#[derive(Clone)]
struct Random(u64);
impl Random {
    fn new(seed: u64) -> Self {
        Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 8) as usize % n
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    fn pick<T: Clone>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())].clone()
    }
    /// Mostly sensible, sometimes at the limits.
    fn length(&mut self) -> f64 {
        match self.below(20) {
            0 => 0.0,
            1 => 1e6,
            2 => f64::INFINITY,
            3 => -20.0,
            _ => self.below(4000) as f64 / 10.0,
        }
    }
    fn finite(&mut self) -> f64 {
        self.below(4000) as f64 / 10.0 - 100.0
    }
}

thread_local! {
    /// What the run is made of, by the numbers of the arms below.
    static MADE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}
fn note(what: String) {
    MADE.with_borrow_mut(|m| *m += &what);
}
fn runs(usual: u64) -> u64 {
    std::env::var("RUSTUI_FUZZ").ok().and_then(|n| n.parse().ok()).unwrap_or(usual)
}
/// Runs `f` for each number, and says which one failed.
fn each(usual: u64, f: impl Fn(Random)) {
    for seed in 1..=runs(usual) {
        MADE.take();
        if let Err(e) = catch_unwind(AssertUnwindSafe(|| f(Random::new(seed)))) {
            let text = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            panic!("run {seed}: {text}\nof {}", MADE.take());
        }
    }
}

const WORDS: [&str; 9] = [
    "",
    "a",
    "Some words that need more than one line",
    "👨‍👩‍👧‍👦 🇻🇳",
    "\u{627}\u{644}\u{639}\u{631}\u{628}\u{64a}\u{629}",
    "Ti\u{1ebf}ng Vi\u{1ec7}t",
    "\n\n",
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
    "\u{65e5}\u{672c}\u{8a9e}",
];

fn view(r: &mut Random, depth: usize) -> AnyView {
    let leaf = depth == 0 || r.chance(20);
    let content = if leaf { leaf_view(r) } else { container(r, depth - 1) };
    if r.chance(60) { modified(r, content, depth) } else { content }
}
fn leaf_view(r: &mut Random) -> AnyView {
    let kind = r.below(12);
    note(format!("leaf {kind} "));
    match kind {
        0 => AnyView::new(Color::RED),
        1 => AnyView::new(Spacer().min_length(r.length())),
        2 => AnyView::new(Divider()),
        3 => AnyView::new(Circle()),
        4 => AnyView::new(Image::system("star")),
        5 => AnyView::new(Button("Tap", || {})),
        6 => AnyView::new(Slider(Binding::constant(0.5), 0.0..=1.0)),
        7 => AnyView::new(ProgressView(None)),
        8 => AnyView::new(()),
        _ => AnyView::new(Text(r.pick(&WORDS).to_string())),
    }
}
fn views(r: &mut Random, depth: usize) -> Vec<AnyView> {
    (0..r.below(4)).map(|_| view(r, depth)).collect()
}
fn container(r: &mut Random, depth: usize) -> AnyView {
    note("(".into());
    let content = views(r, depth);
    let items = ForEachBy(content.into_iter().enumerate().collect::<Vec<_>>(), |(i, _)| *i, |(_, v)| v);
    let space = r.length();
    let kind = r.below(14);
    note(format!(") container {kind} {space} "));
    match kind {
        0 | 1 => AnyView::new(HStack(items).spacing(space)),
        2 | 3 => AnyView::new(VStack(items).spacing(space)),
        4 => AnyView::new(ZStack(items)),
        5 => AnyView::new(ScrollView(items)),
        6 => AnyView::new(ScrollView(items).axis([Axis::Horizontal, Axis::Vertical])),
        7 => AnyView::new(ScrollView(LazyVStack(items).spacing(space.clamp(0.0, 100.0))).default_scroll_anchor(Alignment::BOTTOM)),
        8 => AnyView::new(Grid(GridRow(items))),
        9 => {
            let columns = [GridItem::Flexible, GridItem::Fixed(space), GridItem::Adaptive(space)];
            AnyView::new(LazyVGrid(vec![r.pick(&columns)], items))
        }
        10 => AnyView::new(ViewThatFits(items)),
        11 => AnyView::new(List(items)),
        12 => {
            let inside = view(r, depth);
            AnyView::new(GeometryReader(move |_| inside.clone()))
        }
        _ => AnyView::new(Section("Header", items)),
    }
}
fn modified(r: &mut Random, v: AnyView, depth: usize) -> AnyView {
    let (a, b) = (r.length(), r.length());
    let kind = r.below(16);
    note(format!("modifier {kind} {a} {b} "));
    match kind {
        0 => AnyView::new(v.padding(r.finite())),
        1 => AnyView::new(v.frame(Frame::new().width(a))),
        2 => AnyView::new(v.frame(Frame::new().min_width(a).max_width(b))),
        3 => AnyView::new(v.frame(Frame::new().max_width(f64::INFINITY).max_height(b))),
        4 => AnyView::new(v.fixed_size()),
        5 => AnyView::new(v.aspect_ratio(a, r.pick(&[ContentMode::Fit, ContentMode::Fill]))),
        6 => AnyView::new(v.offset(r.finite(), r.finite())),
        7 => AnyView::new(v.background(leaf_view(r))),
        8 => AnyView::new(v.overlay(view(r, depth.min(1)))),
        9 => AnyView::new(v.layout_priority(r.finite())),
        10 => AnyView::new(v.scale_effect(r.finite() / 50.0)),
        11 => AnyView::new(v.position(r.finite(), r.finite())),
        12 => AnyView::new(v.ignores_safe_area()),
        13 => AnyView::new(v.safe_area_inset(r.pick(&[Edge::TOP, Edge::BOTTOM]), leaf_view(r))),
        14 => AnyView::new(v.environment(r.pick(&[LayoutDirection::LeftToRight, LayoutDirection::RightToLeft]))),
        _ => AnyView::new(v.container_relative_frame(r.pick(&[Axis::Horizontal, Axis::Vertical]))),
    }
}

/// Numbers that are none lead to crashes far away from where they came from.
fn check_frames(nodes: &[AccessibilityNode]) {
    for n in nodes {
        let f = n.frame;
        assert!([f.x0, f.y0, f.x1, f.y1].iter().all(|v| !v.is_nan()), "a frame that is no number: {n:?}");
        check_frames(&n.children);
    }
}

#[test]
fn any_layout_can_be_drawn_at_any_size() {
    each(400, |mut r| {
        let depth = 1 + r.below(4);
        let root = view(&mut r, depth);
        let mut host = Snapshot::default().host(move || root.clone());
        let mut time = 0.0;
        for _ in 0..3 {
            time += 0.1;
            host.frame(time);
            check_frames(&host.accessibility().nodes);
            host.resize(Size::new(r.below(1400) as f64, r.below(1400) as f64), Insets::new(0.0, r.below(60) as f64, 0.0, r.below(40) as f64));
        }
    });
}

const TYPED: [&str; 14] =
    ["a", " ", "\n", "é", "e\u{301}", "👨‍👩‍👧‍👦", "🇻🇳", "\u{200d}", "\u{639}\u{631}\u{628}\u{64a}", "\u{d55c}", "ng\u{1eef}", "word another", "\u{0}", "\t"];

fn event(r: &mut Random) -> TextEvent {
    use Motion::*;
    let motion = r.pick(&[Left, Right, Up, Down, WordLeft, WordRight, LineStart, LineEnd, Start, End]);
    match r.below(12) {
        0..=4 => TextEvent::Insert(r.pick(&TYPED).into()),
        5 => {
            let text = r.pick(&TYPED);
            let (a, b) = (r.below(text.len() + 2), r.below(text.len() + 2));
            TextEvent::Compose(text.into(), a.min(b)..a.max(b))
        }
        6 => TextEvent::Delete(motion),
        7 => TextEvent::Move(motion),
        8 => TextEvent::Extend(motion),
        9 => TextEvent::Submit,
        10 => TextEvent::Tab { back: r.chance(50) },
        _ => {
            use EditCommand::*;
            TextEvent::Command(r.pick(&[Cut, Copy, Paste, Select, SelectAll, Undo, Redo]))
        }
    }
}

#[view]
struct Fields {
    #[state]
    line: String,
    #[state]
    lines: String,
    #[state]
    long: String,
    #[state]
    number: Option<f64>,
}
impl View for Fields {
    fn body(self) -> impl View {
        ui! {
            VStack {
                TextField("Line", text: $line)
                TextField("Lines", text: $lines, axis: .vertical).lineLimit(1..=3)
                TextField("Number", value: $number, format: .number)
                TextEditor(text: $long).accessibilityLabel("Long").frame(height: 120)
            }
        }
    }
}

#[test]
fn any_typing_leaves_text_in_order() {
    each(150, |mut r| {
        let mut host = Snapshot::default().host(Fields);
        let mut time = 1.0;
        host.frame(time);
        for _ in 0..60 {
            time += r.pick(&[0.0, 0.016, 0.4]);
            if host.focused_field().is_none() || r.chance(5) {
                let name = r.pick(&["Line", "Lines", "Number", "Long"]);
                let field = host.accessibility().element(name).map(|e| e.frame).unwrap();
                touch(&mut host, field.origin() + (r.below(200) as f64, r.below(20) as f64), time);
            }
            host.text_event(event(&mut r), time);
            if r.chance(50) {
                host.frame(time);
            }
            if let Some(field) = host.focused_field() {
                let (text, selection) = (field.text(), field.selection());
                assert!(selection.start <= selection.end && selection.end <= text.len(), "{selection:?} is outside of {text:?}");
                let edges = [selection.start, selection.end];
                assert!(edges.iter().all(|i| text.is_char_boundary(*i)), "{selection:?} cuts a letter of {text:?}");
            }
        }
    });
}
fn touch(host: &mut Host, at: Point, time: f64) {
    host.pointer_down(at, time);
    host.pointer_up(at, time + 0.01);
}

#[view]
struct Busy {
    #[state(0.5)]
    level: f64,
    #[state(false)]
    sheet: bool,
    #[state((0..40).collect())]
    items: Vec<i32>,
    #[state]
    text: String,
}
impl View for Busy {
    fn body(self) -> impl View {
        ui! {
            TabView {
                Tab("List", systemImage: "house") {
                    NavigationStack {
                        List {
                            Slider(value: $level, in: 0.0..=1.0).accessibilityLabel("Level")
                            TextField("Text", text: $text)
                            Button("Sheet") { self.sheet = true }
                            ForEach(self.items.get()) { |i|
                                NavigationLink("Row {i}") { Text("Page {i}").navigationTitle("Page") }
                                    .swipeActions(edge: .trailing) { Button("Bin", role: .destructive) { withAnimation { self.items.update(|all| all.retain(|x| *x != i)) } } }
                                    .contextMenu { Button("Copy of {i}") { withAnimation { self.items.update(|all| all.insert(0, i + 100)) } } }
                            }
                            .onMove { |from, to| self.items.update(|all| all.move_to(&from, to)) }
                        }
                        .navigationTitle("List")
                        .searchable(text: $text)
                        .refreshable { sleep(std::time::Duration::from_millis(200)).await }
                    }
                    .sheet(isPresented: $sheet) { ScrollView { ForEach(0..30) { |i| Text("Line {i}") } }.presentationDetents([.medium, .large]) }
                }
                Tab("Zoom", systemImage: "star") { ZoomView(in: 1.0..=4.0) { Color.orange } }
            }
        }
    }
}

#[test]
fn any_touches_can_follow_each_other() {
    each(60, |mut r| {
        let mut host = Snapshot::default().host(Busy);
        let mut time = 1.0;
        let mut down: Vec<(u64, Point)> = Vec::new();
        for _ in 0..150 {
            time += r.pick(&[0.0, 0.008, 0.016, 0.3, 0.7]);
            let at = Point::new(r.below(402) as f64, r.below(874) as f64);
            match r.below(12) {
                0..=2 if down.len() < 3 => {
                    let finger = r.below(5) as u64;
                    if down.iter().all(|d| d.0 != finger) {
                        down.push((finger, at));
                        host.touch_down(finger, at, time);
                    }
                }
                3..=6 => {
                    for (finger, from) in &mut down {
                        *from += Vec2::new(r.below(81) as f64 - 40.0, r.below(161) as f64 - 80.0);
                        host.touch_move(*finger, *from, time);
                    }
                }
                7 | 8 if !down.is_empty() => {
                    let (finger, at) = down.remove(r.below(down.len()));
                    if r.chance(10) { host.touch_cancel(finger) } else { host.touch_up(finger, at, time) }
                }
                9 => host.wheel(at, Vec2::new(0.0, r.finite()), time),
                10 => _ = host.go_back(time),
                11 => match r.below(4) {
                    0 => host.set_keyboard_height(r.pick(&[0.0, 300.0])),
                    1 => host.resize(r.pick(&[Size::new(402.0, 874.0), Size::new(1180.0, 820.0), Size::new(320.0, 480.0)]), Insets::new(0.0, 20.0, 0.0, 20.0)),
                    2 => host.text_event(event(&mut r), time),
                    _ => host.set_color_scheme(r.pick(&[ColorScheme::Light, ColorScheme::Dark])),
                },
                _ => {}
            }
            host.frame(time);
        }
        check_frames(&host.accessibility().nodes);
    });
}
