//! Gestures, animations and effects.

use rustui::Snapshot;
use rustui::geometry::KurboShape;
use rustui::host::{Host, NextFrame};
use rustui::prelude::*;
use rustui::scene::{DrawOp, Effect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The host of a view, with a clock.
struct App {
    host: Host,
    time: f64,
}
impl App {
    fn new<V: View>(root: impl Fn() -> V + 'static) -> Self {
        let mut app = App { host: Snapshot::default().host(root), time: 0.0 };
        app.wait(0.02);
        app
    }
    fn wait(&mut self, seconds: f64) {
        let end = self.time + seconds;
        while self.time < end - 1e-9 {
            self.time = (self.time + 1.0 / 60.0).min(end);
            self.host.frame(self.time);
        }
    }
    fn ops(&mut self) -> Vec<DrawOp> {
        self.host.frame(self.time).0.ops.clone()
    }
    fn down(&mut self, finger: u64, x: f64, y: f64) {
        self.host.touch_down(finger, Point::new(x, y), self.time);
        self.wait(1.0 / 60.0);
    }
    fn to(&mut self, finger: u64, x: f64, y: f64) {
        self.host.touch_move(finger, Point::new(x, y), self.time);
        self.wait(1.0 / 60.0);
    }
    fn up(&mut self, finger: u64, x: f64, y: f64) {
        self.host.touch_up(finger, Point::new(x, y), self.time);
        self.wait(1.0 / 60.0);
    }
    fn tap(&mut self, x: f64, y: f64) {
        self.down(0, x, y);
        self.up(0, x, y);
    }
    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        self.down(0, from.0, from.1);
        for i in 1..=10 {
            let t = f64::from(i) / 10.0;
            self.to(0, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        }
        self.wait(0.1);
        self.up(0, to.0, to.1);
    }
    /// Whether nothing moves any more.
    fn is_idle(&mut self) -> bool {
        self.host.frame(self.time).1 != NextFrame::Now
    }
}
/// What happened, in order.
type Log = Rc<RefCell<Vec<String>>>;
fn log() -> (Log, impl Fn(&str) -> Box<dyn Fn()> + Clone) {
    let log = Log::default();
    let writer = log.clone();
    (log, move |what: &str| {
        let (log, what) = (writer.clone(), what.to_string());
        Box::new(move || log.borrow_mut().push(what.clone()))
    })
}
fn take(log: &Log) -> String {
    log.take().join(" ")
}
/// Areas filled with a colour, in the window.
fn fills(ops: &[DrawOp], color: Color) -> Vec<Rect> {
    let c = color.resolve(ColorScheme::Light);
    let mut out = Vec::new();
    for op in ops {
        match op {
            DrawOp::FillRect { rect, color, transform } if *color == c => out.push(transform.transform_rect_bbox(*rect)),
            DrawOp::Fill { path, brush: rustui::peniko::Brush::Solid(b), transform } if b.components == c => {
                out.push(transform.transform_rect_bbox(path.bounding_box()))
            }
            DrawOp::Group { content, .. } => out.extend(fills(content, color)),
            _ => {}
        }
    }
    out
}
const MIDDLE: (f64, f64) = (201.0, 451.0);

// Gestures

#[test]
fn a_tap_waits_for_a_second_one_only_if_that_means_something() {
    let (said, say) = log();
    let mut app = App::new(move || {
        let (one, two) = (say("one"), say("two"));
        Rectangle().frame(Frame::new().width(200).height(200)).on_tap_gesture_count(2, two).on_tap_gesture(one)
    });
    app.tap(MIDDLE.0, MIDDLE.1);
    assert_eq!(take(&said), "", "there may be a second tap");
    app.wait(0.4);
    assert_eq!(take(&said), "one");
    app.tap(MIDDLE.0, MIDDLE.1);
    app.wait(0.1);
    app.tap(MIDDLE.0, MIDDLE.1);
    app.wait(0.5);
    assert_eq!(take(&said), "two");
    assert!(app.is_idle());
}

#[test]
fn holding_is_not_kept_waiting_by_taps() {
    let (said, say) = log();
    let mut app = App::new(move || {
        let (one, two, long) = (say("one"), say("two"), say("long"));
        let taps = TapGesture().count(2).on_ended(move |()| two()).exclusively(TapGesture().on_ended(move |()| one()));
        Rectangle().frame(Frame::new().width(200).height(200)).gesture(taps).on_long_press_gesture(long)
    });
    app.down(0, MIDDLE.0, MIDDLE.1);
    app.wait(0.7);
    assert_eq!(take(&said), "long");
    app.up(0, MIDDLE.0, MIDDLE.1);
    app.wait(0.5);
    assert_eq!(take(&said), "");
    app.tap(MIDDLE.0, MIDDLE.1);
    app.wait(0.5);
    assert_eq!(take(&said), "one");
}

#[test]
fn the_inner_gesture_wins_unless_the_outer_one_has_priority() {
    for (kind, expected) in [(0, "inner"), (1, "outer"), (2, "inner outer")] {
        let (said, say) = log();
        let mut app = App::new(move || {
            let (inner, outer) = (say("inner"), say("outer"));
            let view = Rectangle().frame(Frame::new().width(200).height(200)).gesture(TapGesture().on_ended(move |()| inner()));
            let tap = TapGesture().on_ended(move |()| outer());
            match kind {
                0 => AnyView::new(view.gesture(tap)),
                1 => AnyView::new(view.high_priority_gesture(tap)),
                _ => AnyView::new(view.simultaneous_gesture(tap)),
            }
        });
        app.tap(MIDDLE.0, MIDDLE.1);
        app.wait(0.5);
        assert_eq!(take(&said), expected);
    }
}

#[test]
fn a_button_and_a_gesture_around_it_can_both_react() {
    let (said, say) = log();
    let mut app = App::new(move || {
        let (button, around, normal) = (say("button"), say("around"), say("never"));
        VStack(Button("Press", button)).padding(60).simultaneous_gesture(TapGesture().on_ended(move |()| around())).on_tap_gesture(normal)
    });
    app.tap(MIDDLE.0, MIDDLE.1);
    let said = take(&said);
    assert!(said.contains("button") && said.contains("around") && !said.contains("never"), "{said}");
}

#[test]
fn a_drag_in_a_scroll_view_takes_the_finger_from_it() {
    let (said, say) = log();
    let mut app = App::new(move || {
        let drag = say("drag");
        ScrollView(VStack((
            Color::RED.frame(Frame::new().height(200)).gesture(DragGesture().on_changed(move |_| drag())),
            Color::BLUE.frame(Frame::new().height(3000)),
        )))
    });
    let top = |app: &mut App| fills(&app.ops(), Color::RED)[0].y0;
    let start = top(&mut app);
    app.drag((200.0, 200.0), (200.0, 120.0));
    assert!(!take(&said).is_empty());
    assert_eq!(top(&mut app), start, "as on iOS 27, the page stays");
    app.drag((200.0, 500.0), (200.0, 420.0));
    app.wait(1.0);
    assert!(top(&mut app) < start - 50.0, "elsewhere it scrolls");
    assert_eq!(take(&said), "");
}

#[test]
fn scrolling_ends_taps_and_long_presses_inside() {
    let (said, say) = log();
    let mut app = App::new(move || {
        let (tap, long, press) = (say("tap"), say("long"), say("press"));
        let row = Color::RED.frame(Frame::new().height(900));
        ScrollView(row.on_long_press_gesture_with(0.5, 10.0, long, move |_| press()).on_tap_gesture(tap)).frame(Frame::new().height(400))
    });
    app.down(0, 200.0, 500.0);
    for i in 1..10 {
        app.to(0, 200.0, 500.0 - 6.0 * f64::from(i));
    }
    app.wait(1.0);
    app.up(0, 200.0, 440.0);
    assert_eq!(take(&said), "press press", "only told that the finger came and went");
}

#[test]
fn a_long_press_tells_when_it_is_pressed_and_when_it_is_long_enough() {
    let (said, say) = log();
    let mut app = App::new(move || {
        let (long, on, off) = (say("long"), say("on"), say("off"));
        Rectangle().frame(Frame::new().width(200).height(200)).on_long_press_gesture_with(0.5, 10.0, long, move |down| if down { on() } else { off() })
    });
    app.down(0, MIDDLE.0, MIDDLE.1);
    app.wait(0.4);
    assert_eq!(take(&said), "on");
    app.wait(0.2);
    assert_eq!(take(&said), "long");
    app.up(0, MIDDLE.0, MIDDLE.1);
    assert_eq!(take(&said), "off");
}

#[test]
fn two_fingers_magnify_and_turn_at_the_same_time() {
    let seen = Rc::new(Cell::new((0.0, 0.0, 0.0)));
    let (a, b) = (seen.clone(), seen.clone());
    let mut app = App::new(move || {
        let (a, b, end) = (a.clone(), a.clone(), a.clone());
        let magnify = MagnifyGesture().on_changed(move |v| a.set((v.magnification, a.get().1, v.start_anchor.0)));
        let turn = RotateGesture().on_changed(move |v| b.set((b.get().0, v.rotation, b.get().2)));
        let both = magnify.simultaneously(turn).on_ended(move |v| end.set((v.first.unwrap().magnification, v.second.unwrap().rotation, -1.0)));
        Rectangle().frame(Frame::new().width(400).height(400)).gesture(both)
    });
    app.down(0, 151.0, 451.0);
    app.down(1, 251.0, 451.0);
    assert_eq!(b.get(), (0.0, 0.0, 0.0), "nothing has moved yet");
    app.to(1, 351.0, 451.0);
    assert!((seen.get().0 - 2.0).abs() < 1e-9 && (seen.get().2 - 0.5).abs() < 0.01, "{:?}", seen.get());
    // The second finger goes below the first one.
    app.to(1, 151.0, 651.0);
    assert!((seen.get().1 - 90.0).abs() < 1e-9 && (seen.get().0 - 2.0).abs() < 1e-9);
    app.up(1, 151.0, 651.0);
    assert_eq!(seen.get().2, -1.0, "it ends with the first finger that lifts");
    app.up(0, 151.0, 451.0);
}

#[test]
fn a_sequence_starts_the_second_gesture_after_the_first() {
    let (said, _) = log();
    let told = said.clone();
    let mut app = App::new(move || {
        let (a, b) = (told.clone(), told.clone());
        let hold = LongPressGesture().sequenced(DragGesture());
        let hold = hold.on_changed(move |v| {
            a.borrow_mut().push(match v {
                SequenceValue::First(_) => "first".into(),
                SequenceValue::Second(_, None) => "held".into(),
                SequenceValue::Second(_, Some(d)) => format!("{}", d.translation.x),
            })
        });
        Rectangle().frame(Frame::new().width(300).height(300)).gesture(hold.on_ended(move |_| b.borrow_mut().push("end".into())))
    });
    app.drag(MIDDLE, (251.0, 451.0));
    assert_eq!(take(&said), "first", "moving too early is no long press");
    app.down(0, MIDDLE.0, MIDDLE.1);
    app.wait(0.6);
    app.to(0, 251.0, 451.0);
    app.up(0, 251.0, 451.0);
    let mut steps = said.take();
    steps.dedup();
    assert_eq!(steps.join(" "), "first held 50 end");
}

#[view]
struct Pulled {
    #[gesture_state(0.0)]
    pull: f64,
}
impl View for Pulled {
    fn body(self) -> impl View {
        ui! {
            Rectangle().fill(.red).frame(width: 100, height: 100).offset(x: self.pull.get(), y: 0)
                .gesture(DragGesture().updating($pull) { |value, pull, _| *pull = value.translation.x })
        }
    }
}

#[test]
fn a_gesture_state_goes_back_however_the_gesture_ends() {
    let mut app = App::new(Pulled);
    let x = |app: &mut App| fills(&app.ops(), Color::RED)[0].x0;
    let home = x(&mut app);
    for cancelled in [false, true] {
        app.down(0, MIDDLE.0, MIDDLE.1);
        app.to(0, MIDDLE.0 + 40.0, MIDDLE.1);
        assert_eq!(x(&mut app), home + 40.0);
        if cancelled {
            app.host.touch_cancel(0)
        } else {
            app.up(0, MIDDLE.0 + 40.0, MIDDLE.1)
        }
        app.wait(0.02);
        assert_eq!(x(&mut app), home);
    }
}

#[test]
fn two_sliders_move_at_the_same_time() {
    let (a, b) = (State::new(0.5), State::new(0.5));
    let mut app = App::new(move || VStack((Slider(a, 0.0..=1.0), Slider(b, 0.0..=1.0))).spacing(100));
    app.down(0, 201.0, 385.0);
    app.down(1, 201.0, 516.0);
    app.to(0, 151.0, 385.0);
    app.to(1, 251.0, 516.0);
    assert!(a.get() < 0.45 && b.get() > 0.55, "{} {}", a.get(), b.get());
    app.up(0, 151.0, 385.0);
    app.up(1, 251.0, 516.0);
}

#[test]
fn pages_go_back_with_a_swipe_from_anywhere_that_nothing_inside_wants() {
    let value = State::new(0.5);
    let mut app =
        App::new(move || NavigationStack(NavigationLink("Next", move || VStack((Text("Page"), Slider(value, 0.0..=1.0))).navigation_title("Second"))));
    let link = app.host.accessibility().element("Next").unwrap().frame.center();
    app.tap(link.x, link.y);
    app.wait(1.0);
    assert!(app.host.accessibility().element("Page").is_some());
    let slider = app.host.accessibility().elements().iter().find(|e| e.is_adjustable()).unwrap().frame.center();
    app.drag((slider.x - 100.0, slider.y), (slider.x + 150.0, slider.y));
    app.wait(1.0);
    assert!(app.host.accessibility().element("Page").is_some(), "the slider keeps its drag");
    app.drag((120.0, 700.0), (380.0, 700.0));
    app.wait(1.0);
    assert!(app.host.accessibility().element("Page").is_none());
    assert!(app.is_idle());
}

#[test]
fn a_picture_zooms_moves_and_then_turns_the_page() {
    let page = State::new(0usize);
    let mut app = App::new(move || {
        let picture = |c: Color| ZoomView(1.0..=4.0, c.frame(Frame::new().width(400).height(300)));
        TabView((picture(Color::RED), picture(Color::GREEN))).selection(page).tab_view_style(TabViewStyle::Page)
    });
    let place = |app: &mut App| fills(&app.ops(), Color::RED)[0];
    let rest = place(&mut app);
    app.down(0, 151.0, 451.0);
    app.down(1, 251.0, 451.0);
    app.to(0, 101.0, 451.0);
    app.to(1, 301.0, 451.0);
    app.up(1, 301.0, 451.0);
    app.up(0, 101.0, 451.0);
    app.wait(1.5);
    let large = place(&mut app);
    assert!((large.width() / rest.width() - 2.0).abs() < 0.01, "{large:?}");
    assert!((large.center().x - rest.center().x).abs() < 1.0, "the point between the fingers stays");
    app.drag((300.0, 451.0), (200.0, 451.0));
    app.wait(1.5);
    assert!(place(&mut app).x0 < large.x0 - 80.0, "one finger moves it");
    assert_eq!(page.get(), 0);
    // To its edge, and then on to the next page.
    app.drag((390.0, 451.0), (10.0, 451.0));
    app.wait(1.5);
    app.drag((390.0, 451.0), (60.0, 451.0));
    app.wait(1.5);
    assert_eq!(page.get(), 1);
    assert!(app.is_idle());
}

#[test]
fn a_value_is_dropped_only_where_its_type_is_wanted() {
    let (dropped, over) = (State::new(String::new()), State::new(0));
    let mut app = App::new(move || {
        VStack((
            Color::RED.frame(Frame::new().height(100)).draggable("apple"),
            Color::GREEN.frame(Frame::new().height(100)).drop_destination::<i32>(|_, _| panic!("a word is no number"), |_| {}),
            Color::BLUE.frame(Frame::new().height(100)).drop_destination::<&'static str>(
                move |words, at| {
                    dropped.set(format!("{} {:.0}", words[0], at.y));
                    true
                },
                move |on| _ = over.update(|o| *o += if on { 1 } else { 10 }),
            ),
        ))
        .spacing(0)
    });
    // Moving at once is not a drag.
    app.drag((200.0, 351.0), (200.0, 551.0));
    assert_eq!(dropped.get(), "");
    for to in [451.0, 551.0] {
        app.down(0, 200.0, 351.0);
        app.wait(0.6);
        for i in 1..=10 {
            app.to(0, 200.0, 351.0 + (to - 351.0) * f64::from(i) / 10.0);
        }
        app.up(0, 200.0, to);
        app.wait(1.0);
    }
    assert_eq!((dropped.get(), over.get()), ("apple 50".to_string(), 11));
    assert!(app.is_idle());
}

