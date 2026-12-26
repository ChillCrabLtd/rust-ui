//! Modifiers that many apps use somewhere: what is in front, space at the edges,
//! placeholders, spacing in lists, what scrolling tells, keys and pointers. The
//! numbers are those of SwiftUI in docs/src/ios-27-metrics.md.

use rustui::geometry::{Point, Rect};
use rustui::peniko::Brush;
use rustui::prelude::*;
use rustui::scene::DrawOp;
use rustui::style::ColorScheme;
use rustui::{Snapshot, TestApp};
use std::cell::RefCell;
use std::rc::Rc;

/// The places of what is filled with a colour, in the order it is drawn.
fn filled(app: &mut TestApp, color: Color) -> Vec<Rect> {
    let color = color.resolve(ColorScheme::Light);
    let ops = ops(app);
    let place = |op: &DrawOp| match op {
        DrawOp::FillRect { rect, color: c, transform } if *c == color => Some(transform.transform_rect_bbox(*rect)),
        _ => None,
    };
    ops.iter().filter_map(place).collect()
}
fn ops(app: &mut TestApp) -> Vec<DrawOp> {
    app.wait(0.01);
    let time = app.time();
    app.host.frame(time).0.ops.clone()
}
#[track_caller]
fn near(found: Rect, x: f64, y: f64, width: f64, height: f64) {
    let expected = Rect::new(x, y, x + width, y + height);
    let off = [found.x0 - expected.x0, found.y0 - expected.y0, found.x1 - expected.x1, found.y1 - expected.y1];
    assert!(off.iter().all(|o| o.abs() < 0.4), "found {found:?}, expected {expected:?}");
}
type Log = Rc<RefCell<Vec<String>>>;
fn log(to: &Log, what: impl Into<String>) {
    to.borrow_mut().push(what.into());
}
fn small(size: (f64, f64)) -> Snapshot {
    Snapshot { size: size.into(), safe_area: Default::default(), ..Snapshot::default() }
}

// In front and behind

#[test]
fn views_in_front_are_drawn_last_and_touched_first() {
    let touched = Log::default();
    let t = touched.clone();
    let mut app = TestApp::on(small((200.0, 100.0)), move || {
        let (a, b) = (t.clone(), t.clone());
        ui! {
            HStack(spacing: -30) {
                Color.red.frame(width: 60, height: 40).zIndex(1).padding(1).onTapGesture { log(&a, "red") }
                Color.green.frame(width: 60, height: 40).onTapGesture { log(&b, "green") }
            }
        }
    });
    let order: Vec<_> = ops(&mut app).iter().filter_map(|op| if let DrawOp::FillRect { color, .. } = op { Some(*color) } else { None }).collect();
    let at = |c: Color| order.iter().position(|o| *o == c.resolve(ColorScheme::Light)).unwrap();
    assert!(at(Color::RED) > at(Color::GREEN));
    let (red, green) = (filled(&mut app, Color::RED)[0], filled(&mut app, Color::GREEN)[0]);
    let both = red.intersect(green);
    assert!(both.width() > 20.0);
    app.tap_at(both.center());
    assert_eq!(*touched.borrow(), ["red"]);
}

#[test]
fn a_depth_counts_only_among_the_views_of_one_container() {
    let mut app = TestApp::on(small((200.0, 100.0)), || {
        ui! {
            HStack(spacing: -30) {
                HStack { Color.red.frame(width: 60, height: 40).zIndex(1) }
                Color.green.frame(width: 60, height: 40)
            }
        }
    });
    let colors: Vec<_> = ops(&mut app).iter().filter_map(|op| if let DrawOp::FillRect { color, .. } = op { Some(*color) } else { None }).collect();
    assert_eq!(colors.last(), Some(&Color::GREEN.resolve(ColorScheme::Light)));
}

// Space at the edges

