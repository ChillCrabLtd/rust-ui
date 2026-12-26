//! Sizes and places that were measured in SwiftUI on iOS 27.3, on the iPhone 18
//! Pro Max and on the folded iPhone Duo. The numbers are in docs/src/ios-27-metrics.md.

use rustui::geometry::{Insets, Point, Rect, Size};
use rustui::peniko::Brush;
use rustui::prelude::*;
use rustui::scene::DrawOp;
use rustui::style::ColorScheme;
use rustui::{Snapshot, TestApp};
use std::cell::Cell;
use std::rc::Rc;

fn max() -> Snapshot {
    Snapshot { size: Size::new(440.0, 956.0), safe_area: Insets::new(0.0, 62.0, 0.0, 34.0), ..Snapshot::default() }
}
/// The iPhone Duo as it is when folded, with its bars beside the page.
fn duo() -> Snapshot {
    Snapshot { size: Size::new(466.0, 678.0), safe_area: Insets::new(0.0, 0.0, 84.0, 34.0), ..Snapshot::default() }
}
/// How large a view is when it can be as large as it wants.
fn size<V: View>(view: impl Fn() -> V + 'static) -> Size {
    let size = Rc::new(Cell::new(Size::ZERO));
    let s = size.clone();
    TestApp::on(max(), move || {
        let s = s.clone();
        view().on_geometry_change(|g| g.size, move |size| s.set(size))
    });
    size.get()
}
#[track_caller]
fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 0.4, "found {found}, expected {expected}");
}
#[track_caller]
fn at(app: &mut TestApp, name: &str) -> Rect {
    let tree = app.tree();
    app.find(name).unwrap_or_else(|| panic!("there is no {name:?} in\n{tree:?}")).frame
}
fn ops(app: &mut TestApp) -> Vec<DrawOp> {
    app.wait(0.01);
    let time = app.time();
    app.host.frame(time).0.ops.clone()
}
/// All pieces of glass on screen.
fn glass(app: &mut TestApp) -> Vec<Rect> {
    let of = |op: DrawOp| match op {
        DrawOp::Glass(layer) => layer.shapes.iter().map(|s| s.transform.transform_rect_bbox(s.rect)).collect(),
        _ => Vec::new(),
    };
    ops(app).into_iter().flat_map(of).collect()
}
fn filled(app: &mut TestApp, color: Color) -> Vec<Rect> {
    let color = color.resolve(ColorScheme::Light);
    let place = |op: &DrawOp| match op {
        DrawOp::FillRect { rect, color: c, transform } if *c == color => Some(transform.transform_rect_bbox(*rect)),
        DrawOp::Fill { path, brush: Brush::Solid(c), transform } if c.components == color => Some(transform.transform_rect_bbox(path.control_box())),
        _ => None,
    };
    ops(app).iter().filter_map(place).collect()
}

// Text, stacks and icons

#[test]
fn lines_are_as_high_as_those_of_ios() {
    let styles = [
        (Font::LARGE_TITLE, 42.67, 43.0),
        (Font::TITLE, 37.67, 38.0),
        (Font::TITLE2, 28.33, 30.0),
        (Font::TITLE3, 26.0, 27.0),
        (Font::BODY, 22.33, 24.0),
        (Font::CALLOUT, 21.33, 23.0),
        (Font::SUBHEADLINE, 20.0, 22.0),
        (Font::FOOTNOTE, 17.67, 20.0),
        (Font::CAPTION, 16.33, 18.0),
        (Font::CAPTION2, 15.33, 15.0),
    ];
    for (font, one, next) in styles {
        near(size(move || Text("a").font(font)).height, one);
        near(size(move || Text("a\nb").font(font)).height, one + next);
    }
}

#[test]
fn stacks_know_what_is_beside_a_gap() {
    let square = || Color::RED.frame(Frame::new().width(20).height(20));
    let (text, title) = (22.33, 37.67);
    // Lines of text are close, a title below them closer, and text beside others further.
    near(size(|| VStack((Text("a"), Text("b")))).height, 2.0 * text + 2.0);
    near(size(|| VStack((Text("a"), Text("b").font(Font::TITLE)))).height, text + title + 0.67);
    near(size(move || VStack((square(), square()))).height, 48.0);
    near(size(move || VStack((square(), Text("a")))).height, 20.0 + 8.0 + text);
    near(size(move || VStack((Text("a"), square()))).height, 20.0 + 12.67 + text);
    near(size(move || VStack((Text("a").font(Font::TITLE), square()))).height, 20.0 + 22.0 + title);
    near(size(move || VStack((Text("a"), square())).spacing(5)).height, 25.0 + text);
}