// Animation

#[test]
fn completions_come_when_the_animation_seems_done_or_at_once_without_one() {
    let (width, done) = (State::new(100.0), State::new(0));
    let mut app = App::new(move || Color::RED.frame(Frame::new().width(width.get()).height(50)));
    with_animation_completion(Animation::SMOOTH, || width.set(200.0), move || done.set(1));
    app.wait(0.4);
    assert_eq!(done.get(), 0);
    app.wait(0.2);
    assert_eq!(done.get(), 1);
    with_animation_completion(Animation::SMOOTH, || {}, move || done.set(2));
    app.wait(0.05);
    assert_eq!(done.get(), 2);
}

#[test]
fn what_repeats_for_ever_can_be_stopped() {
    let on = State::new(false);
    let mut app = App::new(move || {
        let animation = if on.get() { Animation::linear(0.5).repeat_forever(true) } else { Animation::SNAPPY };
        Color::RED.frame(Frame::new().width(50).height(50)).offset(if on.get() { 100.0 } else { 0.0 }, 0.0).animation(animation, on.get())
    });
    let x = |app: &mut App| fills(&app.ops(), Color::RED)[0].x0;
    let home = x(&mut app);
    on.set(true);
    app.wait(20.27);
    assert!(!app.is_idle());
    assert!((1.0..99.0).contains(&(x(&mut app) - home)));
    on.set(false);
    app.wait(2.0);
    assert_eq!(x(&mut app), home);
    assert!(app.is_idle());
}

