//! Behaviour of the whole pipeline, checked against what SwiftUI does.

use crate::Dismiss;
use crate::animation::Animation;
use crate::editing::{EditCommand, Editor, Motion, TextEvent};
use crate::element::BindCx;
use crate::geometry::*;
use crate::host::{Host, NextFrame};
use crate::scene::{DrawOp, GlassLayer};
use crate::state::{self, Binding, Environment, State, with_animation};
use crate::style::*;
use crate::view::*;
use crate::views::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const W: f64 = 300.0;
const H: f64 = 600.0;

fn host_with<V: View>(insets: Insets, root: impl Fn() -> V + 'static) -> Host {
    let mut h = Host::new(root);
    h.resize(Size::new(W, H), insets);
    h.frame(0.0);
    h
}
fn host<V: View>(root: impl Fn() -> V + 'static) -> Host {
    host_with(Insets::ZERO, root)
}

/// Window frames of the leaves that draw something, in tree order.
fn leaves(h: &Host) -> Vec<Rect> {
    let mut out = Vec::new();
    h.tree().walk(Vec2::ZERO, &mut |n, r| {
        if n.children.is_empty() && n.el.is_opaque() {
            out.push(r);
        }
    });
    out
}
fn layout<V: View>(root: impl Fn() -> V + 'static) -> Vec<Rect> {
    leaves(&host(root))
}
#[track_caller]
fn expect(actual: Rect, x: f64, y: f64, w: f64, h: f64) {
    let wanted = Rect::new(x, y, x + w, y + h);
    let d = [actual.x0 - wanted.x0, actual.y0 - wanted.y0, actual.x1 - wanted.x1, actual.y1 - wanted.y1];
    assert!(d.iter().all(|v| v.abs() < 0.01), "got {actual:?}, expected {wanted:?}");
}
fn fixed(w: f64, h: f64) -> impl View {
    Rectangle().frame(Frame::new().width(w).height(h))
}
fn tap(h: &mut Host, x: f64, y: f64, t: f64) {
    h.pointer_down(Point::new(x, y), t);
    h.pointer_up(Point::new(x, y), t + 0.05);
    h.frame(t + 0.05);
}

// Layout

#[test]
fn views_are_centered_in_the_safe_area() {
    let h = host_with(Insets::new(0.0, 60.0, 0.0, 40.0), || fixed(100.0, 50.0));
    expect(leaves(&h)[0], 100.0, 60.0 + 225.0, 100.0, 50.0);
}

#[test]
fn stacks_space_children_by_eight_points() {
    let l = layout(|| VStack((fixed(100.0, 20.0), fixed(40.0, 20.0))));
    expect(l[0], 100.0, 276.0, 100.0, 20.0);
    expect(l[1], 130.0, 304.0, 40.0, 20.0);
}

#[test]
fn stack_alignment_positions_the_cross_axis() {
    let l = layout(|| VStack((fixed(100.0, 20.0), fixed(40.0, 20.0))).alignment(HorizontalAlignment::LEADING).spacing(0));
    assert_eq!(l[0].x0, l[1].x0);
    let l = layout(|| HStack((fixed(10.0, 50.0), fixed(10.0, 20.0))).alignment(VerticalAlignment::BOTTOM));
    assert_eq!(l[0].y1, l[1].y1);
}

#[test]
fn a_spacer_pushes_siblings_apart_without_extra_spacing() {
    let l = layout(|| HStack((fixed(50.0, 20.0), Spacer(), fixed(50.0, 20.0))));
    expect(l[0], 0.0, 290.0, 50.0, 20.0);
    expect(l[1], 250.0, 290.0, 50.0, 20.0);
}

/// In pixels of a screen with three to a point, which is what was measured.
fn pixels(points: f64) -> f64 {
    (points * 3.0 * 100.0).round() / 100.0
}

#[test]
fn text_beside_a_spacer_uses_the_whole_row_before_wrapping() {
    let l = layout(|| HStack((Text("Parents propose, children choose"), Spacer())));
    assert_eq!(pixels(l[0].height()), 67.0);
}

#[test]
fn smooth_corners_match_the_requested_radius() {
    let path = RoundedRectangle(20).path(Rect::new(0.0, 0.0, 200.0, 100.0));
    // On the diagonal a circle of radius 20 is 5.86 points from each side.
    assert!(!path.contains(Point::new(5.4, 5.4)) && path.contains(Point::new(6.4, 6.4)));
}

#[test]
fn flexible_children_share_what_fixed_ones_leave() {
    let l = layout(|| HStack((Rectangle(), fixed(60.0, 10.0), Rectangle())).spacing(0));
    assert_eq!((l[0].width(), l[1].width(), l[2].width()), (120.0, 60.0, 120.0));
}

#[test]
fn a_limited_child_gives_its_unused_share_to_the_others() {
    let l = layout(|| HStack((Rectangle().frame(Frame::new().max_width(40)), Rectangle(), Rectangle())).spacing(0));
    assert_eq!((l[0].width(), l[1].width(), l[2].width()), (40.0, 130.0, 130.0));
}

#[test]
fn layout_priority_chooses_first() {
    let l = layout(|| HStack((Rectangle().frame(Frame::new().min_width(30)), Rectangle().layout_priority(1))).spacing(0));
    assert_eq!((l[0].width(), l[1].width()), (30.0, 270.0));
}

#[test]
fn modifier_order_matters() {
    // Padding inside the background grows it; padding outside does not.
    let inner = layout(|| fixed(50.0, 50.0).padding(10).background(Rectangle()));
    let outer = layout(|| fixed(50.0, 50.0).background(Rectangle()).padding(10));
    assert_eq!((inner[1].width(), outer[1].width()), (70.0, 50.0));
}

#[test]
fn frames_align_their_content() {
    let l = layout(|| fixed(20.0, 20.0).frame(Frame::new().max_width(f64::INFINITY).height(100).alignment(Alignment::BOTTOM_TRAILING)));
    expect(l[0], 280.0, 330.0, 20.0, 20.0);
}

#[test]
fn a_minimum_holds_when_nothing_is_offered() {
    let l = layout(|| ScrollView(fixed(20.0, 20.0).frame(Frame::new().min_height(44)).background(Rectangle())));
    assert_eq!(l[1].height(), 44.0);
}

#[test]
fn overlay_does_not_affect_the_size_of_what_it_covers() {
    let l = layout(|| VStack((fixed(50.0, 50.0).overlay(fixed(200.0, 200.0)), fixed(50.0, 50.0))).spacing(0));
    expect(l[0], 125.0, 250.0, 50.0, 50.0);
    expect(l[1], 50.0, 175.0, 200.0, 200.0);
    expect(l[2], 125.0, 300.0, 50.0, 50.0);
}

#[test]
fn aspect_ratio_fits_and_fills() {
    let l = layout(|| Rectangle().aspect_ratio(2.0, ContentMode::Fit));
    assert_eq!(l[0].size(), Size::new(300.0, 150.0));
    let l = layout(|| Rectangle().aspect_ratio(2.0, ContentMode::Fill));
    assert_eq!(l[0].size(), Size::new(1200.0, 600.0));
}

#[test]
fn backgrounds_extend_under_the_system_bars_but_views_do_not() {
    let insets = Insets::new(0.0, 60.0, 0.0, 40.0);
    let h = host_with(insets, || Color::RED);
    expect(leaves(&h)[0], 0.0, 60.0, W, 500.0);
    let h = host_with(insets, || Rectangle().background(Color::RED));
    expect(leaves(&h)[0], 0.0, 60.0, W, 500.0);
    expect(leaves(&h)[1], 0.0, 0.0, W, H);
    let h = host_with(insets, Rectangle);
    expect(leaves(&h)[0], 0.0, 60.0, W, 500.0);
    let h = host_with(insets, || Rectangle().ignores_safe_area());
    expect(leaves(&h)[0], 0.0, 0.0, W, H);
}