#[test]
fn icons_come_in_three_scales() {
    let star = |scale| size(move || Image::system("star.fill").font(Font::system(100)).image_scale(scale)).width;
    let medium = star(ImageScale::Medium);
    assert!((star(ImageScale::Small) / medium - 0.79).abs() < 0.01 && (star(ImageScale::Large) / medium - 1.28).abs() < 0.01);
}

// Controls

#[test]
fn controls_are_as_high_as_those_of_ios() {
    let button = |c| size(move || ui! { Button("a") {}.buttonStyle(.bordered).controlSize(c) }).height;
    near(button(ControlSize::Regular), 36.33);
    near(button(ControlSize::Large), 52.33);
    near(size(|| ui! { Button("a", systemImage: "star") {}.labelStyle(.iconOnly).buttonStyle(.bordered) }).height, 34.67);
    near(size(|| ui! { TextField("a", text: .constant(String::new())).textFieldStyle(.roundedBorder) }).height, 34.0);
    near(size(|| ui! { Picker(selection: .constant(1), options: [(1, "a"), (2, "b")]).pickerStyle(.segmented) }).height, 31.0);
    near(size(|| ui! { Picker(selection: .constant(1), options: [(1, "a"), (2, "b")]).pickerStyle(.segmented).controlSize(.large) }).height, 48.0);
    near(size(|| ui! { ProgressView() }).height, 20.0);
}

#[test]
fn everything_that_is_drawn_has_its_own_shadow() {
    let shadows = |app: &mut TestApp| ops(app).iter().filter(|op| matches!(op, DrawOp::Group { .. } | DrawOp::Shadow { .. })).count();
    let mut one = TestApp::on(max(), || ui! { Text("a").shadow(radius: 4) });
    let mut two = TestApp::on(max(), || ui! { Text("a").background(.yellow).shadow(radius: 4) });
    assert_eq!((shadows(&mut one), shadows(&mut two)), (1, 2));
}

#[test]
fn large_segments_are_drawn_a_point_higher_than_the_room_they_take() {
    let mut app = TestApp::on(max(), || {
        ui! { Picker(selection: .constant(1), options: [(1, "a"), (2, "b")]).pickerStyle(.segmented).controlSize(.large).padding(.horizontal, 20) }
    });
    let (track, pill) = (filled(&mut app, Color::TERTIARY_SYSTEM_FILL)[0], filled(&mut app, Color::WHITE).pop().unwrap());
    near(track.height(), 49.0);
    near(pill.height(), 45.0);
    near(pill.x0 - track.x0, 2.0);
}

#[test]
fn the_label_of_date_wheels_is_beside_them() {
    let wheels = || ui! { DatePicker("Start", selection: .constant(Date(2023, 11, 14)), displayedComponents: [.date]).datePickerStyle(.wheel) };
    let mut app = TestApp::on(max(), wheels);
    let (label, year) = (at(&mut app, "Start"), at(&mut app, "Year"));
    near(label.x0, 0.0);
    near(label.center().y, year.center().y);
    // The wheels are 320 wide, at the other side.
    near(year.x1, 440.0 - 320.0 + 293.67);
    // Rows of a list have it above.
    let mut app = TestApp::on(max(), move || ui! { Form { wheels() } });
    let (label, year) = (at(&mut app, "Start"), at(&mut app, "Year"));
    near(label.x0, 40.0);
    near(year.y0 - label.y1, 4.0);
    near(year.x1, 40.0 + 293.67);
}