#[test]
fn phases_follow_each_other_once_for_every_trigger() {
    let (trigger, seen) = (State::new(0), Rc::new(RefCell::new(Vec::new())));
    let list = seen.clone();
    let mut app = App::new(move || {
        let list = list.clone();
        let content = move |phase: i32| {
            list.borrow_mut().push(phase);
            Color::RED.frame(Frame::new().width(50 + phase * 50).height(50))
        };
        PhaseAnimator([0, 1, 2], content).trigger(trigger.get()).animation(|_| Animation::linear(0.2))
    });
    app.wait(1.0);
    assert_eq!(seen.take(), [0]);
    trigger.set(1);
    app.wait(0.1);
    let width = fills(&app.ops(), Color::RED)[0].width();
    assert!((60.0..95.0).contains(&width), "on its way to the second phase: {width}");
    app.wait(1.0);
    let mut phases = seen.take();
    phases.dedup();
    assert_eq!(phases, [0, 1, 2, 0]);
    assert!(app.is_idle());
}

#[test]
fn keyframes_move_each_part_on_its_own_track() {
    #[derive(Clone)]
    struct Pose {
        x: f64,
        size: f64,
    }
    let trigger = State::new(0);
    let mut app = App::new(move || {
        ui! {
            KeyframeAnimator(initialValue: Pose { x: 0.0, size: 40.0 }, trigger: trigger.get()) { |pose|
                Rectangle().fill(.red).frame(width: pose.size, height: 40).offset(x: pose.x, y: 0)
            } keyframes: { |_|
                KeyframeTrack(.x) { LinearKeyframe(100.0, duration: 0.5) LinearKeyframe(0.0, duration: 0.5) }
                KeyframeTrack(.size) { MoveKeyframe(80.0) CubicKeyframe(40.0, duration: 0.5) }
            }
        }
    });
    let red = |app: &mut App| fills(&app.ops(), Color::RED)[0];
    let home = red(&mut app);
    trigger.set(1);
    app.wait(0.25);
    let half = red(&mut app);
    assert!((half.center().x - home.center().x - 50.0).abs() < 5.0 && (half.width() - 60.0).abs() < 4.0, "{half:?}");
    app.wait(2.0);
    assert_eq!(red(&mut app), home);
    assert!(app.is_idle());
}