#[test]
fn text_wraps_truncates_and_keeps_its_line_height() {
    let long = "The quick brown fox jumps over the lazy dog and keeps running";
    let one = layout(|| Text("Short"))[0];
    assert_eq!(pixels(one.height()), 67.0);
    let wrapped = layout(move || Text(long))[0];
    assert!(wrapped.height() >= 44.0 && wrapped.width() <= W);
    let limited = layout(move || Text(long).line_limit(1))[0];
    assert_eq!(pixels(limited.height()), 67.0);
    assert!(limited.width() <= W);
}

#[test]
fn text_reproposed_its_own_size_does_not_rewrap() {
    for s in ["Xin chào", "Tiếng Việt có dấu", "iiiiWWWW", "a b c d e f g"] {
        let l = layout(move || HStack((Text(s), fixed(1.0, 1.0))));
        assert_eq!(pixels(l[0].height()), 67.0, "{s}");
    }
}

#[test]
fn baselines_line_up() {
    let l = layout(|| HStack((Text("Big").font(Font::LARGE_TITLE), Text("small"))).alignment(VerticalAlignment::FIRST_TEXT_BASELINE));
    let gap = l[1].y0 - l[0].y0;
    assert!((10.0..25.0).contains(&gap), "{gap}");
}

#[test]
fn grids_fill_rows() {
    let l = layout(|| LazyVGrid([GridItem::Flexible, GridItem::Flexible], ForEach(0..3, |_| Rectangle().frame(Frame::new().height(40)))).spacing(10));
    assert_eq!(l[0].width(), 145.0);
    assert_eq!((l[1].x0, l[2].y0 - l[0].y0), (155.0, 50.0));
}

#[test]
fn geometry_reader_sees_its_own_size() {
    let l = layout(|| GeometryReader(|g| Rectangle().frame(Frame::new().width(g.size.width / 3.0).height(g.size.height / 2.0))));
    expect(l[0], 0.0, 0.0, 100.0, 300.0);
}

// Identity and state

#[derive(Clone)]
struct Counter {
    count: State<i32>,
    log: Rc<RefCell<Vec<i32>>>,
}
impl Counter {
    fn new(log: &Rc<RefCell<Vec<i32>>>) -> Self {
        Counter { count: State::new(0), log: log.clone() }
    }
}
impl Dynamic for Counter {
    fn bind(&mut self, cx: &mut BindCx) {
        cx.state(&mut self.count);
    }
}
impl View for Counter {
    fn body(self) -> impl View {
        self.log.borrow_mut().push(self.count.get());
        let mut count = self.count;
        fixed(100.0, 100.0).on_tap_gesture(move || count += 1)
    }
}

#[test]
fn state_survives_rebuilds() {
    let log = Rc::default();
    let l = Rc::clone(&log);
    let mut h = host(move || Counter::new(&l));
    tap(&mut h, 150.0, 300.0, 1.0);
    tap(&mut h, 150.0, 300.0, 2.0);
    assert_eq!(*log.borrow(), [0, 1, 2]);
}

#[test]
fn leaving_the_tree_resets_state_and_frees_it() {
    let (log, shown) = (Rc::default(), State::new(true));
    let l = Rc::clone(&log);
    let before = state::live_slots();
    let mut h = host(move || VStack((shown.get().then(|| Counter::new(&l)), fixed(10.0, 10.0))));
    tap(&mut h, 150.0, 290.0, 1.0);
    shown.set(false);
    h.frame(2.0);
    assert_eq!(state::live_slots(), before, "state of removed views must be released");
    shown.set(true);
    h.frame(3.0);
    assert_eq!(*log.borrow(), [0, 1, 0]);
}

#[test]
fn for_each_state_follows_the_item_not_the_index() {
    #[derive(Clone)]
    struct Row(i32, State<i32>, Rc<RefCell<Vec<(i32, i32)>>>);
    impl Dynamic for Row {
        fn bind(&mut self, cx: &mut BindCx) {
            cx.state(&mut self.1);
        }
    }
    impl View for Row {
        fn body(self) -> impl View {
            self.2.borrow_mut().push((self.0, self.1.get()));
            fixed(100.0, 40.0)
        }
    }
    let items = State::new(vec![1, 2, 3]);
    let log: Rc<RefCell<Vec<(i32, i32)>>> = Rc::default();
    let l = log.clone();
    let mut h = host(move || {
        let l = l.clone();
        VStack(ForEach(items.get(), move |i| Row(i, State::new(i * 10), l.clone())))
    });
    log.borrow_mut().clear();
    items.set(vec![3, 1]);
    h.frame(1.0);
    assert_eq!(*log.borrow(), [(3, 30), (1, 10)]);
}

#[test]
fn a_new_id_means_a_new_view() {
    let (log, key) = (Rc::default(), State::new(0));
    let l = Rc::clone(&log);
    let mut h = host(move || Counter::new(&l).id(key.get()));
    tap(&mut h, 150.0, 300.0, 1.0);
    key.set(1);
    h.frame(2.0);
    assert_eq!(*log.borrow(), [0, 1, 0]);
}

#[test]
fn bindings_write_through_to_their_source() {
    let s = State::new((1, "a".to_string()));
    let name: Binding<String> = s.binding().project(|v| v.1.clone(), |v, n| v.1 = n);
    name.set("b");
    assert_eq!(s.get(), (1, "b".to_string()));
}

#[test]
fn state_written_after_its_view_is_gone_is_ignored() {
    let kept = Rc::new(Cell::new(None));
    let (k, shown) = (kept.clone(), State::new(true));
    let mut h = host(move || {
        let k = k.clone();
        shown.get().then(move || {
            #[derive(Clone)]
            struct V(State<i32>, Rc<Cell<Option<State<i32>>>>);
            impl Dynamic for V {
                fn bind(&mut self, cx: &mut BindCx) {
                    cx.state(&mut self.0);
                }
            }
            impl View for V {
                fn body(self) -> impl View {
                    self.1.set(Some(self.0));
                    fixed(1.0, 1.0)
                }
            }
            V(State::new(0), k)
        })
    });
    shown.set(false);
    h.frame(1.0);
    let s = kept.get().unwrap();
    assert!(!s.is_alive());
    s.set(5);
}

#[test]
fn environment_values_reach_descendants() {
    #[derive(Clone)]
    struct Reader(Environment<u32>, Rc<Cell<u32>>);
    impl Dynamic for Reader {
        fn bind(&mut self, cx: &mut BindCx) {
            cx.environment(&mut self.0);
        }
    }
    impl View for Reader {
        fn body(self) -> impl View {
            self.1.set(*self.0);
        }
    }
    let seen = Rc::new(Cell::new(0));
    let s = seen.clone();
    host(move || VStack(Reader(Environment::default(), s.clone())).environment(7u32));
    assert_eq!(seen.get(), 7);
}

#[test]
fn lifecycle_callbacks_run_once() {
    let (shown, log) = (State::new(true), Rc::new(RefCell::new(Vec::new())));
    let l = log.clone();
    let mut h = host(move || {
        let (a, b) = (l.clone(), l.clone());
        shown.get().then(|| fixed(1.0, 1.0).on_appear(move || a.borrow_mut().push("appear")).on_disappear(move || b.borrow_mut().push("disappear")))
    });
    state::invalidate();
    h.frame(1.0);
    shown.set(false);
    h.frame(2.0);
    assert_eq!(*log.borrow(), ["appear", "disappear"]);
}

