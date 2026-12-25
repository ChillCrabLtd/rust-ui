//! Behaviour of the whole pipeline, checked against what SwiftUI does.

use crate::Dismiss;
use crate::animation::Animation;
use crate::element::{BindCx, TextEvent};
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

#[test]
fn text_beside_a_spacer_uses_the_whole_row_before_wrapping() {
    let l = layout(|| HStack((Text("Parents propose, children choose"), Spacer())));
    assert_eq!(l[0].height(), 22.0);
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
fn colors_extend_under_the_system_bars_but_content_does_not() {
    let insets = Insets::new(0.0, 60.0, 0.0, 40.0);
    let h = host_with(insets, || Color::RED);
    expect(leaves(&h)[0], 0.0, 0.0, W, H);
    let h = host_with(insets, Rectangle);
    expect(leaves(&h)[0], 0.0, 60.0, W, 500.0);
    let h = host_with(insets, || Rectangle().ignores_safe_area());
    expect(leaves(&h)[0], 0.0, 0.0, W, H);
}

#[test]
fn text_wraps_truncates_and_keeps_its_line_height() {
    let long = "The quick brown fox jumps over the lazy dog and keeps running";
    let one = layout(|| Text("Short"))[0];
    assert_eq!(one.height(), 22.0);
    let wrapped = layout(move || Text(long))[0];
    assert!(wrapped.height() >= 44.0 && wrapped.width() <= W);
    let limited = layout(move || Text(long).line_limit(1))[0];
    assert_eq!(limited.height(), 22.0);
    assert!(limited.width() <= W);
}

#[test]
fn text_reproposed_its_own_size_does_not_rewrap() {
    for s in ["Xin chào", "Tiếng Việt có dấu", "iiiiWWWW", "a b c d e f g"] {
        let l = layout(move || HStack((Text(s), fixed(1.0, 1.0))));
        assert_eq!(l[0].height(), 22.0, "{s}");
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
    assert!(moved >= 199.0, "scrolled by {moved}");
    let mut t = 1.2;
    while h.frame(t).1 == NextFrame::Now {
        t += 1.0 / 60.0;
        assert!(t < 12.0, "momentum must end");
    }
    assert!(top - leaves(&h)[0].y0 > moved + 50.0, "a flick keeps going");
}

#[test]
fn toggles_and_sliders_edit_their_bindings() {
    let (on, value) = (State::new(false), State::new(0.0));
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
    let lens = glass(&mut h, 1.6)[0].shapes[0].rect.center().x;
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
    assert!(glass(&mut h, t).is_empty(), "at rest the knob is not glass");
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
    send(TextEvent::Backspace);
    send(TextEvent::Insert("ộị".into()));
    send(TextEvent::Left);
    send(TextEvent::Backspace);
    send(TextEvent::Home);
    send(TextEvent::Insert("Ở ".into()));
    assert_eq!(text.get(), "Ở Hà Nộị");
    send(TextEvent::Submit);
    assert!(!h.wants_keyboard());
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
    let clear = |op: &crate::scene::DrawOp| matches!(op, crate::scene::DrawOp::PushOpacity(a) if *a < 0.29);
    assert!(!h.frame(1.15).0.ops.iter().any(clear), "the page must be opaque from the start");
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
        ScrollView(LazyVStack(100_000, 50, move |_| {
            b.set(b.get() + 1);
            Rectangle()
        }))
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