#[animatable]
#[view]
struct Width {
    value: f64,
}
impl View for Width {
    fn body(self) -> impl View {
        Color::RED.frame(Frame::new().width(self.value.round()).height(20))
    }
}

#[test]
fn an_animatable_view_runs_for_every_value_in_between() {
    let value = State::new(100.0);
    let mut app = App::new(move || Width(value.get()));
    with_animation(Animation::linear(1.0), || value.set(200.0));
    app.wait(0.5);
    let width = fills(&app.ops(), Color::RED)[0].width();
    assert!((145.0..=155.0).contains(&width) && width.fract() == 0.0, "{width}");
    app.wait(1.0);
    assert_eq!(fills(&app.ops(), Color::RED)[0].width(), 200.0);
    assert!(app.is_idle());
}

#[test]
fn views_leave_another_way_than_they_came() {
    let shown = State::new(false);
    let mut app = App::new(move || {
        let t = Transition::asymmetric(Transition::move_edge(Edge::LEADING), Transition::move_edge(Edge::TRAILING));
        VStack(shown.get().then(|| Color::RED.frame(Frame::new().width(100).height(100)).transition(t)))
    });
    let x = |app: &mut App| fills(&app.ops(), Color::RED).first().map(|r| r.x0);
    with_animation(Animation::linear(1.0), || shown.set(true));
    app.wait(0.5);
    let there = x(&mut app).unwrap();
    assert!(there < 110.0, "in from the left: {there}");
    app.wait(1.0);
    let home = x(&mut app).unwrap();
    with_animation(Animation::linear(1.0), || shown.set(false));
    app.wait(0.5);
    let there = x(&mut app).unwrap();
    assert!((there - home - 50.0).abs() < 4.0, "out to the right: {there}");
    // It turns around where it is.
    with_animation(Animation::linear(1.0), || shown.set(true));
    app.wait(0.02);
    assert_eq!(fills(&app.ops(), Color::RED).len(), 1, "there is only one of it");
    app.wait(1.2);
    assert_eq!(x(&mut app), Some(home));
    assert!(app.is_idle());
}

