//! Lists and lazy containers build what is near the visible area, and nothing
//! on screen jumps while they learn how tall their rows are.

use rustui::Snapshot;
use rustui::geometry::{Point, Rect, Vec2};
use rustui::host::{Host, NextFrame};
use rustui::prelude::*;
use rustui::scene::DrawOp;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

thread_local! {
    static TIME: Cell<f64> = const { Cell::new(0.0) };
    static BUILT: RefCell<Vec<usize>> = RefCell::default();
}
fn tick() -> f64 {
    TIME.set(TIME.get() + 1.0 / 60.0);
    TIME.get()
}
fn built() -> Vec<usize> {
    BUILT.take()
}
fn settle(h: &mut Host) {
    for _ in 0..600 {
        if h.frame(tick()).1 != NextFrame::Now {
            return;
        }
    }
    panic!("the app never came to rest");
}
fn show<V: View>(root: impl Fn() -> V + 'static) -> Host {
    let mut h = Snapshot::default().host(root);
    settle(&mut h);
    h
}
fn wheel(h: &mut Host, by: f64) {
    h.wheel(Point::new(200.0, 400.0), Vec2::new(0.0, -by), tick());
}
fn tap(h: &mut Host, at: Point) {
    h.pointer_down(at, tick());
    h.pointer_up(at, tick());
}

/// Colours that encode the number of a row, so that the picture tells which
/// rows are where.
fn color(n: usize) -> Color {
    Color::rgb(0.001 + n as f32 / 4096.0, 0.25, 0.5)
}
fn rows(h: &mut Host) -> Vec<(usize, Rect)> {
    let ops = &h.frame(tick()).0.ops;
    let row = |op: &DrawOp| match op {
        DrawOp::FillRect { rect, color, transform } if color[1] == 0.25 && color[2] == 0.5 => {
            Some((((f64::from(color[0]) - 0.001) * 4096.0).round() as usize, transform.transform_rect_bbox(*rect)))
        }
        _ => None,
    };
    let mut rows: Vec<(usize, Rect)> = ops.iter().filter_map(row).collect();
    rows.sort_by_key(|r| r.0);
    rows
}
/// Rows are complete, in order and without gaps over the whole visible area.
#[track_caller]
fn check(rows: &[(usize, Rect)], count: usize, spacing: f64, height: impl Fn(usize) -> f64) {
    assert!(!rows.is_empty(), "nothing is visible");
    for (i, r) in rows {
        assert!((r.height() - height(*i)).abs() < 1e-6, "row {i} is {} tall", r.height());
    }
    for w in rows.windows(2) {
        assert_eq!(w[1].0, w[0].0 + 1, "a row is missing");
        assert!((w[1].1.y0 - w[0].1.y1 - spacing).abs() < 1e-6, "rows {} and {} do not meet", w[0].0, w[1].0);
    }
    let (first, last) = (rows[0], rows[rows.len() - 1]);
    assert!(first.0 == 0 || first.1.y0 <= 62.0, "the top is empty");
    assert!(last.0 + 1 == count || last.1.y1 >= 840.0, "the bottom is empty: {last:?}");
}

/// Anything between 20 and 140 points.
fn uneven(i: usize) -> f64 {
    20.0 + (i * 7919 % 121) as f64
}
fn uneven_stack(count: usize) -> impl View {
    ui! {
        ScrollView {
            LazyVStack(spacing: 6) {
                ForEach(0..count) { |i|
                    { BUILT.with_borrow_mut(|b| b.push(i)); color(i) }.frame(height: uneven(i))
                }
            }
        }
    }
}