#[test]
fn bullets_are_in_the_middle_of_their_places() {
    let mut app = TestApp::on(Snapshot { scale: 3.0, ..max() }, || {
        ui! { VStack { SecureField("Secret", text: .constant("abc".to_string())); Spacer() } }
    });
    let field = at(&mut app, "Secret");
    let (width, height, pixels) = app.pixels();
    let dark = |x: u32, y: u32| pixels[((y * width + x) * 4) as usize] < 128;
    let columns: Vec<u32> = (0..width).filter(|x| (0..height).any(|y| dark(*x, y))).collect();
    let rows: Vec<u32> = (0..height).filter(|y| dark(columns[11], *y)).collect();
    let first = columns.iter().zip(columns[0]..).take_while(|(a, b)| **a == *b).count() as f64 / 3.0;
    near(f64::from(columns[0]) / 3.0, 1.73);
    near(first, 7.33);
    near(f64::from(rows[0]) / 3.0 - field.y0, 7.4);
    near(f64::from(rows[rows.len() - 1] + 1 - rows[0]) / 3.0, 7.33);
}

#[test]
fn nothing_can_be_submitted_in_an_empty_search() {
    let mut app = TestApp::on(max(), || {
        ui! { NavigationStack { TextField("Name", text: .constant(String::new())).searchable(text: .constant(String::new()), prompt: "Find") } }
    });
    let needs_text = |app: &mut TestApp, name: &str| {
        app.tap(name);
        app.host.focused_field().expect("nothing has the focus").traits().return_key_needs_text
    };
    assert_eq!((needs_text(&mut app, "Name"), needs_text(&mut app, "Find")), (false, true));
}

// Lists

#[view]
struct Rows {}
impl View for Rows {
    fn body(self) -> impl View {
        ui! {
            List {
                Section { Color.red.frame(height: 24); Slider(value: .constant(0.5), in: 0.0..=1.0) }
                Section { Color.green.frame(height: 24) }
            }
        }
    }
}
#[test]
fn lists_leave_twenty_points_and_end_at_bars_beside_them() {
    let mut app = TestApp::on(max(), Rows);
    let red = filled(&mut app, Color::RED)[0];
    // The margin of the page and that of the row.
    assert_eq!((red.x0, red.x1), (40.0, 400.0));
    let green = filled(&mut app, Color::GREEN)[0];
    // A row of 54, one with a slider, which is 61 high, and what is between sections.
    near(green.y0 - red.y0, 54.0 + 61.0 + 35.0);
    let mut app = TestApp::on(duo(), Rows);
    let red = filled(&mut app, Color::RED)[0];
    assert_eq!((red.x0, red.x1), (40.0, 362.0));
    // In a sheet, which stops before the edge of the screen.
    let mut app = TestApp::on(duo(), || ui! { Text("Page").sheet(isPresented: .constant(true)) { Rows() } });
    let red = filled(&mut app, Color::RED)[0];
    near(red.x0, 8.0 + 16.0 + 20.0);
    near(red.width(), 318.0);
}

#[test]
fn a_plain_list_below_a_small_title_has_space_on_most_iphones() {
    let list = || {
        ui! {
            NavigationStack { List { Section("Fruit") { Text("Pear") } }.listStyle(.plain).navigationTitle("Title").navigationBarTitleDisplayMode(.inline) }
        }
    };
    let header = |app: &mut TestApp| at(app, "Fruit").y0;
    let (mut max, mut duo) = (TestApp::on(max(), list), TestApp::on(duo(), list));
    // The bars end at 116 and at 82.
    near(header(&mut max) - 116.0 - (header(&mut duo) - 82.0), 22.0);
}

#[test]
fn a_picker_that_shows_its_options_is_a_section() {
    let mut app = TestApp::on(max(), || {
        ui! { List { Picker("Size", selection: .constant(1)) { Text("Small").tag(1); Text("Large").tag(2) }.pickerStyle(.inline) } }
    });
    assert!(at(&mut app, "Size").y1 < at(&mut app, "Small").y0);
}

// Sheets, alerts and menus

#[test]
fn a_low_sheet_starts_where_it_does_on_ios() {
    let sheet = |detent: PresentationDetent| move || ui! { Text("Page").sheet(isPresented: .constant(true)) { Color.red.ignoresSafeArea().presentationDetents([detent]) } };
    let top = |app: &mut TestApp| glass(app)[0].y0;
    near(top(&mut TestApp::on(duo(), sheet(PresentationDetent::height(200)))), 436.0);
    near(top(&mut TestApp::on(max(), sheet(PresentationDetent::height(200)))), 722.67);
    near(top(&mut TestApp::on(max(), sheet(PresentationDetent::height(300)))), 626.33);
    near(top(&mut TestApp::on(max(), sheet(PresentationDetent::MEDIUM))), 451.0);
}