#[test]
fn padding_of_the_safe_area_is_space_that_scrolling_uses() {
    let touched = Log::default();
    let t = touched.clone();
    let mut app = TestApp::on(small((300.0, 100.0)), move || {
        let t = t.clone();
        let card = move |i: i32| {
            let t = t.clone();
            Color::RED.frame(Frame::new().width(100).height(40)).on_tap_gesture(move || log(&t, i.to_string()))
        };
        ui! {
            ScrollView(.horizontal) {
                HStack(spacing: 10) { ForEach(0..8) { |i| card(i) } }
            }
            .safeAreaPadding(.horizontal, 40)
        }
    });
    near(filled(&mut app, Color::RED)[0], 40.0, 30.0, 100.0, 40.0);
    // The last one in sight goes on to the edge, and can be touched there.
    app.tap_at(Point::new(290.0, 50.0));
    assert_eq!(*touched.borrow(), ["2"]);
    app.drag(Point::new(200.0, 50.0), Point::new(130.0, 50.0));
    near(filled(&mut app, Color::RED)[0], -20.0, 30.0, 100.0, 40.0);
}

#[test]
fn padding_of_the_safe_area_is_as_large_as_other_padding() {
    let mut app = TestApp::on(small((300.0, 300.0)), || {
        ui! {
            VStack(spacing: 0) {
                Color.red.frame(width: 20, height: 20).safeAreaPadding(20).background(.yellow)
                Color.red.ignoresSafeArea().safeAreaPadding(20).frame(width: 100, height: 60)
            }
        }
    });
    let red = filled(&mut app, Color::RED);
    let yellow = filled(&mut app, Color::YELLOW)[0];
    near(yellow, 120.0, 90.0, 60.0, 60.0);
    near(red[0], 140.0, 110.0, 20.0, 20.0);
    // Without regard for the safe area a view gets that space back.
    near(red[1], 100.0, 150.0, 100.0, 60.0);
}

#[test]
fn bars_can_be_at_every_edge() {
    let mut app = TestApp::on(small((200.0, 400.0)), || {
        ui! {
            VStack(spacing: 0) {
                Color.green.safeAreaInset(edge: .leading, alignment: .top) { Color.red.frame(width: 30, height: 20) }.frame(height: 80)
                Color.green.safeAreaInset(edge: .trailing, alignment: .bottom, spacing: 0) { Color.red.frame(width: 30, height: 20) }.frame(height: 80)
                Color.green.frame(width: 50, height: 20).safeAreaInset(edge: .bottom) { Color.red.frame(width: 10, height: 10) }
                Spacer()
            }
        }
    });
    let (green, red) = (filled(&mut app, Color::GREEN), filled(&mut app, Color::RED));
    near(red[0], 0.0, 0.0, 30.0, 20.0);
    near(green[0], 38.0, 0.0, 162.0, 80.0);
    near(red[1], 170.0, 140.0, 30.0, 20.0);
    near(green[1], 0.0, 80.0, 170.0, 80.0);
    // What does not take all the space does not get larger than it needs.
    near(green[2], 75.0, 160.0, 50.0, 20.0);
    near(red[2], 95.0, 188.0, 10.0, 10.0);
}

// Placeholders

#[test]
fn placeholders_say_nothing_and_keep_their_place() {
    let mut app = TestApp::new(|| {
        ui! {
            VStack {
                Text("Secret name").foregroundStyle(.red)
                Image(systemName: "star")
                Text("Shown").unredacted()
                Text("Own").privacySensitive()
                Circle().fill(.blue).frame(width: 20, height: 20)
            }
            .redacted(reason: .placeholder)
        }
    });
    assert!(!app.shows("Secret name") && app.shows("Shown"));
    assert!(app.shows("Own"), "only `.privacy` hides what is private");
    let bars: Vec<_> = ops(&mut app)
        .iter()
        .filter_map(|op| match op {
            DrawOp::Fill { path, brush: Brush::Solid(c), transform } if c.components[3] < 0.2 => {
                Some((transform.transform_rect_bbox(path.control_box()), c.components))
            }
            _ => None,
        })
        .collect();
    let [(bar, color)] = bars[..] else { panic!("{bars:?}") };
    // Eleven characters of 17 points, from the baseline to the top of capitals.
    assert!((bar.width() - 86.9).abs() < 0.5 && (bar.height() - 12.0).abs() < 0.1, "{bar:?}");
    let red = Color::RED.resolve(ColorScheme::Light);
    assert_eq!(color[..3], red[..3]);
    assert!((color[3] - 0.16).abs() < 0.001);
}