#[test]
fn rows_of_any_height_are_built_as_they_come_into_view() {
    let mut h = show(|| uneven_stack(3000));
    assert!(built().len() < 60);
    check(&rows(&mut h), 3000, 6.0, uneven);
    // Down in small steps: no row is built twice, and few at a time.
    let mut all = Vec::new();
    for _ in 0..200 {
        let before = rows(&mut h);
        wheel(&mut h, 37.0);
        let after = rows(&mut h);
        check(&after, 3000, 6.0, uneven);
        let (id, was) = before[before.len() / 2];
        let is = after.iter().find(|r| r.0 == id).expect("a row in the middle stays visible").1;
        assert!((was.y0 - is.y0 - 37.0).abs() < 1e-6, "scrolled by {}", was.y0 - is.y0);
        let new = built();
        assert!(new.len() < 40);
        all.extend(new);
    }
    let count = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), count, "scrolling does not run rows again");
}

#[test]
fn nothing_jumps_on_the_way_up_through_rows_never_seen() {
    let mut h = show(|| uneven_stack(3000));
    // Far down at once, so that everything above is an estimate.
    wheel(&mut h, 60_000.0);
    settle(&mut h);
    built();
    let mut reached = usize::MAX;
    for _ in 0..4000 {
        let before = rows(&mut h);
        check(&before, 3000, 6.0, uneven);
        reached = before[0].0;
        if reached == 0 && before[0].1.y0 >= 62.0 - 1e-6 {
            break;
        }
        wheel(&mut h, -53.0);
        let after = rows(&mut h);
        let (id, was) = before[0];
        let is = after.iter().find(|r| r.0 == id).expect("the first row moves down").1;
        // The last step stops at the top.
        let moved = is.y0 - was.y0;
        assert!((moved - 53.0).abs() < 1e-6 || after[0].0 == 0 && moved <= 53.0, "moved by {moved} at row {id}");
    }
    assert_eq!(reached, 0, "the first row can be reached");
}

#[test]
fn the_end_can_be_reached_and_is_the_end() {
    let mut h = show(|| uneven_stack(500));
    for _ in 0..200 {
        wheel(&mut h, 700.0);
        check(&rows(&mut h), 500, 6.0, uneven);
    }
    settle(&mut h);
    let (last, frame) = *rows(&mut h).last().unwrap();
    assert_eq!((last, frame.y1.round()), (499, 840.0));
}

#[test]
fn rows_change_size_and_the_rest_makes_room() {
    #[view]
    struct Grows {
        number: usize,
        #[state(50.0)]
        height: f64,
    }
    impl View for Grows {
        fn body(self) -> impl View {
            ui! { color(self.number).frame(height: self.height.get()).onTapGesture { self.height += 100.0 } }
        }
    }
    let mut h = show(|| ScrollView(LazyVStack(ForEach(0..1000, Grows)).spacing(0)));
    let third = rows(&mut h)[2].1;
    tap(&mut h, third.center());
    let after = rows(&mut h);
    check(&after, 1000, 0.0, |i| if i == 2 { 150.0 } else { 50.0 });
    // Its state is still there after it was out of sight.
    wheel(&mut h, 20_000.0);
    settle(&mut h);
    assert!(rows(&mut h)[0].0 > 300);
    wheel(&mut h, -30_000.0);
    settle(&mut h);
    check(&rows(&mut h), 1000, 0.0, |i| if i == 2 { 150.0 } else { 50.0 });
}

#[test]
fn state_goes_with_the_item_and_ends_with_it() {
    #[derive(Clone)]
    struct Alive(Rc<Cell<i32>>);
    impl Alive {
        fn new(count: &Rc<Cell<i32>>) -> Self {
            count.set(count.get() + 1);
            Alive(count.clone())
        }
    }
    impl Drop for Alive {
        fn drop(&mut self) {
            self.0.set(self.0.get() - 1);
        }
    }
    #[view]
    struct Holds {
        number: usize,
        count: Rc<Cell<i32>>,
        #[state(Some(Alive::new(&count)))]
        token: Option<Alive>,
    }
    impl View for Holds {
        fn body(self) -> impl View {
            color(self.number).frame(Frame::new().height(if self.token.with(Option::is_some) { 60.0 } else { 0.0 }))
        }
    }
    let (count, items) = (Rc::new(Cell::new(0)), State::new((0..200).collect::<Vec<usize>>()));
    let c = count.clone();
    let mut h = show(move || {
        let c = c.clone();
        ScrollView(LazyVStack(ForEach(items.get(), move |i| Holds(i, c.clone()))))
    });
    let visible = count.get();
    wheel(&mut h, 3000.0);
    settle(&mut h);
    assert!(count.get() > visible, "rows out of sight keep their state");
    items.update(|i| i.retain(|i| *i >= 190));
    settle(&mut h);
    assert!(count.get() <= 10, "{} rows still hold state", count.get());
    items.update(Vec::clear);
    settle(&mut h);
    assert_eq!(count.get(), 0);
}