#[test]
fn on_change_reports_old_and_new() {
    let (s, log) = (State::new(1), Rc::new(RefCell::new(Vec::new())));
    let l = log.clone();
    let mut h = host(move || {
        let l = l.clone();
        fixed(1.0, 1.0).on_change(s.get(), move |a, b| l.borrow_mut().push((a, b)))
    });
    s.set(2);
    h.frame(1.0);
    state::invalidate();
    h.frame(2.0);
    assert_eq!(*log.borrow(), [(1, 2)]);
}

// Input

#[test]
fn buttons_fire_on_release_inside_and_not_after_dragging_off() {
    let hits = State::new(0);
    let mut h = host(move || Button(fixed(100.0, 50.0), move || _ = hits.update(|v| *v += 1)));
    tap(&mut h, 150.0, 300.0, 1.0);
    assert_eq!(hits.get(), 1);
    h.pointer_down(Point::new(150.0, 300.0), 2.0);
    h.pointer_move(Point::new(150.0, 380.0), 2.1);
    h.pointer_up(Point::new(150.0, 380.0), 2.2);
    assert_eq!(hits.get(), 1);
}

#[test]
fn disabled_views_ignore_touches() {
    let hits = State::new(0);
    let mut h = host(move || Button(fixed(100.0, 50.0), move || _ = hits.update(|v| *v += 1)).disabled(true));
    tap(&mut h, 150.0, 300.0, 1.0);
    assert_eq!(hits.get(), 0);
}

#[test]
fn the_front_view_gets_the_touch() {
    let log = State::new(Vec::new());
    let layer = move |n: i32| Rectangle().on_tap_gesture(move || _ = log.update(|l| l.push(n)));
    let mut h = host(move || ZStack((layer(1), layer(2))));
    tap(&mut h, 150.0, 300.0, 1.0);
    assert_eq!(log.get(), [2]);
}

#[test]
fn touches_follow_transforms() {
    let hits = State::new(0);
    let mut h = host(move || fixed(20.0, 20.0).on_tap_gesture(move || _ = hits.update(|v| *v += 1)).offset(100, 0).scale_effect(1.0));
    tap(&mut h, 150.0, 300.0, 1.0);
    assert_eq!(hits.get(), 0);
    tap(&mut h, 250.0, 300.0, 2.0);
    assert_eq!(hits.get(), 1);
}

#[test]
fn long_press_replaces_the_tap() {
    let log = State::new(Vec::new());
    let mut h = host(move || {
        fixed(100.0, 100.0).on_long_press_gesture(move || _ = log.update(|l| l.push("long"))).on_tap_gesture(move || _ = log.update(|l| l.push("tap")))
    });
    h.pointer_down(Point::new(150.0, 300.0), 1.0);
    let (_, next) = h.frame(1.0);
    assert!(matches!(next, NextFrame::Now | NextFrame::At(_)), "the host must ask to be woken for the long press");
    h.frame(1.6);
    h.pointer_up(Point::new(150.0, 300.0), 1.7);
    tap(&mut h, 150.0, 300.0, 2.0);
    assert_eq!(log.get(), ["long", "tap"]);
}

#[test]
fn dragging_a_scroll_view_scrolls_instead_of_tapping() {
    let hits = State::new(0);
    let mut h = host(move || ScrollView(ForEach(0..50, move |_| Button(Rectangle().frame(Frame::new().height(40)), move || _ = hits.update(|v| *v += 1)))));
    let top = leaves(&h)[0].y0;
    h.pointer_down(Point::new(150.0, 400.0), 1.0);
    for i in 1..=10 {
        h.pointer_move(Point::new(150.0, 400.0 - 20.0 * i as f64), 1.0 + 0.016 * i as f64);
    }
    h.pointer_up(Point::new(150.0, 200.0), 1.2);
    h.frame(1.2);
    assert_eq!(hits.get(), 0);
    let moved = top - leaves(&h)[0].y0;
    assert!((189.0..=191.0).contains(&moved), "scrolled by {moved}");
    let mut t = 1.2;
    while h.frame(t).1 == NextFrame::Now {
        t += 1.0 / 60.0;
        assert!(t < 12.0, "momentum must end");
    }
    assert!(top - leaves(&h)[0].y0 > moved + 50.0, "a flick keeps going");
}

#[test]
fn toggles_and_sliders_edit_their_bindings() {
    let (on, value) = (State::new(false), State::new(0.0_f64));
    let mut h = host(move || VStack((Toggle("Wi-Fi", on), Slider(value, 0.0..=10.0))).spacing(0));
    tap(&mut h, 275.0, 285.0, 1.0);
    assert!(on.get());
    // Half of the 300 points the 37 point thumb does not take up.
    let (y, half) = (315.0, 131.5);
    h.pointer_down(Point::new(18.0, y), 2.0);
    h.pointer_move(Point::new(18.0 + half, y), 2.1);
    h.pointer_up(Point::new(18.0 + half, y), 2.2);
    assert!((value.get() - 5.0).abs() < 0.01, "{}", value.get());
}

#[test]
fn a_toggle_follows_the_finger_and_decides_when_it_lifts() {
    let on = State::new(false);
    let mut h = host(move || Toggle("Wi-Fi", on));
    let drag = |h: &mut Host, by: f64, t: f64| {
        h.pointer_down(Point::new(255.0, 300.0), t);
        h.pointer_move(Point::new(255.0 + by / 2.0, 300.0), t + 0.05);
        h.pointer_move(Point::new(255.0 + by, 300.0), t + 0.1);
        h.frame(t + 0.1);
        h.frame(t + 0.6);
    };
    drag(&mut h, 15.0, 1.0);
    // The lens is centred between the ends: 239 + 2 + 15 + half of 37.
    let lens = lenses(&mut h, 1.6)[0].rect.center().x;
    assert!((lens - 35.5).abs() < 0.5, "{lens}");
    assert!(!on.get());
    h.pointer_up(Point::new(270.0, 300.0), 1.7);
    assert!(on.get());
    h.frame(1.8);
    drag(&mut h, -5.0, 3.0);
    h.pointer_up(Point::new(250.0, 300.0), 3.7);
    assert!(on.get(), "too short a drag changes nothing");
    let mut t = 3.7;
    while h.frame(t).1 == NextFrame::Now {
        t += 1.0 / 60.0;
        assert!(t < 8.0, "the knob must settle");
    }
    assert!(lenses(&mut h, t).is_empty(), "at rest the knob is not glass");
}

#[test]
fn scrolling_lets_go_of_the_glass_under_the_finger() {
    let mut h = host(|| {
        ScrollView(VStack((Text("A").padding(20.0).glass_effect(Glass::REGULAR.interactive(), Capsule()), Rectangle().frame(Frame::new().height(2000)))))
    });
    let scale = |h: &mut Host, t: f64| glass(h, t)[0].shapes[0].transform.as_coeffs()[0];
    h.pointer_down(Point::new(150.0, 30.0), 1.0);
    h.pointer_move(Point::new(150.0, 15.0), 1.1);
    h.pointer_move(Point::new(150.0, 10.0), 1.2);
    h.frame(1.2);
    let mut t = 1.2;
    while t < 4.0 {
        t += 1.0 / 60.0;
        h.frame(t);
    }
    assert_eq!(scale(&mut h, t), 1.0);
}