#[test]
fn what_is_private_is_hidden_for_that_reason_only() {
    let mut app = TestApp::new(|| {
        ui! {
            VStack { Text("Balance"); Text("1 000 €").privacySensitive() }.redacted(reason: .privacy)
        }
    });
    assert!(app.shows("Balance") && !app.shows("1 000 €"));
}

#[view]
struct Loading {
    #[state(true)]
    loading: bool,
}
impl View for Loading {
    fn body(self) -> impl View {
        ui! {
            VStack {
                Profile().redacted(reason: if self.loading.get() { .placeholder } else { [] })
                Button("Load") { self.loading = false }
            }
        }
    }
}
#[view]
struct Profile {
    #[environment]
    reasons: RedactionReasons,
}
impl View for Profile {
    fn body(self) -> impl View {
        let is_real = self.reasons.is_empty();
        ui! { VStack { Text("Lan"); if is_real { Text("Real") } } }
    }
}
#[test]
fn views_know_why_they_are_redacted() {
    let mut app = TestApp::new(Loading);
    assert!(!app.shows("Lan") && !app.shows("Real"));
    app.tap("Load");
    assert!(app.shows("Lan") && app.shows("Real"));
}

// Lists

fn rows(app: &mut TestApp, names: &[&str]) -> Vec<f64> {
    let tree = app.tree();
    names.iter().map(|n| tree.element(n).unwrap_or_else(|| panic!("no {n}")).frame.y0).collect()
}
#[track_caller]
fn apart(app: &mut TestApp, expected: &[f64]) {
    let y = rows(app, &["One", "Two", "Three", "Four", "Five"]);
    let gaps: Vec<f64> = y.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.5), "{gaps:?}");
}
fn sections() -> impl View {
    ui! {
        Section { Text("One"); Text("Two") }
        Section(footer: "Foot") { Text("Three") }
        Section { Text("Four") }
        Section("Head") { Text("Five") }
    }
}
#[test]
fn rows_and_sections_are_as_far_apart_as_asked() {
    let (row, foot, head) = (54.0, 17.67 + 16.0, 42.33);
    apart(&mut TestApp::new(|| List(sections())), &[row, row + 35.0, row + foot + 17.33, row + 17.33 + head]);
    apart(&mut TestApp::new(|| List(sections()).list_row_spacing(10)), &[row + 10.0, row + 35.0, row + foot + 17.33, row + 17.33 + head]);
    let compact = || List(sections()).list_section_spacing(ListSectionSpacing::Compact);
    apart(&mut TestApp::new(compact), &[row, row + 12.0, row + foot + 6.0, row + 6.0 + head]);
    apart(&mut TestApp::new(|| List(sections()).list_section_spacing(50)), &[row, row + 50.0, row + foot + 50.0, row + 50.0 + head]);
}

#[test]
fn a_section_can_have_space_of_its_own() {
    let mut app = TestApp::new(|| {
        ui! {
            List {
                Section { Text("One") }
                Section { Text("Two") }.listSectionSpacing(60)
                Section { Text("Three") }
                Section { Text("Four") }
                Section { Text("Five") }
            }
            .listSectionSpacing(5)
        }
    });
    apart(&mut app, &[114.0, 114.0, 59.0, 59.0]);
}

#[test]
fn lists_and_editors_show_what_is_behind_them_when_asked() {
    let grey = Color::SYSTEM_GROUPED_BACKGROUND;
    let mut app = TestApp::new(|| ui! { List { Text("a") }.background(.yellow) });
    assert!(!filled(&mut app, grey).is_empty());
    let mut app = TestApp::new(|| ui! { List { Text("a") }.scrollContentBackground(.hidden).background(.yellow) });
    assert!(filled(&mut app, grey).is_empty() && !filled(&mut app, Color::YELLOW).is_empty());
    let text = State::new(String::from("a"));
    let editor = move |hidden| TextEditor(text).scroll_content_background(if hidden { Visibility::Hidden } else { Visibility::Automatic });
    let white = |app: &mut TestApp| filled(app, Color::SYSTEM_BACKGROUND).len();
    let (mut a, mut b) = (TestApp::new(move || editor(false)), TestApp::new(move || editor(true)));
    assert_eq!(white(&mut a), white(&mut b) + 1);
}