#[test]
fn items_come_and_go() {
    let items = State::new((0..300).collect::<Vec<usize>>());
    let mut h = show(move || {
        ui! {
            ScrollView {
                LazyVStack(spacing: 2) {
                    if items.with(Vec::is_empty) { Text("Nothing here") }
                    ForEach(items.get()) { |i| { BUILT.with_borrow_mut(|b| b.push(i)); color(i) }.frame(height: uneven(i)) }
                }
            }
        }
    });
    let visible = |h: &mut Host| rows(h).iter().map(|r| r.0).collect::<Vec<_>>();
    items.update(|i| i.insert(0, 1000));
    settle(&mut h);
    assert_eq!(visible(&mut h)[..2], [0, 1]);
    assert_eq!(rows(&mut h).last().unwrap().0, 1000, "a new item appears at the top");
    items.update(|i| i.retain(|i| i % 2 == 1));
    settle(&mut h);
    assert_eq!(visible(&mut h)[..3], [1, 3, 5]);
    items.update(Vec::clear);
    settle(&mut h);
    assert!(visible(&mut h).is_empty());
    items.set((5..9).collect::<Vec<usize>>());
    settle(&mut h);
    assert_eq!(visible(&mut h), [5, 6, 7, 8]);
}

#[test]
fn lists_take_sections_apart() {
    let mut h = show(|| {
        ui! {
            List {
                color(0).frame(height: 30)
                Section("First") { ForEach(1..1000) { |i| { BUILT.with_borrow_mut(|b| b.push(i)); color(i) }.frame(height: 30) } }
                Section("Second", footer: "The end") { color(1000).frame(height: 30) color(1001).frame(height: 30) }
            }
        }
    });
    assert!(built().len() < 40);
    let top = rows(&mut h);
    // 35 above, then 60 for the row itself, then 17.67 and the 42.33 of the header.
    assert_eq!((top[0].1.y0.round(), top[1].1.y0.round()), (62.0 + 35.0 + 15.0, 62.0 + 35.0 + 60.0 + 60.0 + 15.0));
    for _ in 0..80 {
        wheel(&mut h, 1000.0);
        h.frame(tick());
    }
    settle(&mut h);
    let end = rows(&mut h);
    let [.., (999, a), (1000, b), (1001, c)] = end[..] else { panic!("{end:?}") };
    assert_eq!(((b.y0 - a.y0).round(), (c.y0 - b.y0).round()), (120.0, 60.0));
}

#[test]
fn grids_and_horizontal_stacks_are_lazy_too() {
    let mut h = show(|| {
        ui! {
            ScrollView {
                LazyVGrid(columns: [GridItem::Adaptive(90.0)], spacing: 4) {
                    ForEach(0..4000) { |i| { BUILT.with_borrow_mut(|b| b.push(i)); color(i) }.frame(height: 40.0 + (i % 3) as f64) }
                }
            }
        }
    });
    let new = built().len();
    assert!((60..300).contains(&new), "built {new}");
    wheel(&mut h, 9000.0);
    settle(&mut h);
    let cells = rows(&mut h);
    // Four columns, whose cells share the height of the tallest.
    let line: Vec<f64> = cells.iter().filter(|c| c.0 / 4 == cells[8].0 / 4).map(|c| c.1.x0.round()).collect();
    assert_eq!(line, [0.0, 102.0, 203.0, 305.0].map(|x: f64| x));
    built();

    let mut h = show(|| {
        ui! {
            VStack {
                ScrollView(.horizontal) {
                    LazyHStack(spacing: 10) {
                        ForEach(0..2000) { |i| { BUILT.with_borrow_mut(|b| b.push(i)); color(i) }.frame(width: uneven(i), height: 50) }
                    }
                }
                Text("Below")
            }
        }
    });
    assert!(built().len() < 60);
    let all = rows(&mut h);
    assert!(all.windows(2).all(|w| (w[1].1.x0 - w[0].1.x1 - 10.0).abs() < 1e-6));
    assert!(all.iter().all(|r| r.1.height() == 50.0), "the stack is as tall as its tallest view");
    h.wheel(all[0].1.center(), Vec2::new(-30_000.0, 0.0), tick());
    settle(&mut h);
    assert!(rows(&mut h)[0].0 > 200);
}