#[test]
fn text_fields_edit_at_the_caret() {
    let text = State::new("Hà Nội".to_string());
    let mut h = host(move || TextField("Name", text));
    assert!(!h.wants_keyboard());
    tap(&mut h, 280.0, 300.0, 1.0);
    assert!(h.wants_keyboard());
    let mut send = |e| {
        h.text_event(e, 2.0);
        h.frame(2.0);
    };
    send(TextEvent::Delete(Motion::Left));
    send(TextEvent::Insert("ộị".into()));
    send(TextEvent::Move(Motion::Left));
    send(TextEvent::Delete(Motion::Left));
    send(TextEvent::Move(Motion::LineStart));
    send(TextEvent::Insert("Ở ".into()));
    assert_eq!(text.get(), "Ở Hà Nộị");
    send(TextEvent::Submit);
    assert!(!h.wants_keyboard());
}

/// A field that has focus, with its editor.
fn typing(text: State<String>, field: impl Fn(TextField) -> TextField + 'static) -> (Host, Rc<Editor>) {
    let mut h = host(move || field(TextField("", text)));
    tap(&mut h, 280.0, 300.0, 1.0);
    let editor = h.focused_field().expect("a tap gives focus");
    (h, editor)
}
fn plain(f: TextField) -> TextField {
    f
}

#[test]
fn carets_and_deletion_go_by_what_readers_see_as_characters() {
    // A family joined from four people, a flag, and a decomposed letter.
    let text = State::new("a👨‍👩‍👧‍👦🇻🇳e\u{301}".to_string());
    let (_, e) = typing(text, plain);
    e.move_caret(Motion::Left, false);
    e.delete(Motion::Left);
    assert_eq!(text.get(), "a👨‍👩‍👧‍👦e\u{301}");
    e.move_caret(Motion::Left, false);
    assert_eq!(e.selection(), 1..1);
    e.delete(Motion::Right);
    assert_eq!(text.get(), "ae\u{301}");
    // A position inside a character is moved to its start.
    e.select(3..3);
    e.insert("b");
    assert_eq!(text.get(), "abe\u{301}");
}

#[test]
fn composed_text_replaces_itself_until_it_is_accepted() {
    let text = State::new("Xin ".to_string());
    let (_, e) = typing(text, plain);
    for s in ["n", "ni", "に"] {
        e.compose(s, s.len()..s.len());
        assert_eq!((text.get(), e.marked()), (format!("Xin {s}"), Some(4..4 + s.len())));
    }
    e.insert("日");
    assert_eq!((text.get(), e.marked(), e.selection()), ("Xin 日".into(), None, 7..7));
    e.compose("本", 0..3);
    assert_eq!(e.selection(), 7..10);
    e.finish_composing();
    assert_eq!((text.get(), e.marked()), ("Xin 日本".into(), None));
    // Composing is one step to undo, however many keys it took.
    e.perform(EditCommand::Undo);
    e.perform(EditCommand::Undo);
    assert_eq!(text.get(), "Xin ");
}

#[test]
fn undo_takes_back_runs_of_typing() {
    let text = State::new(String::new());
    let (_, e) = typing(text, plain);
    "Hello big".chars().for_each(|c| e.insert(&c.to_string()));
    e.delete(Motion::Left);
    e.delete(Motion::Left);
    assert_eq!(text.get(), "Hello b");
    let mut seen = Vec::new();
    while e.can(EditCommand::Undo) {
        e.perform(EditCommand::Undo);
        seen.push(text.get());
    }
    assert_eq!(seen, ["Hello big", "Hello ", ""]);
    e.perform(EditCommand::Redo);
    assert_eq!(text.get(), "Hello ");
    // What the app writes cannot be undone by the user.
    text.set("New");
    assert!(!e.can(EditCommand::Undo) && !e.can(EditCommand::Redo));
}

#[test]
fn cut_copy_and_paste_use_the_selection() {
    let text = State::new("one two three".to_string());
    let (_, e) = typing(text, plain);
    e.select(4..7);
    e.perform(EditCommand::Cut);
    assert_eq!(text.get(), "one  three");
    e.perform(EditCommand::SelectAll);
    e.perform(EditCommand::Copy);
    e.select(0..0);
    e.perform(EditCommand::Paste);
    assert_eq!(text.get(), "one  threeone  three");
    // One line stays one line.
    e.perform(EditCommand::SelectAll);
    e.insert("a\r\nb\u{7}");
    assert_eq!(text.get(), "a b");
}

#[test]
fn secure_fields_do_not_give_their_text_away() {
    let text = State::new("pä55".to_string());
    let mut h = host(move || SecureField("", text));
    tap(&mut h, 280.0, 300.0, 1.0);
    let e = h.focused_field().unwrap();
    e.perform(EditCommand::SelectAll);
    assert!(!e.can(EditCommand::Copy) && !e.can(EditCommand::Cut));
    // Bullets stand for characters, not bytes.
    let end = e.caret(5).x0 - e.caret(0).x0;
    assert!((e.caret(3).x0 - e.caret(0).x0 - end / 2.0).abs() < 0.01);
}

#[test]
fn motions_go_by_word_and_line() {
    let text = State::new("one two, three\nfour".to_string());
    let (_, e) = typing(text, |f| f.axis(Axis::Vertical));
    let go = |m, extend| {
        e.move_caret(m, extend);
        e.selection()
    };
    assert_eq!(go(Motion::Start, false), 0..0);
    assert_eq!(go(Motion::WordRight, false), 3..3);
    assert_eq!(go(Motion::WordRight, true), 3..7);
    // Leaves the selection at its end.
    assert_eq!(go(Motion::Right, false), 7..7);
    assert_eq!(go(Motion::LineEnd, false), 14..14);
    assert_eq!(go(Motion::Down, false), 19..19);
    // Goes back to the column it came from.
    assert_eq!(go(Motion::Up, false), 14..14);
    assert_eq!(go(Motion::LineStart, true), 0..14);
}

#[test]
fn taps_select_words_and_paragraphs() {
    let text = State::new("one two\nthree".to_string());
    let (mut h, e) = typing(text, |f| f.axis(Axis::Vertical));
    let at = e.caret(5).center();
    let mut select = |t: f64| {
        tap(&mut h, at.x, at.y, t);
        (e.selection(), e.menu().is_some())
    };
    assert_eq!(select(2.0), (5..5, false));
    assert_eq!(select(2.2), (4..7, true));
    assert_eq!(select(2.4), (0..7, true));
    // A tap on the selection hides the menu, and brings it back.
    assert_eq!(select(4.0), (0..7, false));
    assert_eq!(select(5.0), (0..7, true));
}

#[test]
fn handles_move_one_end_of_the_selection() {
    let text = State::new("one two three".to_string());
    let (mut h, e) = typing(text, plain);
    e.select(4..7);
    h.frame(2.0);
    // Handles hang below the end and above the start.
    let (from, to) = (e.caret(7).center() + Vec2::new(0.0, 18.0), e.caret(13).center());
    h.pointer_down(from, 3.0);
    h.pointer_move(from + Vec2::new(5.0, 0.0), 3.1);
    h.pointer_move(Point::new(to.x, from.y), 3.2);
    assert_eq!(e.selection(), 4..13);
    // Dragging past the other end keeps one character.
    h.pointer_move(Point::new(0.0, from.y), 3.3);
    assert_eq!(e.selection(), 4..5);
    h.pointer_up(Point::new(0.0, from.y), 3.4);
    h.frame(3.5);
    assert!(e.menu().is_some());
}