// Scrolling

#[test]
fn scrolling_tells_where_it_is_and_why() {
    let told = Log::default();
    let t = told.clone();
    let mut app = TestApp::on(small((300.0, 400.0)), move || {
        let (a, b) = (t.clone(), t.clone());
        ui! {
            ScrollView { VStack(spacing: 0) { ForEach(0..30) { |i| Text("Row {i}").frame(height: 40) } } }
                .contentMargins(.vertical, 20)
                .onScrollGeometryChange(for: bool) { |g| g.content_offset.y > 100.0 } action: { |old, new| log(&a, format!("{old} {new}")) }
                .onScrollPhaseChange { |old, new| log(&b, format!("{old:?} {new:?}")) }
        }
    });
    assert_eq!(*told.borrow(), ["false false"], "once at the start");
    told.borrow_mut().clear();
    app.drag(Point::new(150.0, 300.0), Point::new(150.0, 100.0));
    assert_eq!(*told.borrow(), ["Idle Interacting", "false true", "Interacting Idle"]);
}

#[test]
fn a_wheel_that_stops_brings_the_content_to_rest() {
    let phase: Rc<RefCell<ScrollPhase>> = Rc::default();
    let p = phase.clone();
    let mut app = TestApp::on(small((300.0, 400.0)), move || {
        let p = p.clone();
        ScrollView(Color::RED.frame(Frame::new().width(200).height(1000))).on_scroll_phase_change(move |_, new| *p.borrow_mut() = new)
    });
    let time = app.time();
    app.host.wheel(Point::new(150.0, 200.0), Vec2::new(0.0, -50.0), time);
    app.host.frame(time);
    assert_eq!(*phase.borrow(), ScrollPhase::Interacting);
    let rustui::host::NextFrame::At(later) = app.host.frame(time + 0.01).1 else { panic!("it has to look again") };
    app.host.frame(later);
    assert_eq!(*phase.borrow(), ScrollPhase::Idle);
}

#[test]
fn the_geometry_is_that_of_the_content() {
    let seen: Rc<RefCell<Option<ScrollGeometry>>> = Rc::default();
    let s = seen.clone();
    let mut app = TestApp::on(Snapshot { size: (300.0, 400.0).into(), safe_area: Insets::new(0.0, 50.0, 0.0, 30.0), ..Snapshot::default() }, move || {
        let s = s.clone();
        let rows = VStack(Color::RED.frame(Frame::new().width(200).height(1000)));
        ScrollView(rows).content_margins(20).on_scroll_geometry_change(|g| g, move |_, g| *s.borrow_mut() = Some(g))
    });
    app.settle();
    let g = seen.borrow().unwrap();
    assert_eq!(g.content_size.height, 1000.0);
    assert_eq!((g.content_insets.y0, g.content_insets.y1), (70.0, 50.0));
    assert_eq!((g.container_size.height, g.content_offset.y), (280.0, -70.0));
    assert_eq!(g.visible_rect().height(), 400.0);
}

#[test]
fn what_sticks_out_of_a_scroll_view_can_be_seen() {
    let clips = |app: &mut TestApp| ops(app).iter().filter(|op| matches!(op, DrawOp::PushClip { .. })).count();
    let row = |unclipped| ScrollView(Color::RED.frame(Frame::new().width(20).height(20))).axis([Axis::Horizontal]).scroll_clip_disabled(unclipped);
    let (mut a, mut b) = (TestApp::new(move || row(false)), TestApp::new(move || row(true)));
    assert_eq!(clips(&mut a), clips(&mut b) + 1);
}

// Colours