#[view]
struct Moving {
    #[binding]
    large: bool,
    /// Whether it asks for its size, which is known during layout.
    reads: bool,
    #[namespace]
    space: Namespace,
}
impl View for Moving {
    fn body(self) -> impl View {
        let thing = || {
            let reads = self.reads;
            ui! { if reads { GeometryReader { |_| Rectangle().fill(.red) } } else { Rectangle().fill(.red) } }
        };
        ui! {
            ZStack {
                if self.large.get() {
                    thing().matchedGeometryEffect(id: "it", in: self.space).frame(width: 300, height: 300)
                } else {
                    thing().matchedGeometryEffect(id: "it", in: self.space).frame(width: 100, height: 100)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                }
                Capsule().fill(.blue).matchedGeometryEffect(id: "it", in: self.space, isSource: false)
            }
        }
    }
}

#[test]
fn matched_views_fly_from_one_place_to_the_other() {
    matched_views_fly(false);
    matched_views_fly(true);
}
fn matched_views_fly(reads: bool) {
    let large = State::new(false);
    let mut app = App::new(move || Moving(large, reads));
    let first = fills(&app.ops(), Color::RED)[0];
    let same = |a: Rect, b: Rect| (a.origin() - b.origin()).hypot() + (a.size() - b.size()).to_vec2().hypot() < 1e-6;
    assert!(same(fills(&app.ops(), Color::BLUE)[0], first), "a follower is where its source is");
    with_animation(Animation::linear(1.0), || large.set(true));
    app.wait(0.5);
    let places = fills(&app.ops(), Color::RED);
    assert_eq!(places.len(), 2, "one fades into the other");
    for r in &places {
        assert!((r.width() - 200.0).abs() < 6.0 && r.x0 > first.x0, "{places:?}");
    }
    app.wait(1.0);
    let last = fills(&app.ops(), Color::RED);
    assert_eq!((last.len(), last[0].width()), (1, 300.0));
    assert!(same(fills(&app.ops(), Color::BLUE)[0], last[0]));
    assert!(app.is_idle());
}