#[test]
fn holding_the_text_moves_the_caret_with_the_finger() {
    let text = State::new("one two three".to_string());
    let (mut h, e) = typing(text, plain);
    let loupe = |h: &mut Host, t: f64| h.frame(t).0.ops.iter().any(|op| matches!(op, DrawOp::Lens { .. }));
    let (a, b) = (e.caret(2).center(), e.caret(9).center());
    h.pointer_down(a, 3.0);
    h.frame(3.6);
    assert_eq!(e.selection(), 2..2);
    assert!(loupe(&mut h, 3.8));
    h.pointer_move(b, 4.0);
    assert_eq!(e.selection(), 9..9);
    h.pointer_up(b, 4.1);
    h.frame(4.2);
    assert!(!loupe(&mut h, 6.0));
}

#[test]
fn the_edit_menu_works_where_the_system_has_none() {
    let text = State::new("word".to_string());
    let (mut h, e) = typing(text, plain);
    e.perform(EditCommand::SelectAll);
    h.frame(2.0);
    h.frame(3.0);
    // Cut is the first item, above the text.
    let area = e.menu().unwrap();
    let cut = leaves(&h).into_iter().filter(|r| r.y1 < area.y0 && r.y0 > area.y0 - 70.0).min_by(|a, b| a.x0.total_cmp(&b.x0)).unwrap();
    tap(&mut h, cut.center().x, cut.center().y, 3.1);
    assert_eq!(text.get(), "");
    assert!(h.wants_keyboard(), "the menu leaves the keyboard alone");
}

#[test]
fn focus_state_follows_and_moves_the_focus() {
    let field = State::new(None::<u8>);
    let (a, b, log) = (State::new(String::new()), State::new(String::new()), State::new(0));
    let mut h = host(move || {
        let next = move || field.set(Some(2));
        VStack((TextField("", a).focused_equals(field, 1).on_submit(next), TextField("", b).focused_equals(field, 2)))
            .on_submit(move || log.update(|l| *l += 1).unwrap_or(()))
    });
    let focused = |h: &Host| h.focused_field().map(|e| e.caret(0).y0 < 300.0);
    field.set(Some(1));
    h.frame(1.0);
    assert_eq!(focused(&h), Some(true));
    // Return submits, and the action gives focus to the other field.
    h.text_event(TextEvent::Submit, 1.1);
    h.frame(1.2);
    assert_eq!((focused(&h), field.get(), log.get()), (Some(false), Some(2), 1));
    h.text_event(TextEvent::Tab { back: false }, 1.3);
    h.frame(1.4);
    assert_eq!((focused(&h), field.get()), (Some(true), Some(1)));
    // The state hears about focus lost in other ways.
    h.resign_focus();
    h.frame(1.5);
    assert_eq!(field.get(), None);
    field.set(Some(2));
    h.frame(1.6);
    field.set(None);
    h.frame(1.7);
    assert!(!h.wants_keyboard());
}

#[test]
fn submitting_can_keep_the_focus() {
    let (on, text) = (State::new(false), State::new(String::new()));
    let mut h = host(move || TextField("", text).focused(on).on_submit(move || on.set(true)));
    on.set(true);
    h.frame(1.0);
    h.text_event(TextEvent::Submit, 1.1);
    h.frame(1.2);
    assert!(h.wants_keyboard() && on.get());
}

#[test]
fn vertical_fields_grow_up_to_their_limit() {
    let text = State::new(String::new());
    let mut h = host(move || TextField("", text).axis(Axis::Vertical).line_limit(2..=4).background(Rectangle()));
    let mut height = |s: &str| {
        text.set(s);
        h.frame(1.0);
        leaves(&h).iter().map(|r| r.height()).fold(0.0, f64::max)
    };
    // Every line is as high as from one line to the next.
    assert_eq!(height(""), 48.0);
    assert_eq!(height("1\n2\n3"), 72.0);
    // The space above the first line is not part of the text.
    assert_eq!(pixels(leaves(&h)[0].height()), 211.0);
}

#[test]
fn the_caret_is_scrolled_above_the_keyboard() {
    let text = State::new(String::new());
    let mut h = host(move || ScrollView(VStack((fixed(100.0, 450.0), TextField("", text), fixed(100.0, 600.0))).spacing(0.0)));
    tap(&mut h, 150.0, 460.0, 1.0);
    let e = h.focused_field().unwrap();
    assert!(e.caret(0).y0 > 440.0);
    h.set_keyboard_height(300.0);
    (0..90).for_each(|i| _ = h.frame(1.1 + i as f64 / 60.0));
    let caret = e.caret(0);
    assert!(caret.y1 < 300.0 && caret.y0 > 250.0, "{caret:?}");
}

#[test]
fn scrolling_dismisses_the_keyboard_when_asked_to() {
    let drag = |mode, end: f64| {
        let text = State::new(String::new());
        let mut h = host(move || ScrollView(VStack((TextField("", text), fixed(100.0, 900.0)))).scroll_dismisses_keyboard(mode));
        tap(&mut h, 150.0, 10.0, 1.0);
        h.set_keyboard_height(200.0);
        h.frame(2.0);
        h.pointer_down(Point::new(20.0, 300.0), 3.0);
        [0.3, 0.6, 1.0].iter().for_each(|f| h.pointer_move(Point::new(20.0, 300.0 + (end - 300.0) * f), 3.0 + f));
        h.wants_keyboard()
    };
    assert!(drag(ScrollDismissesKeyboardMode::Automatic, 200.0));
    assert!(!drag(ScrollDismissesKeyboardMode::Immediately, 200.0));
    assert!(drag(ScrollDismissesKeyboardMode::Interactively, 350.0));
    assert!(!drag(ScrollDismissesKeyboardMode::Interactively, 450.0));
}

// Containers

#[test]
fn navigation_pushes_pops_and_keeps_the_root_alive() {
    let log = Rc::default();
    let l = Rc::clone(&log);
    let mut h = host(move || {
        NavigationStack(VStack((Counter::new(&l), NavigationLink(fixed(100.0, 40.0), || Text("Detail").navigation_title("Detail")))).navigation_title("Root"))
    });
    let run = |h: &mut Host, from: f64| (0..120).for_each(|i| _ = h.frame(from + i as f64 / 60.0));
    let link = *leaves(&h).iter().find(|r| r.width() == 100.0 && r.height() == 40.0).unwrap();
    let counter = *leaves(&h).iter().find(|r| r.height() == 100.0).unwrap();
    tap(&mut h, counter.center().x, counter.center().y, 0.5);
    tap(&mut h, link.center().x, link.center().y, 1.0);
    run(&mut h, 1.1);
    assert!(!leaves(&h).contains(&link), "the root is covered");
    assert!(h.go_back(4.0));
    run(&mut h, 4.0);
    assert!(leaves(&h).contains(&link));
    assert_eq!(log.borrow().last(), Some(&1), "the root kept its state");
    assert!(!h.go_back(7.0));
}

#[test]
fn swiping_from_the_edge_goes_back() {
    let mut h = host(|| NavigationStack(NavigationLink(fixed(100.0, 40.0), Rectangle)));
    let y = leaves(&h)[0].center().y;
    let link = *leaves(&h).iter().find(|r| r.width() == 100.0).unwrap();
    tap(&mut h, 150.0, y.max(link.center().y), 1.0);
    (0..60).for_each(|i| _ = h.frame(1.0 + i as f64 / 60.0));
    assert!(!leaves(&h).contains(&link));
    h.pointer_down(Point::new(5.0, 300.0), 3.0);
    for i in 1..=10 {
        h.pointer_move(Point::new(5.0 + 25.0 * i as f64, 300.0), 3.0 + 0.02 * i as f64);
    }
    h.pointer_up(Point::new(255.0, 300.0), 3.2);
    (0..90).for_each(|i| _ = h.frame(3.2 + i as f64 / 60.0));
    assert!(leaves(&h).contains(&link));
}