#[test]
fn only_real_insertions_and_removals_fade() {
    let items = State::new((0..100).collect::<Vec<usize>>());
    let mut h = show(move || List(ForEach(items.get(), |i| color(i).frame(Frame::new().height(24)))));
    let faded = |h: &mut Host| h.frame(tick()).0.ops.iter().filter(|op| matches!(op, DrawOp::PushOpacity(a) if *a < 1.0)).count();
    with_animation(Animation::linear(1.0), || items.update(|i| i.insert(1, 500)));
    assert_eq!(faded(&mut h), 1);
    (0..70).for_each(|_| _ = h.frame(tick()));
    with_animation(Animation::linear(1.0), || items.update(|i| _ = i.remove(1)));
    h.frame(tick());
    assert_eq!(faded(&mut h), 1, "rows that move into view do not fade");
    (0..70).for_each(|_| _ = h.frame(tick()));
    assert_eq!(faded(&mut h), 0);
}

#[test]
fn a_chat_starts_at_its_end_and_stays_there() {
    let items = State::new((0..2000).collect::<Vec<usize>>());
    let list = move || {
        let rows = ForEach(items.get(), |i| color(i).frame(Frame::new().height(uneven(i))));
        ScrollView(LazyVStack(rows).spacing(0)).default_scroll_anchor(Alignment::BOTTOM).ignores_safe_area()
    };
    let mut h = show(list);
    let bottom = |h: &mut Host| rows(h).last().map(|r| (r.0, r.1.y1.round())).unwrap();
    let end = bottom(&mut h);
    assert_eq!(end.0, 1999, "the last row is there at once");

    // More at the end moves the rest up, also in an animation.
    items.update(|i| i.push(2000));
    settle(&mut h);
    assert_eq!(bottom(&mut h), (2000, end.1));
    let before = rows(&mut h).iter().find(|r| r.0 == 1999).unwrap().1.y0;
    with_animation(Animation::linear(1.0), || items.update(|i| i.push(2001)));
    h.frame(tick());
    let on_the_way = rows(&mut h).iter().find(|r| r.0 == 1999).unwrap().1.y0;
    assert!(on_the_way > before - uneven(2001) * 0.5, "it does not jump: {before} to {on_the_way}");
    settle(&mut h);
    assert_eq!(bottom(&mut h), (2001, end.1));

    // So does the keyboard.
    h.set_keyboard_height(300.0);
    settle(&mut h);
    let raised = bottom(&mut h);
    assert_eq!(raised.0, 2001);
    h.set_keyboard_height(0.0);
    settle(&mut h);

    // Whoever reads further up is left alone.
    wheel(&mut h, -900.0);
    settle(&mut h);
    let reading = rows(&mut h);
    items.update(|i| i.push(2002));
    settle(&mut h);
    assert_eq!(rows(&mut h), reading);
}

#[test]
fn short_content_goes_to_the_anchor_too() {
    let list = || ScrollView(color(1).frame(Frame::new().height(100))).default_scroll_anchor(Alignment::BOTTOM);
    let mut h = show(list);
    let (at, height) = (rows(&mut h)[0].1, Snapshot::default().size.height);
    assert!(at.y1 > height - 50.0, "{at:?}");
}