#[test]
fn a_gradient_goes_across_the_text_that_has_it() {
    let gradient = || LinearGradient([Color::RED, Color::BLUE], Alignment::LEADING, Alignment::TRAILING);
    let mut app = TestApp::new(move || (Text("Plain ") + Text("shiny words").foreground_style(gradient()).underline()).font(Font::TITLE));
    let mut gradients = Vec::new();
    for op in ops(&mut app) {
        if let DrawOp::Glyphs { run, gradient, .. } = op {
            gradients.push((run.baseline, gradient));
        }
    }
    let [(_, None), (words, Some(brush))] = &gradients[..] else { panic!("one plain and one shiny run") };
    let Brush::Gradient(g) = &**brush else { panic!("it is a gradient") };
    let rustui::peniko::GradientKind::Linear(line) = &g.kind else { panic!("along a line") };
    assert!((line.start.x - words.0).abs() < 0.1 && (line.end.x - words.0 - words.2).abs() < 0.1, "{line:?} {words:?}");
}

#[test]
fn the_colour_that_an_app_chooses_goes_before_that_of_controls() {
    let color = |view: AnyView| {
        let mut app = TestApp::new(move || view.clone());
        ops(&mut app).iter().find_map(|op| if let DrawOp::Glyphs { color, .. } = op { Some(*color) } else { None }).unwrap()
    };
    let (red, blue) = (Color::RED.resolve(ColorScheme::Light), Color::BLUE.resolve(ColorScheme::Light));
    assert_eq!(color(AnyView(ui! { Button("a") {} })), blue);
    assert_eq!(color(AnyView(ui! { Button("a") {}.foregroundStyle(.red) })), red);
    assert_eq!(color(AnyView(ui! { VStack { Button("a") {}.buttonStyle(.bordered) }.foregroundStyle(.red) })), red);
    assert_eq!(color(AnyView(ui! { Link("a", destination: "b").foregroundStyle(.red) })), red);
}

#[test]
fn a_picture_can_have_the_colour_of_text() {
    let picture = || Image::from_rgba([0, 0, 0, 255].repeat(4), 2, 2);
    let mut app = TestApp::new(move || picture().rendering_mode(TemplateRenderingMode::Template).foreground_style(Color::RED));
    assert!(ops(&mut app).iter().any(|op| matches!(op, DrawOp::Group { effect: rustui::scene::Effect::Mask(_), .. })));
    let mut app = TestApp::new(move || picture().interpolation(Interpolation::None).resizable());
    assert!(ops(&mut app).iter().any(|op| matches!(op, DrawOp::Image { sharp: true, .. })));
}

// Layouts

#[layout]
struct Stairs {
    step: f64,
}
impl Layout for Stairs {
    fn size_that_fits(&self, _: Proposal, views: &mut LayoutSubviews) -> Size {
        Size::new(100.0, self.step * views.count() as f64)
    }
    fn place_subviews(&self, bounds: Rect, _: Proposal, views: &mut LayoutSubviews) {
        for i in 0..views.count() {
            views.place(i, bounds.origin() + Vec2::new(i as f64, i as f64) * self.step, UnitPoint::TOP_LEADING, Proposal::UNSPECIFIED);
        }
    }
}
#[layout]
struct Pile;
impl Layout for Pile {
    fn size_that_fits(&self, _: Proposal, _: &mut LayoutSubviews) -> Size {
        Size::new(30.0, 30.0)
    }
    fn place_subviews(&self, _: Rect, _: Proposal, _: &mut LayoutSubviews) {}
}

#[test]
fn layouts_of_an_app_take_views_in_braces() {
    let square = || Color::RED.frame(Frame::new().width(10).height(10));
    let mut app = TestApp::on(small((100.0, 100.0)), move || {
        ui! {
            VStack(spacing: 0) {
                Stairs(step: 20) { square(); if true { square() } }
                Pile { square() }
                AnyLayout(Stairs { step: 10.0 }) { square() }
                AnyLayout(Pile {}) { square() }
            }
        }
    });
    let red = filled(&mut app, Color::RED);
    assert_eq!(red.len(), 5);
    near(red[1], red[0].x0 + 20.0, red[0].y0 + 20.0, 10.0, 10.0);
}

// Keys and pointers