#[test]
fn tabs_switch_and_keep_state() {
    let log = Rc::default();
    let l = Rc::clone(&log);
    let mut h = host(move || TabView((Counter::new(&l).tab_item("One", "house"), Text("Two").tab_item("Two", "star"))));
    tap(&mut h, 150.0, 275.0, 1.0);
    tap(&mut h, 193.0, 548.0, 2.0);
    tap(&mut h, 150.0, 275.0, 3.0);
    tap(&mut h, 107.0, 548.0, 4.0);
    assert_eq!(log.borrow().last(), Some(&1));
}

#[test]
fn dragging_across_the_tab_bar_selects_where_it_ends() {
    let tab = State::new(0);
    let mut h = host(move || TabView((Text("One").tab_item("One", "house"), Text("Two").tab_item("Two", "star"))).selection(tab));
    h.pointer_down(Point::new(107.0, 548.0), 1.0);
    for i in 1..=8 {
        h.pointer_move(Point::new(107.0 + 10.0 * i as f64, 548.0), 1.0 + 0.02 * i as f64);
    }
    h.frame(1.2);
    assert_eq!(tab.get(), 0, "nothing changes until the finger lifts");
    h.pointer_up(Point::new(187.0, 548.0), 1.3);
    assert_eq!(tab.get(), 1);
    let mut t = 1.3;
    while h.frame(t).1 == NextFrame::Now {
        t += 1.0 / 60.0;
        assert!(t < 5.0, "the pill must settle");
    }
}

#[test]
fn sheets_present_and_dismiss_from_within() {
    #[derive(Clone)]
    struct Content(Environment<Dismiss>);
    impl Dynamic for Content {
        fn bind(&mut self, cx: &mut BindCx) {
            cx.environment(&mut self.0);
        }
    }
    impl View for Content {
        fn body(self) -> impl View {
            Rectangle().on_tap_gesture(move || self.0.call())
        }
    }
    let open = State::new(false);
    let mut h = host(move || fixed(10.0, 10.0).sheet(open, || Content(Environment::default())));
    assert_eq!(leaves(&h).len(), 1);
    open.set(true);
    (0..60).for_each(|i| _ = h.frame(1.0 + i as f64 / 60.0));
    assert_eq!(leaves(&h).len(), 2);
    tap(&mut h, 150.0, 500.0, 3.0);
    assert!(!open.get());
    (0..90).for_each(|i| _ = h.frame(3.1 + i as f64 / 60.0));
    assert_eq!(leaves(&h).len(), 1, "closed sheets leave the tree");
}

#[test]
fn presenting_puts_the_keyboard_away() {
    let (text, open) = (State::new(String::new()), State::new(false));
    let mut h = host(move || TextField("Name", text).sheet(open, Rectangle));
    tap(&mut h, 280.0, 300.0, 1.0);
    assert!(h.wants_keyboard());
    open.set(true);
    h.frame(2.0);
    assert!(!h.wants_keyboard());
}

#[test]
fn the_keyboard_covers_the_tab_bar() {
    let mut h = host_with(Insets::new(0.0, 0.0, 0.0, 30.0), || TabView(Rectangle().tab_item("One", "house")));
    let frames = |h: &Host| {
        let mut out = Vec::new();
        h.tree().walk(Vec2::ZERO, &mut |_, r| out.push(r));
        out
    };
    // A capsule of 62 points, 21 above the bottom of the screen.
    let bar = Rect::new(99.0, H - 83.0, 201.0, H - 21.0);
    assert!(frames(&h).contains(&bar));
    assert_eq!(leaves(&h)[0].y1, bar.y0);
    h.set_keyboard_height(250.0);
    h.frame(1.0);
    assert!(frames(&h).contains(&bar), "the bar stays where it was");
    assert_eq!(leaves(&h)[0].y1, H - 250.0, "the screen ends at the keyboard");
    // A strip of keys shorter than the bar moves nothing.
    h.set_keyboard_height(50.0);
    h.frame(2.0);
    assert_eq!(leaves(&h)[0].y1, bar.y0);
}

#[test]
fn a_sheet_and_an_alert_on_one_view_are_independent() {
    let (sheet, alert) = (State::new(false), State::new(false));
    let mut h = host(move || fixed(10.0, 10.0).sheet(sheet, Rectangle).alert("Title", alert, "", []));
    alert.set(true);
    h.frame(1.0);
    assert_eq!(h.tree().children.len(), 2);
    sheet.set(true);
    h.frame(2.0);
    assert_eq!(h.tree().children.len(), 3);
    assert!(h.go_back(3.0));
    assert!(!sheet.get() && alert.get(), "back closes the sheet, never the alert");
}

#[test]
fn pushed_pages_slide_in_without_fading() {
    let mut h = host(|| NavigationStack(NavigationLink(fixed(100.0, 40.0), Rectangle)));
    let link = *leaves(&h).iter().find(|r| r.width() == 100.0).unwrap();
    h.pointer_down(link.center(), 1.0);
    h.frame(1.0);
    with_animation(Animation::linear(1.0), || h.pointer_up(link.center(), 1.1));
    h.frame(1.1);
    use crate::scene::DrawOp;
    let (mut layers, mut pages) = (vec![1.0], 0);
    for op in &h.frame(1.15).0.ops {
        match op {
            DrawOp::PushOpacity(a) => layers.push(layers[layers.len() - 1] * a),
            DrawOp::PushClip { .. } => layers.push(layers[layers.len() - 1]),
            DrawOp::Pop => _ = layers.pop(),
            DrawOp::FillRect { rect, .. } if rect.width() >= W => {
                pages += 1;
                assert_eq!(layers[layers.len() - 1], 1.0, "the page must be opaque from the start");
            }
            _ => {}
        }
    }
    assert!(pages >= 2);
}

#[test]
fn list_rows_are_54_points_and_tappable_across() {
    let hits = State::new(0);
    let mut h = host(move || List(Section("Header", (Button("Row", move || _ = hits.update(|v| *v += 1)), Text("Other")))));
    let mut rows = Vec::new();
    h.tree().walk(Vec2::ZERO, &mut |n, r| {
        if n.el.forwards_hits() {
            rows.push(r);
        }
    });
    assert_eq!((rows[0].height().round(), rows[0].width()), (54.0, W - 32.0));
    tap(&mut h, rows[0].x1 - 5.0, rows[0].center().y, 1.0);
    assert_eq!(hits.get(), 1, "the empty part of a row activates its button");
}

#[test]
fn lazy_stacks_only_build_visible_rows() {
    let built = Rc::new(Cell::new(0));
    let b = built.clone();
    let mut h = host(move || {
        let b = b.clone();
        let row = move |_| {
            b.set(b.get() + 1);
            Rectangle().frame(Frame::new().height(50))
        };
        ScrollView(LazyVStack(ForEach(0..100_000, row)).spacing(0))
    });
    (0..5).for_each(|i| _ = h.frame(0.1 * i as f64));
    assert!(built.get() < 400, "built {}", built.get());
    h.wheel(Point::new(150.0, 300.0), Vec2::new(0.0, -2_000_000.0), 1.0);
    (0..5).for_each(|i| _ = h.frame(1.0 + 0.1 * i as f64));
    assert!(leaves(&h).iter().any(|r| r.y0 >= 0.0 && r.y1 <= H), "rows appear after a jump");
}

// Glass

fn glass(h: &mut Host, t: f64) -> Vec<Rc<GlassLayer>> {
    let layers = h.frame(t).0.ops.iter().filter_map(|op| match op {
        DrawOp::Glass(l) => Some(l.clone()),
        _ => None,
    });
    layers.collect()
}