/// The greys on screen at some points.
fn greys<const N: usize>(app: &mut TestApp, at: [(u32, u32); N]) -> [u8; N] {
    let (width, _, pixels) = app.pixels();
    at.map(|(x, y)| pixels[((y * 2 * width + x * 2) * 4) as usize])
}
#[track_caller]
fn same<const N: usize>(found: [u8; N], expected: [u8; N]) {
    let far = found.iter().zip(expected).any(|(a, b)| a.abs_diff(b) > 2);
    assert!(!far, "found {found:?}, expected {expected:?}");
}
#[test]
fn rows_on_a_glass_sheet_are_as_much_darker_on_every_page() {
    let sheet = |page: Color| move || ui! { page.ignoresSafeArea().sheet(isPresented: .constant(true)) { Form { Section("Head") { Text("Row"); Text("Row") } }.presentationDetents([.medium]) } };
    // The sheet, a row, and the other row.
    let points = [(220, 850), (220, 530), (220, 580)];
    same(greys(&mut TestApp::on(max(), sheet(Color::WHITE)), points), [231, 216, 216]);
    same(greys(&mut TestApp::on(max(), sheet(Color::rgb(0.5, 0.5, 0.5))), points), [183, 168, 168]);
    same(greys(&mut TestApp::on(max(), sheet(Color::BLACK)), points), [133, 118, 118]);
    let dark = || Snapshot { color_scheme: ColorScheme::Dark, ..max() };
    same(greys(&mut TestApp::on(dark(), sheet(Color::rgb(0.5, 0.5, 0.5))), points), [87, 102, 102]);
    same(greys(&mut TestApp::on(dark(), sheet(Color::BLACK)), points), [32, 47, 47]);
}
#[test]
fn large_glass_is_more_opaque() {
    let panes = |page: f32| {
        move || {
            ui! {
                ZStack {
                    Color::rgb(page, page, page).ignoresSafeArea()
                    VStack(spacing: 12) { ForEach([44, 102, 200]) { |h| Color.clear.frame(width: 300, height: f64::from(h)).glassEffect(.regular, in: .rect(cornerRadius: 15)) } }
                }
            }
        }
    };
    // Their middles, as they take 370 around 492, the middle of the safe area.
    let points = [(220, 324), (220, 409), (220, 572)];
    same(greys(&mut TestApp::on(max(), panes(0.4)), points), [184, 186, 190]);
    same(greys(&mut TestApp::on(max(), panes(0.8)), points), [231, 233, 237]);
    let dark = || Snapshot { color_scheme: ColorScheme::Dark, ..max() };
    same(greys(&mut TestApp::on(dark(), panes(0.34)), points), [107, 98, 96]);
    same(greys(&mut TestApp::on(dark(), panes(0.8)), points), [170, 131, 129]);
}
#[test]
fn a_popover_does_not_show_its_own_shadow() {
    let mut app = TestApp::on(max(), || {
        ui! { VStack { Button("Open") {}.popover(isPresented: .constant(true)) { Color.clear.frame(width: 260, height: 260) }; Spacer() }.background(.white) }
    });
    same(greys(&mut app, [(220, 230)]), [254]);
}

#[test]
fn cancel_has_its_place_in_alerts_and_none_in_dialogs() {
    let mut app = TestApp::on(max(), || {
        ui! { Text("Page").alert("Delete?", isPresented: .constant(true)) { Button("Delete", role: .destructive) {}; Button("Cancel", role: .cancel) {} } }
    });
    let (cancel, delete) = (at(&mut app, "Cancel"), at(&mut app, "Delete"));
    assert!(cancel.x1 < delete.x0 && cancel.y0 == delete.y0, "to the left of one other");
    let mut app = TestApp::on(max(), || {
        ui! {
            Text("Page").alert("Which?", isPresented: .constant(true)) { Button("Cancel", role: .cancel) {}; Button("One") {}; Button("Two") {} }
        }
    });
    assert!(at(&mut app, "Cancel").y0 > at(&mut app, "Two").y0, "below several");
    let mut app = TestApp::on(max(), || {
        ui! {
            Text("Page").confirmationDialog("Which?", isPresented: .constant(true)) { Button("Keep") {}; Button("Cancel", role: .cancel) {} }
        }
    });
    assert!(app.shows("Keep") && !app.shows("Cancel"), "a tap beside it does that");
}

