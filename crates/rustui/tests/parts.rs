//! Lists that are edited, navigation by values, sheets with detents, pickers,
//! scrolling by code and layouts: what they do, checked against SwiftUI.

use rustui::Snapshot;
use rustui::geometry::{Point, Rect, Vec2};
use rustui::host::{Host, NextFrame};
use rustui::prelude::*;
use rustui::scene::DrawOp;
use rustui::style::ColorScheme;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

struct App {
    host: Host,
    time: f64,
}
impl App {
    fn new<V: View>(root: impl Fn() -> V + 'static) -> Self {
        let mut app = App { host: Snapshot::default().host(root), time: 0.0 };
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
    /// Moves slowly enough that lifting the finger throws nothing.
    fn drag(&mut self, from: (f64, f64), by: (f64, f64)) {
        let (from, by) = (Point::from(from), Vec2::from(by));
        self.host.pointer_down(from, self.time);
        self.frame();
        for i in 1..=20 {
            self.host.pointer_move(from + by * (f64::from(i) / 20.0), self.time);
            self.frame();
        }
        self.wait(0.2);
        self.host.pointer_up(from + by, self.time);
        self.settle();
    }
    fn wheel(&mut self, by: f64) {
        self.host.wheel(Point::new(200.0, 400.0), Vec2::new(0.0, -by), self.time);
        self.settle();
    }
    fn ops(&mut self) -> Vec<DrawOp> {
        self.time += 1.0 / 60.0;
        self.host.frame(self.time).0.ops.clone()
    }
    /// The squares drawn by [`mark`], by number.
    fn marks(&mut self) -> Vec<(usize, Rect)> {
        let number = |op: &DrawOp| match op {
            DrawOp::FillRect { rect, color, transform } if color[1] == 0.25 && color[2] == 0.5 => {
                Some(((f64::from(color[0]) * 1000.0).round() as usize, transform.transform_rect_bbox(*rect)))
            }
            _ => None,
        };
        self.ops().iter().filter_map(number).collect()
    }
    fn place(&mut self, number: usize) -> Rect {
        let marks = self.marks();
        marks.iter().find(|m| m.0 == number).unwrap_or_else(|| panic!("{number} is not on screen, only {marks:?}")).1
    }
    fn shows(&mut self, number: usize) -> bool {
        self.marks().iter().any(|m| m.0 == number)
    }
}
/// Something to find in the picture.
fn mark(number: usize) -> impl View {
    Color::rgb(number as f32 / 1000.0, 0.25, 0.5).frame(Frame::new().width(20).height(20))
}

// Lists

#[test]
fn a_swiped_row_shows_its_actions_and_runs_them() {
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let l = log.clone();
    let mut app = App::new(move || {
        let l = l.clone();
        List(ForEach(1..=3, move |i| {
            let (a, b, c) = (l.clone(), l.clone(), l.clone());
            let trailing = (
                Button("Delete", move || a.borrow_mut().push(format!("delete {i}"))).destructive(),
                Button("Flag", move || b.borrow_mut().push(format!("flag {i}"))),
            );
            mark(i).swipe_actions(HorizontalEdge::Trailing, true, trailing).swipe_actions(
                HorizontalEdge::Leading,
                false,
                Button("Pin", move || c.borrow_mut().push(format!("pin {i}"))),
            )
        }))
    });
    let (rest, below) = (app.place(2), app.place(3));
    let y = rest.center().y;
    app.drag((300.0, y), (-150.0, 0.0));
    assert!(!app.shows(2), "the row stays open");
    app.tap(300.0, below.center().y);
    assert_eq!(app.place(2), rest, "a tap elsewhere closes it");
    assert!(log.borrow().is_empty());

    app.drag((300.0, y), (-150.0, 0.0));
    app.tap(360.0, y);
    app.wait(1.0);
    assert_eq!(*log.borrow(), ["delete 2"], "the first action is at the edge");
    app.drag((100.0, y), (150.0, 0.0));
    app.tap(50.0, y);
    assert_eq!(*log.borrow(), ["delete 2", "pin 2"]);

    app.drag((370.0, y), (-340.0, 0.0));
    app.wait(1.0);
    assert_eq!(*log.borrow(), ["delete 2", "pin 2", "delete 2"], "swiping all the way runs the first action");
    app.drag((20.0, y), (340.0, 0.0));
    app.wait(1.0);
    assert_eq!(log.borrow().len(), 3, "unless it may not");
}

fn editable(items: State<Vec<usize>>) -> impl View {
    let rows = ForEach(items.get(), mark)
        .on_delete(move |at| _ = items.update(|i| i.remove_at(&at)))
        .on_move(move |from, to| _ = items.update(|i| i.move_to(&from, to)));
    NavigationStack(List(rows).navigation_title("Items").toolbar(EditButton()))
}

#[test]
fn rows_are_deleted_and_moved() {
    let items = State::new((1..=5).collect::<Vec<usize>>());
    let mut app = App::new(move || editable(items));
    let y = app.place(2).center().y;
    app.drag((300.0, y), (-90.0, 0.0));
    app.tap(365.0, y);
    app.wait(1.0);
    assert_eq!(items.get(), [1, 3, 4, 5]);

    // The very next touch counts, although a row was open until now.
    app.tap(360.0, 84.0);
    let (first, third) = (app.place(1).center().y, app.place(4).center().y);
    app.drag((355.0, first), (0.0, third - first + 5.0));
    assert_eq!(items.get(), [3, 4, 1, 5]);
    assert_eq!(app.place(1).center().y, third, "the row rests where it was dropped");

    // In edit mode the red button only opens the row.
    app.tap(48.0, first);
    assert_eq!(items.get().len(), 4);
    app.tap(365.0, first);
    app.wait(1.0);
    assert_eq!(items.get(), [4, 1, 5]);

    // Holding a row moves it without edit mode.
    app.tap(360.0, 84.0);
    let (from, to) = (app.place(4).center().y, app.place(5).center().y + 5.0);
    app.host.pointer_down(Point::new(200.0, from), app.time);
    app.wait(0.6);
    app.host.pointer_move(Point::new(200.0, to), app.time);
    app.wait(0.3);
    app.host.pointer_up(Point::new(200.0, to), app.time);
    app.settle();
    assert_eq!(items.get(), [1, 5, 4]);
}

#[test]
fn a_disabled_row_stays() {
    let items = State::new(vec![1, 2, 3]);
    let mut app = App::new(move || {
        let row = |i| mark(i).delete_disabled(i == 2);
        List(ForEach(items.get(), row).on_delete(move |at| _ = items.update(|i| i.remove_at(&at))))
    });
    for i in [2, 3] {
        let y = app.place(i).center().y;
        app.drag((350.0, y), (-320.0, 0.0));
        app.wait(1.0);
    }
    assert_eq!(items.get(), [1, 2]);
}

#[test]
fn places_are_removed_and_moved_as_in_swift() {
    let set = |v: &[usize]| v.iter().copied().collect::<IndexSet>();
    let moved = |from: &[usize], to: usize| {
        let mut v = vec!['a', 'b', 'c', 'd', 'e'];
        v.move_to(&set(from), to);
        v.into_iter().collect::<String>()
    };
    assert_eq!(moved(&[0], 3), "bcade");
    assert_eq!(moved(&[3], 0), "dabce");
    assert_eq!(moved(&[0, 2, 4], 3), "baced");
    assert_eq!(moved(&[1], 5), "acdeb");
    let mut v = vec![1, 2, 3, 4];
    v.remove_at(&set(&[2, 0, 9]));
    assert_eq!(v, [2, 4]);
}

#[test]
fn rows_are_selected() {
    let (one, many) = (State::new(None::<usize>), State::new(HashSet::<usize>::new()));
    let mut app = App::new(move || List(ForEach(1..=3, mark)).selection(one));
    let y = app.place(3).center().y;
    app.tap(300.0, y);
    assert_eq!(one.get(), Some(3));

    let mut app = App::new(move || NavigationStack(List((ForEach(1..=3, mark), mark(9).tag(9_usize))).selection(many).toolbar(EditButton())));
    let y = |app: &mut App, i| app.place(i).center().y;
    let at = y(&mut app, 2);
    app.tap(300.0, at);
    assert!(many.with(HashSet::is_empty), "several rows are only selected in edit mode");
    app.tap(360.0, 84.0);
    for i in [2, 9, 3, 2] {
        let at = y(&mut app, i);
        app.tap(300.0, at);
    }
    assert_eq!(many.get(), HashSet::from([3, 9]));
}

#[test]
fn headers_of_plain_lists_stay_in_sight() {
    let sections = || ForEach(0..5, |s| Section(mark(100 + s), ForEach(0..20, move |r| mark(200 + 20 * s + r))));
    let mut app = App::new(move || List(sections()).list_style(ListStyle::Plain));
    app.wheel(500.0);
    let top = app.place(100).y0;
    assert!((62.0..90.0).contains(&top), "{top}");
    let gap = |app: &mut App| app.place(101).y0 - app.place(100).y0;
    // The next header pushes the first one out.
    app.wheel(1080.0 + 42.33 + 22.0 + 22.0 - 500.0 - 20.0);
    assert!((gap(&mut app) - 42.33).abs() < 0.5, "{}", gap(&mut app));
    assert!(app.place(100).y0 < top);
    app.wheel(3000.0);
    assert!((app.place(103).y0 - top).abs() < 1e-6, "however far it has been scrolled");
}

#[test]
fn rows_have_backgrounds_insets_and_headers_of_their_own() {
    #[view]
    struct Styled {}
    impl View for Styled {
        fn body(self) -> impl View {
            mark(2).list_row_insets(EdgeInsets(0, 100, 0, 0)).list_row_background(Color::rgb(0.9, 0.25, 0.5))
        }
    }
    let mut app = App::new(|| List(Section((mark(5), Spacer(), mark(6)), (mark(1), Styled())).footer(mark(7))));
    let (plain, inset, background) = (app.place(1), app.place(2), app.place(900));
    assert_eq!(inset.x0 - background.x0, 100.0);
    assert_eq!((background.width(), background.height()), (370.0, 54.0));
    assert_eq!(background.y0, plain.y1 + 17.0, "it covers the whole row");
    assert!(app.place(5).y0 < plain.y0 && app.place(7).y0 > background.y1 && app.shows(6));
}

#[test]
fn pulling_down_refreshes_until_the_work_is_done() {
    let runs = Rc::new(Cell::new(0));
    let r = runs.clone();
    let mut app = App::new(move || {
        let r = r.clone();
        List(mark(1)).refreshable(move || {
            r.set(r.get() + 1);
            sleep(Duration::from_secs(2))
        })
    });
    let rest = app.place(1).y0;
    app.drag((200.0, 200.0), (0.0, 100.0));
    assert_eq!(runs.get(), 0, "a short pull does nothing");
    let from = Point::new(200.0, 200.0);
    app.host.pointer_down(from, app.time);
    for i in 1..=30 {
        app.host.pointer_move(from + (0.0, f64::from(i) * 20.0), app.time);
        app.frame();
    }
    assert_eq!(runs.get(), 1, "it starts before the finger lifts, and once");
    app.host.pointer_up(from + (0.0, 600.0), app.time);
    app.wait(1.0);
    assert!((app.place(1).y0 - rest - 60.0).abs() < 1.0, "it stays open for the spinner");
    app.wait(2.0);
    assert_eq!((app.place(1).y0, runs.get()), (rest, 1));
}

#[test]
fn a_view_that_goes_away_under_a_finger_is_left_alone() {
    let (shown, taps) = (State::new(true), State::new(0));
    let mut app = App::new(move || VStack(shown.get().then(|| mark(1).padding(50.0).on_tap_gesture(move || _ = taps.update(|t| *t += 1)))));
    app.host.pointer_down(Point::new(201.0, 451.0), app.time);
    shown.set(false);
    app.settle();
    app.host.pointer_up(Point::new(201.0, 451.0), app.time);
    assert_eq!(taps.get(), 0);
}

// Navigation

#[test]
fn a_path_opens_and_closes_pages() {
    let path = State::new(NavigationPath::new());
    let mut app = App::new(move || {
        let root = VStack((mark(1), NavigationLink::value(mark(2), 7_i32)));
        let root = root.navigation_destination(|n: i32| mark(n as usize * 10)).navigation_destination(|_: &'static str| mark(500));
        NavigationStack(root).path(path)
    });
    let link = app.place(2).center();
    app.tap(link.x, link.y);
    assert!(app.shows(70) && !app.shows(1));
    assert_eq!(path.with(NavigationPath::count), 1);
    app.tap(38.0, 84.0);
    app.wait(1.0);
    assert!(app.shows(1) && path.with(NavigationPath::is_empty), "going back is written to the path");

    path.update(|p| {
        p.append(3);
        p.append("text");
        p.append(4);
    });
    app.settle();
    assert!(app.shows(40));
    path.update(NavigationPath::remove_last);
    app.settle();
    assert!(app.shows(500));
    path.update(NavigationPath::clear);
    app.settle();
    assert!(app.shows(1), "back to the start in one go");
    // One that is not known is not a reason to crash.
    path.update(|p| p.append(1.5));
    app.settle();
    assert!(!app.shows(1));
}

#[test]
fn a_path_can_be_a_vector_and_start_full() {
    let path = State::new(vec![1_i32, 2]);
    let mut app = App::new(move || NavigationStack(mark(1).navigation_destination(|n: i32| mark(n as usize * 10))).path(path));
    assert!(app.shows(20), "a deep link opens at its page");
    app.drag((5.0, 400.0), (300.0, 0.0));
    assert!(app.shows(10));
    assert_eq!(path.get(), [1]);
}

#[test]
fn a_page_can_follow_a_value() {
    let (open, item) = (State::new(false), State::new(None::<usize>));
    let mut app = App::new(move || {
        let root = mark(1).navigation_destination_presented(open, || mark(2)).navigation_destination_item(item, mark);
        NavigationStack(root)
    });
    open.set(true);
    app.settle();
    assert!(app.shows(2));
    app.tap(38.0, 84.0);
    app.wait(1.0);
    assert!(app.shows(1) && !open.get());
    item.set(Some(33));
    app.settle();
    assert!(app.shows(33));
    item.set(None::<usize>);
    app.settle();
    assert!(app.shows(1));
}

// Presentation

#[test]
fn a_sheet_is_dragged_between_its_detents_and_away() {
    let (open, detent, dismissed) = (State::new(false), State::new(PresentationDetent::Medium), State::new(0));
    let mut app = App::new(move || {
        let content = move || {
            let all = [PresentationDetent::Height(200.0), PresentationDetent::Medium, PresentationDetent::Large];
            ScrollView(VStack(mark(5)).frame(Frame::new().height(2000).alignment(Alignment::TOP))).presentation_detents_selection(all, detent)
        };
        mark(1).sheet_dismissed(open, move || _ = dismissed.update(|d| *d += 1), content)
    });
    open.set(true);
    app.settle();
    let medium = app.place(5).y0;
    // Scrolling up at the top makes room first.
    app.drag((200.0, 600.0), (0.0, -250.0));
    assert_eq!(detent.get(), PresentationDetent::Large);
    let large = app.place(5).y0;
    assert!(large < medium - 200.0);
    app.drag((200.0, 600.0), (0.0, -250.0));
    assert!(!app.shows(5) || app.place(5).y0 < large, "now the content scrolls");
    app.drag((200.0, 300.0), (0.0, 300.0));
    detent.set(PresentationDetent::Height(200.0));
    app.settle();
    assert!(app.place(5).y0 > medium + 100.0);
    assert_eq!(dismissed.get(), 0);
    app.drag((200.0, 700.0), (0.0, 160.0));
    app.settle();
    assert!(!open.get());
    assert_eq!(dismissed.get(), 1);
}

#[test]
fn a_locked_sheet_and_a_cover_wait_for_a_button() {
    let (sheet, cover) = (State::new(true), State::new(None::<usize>));
    let mut app = App::new(move || mark(1).sheet(sheet, || mark(2).interactive_dismiss_disabled(true)).full_screen_cover_item(cover, mark));
    app.wait(1.0);
    app.drag((200.0, 300.0), (0.0, 400.0));
    app.tap(200.0, 30.0);
    assert!(sheet.get() && app.shows(2));
    sheet.set(false);
    app.settle();
    assert!(!app.shows(2));
    cover.set(Some(44));
    app.settle();
    assert!(app.shows(44) && !app.ops().is_empty());
    app.drag((200.0, 100.0), (0.0, 600.0));
    assert_eq!(cover.get(), Some(44));
}

#[test]
fn accents_turn_grey_behind_a_sheet_but_other_tints_do_not() {
    let open = State::new(false);
    let mut app = App::new(move || {
        let button = |c: &'static str| Button(c, || {}).button_style(ButtonStyle::BorderedProminent);
        VStack((button("A"), button("B").tint(Color::ORANGE))).alert("Title", open, "", [])
    });
    let fills = |app: &mut App| {
        let solid = |op: &DrawOp| if let DrawOp::Fill { brush: peniko::Brush::Solid(c), .. } = op { Some(c.components) } else { None };
        app.ops().iter().filter_map(solid).collect::<Vec<_>>()
    };
    use rustui::peniko;
    let has = |all: &[[f32; 4]], c: Color| all.iter().any(|f| f.iter().zip(c.resolve(ColorScheme::Light)).all(|(a, b)| (a - b).abs() < 0.01));
    let before = fills(&mut app);
    assert!(has(&before, Color::BLUE) && has(&before, Color::ORANGE));
    open.set(true);
    app.settle();
    let behind = fills(&mut app);
    assert!(!has(&behind, Color::BLUE) && has(&behind, Color::hex(0xA0A0A0)) && has(&behind, Color::ORANGE));
}

#[test]
fn choosing_in_a_submenu_closes_all_menus() {
    let chosen = State::new(0);
    let mut app = App::new(move || {
        let inner = (Button("One", move || chosen.set(1)), Button("Two", move || chosen.set(2)));
        VStack((Menu("Open", (Button("First", || {}), Menu("More", inner))), Spacer()))
    });
    let glass = |app: &mut App| {
        let pane = |op: &DrawOp| if let DrawOp::Glass(l) = op { Some(l.shapes[0].transform.transform_rect_bbox(l.shapes[0].rect)) } else { None };
        app.ops().iter().filter_map(pane).collect::<Vec<_>>()
    };
    app.tap(201.0, 75.0);
    let menu = glass(&mut app)[0];
    app.tap(menu.center().x, menu.y1 - 31.0);
    let panes = glass(&mut app);
    assert_eq!(panes.len(), 2);
    assert!(panes[0].width() < menu.width(), "the menu steps back");
    assert_eq!(chosen.get(), 0);
    // A title, a line and two rows.
    assert!((panes[1].height() - (10.0 + 42.0 + 21.0 + 84.0 + 10.0)).abs() < 0.1);
    app.tap(panes[1].center().x, panes[1].y1 - 31.0);
    assert_eq!(chosen.get(), 2);
    assert!(glass(&mut app).is_empty());
}

#[test]
fn a_second_tap_on_a_tab_goes_back_then_up() {
    let mut app = App::new(|| {
        let rows = ForEach(1..=60, |i| NavigationLink(mark(i), move || mark(900 + i)));
        TabView((Tab("A", "star", NavigationStack(List(rows))), Tab("B", "star", mark(99))))
    });
    app.wheel(600.0);
    let row = app.marks()[4];
    app.tap(200.0, row.1.center().y);
    assert!(app.shows(900 + row.0));
    app.tap(150.0, 815.0);
    app.wait(1.0);
    assert!(app.shows(row.0) && !app.shows(1), "first to the first page, as it was");
    app.tap(150.0, 815.0);
    app.wait(1.0);
    assert!(app.shows(1));
}

#[test]
fn pages_are_swiped_one_at_a_time() {
    let page = State::new(1_usize);
    let mut app = App::new(move || TabView((mark(1), mark(2), mark(3))).selection(page).tab_view_style(TabViewStyle::Page));
    assert_eq!(app.place(2).center().x, 201.0);
    app.drag((300.0, 400.0), (-250.0, 0.0));
    assert_eq!((page.get(), app.place(3).center().x), (2, 201.0));
    app.drag((100.0, 400.0), (100.0, 0.0));
    assert_eq!(page.get(), 2, "too little to turn the page");
    page.set(0_usize);
    app.settle();
    assert_eq!(app.place(1).center().x, 201.0);
}

// Controls

#[test]
fn numbers_of_any_type_have_steps() {
    let (count, level, edits) = (State::new(4_u8), State::new(0.0_f32), Rc::new(RefCell::new(Vec::new())));
    let e = edits.clone();
    let mut app = App::new(move || {
        let e = e.clone();
        let slider = Slider(level, 0.0..=10.0).step(2.5_f64).on_editing_changed(move |on| e.borrow_mut().push(on));
        VStack((Stepper("Count", count, 0..=6).step(2), slider)).spacing(0)
    });
    let y = 451.0 - 15.5;
    app.tap(380.0, y);
    app.tap(380.0, y);
    assert_eq!(count.get(), 6, "it stops at the end of the range");
    app.tap(330.0, y);
    assert_eq!(count.get(), 4);
    // Half of what the thumb leaves of the width, and a little.
    app.drag((18.0, y + 31.0), (182.0 + 20.0, 0.0));
    assert_eq!(level.get(), 5.0);
    assert_eq!(*edits.borrow(), [true, false]);
}

#[test]
fn a_picker_takes_tags_or_the_ids_of_for_each() {
    let (tagged, plain) = (State::new(20), State::new("b"));
    let mut app = App::new(move || {
        List((
            Picker("Tagged", tagged, (mark(1).tag(10), mark(2).tag(20), mark(3).tag(30))).picker_style(PickerStyle::Inline),
            Picker("Plain", plain, ForEach(["a", "b", "c"], |s| mark(4 + (s.as_bytes()[0] - b'a') as usize))).picker_style(PickerStyle::Inline),
        ))
    });
    for (row, i) in [(3, 30), (1, 10)] {
        let y = app.place(row).center().y;
        app.tap(200.0, y);
        assert_eq!(tagged.get(), i);
    }
    let y = app.place(6).center().y;
    app.tap(200.0, y);
    assert_eq!(plain.get(), "c");
}

#[test]
fn a_wheel_stops_at_a_row() {
    let value = State::new(3);
    let mut app = App::new(move || Picker("", value, ForEach(0..30, |i| Text(i.to_string()))).picker_style(PickerStyle::Wheel));
    let middle = 451.0;
    app.drag((200.0, middle), (0.0, -3.0 * 32.0 - 9.0));
    assert_eq!(value.get(), 6);
    app.tap(200.0, middle + 31.0);
    assert_eq!(value.get(), 7, "a tap brings a row to the middle");
    app.drag((200.0, middle), (0.0, 400.0));
    assert_eq!(value.get(), 0);
}

/// Wheels for a date in the middle of the screen, which start at 41.
fn wheels(date: State<Date>, components: DatePickerComponents, until: Date) -> App {
    App::new(move || {
        DatePicker("", date).range(Date(1, 1, 1)..=until).displayed_components(components).date_picker_style(DatePickerStyle::Wheel).labels_hidden()
    })
}
/// The middle of wheels in English.
const MONTH: f64 = 41.0 + 60.0;
const DAY: f64 = 41.0 + 180.0;
const HOUR: f64 = 41.0 + 85.0;
/// Turns one of them so that the row this much further is in the middle.
fn turn(app: &mut App, wheel: f64, rows: f64) {
    app.drag((wheel, 451.0), (0.0, -rows * 32.0 - 4.0 * rows.signum()));
}

#[test]
fn days_and_months_go_round() {
    let date = State::new(Date(2023, 1, 30));
    let mut app = wheels(date, DatePickerComponents::DATE, Date(2030, 1, 1));
    turn(&mut app, DAY, 3.0);
    assert_eq!(date.get(), Date(2023, 1, 2), "on from the 31st to the 1st of the same month");
    turn(&mut app, DAY, -3.0);
    assert_eq!(date.get(), Date(2023, 1, 30));
    turn(&mut app, MONTH, -2.0);
    assert_eq!(date.get(), Date(2023, 11, 30), "back past January, in the same year");
    turn(&mut app, MONTH, 3.0);
    assert_eq!(date.get(), Date(2023, 2, 28), "a day that is not there becomes the last");
}

#[test]
fn a_wheel_turns_back_from_what_is_not_there() {
    let date = State::new(Date(2023, 2, 28));
    let mut app = wheels(date, DatePickerComponents::DATE, Date(2023, 3, 15).at(23, 59));
    // The 30th of February leads to the 28th, where it was: nothing changes, and
    // still the wheel must not stay there.
    turn(&mut app, DAY, 2.0);
    assert_eq!(date.get(), Date(2023, 2, 28));
    turn(&mut app, DAY, -1.0);
    assert_eq!(date.get(), Date(2023, 2, 27), "it is one row from the 28th");
    turn(&mut app, MONTH, 1.0);
    assert_eq!(date.get(), Date(2023, 3, 15).at(23, 59), "the limit");
    turn(&mut app, DAY, -5.0);
    assert_eq!(date.get(), Date(2023, 3, 10).at(23, 59));
    // What cannot be chosen is pale: 28, 29, 30 and 31 are before the 1st here.
    turn(&mut app, DAY, -9.0);
    let pale = |app: &mut App| {
        let of = |op: &DrawOp| if let DrawOp::Glyphs { color, transform, .. } = op { Some((color[3], transform.as_coeffs())) } else { None };
        // Those of the days, beside the band.
        let beside = |(alpha, [_, _, _, d, x, _]): &(f32, [f64; 6])| (190.0..235.0).contains(x) && *d < 0.99 && *alpha < 0.1;
        app.ops().iter().filter_map(of).filter(beside).count()
    };
    assert_eq!(date.get().day(), 1);
    assert_eq!(pale(&mut app), 4);
}

#[test]
fn the_morning_begins_after_eleven() {
    let time = State::new(Date(2024, 1, 2).at(21, 7));
    let mut app = wheels(time, DatePickerComponents::HOUR_AND_MINUTE, Date(2030, 1, 1));
    turn(&mut app, HOUR, 3.0);
    assert_eq!(time.get(), Date(2024, 1, 2).at(0, 7), "the day stays");
    turn(&mut app, HOUR, -1.0);
    assert_eq!(time.get(), Date(2024, 1, 2).at(23, 7));
}

#[test]
fn a_swiped_row_has_no_line_above_it() {
    let line = Color::SEPARATOR.resolve(ColorScheme::Light);
    let lines = |app: &mut App| {
        let of = |op: &DrawOp| if let DrawOp::FillRect { rect, color, .. } = op { (rect.height() == 1.0 && *color == line).then_some(()) } else { None };
        app.ops().iter().filter_map(of).count()
    };
    let mut app = App::new(|| List(ForEach(1..=5, |i| mark(i).swipe_actions(HorizontalEdge::Trailing, true, Button("Flag", || {})))));
    assert_eq!(lines(&mut app), 4);
    let y = app.place(3).center().y;
    app.drag((300.0, y), (-90.0, 0.0));
    assert_eq!(lines(&mut app), 2, "nor one below it");
    let other = app.place(5).center().y;
    app.tap(300.0, other);
    assert_eq!(lines(&mut app), 4);
}

#[test]
fn a_date_is_picked_from_the_calendar_within_its_limits() {
    let date = State::new(Date(2026, 9, 16).at(9, 30));
    let mut app = App::new(move || {
        let picker = DatePicker("", date).range(Date(2026, 9, 10)..=Date(2026, 10, 20)).displayed_components(DatePickerComponents::DATE);
        picker.date_picker_style(DatePickerStyle::Graphical).frame(Frame::new().width(350))
    });
    // English weeks start on Sunday: the 16th is the fourth day of the third
    // week. A day is 50 points wide and high.
    let top = 451.0 - (88.33 + 250.0) / 2.0;
    let day = |column: f64, week: f64| (26.0 + 50.0 * column + 25.0, top + 88.33 + 50.0 * week + 25.0);
    let (x, y) = day(5.0, 2.0);
    app.tap(x, y);
    assert_eq!(date.get(), Date(2026, 9, 18).at(9, 30), "the time stays");
    let (x, y) = day(2.0, 1.0);
    app.tap(x, y);
    assert_eq!(date.get().day(), 18, "the 8th is too early");
    // On to October, which starts on a Thursday.
    app.tap(26.0 + 350.0 - 15.0, top + 34.8);
    let (x, y) = day(4.0, 0.0);
    app.tap(x, y);
    assert_eq!(date.get(), Date(2026, 10, 1).at(9, 30));
}

// Scrolling

#[test]
fn code_scrolls_to_rows_that_were_never_built() {
    let proxy: Rc<RefCell<Option<ScrollViewProxy>>> = Rc::default();
    let p = proxy.clone();
    let mut app = App::new(move || {
        let p = p.clone();
        ScrollViewReader(move |proxy| {
            p.replace(Some(proxy));
            ScrollView(LazyVStack(ForEach(0..900, |i| mark(i).frame(Frame::new().height(30.0 + (i % 7) as f64 * 9.0)))).spacing(4))
        })
    });
    let proxy = proxy.borrow().clone().expect("the content has been built");
    proxy.scroll_to(500, UnitPoint::TOP);
    app.settle();
    let frame = app.place(500);
    let height = 30.0 + (500 % 7) as f64 * 9.0;
    assert!((frame.center().y - 62.0 - height / 2.0).abs() < 1.0, "{frame:?}");
    with_animation(Animation::SMOOTH, || proxy.scroll_to(120, UnitPoint::CENTER));
    app.wait(0.1);
    assert!(!app.shows(120), "it is on its way");
    app.settle();
    assert!((app.place(120).center().y - 451.0).abs() < 1.0);
    // Already visible: nothing moves.
    let before = app.place(121);
    proxy.scroll_to(121, None);
    app.settle();
    assert_eq!(app.place(121), before);
}

#[test]
fn the_scroll_position_goes_both_ways() {
    let top = State::new(None::<usize>);
    let mut app = App::new(move || ScrollView(LazyVStack(ForEach(0..200, |i| mark(i).frame(Frame::new().height(50)))).spacing(0)).scroll_position(top));
    app.wheel(1010.0);
    assert_eq!(top.get(), Some(20));
    top.set(Some(90));
    app.settle();
    assert_eq!(app.place(90).center().y, 62.0 + 25.0);
}

#[test]
fn scrolling_stops_at_pages_and_views() {
    let mut app = App::new(|| {
        let page = |i: usize| mark(i).container_relative_frame(Axis::Horizontal);
        let card = |i: usize| mark(100 + i).frame(Frame::new().width(150));
        let pages = ScrollView(LazyHStack(ForEach(0..5, page)).spacing(0)).axis(Axis::Horizontal).scroll_target_behavior(ScrollTargetBehavior::Paging);
        let cards = ScrollView(HStack(ForEach(0..9, card)).spacing(10).scroll_target_layout()).axis(Axis::Horizontal);
        let cards = cards.scroll_target_behavior(ScrollTargetBehavior::ViewAligned).content_margins((Edge::HORIZONTAL, 30.0));
        VStack((pages.frame(Frame::new().height(100)), cards.frame(Frame::new().height(100)))).spacing(0)
    });
    let (pages, cards) = (401.0, 501.0);
    assert_eq!(app.place(0).center().x, 201.0, "a page is as wide as the scroll view");
    app.drag((350.0, pages), (-240.0, 0.0));
    assert_eq!(app.place(1).center().x, 201.0);
    app.drag((350.0, pages), (-100.0, 0.0));
    assert_eq!(app.place(1).center().x, 201.0, "too little to turn the page");
    assert_eq!(app.place(100).center().x, 30.0 + 75.0);
    app.drag((350.0, cards), (-300.0, 0.0));
    assert_eq!(app.place(102).center().x, 30.0 + 75.0);
}

// Layout

#[test]
fn a_grid_lines_up_its_columns() {
    let mut app = App::new(|| {
        let wide = |n, w: f64| mark(n).frame(Frame::new().width(w).alignment(Alignment::LEADING));
        let rows = (GridRow((wide(1, 60.0), wide(2, 20.0))), GridRow((wide(3, 20.0), wide(4, 90.0))), GridRow(wide(5, 170.0).grid_cell_columns(2)));
        Grid(rows).alignment(Alignment::TOP_LEADING).horizontal_spacing(10).vertical_spacing(5)
    });
    let at = [1, 2, 3, 4, 5].map(|i| app.place(i));
    // The last row is 10 wider than the first two columns, which share that.
    assert_eq!((at[1].x0 - at[0].x0, at[3].x0 - at[2].x0), (75.0, 75.0));
    assert_eq!((at[2].y0 - at[0].y0, at[4].y0 - at[2].y0), (25.0, 25.0));
}

#[test]
fn the_first_view_that_fits_is_shown() {
    let width = State::new(300.0);
    let mut app = App::new(move || {
        let of = |n, w: f64| mark(n).frame(Frame::new().width(w));
        ViewThatFits((of(1, 250.0), of(2, 100.0), of(3, 20.0))).axis(Axis::Horizontal).frame(Frame::new().width(width.get()))
    });
    for (w, n) in [(300.0, 1), (200.0, 2), (50.0, 3), (5.0, 3)] {
        width.set(w);
        app.settle();
        assert_eq!(app.marks().iter().map(|m| m.0).collect::<Vec<_>>(), [n], "in {w}");
    }
}

#[test]
fn an_app_can_write_layouts_and_switch_between_them() {
    struct Shift;
    impl LayoutValueKey for Shift {
        type Value = f64;
        fn default_value() -> f64 {
            0.0
        }
    }
    #[derive(Clone)]
    struct Diagonal;
    impl Layout for Diagonal {
        fn size_that_fits(&self, _: Proposal, views: &mut LayoutSubviews) -> Size {
            let side = 40.0 * views.count() as f64;
            Size::new(side, side)
        }
        fn place_subviews(&self, bounds: Rect, _: Proposal, views: &mut LayoutSubviews) {
            for i in 0..views.count() {
                let (step, shift) = (40.0 * i as f64, views.value(i, Shift));
                views.place(i, bounds.origin() + (step + shift, step), UnitPoint::TOP_LEADING, Proposal::UNSPECIFIED);
            }
        }
    }
    let row = State::new(false);
    let mut app = App::new(move || {
        let layout = if row.get() { AnyLayout(HStackLayout().spacing(5)) } else { AnyLayout(Diagonal) };
        layout.content((mark(1), mark(2), mark(3).layout_value(Shift, 7.0)))
    });
    let (a, b, c) = (app.place(1), app.place(2), app.place(3));
    assert_eq!((b.origin() - a.origin(), c.origin() - a.origin()), (Vec2::new(40.0, 40.0), Vec2::new(87.0, 80.0)));
    with_animation(Animation::linear(1.0), || row.set(true));
    app.frame();
    app.wait(0.5);
    let (a, b) = (app.place(1), app.place(2));
    assert!(b.y0 - a.y0 > 1.0 && b.y0 - a.y0 < 39.0, "the views move to their new places: {a:?} {b:?}");
    app.settle();
    let (a, b) = (app.place(1), app.place(2));
    assert_eq!(b.origin() - a.origin(), Vec2::new(25.0, 0.0));
}

#[test]
fn guides_line_views_up() {
    let mut app = App::new(|| {
        let a = mark(1).frame(Frame::new().width(100).alignment(Alignment::LEADING)).alignment_guide(HorizontalAlignment::LEADING, |d| d.width / 2.0);
        VStack((a, mark(2))).alignment(HorizontalAlignment::LEADING)
    });
    assert_eq!(app.place(2).x0 - app.place(1).x0, 50.0);
}

#[test]
fn content_scrolls_under_a_bar_and_out_again() {
    let mut app = App::new(|| ScrollView(VStack(ForEach(1..=40, mark)).spacing(0)).safe_area_inset(Edge::BOTTOM, mark(99).frame(Frame::new().height(50))));
    let bar = app.place(99);
    assert!(app.marks().iter().any(|m| m.0 < 99 && m.1.y1 > bar.y0), "rows go on under the bar");
    app.wheel(5000.0);
    assert!(app.place(40).y1 <= bar.y0 - 14.0, "the last one ends above it");
}

#[test]
fn the_new_syntax_means_the_same() {
    #[view]
    struct Everything {
        #[state(1)]
        choice: i32,
        #[state(Date(2026, 1, 2))]
        date: Date,
        #[state]
        chosen: Option<i32>,
        #[state(false)]
        shown: bool,
        #[state(0.5)]
        level: f64,
        #[state]
        log: Vec<String>,
    }
    impl View for Everything {
        fn body(self) -> impl View {
            ui! {
                NavigationStack {
                    List(selection: $chosen) {
                        Section {
                            mark(1).listRowSeparator(.hidden, edges: .bottom).listRowBackground(.yellow)
                            Picker("Choice", selection: $choice) { Text("One").tag(1) Text("Two").tag(2) }.pickerStyle(.navigationLink)
                            DatePicker("Date", selection: $date, in: Date(2026, 1, 1)..=Date(2026, 2, 1), displayedComponents: [.date])
                            Slider(value: $level, in: 0.0..=1.0, onEditingChanged: { |on| self.shown = on }) { Text("Level") } minimumValueLabel: { mark(2) }
                            Stepper("More", onIncrement: { self.choice += 1 }, onDecrement: { self.choice -= 1 })
                            Gauge(value: 0.5) { Text("Gauge") } currentValueLabel: { mark(3) }
                        } header: { mark(4) } footer: { mark(5) }
                        NavigationLink("Go", value: 5)
                    }
                    .navigationDestination(for: i32) { |n| mark(n as usize) }
                    .navigationDestination(isPresented: $shown) { mark(6) }
                    .sheet(isPresented: $shown, onDismiss: { self.log.update(|l| l.push("gone".into())) }) {
                        mark(7).presentationDetents([.fraction(0.3), .height(200), .large]).presentationDragIndicator(.hidden)
                    }
                    .toolbar { EditButton() }
                }
            }
        }
    }
    let mut app = App::new(Everything);
    assert!((1..=5).all(|i| app.shows(i)));
}