#[view]
struct Keys {
    log: Log,
    #[state(false)]
    sheet: bool,
    #[state(false)]
    on: bool,
    #[state]
    text: String,
}
impl View for Keys {
    fn body(self) -> impl View {
        let l = self.log.clone();
        let say = move |what: &'static str| {
            let l = l.clone();
            move || log(&l, what)
        };
        ui! {
            VStack {
                Button("Save", action: say("save")).keyboardShortcut("s")
                Button("Save as", action: say("save as")).keyboardShortcut("s", modifiers: [.command, .shift])
                Button("Off", action: say("off")).keyboardShortcut("d").disabled(true)
                Button("Hidden", action: say("hidden")).keyboardShortcut("h").hidden()
                Button("Clear", action: say("clear")).keyboardShortcut("o").opacity(0)
                Button("First", action: say("first")).keyboardShortcut("t")
                Button("Second", action: say("second")).keyboardShortcut("t")
                Button("Find", action: say("find")).keyboardShortcut("k", modifiers: [])
                Button("Return", action: say("return")).keyboardShortcut(.defaultAction)
                Toggle("Switch", isOn: $on).keyboardShortcut("g")
                TextField("Field", text: $text)
                Button("Open") { self.sheet = true }.keyboardShortcut("n")
            }
            .sheet(isPresented: $sheet) {
                VStack {
                    Button("Inside", action: say("inside")).keyboardShortcut("s")
                    Button("Close") { self.sheet = false }.keyboardShortcut(.cancelAction)
                }
            }
            .onChange(of: self.on.get()) { |_, on| log(&self.log, format!("on {on}")) }
        }
    }
}
fn press(app: &mut TestApp, key: &str, modifiers: &[EventModifiers]) -> bool {
    let shortcut = KeyboardShortcut::new(key, modifiers.iter().copied());
    let press = rustui::keys::KeyPress { key: shortcut.key, written: None, modifiers: shortcut.modifiers };
    let time = app.time();
    let used = app.host.key_press(press, time);
    app.settle();
    used
}

#[test]
fn keys_do_what_a_tap_does() {
    let done = Log::default();
    let d = done.clone();
    let mut app = TestApp::new(move || Keys(d.clone()));
    app.press_keys("s");
    app.press_keys(KeyboardShortcut::new("S", [EventModifiers::COMMAND, EventModifiers::SHIFT]));
    for key in ["o", "t", "g"] {
        app.press_keys(key);
    }
    app.press_keys(KeyboardShortcut::new("k", []));
    app.press_keys(KeyboardShortcut::DEFAULT_ACTION);
    assert_eq!(*done.borrow(), ["save", "save as", "clear", "first", "on true", "find", "return"]);
    let command = [EventModifiers::COMMAND];
    assert!(!press(&mut app, "d", &command) && !press(&mut app, "h", &command) && !press(&mut app, "x", &command));
}

#[test]
fn a_text_field_gets_its_keys_first() {
    let done = Log::default();
    let d = done.clone();
    let mut app = TestApp::new(move || Keys(d.clone()));
    app.tap("Field");
    assert!(!press(&mut app, "k", &[]), "it is a letter for the field");
    assert!(press(&mut app, "s", &[EventModifiers::COMMAND]));
    assert_eq!(*done.borrow(), ["save"]);
}

#[test]
fn a_sheet_has_the_keys_while_it_is_open() {
    let done = Log::default();
    let d = done.clone();
    let mut app = TestApp::new(move || Keys(d.clone()));
    app.press_keys("n");
    app.press_keys("s");
    assert!(!press(&mut app, "t", &[EventModifiers::COMMAND]), "what is behind it does not hear them");
    app.press_keys(KeyboardShortcut::CANCEL_ACTION);
    app.press_keys("s");
    assert_eq!(*done.borrow(), ["inside", "save"]);
}

#[test]
fn views_know_when_a_pointer_is_above_them() {
    let seen = Log::default();
    let s = seen.clone();
    let mut app = TestApp::new(move || {
        let (a, b) = (s.clone(), s.clone());
        ui! {
            VStack {
                Text("Upper").padding(20).onHover { |on| log(&a, format!("upper {on}")) }.hoverEffect()
                Text("Lower").padding(20).onHover { |on| log(&b, format!("lower {on}")) }.hoverEffect(.lift)
            }
        }
    });
    app.hover("Upper");
    app.hover("Lower");
    app.hover(None);
    assert_eq!(*seen.borrow(), ["upper true", "upper false", "lower true", "lower false"]);
    seen.borrow_mut().clear();
    app.tap("Upper");
    assert!(seen.borrow().is_empty(), "fingers do not hover");
}