fn lenses(h: &mut Host, t: f64) -> Vec<crate::scene::Lens> {
    let lens = |op: &DrawOp| if let DrawOp::Lens { lens, .. } = op { Some(*lens) } else { None };
    h.frame(t).0.ops.iter().filter_map(lens).collect()
}

#[test]
fn the_lens_of_a_tab_bar_flies_to_the_finger_and_back() {
    let tab = State::new(0usize);
    let mut h = host(move || TabView((Text("A").tab_item("A", "star"), Text("B").tab_item("B", "star"))).selection(tab));
    h.frame(0.5);
    assert!(lenses(&mut h, 0.6).is_empty());
    let bar = glass(&mut h, 0.6)[0].shapes[0].clone();
    let at = |x: f64| bar.transform * Point::new(x, bar.rect.center().y);
    let settle = |h: &mut Host, from: f64| {
        (0..60).for_each(|i| {
            h.frame(from + f64::from(i) / 60.0);
        })
    };
    h.pointer_down(at(bar.rect.x1 - 40.0), 1.0);
    settle(&mut h, 1.0);
    assert!(lenses(&mut h, 2.0)[0].rect.center().x > bar.rect.center().x, "it does not wait for the finger to lift");
    assert_eq!(tab.get(), 0);
    h.pointer_cancel();
    settle(&mut h, 2.0);
    settle(&mut h, 3.0);
    assert!(lenses(&mut h, 4.0).is_empty(), "it settles back");
    h.pointer_down(at(bar.rect.x1 - 40.0), 5.0);
    h.pointer_up(at(bar.rect.x1 - 40.0), 5.1);
    assert_eq!(tab.get(), 1);
}

#[test]
fn a_container_draws_its_glass_as_one_layer_below_the_content() {
    let piece = || Text("A").padding(20.0).glass_effect(Glass::REGULAR, Capsule());
    let mut apart = host(move || HStack((piece(), piece())));
    assert_eq!(glass(&mut apart, 1.0).len(), 2);
    let mut together = host(move || GlassEffectContainer(HStack((piece(), piece()))).spacing(40));
    let layers = glass(&mut together, 1.0);
    assert_eq!(layers.iter().map(|l| l.shapes.len()).collect::<Vec<_>>(), [2]);
    let kinds: Vec<bool> =
        together.frame(1.0).0.ops.iter().filter(|op| matches!(op, DrawOp::Glass(_) | DrawOp::Glyphs { .. })).map(|op| matches!(op, DrawOp::Glass(_))).collect();
    assert_eq!(kinds, [true, false, false], "the text is drawn once, over the glass");
}

#[test]
fn interactive_glass_swells_under_a_finger_and_settles() {
    let mut h = host(|| fixed(100.0, 40.0).glass_effect(Glass::REGULAR.interactive(), Capsule()));
    let scale = |h: &mut Host, t: f64| glass(h, t)[0].shapes[0].transform.as_coeffs()[0];
    assert_eq!(scale(&mut h, 1.0), 1.0);
    h.pointer_down(Point::new(150.0, 300.0), 1.0);
    h.frame(1.0);
    assert!(scale(&mut h, 1.6) > 1.05);
    h.pointer_up(Point::new(150.0, 300.0), 1.7);
    let mut t = 1.7;
    while h.frame(t).1 == NextFrame::Now {
        t += 1.0 / 60.0;
        assert!(t < 6.0, "the glass must settle");
    }
    assert_eq!(scale(&mut h, t), 1.0);
}

#[test]
fn toolbar_items_share_glass_except_prominent_ones() {
    let mut h = host(|| {
        let items =
            (Button(Image::system("bell"), || {}), Button(Image::system("plus"), || {}), Button("Done", || {}).button_style(ButtonStyle::GLASS_PROMINENT));
        NavigationStack(Rectangle().navigation_title("Title").toolbar(items))
    });
    let layers = glass(&mut h, 1.0);
    let sizes: Vec<_> = layers.iter().map(|l| l.shapes[0].rect.height()).collect();
    assert_eq!(sizes, [44.0, 44.0]);
    assert!(layers[0].shapes[0].rect.width() > 88.0 && layers[1].shapes[0].tint[3] == 1.0);
}

// Animation

#[test]
fn with_animation_moves_views_over_time() {
    let wide = State::new(false);
    let mut h = host(move || Rectangle().frame(Frame::new().width(if wide.get() { 200.0 } else { 100.0 }).height(10)));
    with_animation(Animation::linear(1.0), || wide.set(true));
    let shown = |h: &mut Host, t: f64| {
        let (scene, next) = h.frame(t);
        let width = scene.ops.iter().find_map(|op| match op {
            crate::scene::DrawOp::Fill { path, .. } => Some(path.bounding_box().width()),
            _ => None,
        });
        (width.unwrap(), next)
    };
    assert_eq!(shown(&mut h, 1.0), (100.0, NextFrame::Now));
    assert!((shown(&mut h, 1.5).0 - 150.0).abs() < 0.01);
    assert_eq!(shown(&mut h, 2.1), (200.0, NextFrame::Idle));
    wide.set(false);
    assert_eq!(shown(&mut h, 3.0).0, 100.0, "changes outside with_animation are immediate");
}

#[test]
fn removed_views_fade_out() {
    let shown = State::new(true);
    let mut h = host(move || shown.get().then(Rectangle));
    let fills = |h: &mut Host, t: f64| h.frame(t).0.ops.iter().filter(|o| matches!(o, crate::scene::DrawOp::Fill { .. })).count();
    with_animation(Animation::linear(1.0), || shown.set(false));
    assert_eq!(fills(&mut h, 1.0), 1);
    assert_eq!(fills(&mut h, 1.5), 1);
    assert_eq!(fills(&mut h, 2.5), 0);
}

#[test]
fn an_idle_app_does_not_ask_for_frames() {
    let mut h = host(|| TabView(NavigationStack(List(ForEach(0..30, Text))).tab_item("A", "house")));
    assert_eq!(h.frame(1.0).1, NextFrame::Idle);
}

#[test]
fn background_work_reports_back_on_the_main_thread() {
    let result = State::new(0);
    let mut h = host(move || Text(result));
    crate::task::spawn(|| 6 * 7, move |v| result.set(v));
    let mut t = 1.0;
    while result.get() == 0 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.frame(t);
        t += 0.01;
        assert!(t < 10.0, "the result never arrived");
    }
    assert_eq!(result.get(), 42);
}

#[test]
fn a_menu_opens_from_its_button_and_runs_what_is_chosen() {
    let chosen = State::new(0);
    let mut h = host(move || {
        let items = (Button(Label("One", "star"), move || chosen.set(1)), Divider(), Button("Two", move || chosen.set(2)).destructive());
        VStack((Menu("Open", items), Spacer()))
    });
    h.frame(0.1);
    let at = leaves(&h)[0].center();
    tap(&mut h, at.x, at.y, 0.2);
    h.frame(1.5);
    assert_eq!(glass(&mut h, 1.5).len(), 1);
    let pane = glass(&mut h, 1.5)[0].shapes[0].rect;
    assert_eq!((pane.width(), pane.height()), (250.0, 10.0 + 42.0 + 21.0 + 42.0 + 10.0));
    tap(&mut h, pane.center().x, pane.y1 - 30.0, 2.0);
    assert_eq!(chosen.get(), 2);
    h.frame(2.1);
    h.frame(4.0);
    assert!(glass(&mut h, 4.1).is_empty(), "choosing closes the menu");
}