#[test]
fn menus_open_towards_the_middle_of_the_screen() {
    let mut app = TestApp::on(max(), || {
        ui! {
            VStack {
                Menu("Upper") { Button("One") {}; Button("Two") {} }
                Spacer()
                Menu("Lower") { Button("Three") {}; Button("Four") {} }
            }
        }
    });
    let (upper, lower) = (at(&mut app, "Upper"), at(&mut app, "Lower"));
    app.tap("Upper");
    assert!(at(&mut app, "Two").y0 > upper.y0);
    app.tap_at(Point::new(20.0, 500.0));
    app.tap("Lower");
    // The first item stays closest to the finger.
    assert!(at(&mut app, "Three").y1 < lower.y1 + 1.0 && at(&mut app, "Three").y0 > at(&mut app, "Four").y0, "{:?}", app.tree());
}

// Bars

#[view]
struct Page {
    large: bool,
}
impl View for Page {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                List { ForEach(0..40) { |i| Text("Row {i}") } }
                    .navigationTitle("Title").navigationSubtitle("Subtitle")
                    .navigationBarTitleDisplayMode(if self.large { .large } else { .inline })
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) { Button("Cancel") {} }
                        ToolbarItem(placement: .confirmationAction) { Button("Done", systemImage: "checkmark") {} }
                    }
            }
        }
    }
}
#[test]
fn a_title_can_have_a_second_line() {
    let mut app = TestApp::on(max(), || Page(false));
    let (title, subtitle) = (at(&mut app, "Title"), at(&mut app, "Subtitle"));
    // Both are in the middle of the bar, and a little below that of its items.
    near(title.center().x, 220.0);
    near((title.y0 + subtitle.y1) / 2.0, 84.0 + 1.2);
    assert!(at(&mut app, "Cancel").x1 < title.x0 && at(&mut app, "Done").x0 > title.x1);
    let first = at(&mut app, "Row 0").y0;
    // A large title takes 52 points, and a line below it another 21.33.
    let mut app = TestApp::on(max(), || Page(true));
    near(at(&mut app, "Row 0").y0 - first, 189.33 - 151.0);
    assert_eq!(at(&mut app, "Subtitle").x0, 20.0);
}

#[view]
struct Named {
    #[state(0)]
    renamed: i32,
}
impl View for Named {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                Text("Renamed {self.renamed}").navigationTitle("Title").navigationBarTitleDisplayMode(.inline)
                    .toolbarTitleMenu { Button("Rename", systemImage: "pencil") { self.renamed += 1 } }
            }
        }
    }
}
#[test]
fn a_title_can_open_a_menu() {
    for device in [max(), duo()] {
        let mut app = TestApp::on(device, Named);
        app.tap("Title");
        app.tap("Rename");
        assert!(app.shows("Renamed 1"));
    }
}

/// Orange in a rectangle at the top of the screen.
fn orange(app: &mut TestApp) -> Option<Rect> {
    filled(app, Color::ORANGE).into_iter().find(|r| r.width() >= 440.0)
}
#[test]
fn a_bar_can_have_a_background() {
    let page = |shown: Visibility| {
        move || {
            ui! {
                NavigationStack {
                    List { ForEach(0..40) { |i| Text("Row {i}") } }.navigationTitle("Title").navigationBarTitleDisplayMode(.inline)
                        .toolbarBackground(.orange, for: .navigationBar).toolbarBackgroundVisibility(shown, for: .navigationBar, .tabBar)
                }
            }
        }
    };
    let mut app = TestApp::on(max(), page(Visibility::Automatic));
    assert_eq!(orange(&mut app), None, "nothing is under it yet");
    app.drag(Point::new(200.0, 600.0), Point::new(200.0, 400.0));
    assert_eq!(orange(&mut app), Some(Rect::new(0.0, 0.0, 440.0, 116.0)));
    let mut app = TestApp::on(max(), page(Visibility::Visible));
    assert_eq!(orange(&mut app), Some(Rect::new(0.0, 0.0, 440.0, 116.0)));
    let mut app = TestApp::on(max(), page(Visibility::Hidden));
    app.drag(Point::new(200.0, 600.0), Point::new(200.0, 400.0));
    assert_eq!(orange(&mut app), None);
}