// Sheets

#[test]
fn a_sheet_can_have_a_background_of_its_own() {
    let mut app = TestApp::on(small((400.0, 800.0)), || {
        ui! { Text("Page").sheet(isPresented: .constant(true)) { Text("Sheet").presentationDetents([.medium]).presentationBackground(.yellow).presentationCornerRadius(5) } }
    });
    let yellow = filled(&mut app, Color::YELLOW);
    // It is laid out as wide as the screen, and drawn 16 points narrower.
    near(yellow[0], 8.0, 363.9, 384.0, 428.1);
}

#[view]
struct KeyForm {
    #[state(0)]
    saved: i32,
}
impl View for KeyForm {
    fn body(self) -> impl View {
        ui! {
            Form {
                LabeledContent("Key") { Button("Save") { self.saved += 1 }.keyboardShortcut("s") }
                LabeledContent("Saved", value: "{self.saved}")
            }
        }
    }
}
#[test]
fn keys_reach_buttons_in_the_rows_of_a_form() {
    let mut app = TestApp::new(KeyForm);
    app.press_keys("s");
    assert!(app.shows("1"));
    assert_eq!(app.host.keyboard_shortcuts(), [("s".into(), "Key, Save".to_string())]);
}

// Tints and labels

#[test]
fn the_tint_is_that_of_the_place_where_it_is_drawn() {
    let mut app = TestApp::on(small((200.0, 300.0)), || {
        ui! {
            VStack(spacing: 0) {
                Rectangle().fill(.tint).frame(width: 10, height: 10)
                VStack(spacing: 0) {
                    Text("a").foregroundStyle(.tint)
                    Button("b") {}.foregroundStyle(.tint)
                    Color.clear.frame(width: 10, height: 10).background(.tint.opacity(0.5))
                }
                .tint(.red)
                Text("c").tint(.green).foregroundStyle(.tint)
                // A tint of itself changes nothing.
                Text("d").foregroundStyle(.tint).tint(.tint).tint(.orange)
            }
        }
    });
    let mut found = Vec::new();
    for op in ops(&mut app) {
        match op {
            DrawOp::Glyphs { color, .. } | DrawOp::FillRect { color, .. } if color[3] > 0.0 => found.push(color),
            DrawOp::Fill { brush: Brush::Solid(c), .. } => found.push(c.components),
            _ => {}
        }
    }
    let half = Color::RED.opacity(0.5);
    let expected = [Color::BLUE, Color::RED, Color::RED, half, Color::GREEN, Color::ORANGE];
    // The page comes first.
    assert_eq!(found[1..], expected.map(|c| c.resolve(ColorScheme::Light)));
}

#[test]
fn a_view_can_be_the_icon_of_a_label() {
    let label = || ui! { Label { Text("Title") } icon: { Color.red.frame(width: 30, height: 30) } };
    let title = |app: &mut TestApp| app.find("Title").expect("there is no title").frame;
    let mut app = TestApp::on(small((200.0, 100.0)), label);
    let (icon, text) = (filled(&mut app, Color::RED)[0], title(&mut app));
    assert_eq!(text.x0 - icon.x1, 8.0);
    // In a list icons share a column, and do not make rows higher.
    let mut app = TestApp::on(small((440.0, 400.0)), move || ui! { List { label(); Text("Row") } });
    let icon = filled(&mut app, Color::RED)[0];
    assert_eq!((icon.center().x, icon.center().y), (52.0, 35.0 + 27.0));
    let mut app = TestApp::on(small((200.0, 100.0)), move || ui! { label().labelStyle(.titleOnly) });
    assert!(filled(&mut app, Color::RED).is_empty());
}

#[test]
fn a_slider_goes_from_0_to_1_unless_it_is_told() {
    let value = rustui::state::State::new(0.5);
    let mut app = TestApp::on(small((300.0, 100.0)), move || ui! { Slider(value: value) { Text("Volume") } });
    assert_eq!(app.find("Volume").unwrap().value, "50%");
    app.drag(Point::new(150.0, 50.0), Point::new(299.0, 50.0));
    assert_eq!(value.get(), 1.0);
}