#[view]
struct Cards {
    #[namespace]
    space: Namespace,
}
impl View for Cards {
    fn body(self) -> impl View {
        let space = self.space;
        ui! {
            NavigationStack {
                VStack {
                    NavigationLink { Rectangle().fill(.blue).navigationTransition(.zoom(sourceID: 1, in: space)) } label: {
                        Rectangle().fill(.red).frame(width: 100, height: 60).matchedTransitionSource(id: 1, in: space)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }
}

#[test]
fn a_page_grows_out_of_its_card_and_is_pulled_back_into_it() {
    let mut app = App::new(Cards);
    let card = fills(&app.ops(), Color::RED)[0];
    app.tap(card.center().x, card.center().y);
    app.wait(0.03);
    let ops = app.ops();
    let clip = ops
        .iter()
        .rev()
        .find_map(|op| if let DrawOp::PushClip { path, transform } = op { Some(transform.transform_rect_bbox(path.bounding_box())) } else { None });
    assert!(clip.is_some_and(|c| c.width() < 402.0), "{clip:?}");
    app.wait(1.5);
    assert!(fills(&app.ops(), Color::RED).is_empty() && app.is_idle());
    app.drag((200.0, 300.0), (220.0, 330.0));
    app.wait(1.5);
    assert!(fills(&app.ops(), Color::RED).is_empty(), "a little is not enough");
    app.drag((200.0, 300.0), (240.0, 700.0));
    app.wait(1.5);
    assert_eq!(fills(&app.ops(), Color::RED), [card]);
    assert!(app.is_idle());
}

#[test]
fn a_page_only_fades_in_for_those_who_want_less_motion() {
    let still = rustui::accessibility::AccessibilitySettings { reduce_motion: true, ..Default::default() };
    let device = Snapshot { accessibility: still, ..Snapshot::default() };
    let mut app = App { host: device.host(Cards), time: 0.0 };
    app.wait(0.02);
    let card = fills(&app.ops(), Color::RED)[0];
    app.tap(card.center().x, card.center().y);
    app.wait(0.1);
    let ops = app.ops();
    let page = fills(&ops, Color::BLUE)[0];
    assert!(page.width() >= 402.0, "{page:?}");
    assert!(ops.iter().any(|op| matches!(op, DrawOp::PushOpacity(a) if (0.05..0.95).contains(a))));
}

#[test]
fn digits_roll_only_where_they_differ() {
    let n = State::new(109);
    let mut app = App::new(move || ui! { Text("{n.get()}").font(.largeTitle).contentTransition(.numericText()) });
    let blurs = |ops: &[DrawOp]| ops.iter().filter(|op| matches!(op, DrawOp::Group { effect: Effect::Blur(_), .. })).count();
    n.set(110);
    app.wait(0.02);
    assert_eq!(blurs(&app.ops()), 0, "without an animation it is there at once");
    with_animation(Animation::DEFAULT, || n.set(119));
    app.wait(0.05);
    assert!((1..=2).contains(&blurs(&app.ops())), "only the last digit");
    app.wait(2.0);
    assert_eq!(blurs(&app.ops()), 0);
    assert!(app.is_idle());
}

#[test]
fn a_timeline_builds_its_content_when_it_is_time() {
    let runs = Rc::new(Cell::new(0));
    let counted = runs.clone();
    let mut app = App::new(move || {
        let runs = counted.clone();
        TimelineView(TimelineSchedule::periodic(1.0), move |_| {
            runs.set(runs.get() + 1);
            Color::RED
        })
    });
    app.wait(3.5);
    assert_eq!(runs.get(), 4);
    let NextFrame::At(next) = app.host.frame(app.time).1 else { panic!("it waits") };
    assert!((next - 4.0).abs() < 0.01, "{next}");
}

// Graphics

fn color_at(pixels: &(u32, u32, Vec<u8>), x: f64, y: f64) -> [i32; 3] {
    let at = ((y * 2.0) as usize * pixels.0 as usize + (x * 2.0) as usize) * 4;
    [0, 1, 2].map(|i| i32::from(pixels.2[at + i]))
}
#[track_caller]
fn near(a: [i32; 3], b: [i32; 3]) {
    assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 4), "{a:?} is not {b:?}");
}

/// Values from screenshots of SwiftUI on iOS 27.3.
#[test]
fn effects_give_the_colours_that_swiftui_does() {
    let device = Snapshot::default();
    let paint = |change: fn(AnyView) -> AnyView| {
        let mut h = device.host(move || change(AnyView::new(Color::rgb(0.8, 0.3, 0.1))));
        color_at(&device.pixels(&mut h, 1.0), 201.0, 451.0)
    };
    near(paint(|v| AnyView::new(v.brightness(0.2))), [255, 128, 76]);
    near(paint(|v| AnyView::new(v.contrast(1.5))), [242, 52, 0]);
    near(paint(|v| AnyView::new(v.saturation(0.3))), [131, 93, 78]);
    near(paint(|v| AnyView::new(v.hue_rotation(90))), [25, 133, 0]);
    near(paint(|v| AnyView::new(v.color_invert())), [51, 178, 230]);
    let blue = || Color::rgb(0.2, 0.6, 0.9).opacity(0.7);
    let blended = [(BlendMode::Multiply, [90, 55, 23]), (BlendMode::Screen, [211, 152, 170]), (BlendMode::Luminosity, [219, 92, 40])];
    for (mode, expected) in blended {
        let mut h = device.host(move || ZStack((Color::rgb(0.8, 0.3, 0.1), blue().blend_mode(mode))));
        near(color_at(&device.pixels(&mut h, 1.0), 201.0, 451.0), expected);
    }
    for (grey, expected) in [(0.0, 87), (0.5, 170), (1.0, 245)] {
        let mut h = device.host(move || ZStack((Color::rgb(grey, grey, grey), Material::ULTRA_THIN_MATERIAL.frame(Frame::new().height(100)))));
        near(color_at(&device.pixels(&mut h, 1.0), 201.0, 451.0), [expected; 3]);
    }
}

#[test]
fn a_mask_and_a_turn_change_what_is_seen_and_what_is_touched() {
    let device = Snapshot::default();
    let mut h = device.host(|| Color::RED.frame(Frame::new().width(200).height(200)).mask(Circle()));
    let pixels = device.pixels(&mut h, 1.0);
    near(color_at(&pixels, 201.0, 451.0), [255, 56, 60]);
    near(color_at(&pixels, 105.0, 355.0), [255, 255, 255]);
    let taps = Rc::new(Cell::new(0));
    let counted = taps.clone();
    let mut app = App::new(move || {
        let taps = counted.clone();
        Color::RED.frame(Frame::new().width(200).height(120)).on_tap_gesture(move || taps.set(taps.get() + 1)).rotation_3d_effect(45, (0, 1, 0))
    });
    // The far side is nearer to the middle than without the turn, and lower.
    app.tap(201.0 + 45.0, 451.0);
    assert_eq!(taps.get(), 1);
    app.tap(201.0 + 60.0, 451.0);
    app.tap(201.0 - 100.0, 451.0 - 85.0);
    app.wait(0.5);
    assert_eq!(taps.get(), 2, "the near side is higher than the view was");
}

// Icons

/// How much the red icon is scaled, how it is turned, and how much of it shows.
fn icon(app: &mut App) -> (f64, f64, f32) {
    let red = Color::RED.resolve(rustui::style::ColorScheme::Light);
    let mut opacity = 1.0;
    for op in app.ops() {
        match op {
            DrawOp::PushOpacity(o) => opacity = o,
            DrawOp::Fill { brush: rustui::peniko::Brush::Solid(c), transform, .. } if c.components == red => {
                let c = transform.as_coeffs();
                return (c[0].hypot(c[1]), c[1].atan2(c[0]).to_degrees(), opacity);
            }
            _ => {}
        }
    }
    panic!("there is no icon");
}
#[test]
fn icons_move_once_for_each_change() {
    let likes = rustui::state::State::new(0);
    let mut app = App::new(move || ui! { Image(systemName: "star.fill").foregroundStyle(.red).symbolEffect(.bounce, value: likes.get()) });
    let rest = icon(&mut app).0;
    app.wait(0.2);
    assert_eq!(icon(&mut app).0, rest, "not when it appears");
    likes.set(1);
    app.wait(0.2);
    assert!((icon(&mut app).0 / rest - 1.25).abs() < 0.02);
    // The second one waits for the first.
    likes.set(2);
    app.wait(0.22);
    assert!((icon(&mut app).0 / rest - 0.91).abs() < 0.02);
    app.wait(0.48);
    assert!((icon(&mut app).0 / rest - 1.25).abs() < 0.02, "{:?}", icon(&mut app));
    app.wait(0.6);
    assert!(icon(&mut app).0 == rest && app.is_idle());
}
#[test]
fn icons_come_to_rest_at_the_end_of_a_turn() {
    let on = rustui::state::State::new(false);
    let mut app = App::new(move || {
        ui! { VStack { Image(systemName: "star.fill").foregroundStyle(.red).symbolEffect(.rotate, isActive: on.get()).symbolEffect(.pulse, isActive: false) } }
    });
    assert!(app.is_idle());
    on.set(true);
    app.wait(3.0);
    // One slow turn of 2.5 seconds, and then 180 degrees in each.
    assert!((icon(&mut app).1 - 90.0).abs() < 4.0, "{:?}", icon(&mut app));
    on.set(false);
    app.wait(0.5);
    assert!((icon(&mut app).1.abs() - 180.0).abs() < 4.0, "{:?}", icon(&mut app));
    app.wait(1.0 + 2.6);
    assert!(icon(&mut app).1 == 0.0 && app.is_idle());

    let on = rustui::state::State::new(true);
    let mut app = App::new(move || ui! { Image(systemName: "star.fill").foregroundStyle(.red).symbolEffect(.pulse, isActive: on.get()) });
    app.wait(1.0);
    assert!((icon(&mut app).2 - 0.3).abs() < 0.02);
    on.set(false);
    app.wait(0.5);
    assert!((icon(&mut app).2 - 0.65).abs() < 0.08);
    app.wait(0.6);
    assert!(icon(&mut app).2 == 1.0 && app.is_idle());
}
#[test]
fn only_the_icon_of_a_label_moves() {
    let on = rustui::state::State::new(true);
    let mut app = App::new(move || ui! { Label("Title", systemImage: "star.fill").foregroundStyle(.red).symbolEffect(.pulse, isActive: on.get()) });
    app.wait(1.0);
    let mut opacity = vec![1.0];
    for op in app.ops() {
        match op {
            DrawOp::PushOpacity(o) => opacity.push(o),
            DrawOp::PushClip { .. } => opacity.push(1.0),
            DrawOp::Pop => _ = opacity.pop(),
            DrawOp::Glyphs { .. } => assert_eq!(opacity.iter().product::<f32>(), 1.0),
            _ => {}
        }
    }
    assert!((icon(&mut app).2 - 0.3).abs() < 0.02);
}