#[test]
fn a_bar_can_be_dark_on_a_light_page() {
    let mut colors = [None, Some(ColorScheme::Dark)].map(|scheme| {
        let mut app = TestApp::on(max(), move || {
            ui! { NavigationStack { Color.yellow.navigationTitle("Title").navigationBarTitleDisplayMode(.inline).toolbarColorScheme(scheme, for: .navigationBar) } }
        });
        let of = |op: &DrawOp| if let DrawOp::Glyphs { color, .. } = op { Some(color[0]) } else { None };
        ops(&mut app).iter().filter_map(of).collect::<Vec<f32>>()
    });
    colors.iter_mut().for_each(|c| c.dedup());
    assert_eq!(colors, [[0.0], [1.0]]);
    // What the app puts behind the bar is that of dark mode too.
    let mut app = TestApp::on(max(), || {
        ui! {
            NavigationStack {
                Text("Page").navigationTitle("Title").navigationBarTitleDisplayMode(.inline).toolbarColorScheme(.dark, for: .navigationBar)
                    .toolbarBackground(.orange, for: .navigationBar).toolbarBackgroundVisibility(.visible, for: .navigationBar)
            }
        }
    });
    let dark = Color::ORANGE.resolve(ColorScheme::Dark);
    assert!(ops(&mut app).iter().any(|op| matches!(op, DrawOp::Fill { brush: Brush::Solid(c), .. } if c.components == dark)));
}

#[test]
fn buttons_beside_the_page_let_it_scroll_between_them() {
    let mut app = TestApp::on(duo(), || {
        ui! {
            NavigationStack {
                ScrollView { VStack(alignment: .leading) { ForEach(0..60) { |i| Text("Line {i}") } }.frame(maxWidth: .infinity) }
                    .navigationTitle("Title").navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        Button("Star", systemImage: "star") {}
                        ToolbarItem(placement: .bottomBar) { Button("Trash", systemImage: "trash") {} }
                    }
            }
        }
    });
    let before = at(&mut app, "Line 9").y0;
    // The first ten points decide that this is a drag.
    app.drag(Point::new(200.0, 560.0), Point::new(200.0, 460.0));
    near(before - at(&mut app, "Line 9").y0, 90.0);
    // The indicator is at the edge of the screen, beside the bars.
    let bar = indicator(&mut app);
    assert_eq!((bar.x0, bar.x1), (460.0, 463.0));
}
/// The indicator of a scroll view, which shows while it moves.
fn indicator(app: &mut TestApp) -> Rect {
    let of = |op| match op {
        DrawOp::Fill { path, transform, .. } => Some(transform.transform_rect_bbox(path.control_box())).filter(|r| (r.width() - 3.0).abs() < 0.01),
        _ => None,
    };
    ops(app).into_iter().find_map(of).expect("there is no indicator")
}

#[view]
struct Long {
    large: bool,
    tabs: bool,
}
impl View for Long {
    fn body(self) -> impl View {
        let page = move || {
            ui! {
                NavigationStack {
                    List { ForEach(0..30) { |i| Text("Row {i}") } }.navigationTitle("Title").navigationBarTitleDisplayMode(if self.large { .large } else { .inline })
                }
            }
        };
        ui! {
            if self.tabs { TabView { Tab("Home", systemImage: "house") { page() }; Tab("Music", systemImage: "music.note") { Text("Music") } } } else { page() }
        }
    }
}
#[test]
fn indicators_are_as_long_as_on_ios() {
    for (large, tabs, top, length) in [(false, false, 127.33, 404.33), (false, true, 127.0, 383.0)] {
        let mut app = TestApp::on(max(), move || Long(large, tabs));
        app.drag(Point::new(200.0, 500.0), Point::new(200.0, 470.0));
        let bar = indicator(&mut app);
        near(bar.height(), length);
        near(bar.y0, top);
        assert_eq!(bar.x1, 437.0);
    }
}

// Words in parentheses

#[test]
fn views_can_be_in_parentheses() {
    let (joined, apart) = (size(|| ui! { (Text("a") + Text("b")).bold() }), size(|| ui! { Text("ab").bold() }));
    assert_eq!(joined, apart);
}