#[test]
fn a_tap_outside_closes_a_popover_without_reaching_the_screen() {
    let (open, taps) = (State::new(false), State::new(0));
    let mut h = host(move || {
        let label = Text("Here").popover(open, Text("Pane").padding(20.0));
        VStack((label, Spacer(), Button("Below", move || taps.set(taps.get() + 1))))
    });
    h.frame(0.1);
    open.set(true);
    h.frame(0.2);
    h.frame(1.5);
    let layer = glass(&mut h, 1.5)[0].clone();
    assert_eq!(layer.shapes.len(), 2, "the pane and its arrow");
    tap(&mut h, 150.0, 590.0, 2.0);
    assert_eq!((open.get(), taps.get()), (false, 0));
}

#[test]
fn a_context_menu_lifts_the_view_that_is_held() {
    let mut h = host(|| VStack((Spacer(), Text("Hold").padding(10.0).context_menu(Button("Copy", || {})), Spacer())));
    h.frame(0.1);
    h.pointer_down(Point::new(150.0, 300.0), 1.0);
    h.frame(1.6);
    h.pointer_up(Point::new(150.0, 300.0), 1.7);
    h.frame(3.0);
    let scale = |op: &DrawOp| if let DrawOp::Glyphs { transform, .. } = op { Some(transform.as_coeffs()[0]) } else { None };
    let scales: Vec<f64> = h.frame(3.0).0.ops.iter().filter_map(scale).collect();
    assert!(scales.iter().any(|s| (s - 1.15).abs() < 0.01), "{scales:?}");
    assert_eq!(glass(&mut h, 3.1).len(), 1);
}

#[test]
fn toolbar_items_go_to_their_places() {
    let mut h = host(|| {
        let item = |s: &'static str, p: ToolbarItemPlacement| ToolbarItem(Text(s)).placement(p);
        let items = (
            item("L", ToolbarItemPlacement::TopBarLeading),
            item("T", ToolbarItemPlacement::TopBarTrailing),
            item("B", ToolbarItemPlacement::BottomBar),
            ToolbarSpacer(SpacerSizing::Flexible).placement(ToolbarItemPlacement::BottomBar),
            item("C", ToolbarItemPlacement::BottomBar),
        );
        NavigationStack(Color::BLUE.toolbar(items))
    });
    h.frame(1.0);
    let panes: Vec<Rect> = glass(&mut h, 1.0).iter().map(|l| l.shapes[0].transform.transform_rect_bbox(l.shapes[0].rect)).collect();
    let find = |x: f64, y: f64| panes.iter().any(|r| (r.center().x - x).abs() < 40.0 && (r.center().y - y).abs() < 30.0);
    assert_eq!(panes.len(), 4, "{panes:?}");
    assert!(find(40.0, 22.0) && find(260.0, 22.0) && find(40.0, 568.0) && find(260.0, 568.0), "{panes:?}");
}

#[test]
fn a_search_replaces_the_bar_until_it_ends() {
    let text = State::new(String::new());
    let mut h = host(move || NavigationStack(Color::BLUE.navigation_title("Title").searchable(text, "Find")));
    h.frame(0.5);
    let field = glass(&mut h, 0.5)[0].shapes[0].clone();
    let at = field.transform * field.rect.center();
    // Near the edge of the glass, not on the text.
    tap(&mut h, at.x, at.y + 18.0, 1.0);
    h.set_keyboard_height(200.0);
    h.frame(1.1);
    h.frame(3.0);
    assert!(h.wants_keyboard());
    let panes = glass(&mut h, 3.0);
    assert_eq!(panes.len(), 2, "the field and the button that ends the search");
    let bottom = panes.iter().map(|l| l.shapes[0].transform.transform_rect_bbox(l.shapes[0].rect).y1).fold(0.0, f64::max);
    assert!((bottom - 392.0).abs() < 1.0, "it sits on the keyboard: {bottom}");
    text.set(String::from("abc"));
    h.frame(3.1);
    let end = panes[1].shapes[0].transform * panes[1].shapes[0].rect.center();
    tap(&mut h, end.x, end.y, 3.2);
    assert!(text.get().is_empty() && !h.wants_keyboard());
}

#[test]
fn a_tab_bar_folds_on_the_way_down_and_opens_at_the_top() {
    let push = State::new(false);
    let mut h = host(move || {
        let long = || ScrollView(Color::BLUE.frame(Frame::new().height(5000)));
        let page = move || NavigationStack(long().navigation_destination_presented(push, long));
        TabView((Tab("A", "star", page()), Tab("B", "star", page()), Tab("Search", "magnifyingglass", page()).searches()))
            .tab_bar_minimize_behavior(TabBarMinimizeBehavior::OnScrollDown)
    });
    let settle = |h: &mut Host, t: f64| {
        (0..90).for_each(|i| {
            h.frame(t + f64::from(i) / 60.0);
        })
    };
    settle(&mut h, 0.0);
    let folded = |h: &mut Host, t: f64| glass(h, t).iter().any(|l| l.shapes.iter().map(|s| s.rect.width()).eq([48.0, 48.0]));
    assert!(!folded(&mut h, 1.5));
    h.wheel(Point::new(150.0, 200.0), Vec2::new(0.0, -200.0), 2.0);
    settle(&mut h, 2.0);
    assert!(folded(&mut h, 3.5));
    // Neither other pages nor scrolling back a little open it.
    push.set(true);
    settle(&mut h, 4.0);
    assert!(folded(&mut h, 5.5));
    push.set(false);
    settle(&mut h, 6.0);
    assert!(folded(&mut h, 7.5));
    h.wheel(Point::new(150.0, 200.0), Vec2::new(0.0, 60.0), 8.0);
    settle(&mut h, 8.0);
    assert!(folded(&mut h, 9.5));
    h.wheel(Point::new(150.0, 200.0), Vec2::new(0.0, 300.0), 10.0);
    settle(&mut h, 10.0);
    assert!(!folded(&mut h, 11.5));
}

#[test]
fn glass_that_appears_flows_out_of_its_neighbour() {
    let more = State::new(false);
    let mut h = host(move || {
        let piece = || Color::CLEAR.frame(Frame::new().width(60).height(60)).glass_effect(Glass::REGULAR, Capsule());
        GlassEffectContainer(HStack((piece(), more.get().then(piece))).spacing(20)).spacing(30)
    });
    h.frame(0.5);
    crate::state::with_animation(Animation::linear(1.0), || more.set(true));
    h.frame(1.0);
    let apart = |h: &mut Host, t: f64| {
        let l = glass(h, t)[0].clone();
        let x: Vec<f64> = l.shapes.iter().map(|s| (s.transform * s.rect.center()).x).collect();
        x[1] - x[0]
    };
    assert!(apart(&mut h, 1.05) < 15.0);
    // Half of what is left: the neighbour is itself still on its way.
    assert!((apart(&mut h, 1.5) - 30.0).abs() < 6.0);
    assert!((apart(&mut h, 2.5) - 80.0).abs() < 0.1);
}

#[test]
fn a_bottom_bar_stays_above_the_tab_bar() {
    let page = || NavigationStack(Color::BLUE.toolbar(ToolbarItem(Text("X")).placement(ToolbarItemPlacement::BottomBar)));
    let mut h = host_with(Insets::new(0.0, 40.0, 0.0, 34.0), move || TabView((Tab("A", "star", page()), Tab("B", "star", page()))));
    h.frame(1.0);
    let frames: Vec<Rect> = glass(&mut h, 1.0).iter().map(|l| l.shapes[0].transform.transform_rect_bbox(l.shapes[0].rect)).collect();
    let (item, bar) = (frames[0], frames[1]);
    assert!((item.height() - 48.0).abs() < 0.1 && item.y1 <= bar.y0 - 7.9, "{frames:?}");
}
