//! Which bodies run when something changes.

use rustui::Snapshot;
use rustui::geometry::Point;
use rustui::host::{Host, NextFrame};
use rustui::prelude::*;
use rustui::scene::DrawOp;
use std::cell::RefCell;

thread_local! {
    static RAN: RefCell<Vec<String>> = RefCell::default();
}
/// Notes that a body ran.
fn ran(name: impl ToString) {
    RAN.with_borrow_mut(|r| r.push(name.to_string()));
}
/// Draws a frame, and returns the bodies that ran for it, in order.
fn update(h: &mut Host) -> String {
    RAN.take();
    h.frame(h_time());
    RAN.take().join(" ")
}
/// A clock that moves on with every frame.
fn h_time() -> f64 {
    thread_local! {
        static TIME: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
    }
    TIME.set(TIME.get() + 1.0);
    TIME.get()
}
fn show<V: View>(root: impl Fn() -> V + 'static) -> Host {
    let mut h = Snapshot::default().host(root);
    update(&mut h);
    h
}
fn tap(h: &mut Host, x: f64, y: f64) {
    let t = h_time();
    h.pointer_down(Point::new(x, y), t);
    h.pointer_up(Point::new(x, y), t);
}
fn glyphs(h: &mut Host) -> Vec<usize> {
    h.frame(h_time()).0.ops.iter().filter_map(|op| if let DrawOp::Glyphs { run, .. } = op { Some(run.glyphs.len()) } else { None }).collect()
}

/// Shows a value it is given, and state it is given to read.
#[view]
struct Leaf {
    name: String,
    value: i32,
    #[state(0)]
    own: i32,
}
impl View for Leaf {
    fn body(self) -> impl View {
        ran(&self.name);
        ui! { Text("{self.value}/{self.own}").onTapGesture { self.own += 1 } }
    }
}

#[test]
fn a_change_runs_only_the_bodies_that_read_it() {
    #[view]
    struct Parent {
        count: State<i32>,
        unread: State<i32>,
    }
    impl View for Parent {
        fn body(self) -> impl View {
            ran("parent");
            ui! {
                VStack {
                    Leaf("same", 1)
                    Leaf("changed", self.count.get())
                    Reader("reader", self.count)
                }
            }
        }
    }
    #[view]
    struct Reader {
        name: String,
        #[binding]
        value: i32,
    }
    impl View for Reader {
        fn body(self) -> impl View {
            ran(&self.name);
            ui! { Text("{self.value}") }
        }
    }
    let (count, unread) = (State::new(0), State::new(0));
    let mut h = show(move || Parent(count, unread));
    assert_eq!(update(&mut h), "", "nothing changed");
    unread.set(1);
    assert_eq!(update(&mut h), "", "nobody reads it");
    count.set(1);
    assert_eq!(update(&mut h), "parent changed reader");
}

#[test]
fn a_child_changes_without_its_parent_or_siblings() {
    #[view]
    struct Parent {}
    impl View for Parent {
        fn body(self) -> impl View {
            ran("parent");
            ui! { VStack(spacing: 0) { Leaf("a", 1).frame(height: 100) Leaf("b", 2).frame(height: 100) } }
        }
    }
    let mut h = show(Parent);
    // The safe area is centred on 451.
    tap(&mut h, 201.0, 401.0);
    assert_eq!(update(&mut h), "a");
    tap(&mut h, 201.0, 501.0);
    assert_eq!(update(&mut h), "b");
}

#[test]
fn a_binding_connects_the_child_that_reads_it_only() {
    #[view]
    struct Parent {
        #[state(false)]
        on: bool,
    }
    impl View for Parent {
        fn body(self) -> impl View {
            ran("parent");
            ui! {
                VStack(spacing: 0) {
                    Toggle("Switch", isOn: $on).frame(height: 100)
                    Child($on)
                }
            }
        }
    }
    #[view]
    struct Child {
        #[binding]
        on: bool,
    }
    impl View for Child {
        fn body(self) -> impl View {
            ran("child");
            ui! { Text("{self.on}").frame(height: 100) }
        }
    }
    let mut h = show(Parent);
    tap(&mut h, 370.0, 401.0);
    assert_eq!(update(&mut h), "child", "the parent passes the state on without reading it");
}

#[test]
fn opening_a_sheet_does_not_run_the_view_it_belongs_to() {
    #[view]
    struct Page {
        #[state(false)]
        open: bool,
    }
    impl View for Page {
        fn body(self) -> impl View {
            ran("page");
            ui! {
                Button("Open") { self.open = true }
                    .frame(width: 200, height: 200)
                    .sheet(isPresented: $open) { Leaf("sheet", 0).frame(height: 400) }
            }
        }
    }
    let mut h = show(Page);
    tap(&mut h, 201.0, 451.0);
    assert_eq!(update(&mut h), "sheet");
    update(&mut h);
    tap(&mut h, 201.0, 451.0);
    assert_eq!(update(&mut h), "sheet", "state inside a sheet still works");
}

#[test]
fn environment_changes_reach_the_views_that_read_them() {
    #[derive(Clone, PartialEq)]
    struct Theme(i32);
    #[view]
    struct Themed {
        #[environment]
        theme: Theme,
    }
    impl View for Themed {
        fn body(self) -> impl View {
            ran(format!("themed{}", self.theme.0));
            Text(self.theme.0)
        }
    }
    #[view]
    struct Middle {}
    impl View for Middle {
        fn body(self) -> impl View {
            ran("middle");
            ui! { VStack { Themed() Leaf("leaf", 0) } }
        }
    }
    let (theme, tint) = (State::new(1), State::new(Color::RED));
    let mut h = show(move || Middle().environment(Theme(theme.get())).foreground_style(tint.get()));
    theme.set(2);
    assert_eq!(update(&mut h), "themed2", "the views between are skipped");
    theme.set(2);
    assert_eq!(update(&mut h), "", "the same value again");
    let color = |h: &mut Host| {
        h.frame(h_time()).0.ops.iter().filter(|op| matches!(op, DrawOp::Glyphs { color, .. } if *color == Color::BLUE.resolve(ColorScheme::Light))).count()
    };
    assert_eq!(color(&mut h), 0);
    tint.set(Color::BLUE);
    assert_eq!(update(&mut h), "middle themed2 leaf", "styles are part of every view");
    assert_eq!(color(&mut h), 2);
}

#[test]
fn rows_run_when_they_change_and_not_when_they_move() {
    #[derive(Clone, PartialEq)]
    struct Item(i32, &'static str);
    impl Identifiable for Item {
        type Id = i32;
        fn id(&self) -> i32 {
            self.0
        }
    }
    #[view]
    struct Row {
        item: Item,
        #[state(0)]
        taps: i32,
    }
    impl View for Row {
        fn body(self) -> impl View {
            ran(format!("{}{}", self.item.1, self.taps));
            ui! { Text(self.item.1).frame(width: 300, height: 40).onTapGesture { self.taps += 1 } }
        }
    }
    let items = State::new(vec![Item(1, "a"), Item(2, "b"), Item(3, "c")]);
    let mut h = show(move || VStack(ForEach(items.get(), Row)).spacing(0));
    tap(&mut h, 201.0, 411.0);
    assert_eq!(update(&mut h), "a1");
    items.update(|i| i[1].1 = "B");
    assert_eq!(update(&mut h), "B0");
    items.update(|i| i.reverse());
    assert_eq!(update(&mut h), "", "rows move without running");
    items.update(|i| i.insert(0, Item(4, "d")));
    assert_eq!(update(&mut h), "d0");
    items.update(|i| i.retain(|i| i.0 == 1));
    assert_eq!(update(&mut h), "");
    tap(&mut h, 201.0, 451.0);
    assert_eq!(update(&mut h), "a2", "its state came along");
}

#[test]
fn a_body_with_a_new_number_of_views_still_fits() {
    #[view]
    struct Several {
        count: State<usize>,
    }
    impl View for Several {
        fn body(self) -> impl View {
            ran("several");
            ui! { for i in 0..self.count.get() { Text("{i}") } }
        }
    }
    let count = State::new(2);
    let mut plain = show(move || VStack((Several(count), Leaf("leaf", 0))));
    let mut padded = show(move || VStack((Several(count).padding(4.0), Leaf("leaf", 0))));
    for n in [3, 0, 1, 5, 0, 2] {
        count.set(n);
        assert_eq!(update(&mut plain), "several");
        assert_eq!(update(&mut padded), "several");
        assert_eq!((glyphs(&mut plain).len(), glyphs(&mut padded).len()), (n + 1, n + 1));
    }
}

#[test]
fn state_reaches_pages_tabs_and_views_built_during_layout() {
    let (hidden, sized) = (State::new(0), State::new(0));
    #[view]
    struct Shows {
        name: String,
        value: State<i32>,
    }
    impl View for Shows {
        fn body(self) -> impl View {
            ran(format!("{}{}", self.name, self.value));
            ui! { Text("{self.value}").navigationTitle("{self.name} {self.value}") }
        }
    }
    let mut h = show(move || {
        ui! {
            TabView {
                Tab("One", systemImage: "star") {
                    GeometryReader { |g| VStack { Text("{g.size.width} {sized}") Shows("inner", sized) } }
                }
                Tab("Two", systemImage: "star") { NavigationStack { Shows("page", hidden) } }
            }
        }
    });
    let digits = |h: &mut Host| glyphs(h);
    let before = digits(&mut h);
    sized.set(1000);
    assert_eq!(update(&mut h), "inner1000");
    assert_ne!(digits(&mut h), before, "a value read in the reader's closure is followed too");
    hidden.set(1000);
    assert_eq!(update(&mut h), "page1000", "also in a tab that is not showing");
    let titles = |h: &mut Host| glyphs(h).iter().filter(|n| **n == "page 1,000".len()).count();
    tap(&mut h, 244.0, 815.0);
    update(&mut h);
    assert!(titles(&mut h) > 0, "the bar shows the new title");
}

#[test]
fn siblings_that_move_animate_when_only_a_child_ran() {
    #[view]
    struct Grows {
        tall: State<bool>,
    }
    impl View for Grows {
        fn body(self) -> impl View {
            ran("grows");
            Color::RED.frame(Frame::new().height(if self.tall.get() { 300.0 } else { 100.0 }))
        }
    }
    let tall = State::new(false);
    let mut h = show(move || VStack((Grows(tall), Color::BLUE.frame(Frame::new().height(100)))).spacing(0));
    let blue = |h: &mut Host, t: f64| {
        let ops = &h.frame(t).0.ops;
        let blue = Color::BLUE.resolve(ColorScheme::Light);
        ops.iter()
            .find_map(|op| {
                if let DrawOp::FillRect { rect, color, transform } = op { (*color == blue).then(|| transform.transform_rect_bbox(*rect).y0) } else { None }
            })
            .unwrap()
    };
    let t = h_time();
    let start = blue(&mut h, t);
    with_animation(Animation::linear(1.0), || tall.set(true));
    RAN.take();
    assert_eq!(blue(&mut h, t), start);
    assert_eq!(RAN.take(), ["grows"]);
    assert!((blue(&mut h, t + 0.5) - start - 50.0).abs() < 0.1);
    assert!((blue(&mut h, t + 1.1) - start - 100.0).abs() < 0.1);
    // The animation was for that change alone.
    tall.set(false);
    assert_eq!(blue(&mut h, t + 2.0), start);
}

#[test]
fn an_animation_that_changed_nothing_does_not_wait_for_the_next_change() {
    let (unread, wide) = (State::new(0), State::new(false));
    let mut h = show(move || Color::RED.frame(Frame::new().width(if wide.get() { 200.0 } else { 100.0 }).height(10)));
    with_animation(Animation::linear(1.0), || unread.set(1));
    update(&mut h);
    wide.set(true);
    assert_eq!(h.frame(h_time()).1, NextFrame::Idle);
}

#[test]
fn equatable_compares_views_with_their_own_operator() {
    #[view]
    struct Rounded {
        value: f64,
        // Not comparable, so the view would run whenever its parent does.
        format: std::rc::Rc<dyn Fn(f64) -> String>,
    }
    impl PartialEq for Rounded {
        fn eq(&self, other: &Self) -> bool {
            self.value.round() == other.value.round()
        }
    }
    impl View for Rounded {
        fn body(self) -> impl View {
            ran("rounded");
            Text((self.format)(self.value))
        }
    }
    let value = State::new(1.0);
    let format: std::rc::Rc<dyn Fn(f64) -> String> = std::rc::Rc::new(|v| format!("{v:.0}"));
    let f = format.clone();
    let mut plain = show(move || Rounded(value.get(), f.clone()));
    let mut equatable = show(move || Rounded(value.get(), format.clone()).equatable());
    for (v, runs) in [(1.2, ""), (1.4, ""), (1.6, "rounded")] {
        value.set(v);
        assert_eq!(update(&mut plain), "rounded");
        assert_eq!(update(&mut equatable), runs);
    }
}

#[test]
fn built_in_controls_run_nothing_that_did_not_change() {
    #[view]
    struct Screen {
        name: String,
    }
    impl View for Screen {
        fn body(self) -> impl View {
            ran(&self.name);
            ui! {
                VStack {
                    NavigationLink("Open") { Leaf("detail", 0) }.frame(width: 200, height: 100)
                    TextField("Name", text: Binding::constant(String::new())).frame(width: 200, height: 100)
                }
                .navigationTitle("Title")
            }
        }
    }
    #[view]
    struct App {
        #[state(0)]
        tab: usize,
    }
    impl View for App {
        fn body(self) -> impl View {
            ran("app");
            ui! {
                TabView(selection: $tab) {
                    NavigationStack { Screen("first") }.tabItem("One", systemImage: "star")
                    Screen("second").tabItem("Two", systemImage: "star")
                }
            }
        }
    }
    let mut h = show(App);
    tap(&mut h, 244.0, 815.0);
    assert_eq!(update(&mut h), "", "both tabs exist already");
    tap(&mut h, 158.0, 815.0);
    assert_eq!(update(&mut h), "");
    let middle = (168.0 + 779.0) / 2.0;
    tap(&mut h, 201.0, middle - 54.0);
    assert_eq!(update(&mut h), "detail", "pushing a page builds that page");
    update(&mut h);
    assert!(h.go_back(h_time()));
    update(&mut h);
    assert_eq!(update(&mut h), "");
    tap(&mut h, 201.0, middle + 54.0);
    assert!(h.wants_keyboard());
    assert_eq!(update(&mut h), "", "moving the focus concerns the field alone");
}

// Models

#[observable]
#[derive(Default, Debug)]
struct Cart {
    items: Vec<&'static str>,
    coupon: String,
    total: i32,
    #[observation_ignored]
    calls: std::cell::Cell<i32>,
}
impl Cart {
    fn add(&self, item: &'static str) {
        self.calls.set(self.calls.get() + 1);
        self.items.update(|i| i.push(item));
        self.total.update(|t| *t += 5);
    }
}

#[test]
fn views_follow_the_fields_of_a_model_they_read() {
    #[view]
    struct Items {
        cart: Cart,
    }
    impl View for Items {
        fn body(self) -> impl View {
            ran("items");
            Text(self.cart.items.with(Vec::len))
        }
    }
    #[view]
    struct Coupon {
        #[environment]
        cart: Cart,
    }
    impl View for Coupon {
        fn body(self) -> impl View {
            ran("coupon");
            ui! {
                VStack(spacing: 0) {
                    Text("{self.cart.coupon}").frame(height: 100)
                    TextField("Code", text: $cart.coupon).frame(height: 100)
                }
            }
        }
    }
    let cart = Cart::default();
    let c = cart.clone();
    let mut h = show(move || VStack((Items(c.clone()), Coupon())).environment(c.clone()));
    cart.add("pear");
    assert_eq!(update(&mut h), "items");
    cart.coupon.set("X");
    assert_eq!(update(&mut h), "coupon");
    cart.calls.set(9);
    cart.total.set(1);
    assert_eq!(update(&mut h), "", "nobody reads the total");
    assert_eq!(format!("{cart:?}"), r#"Cart { items: ["pear"], coupon: "X", total: 1, calls: Cell { value: 9 } }"#);
    assert!(cart == cart.clone() && cart != Cart::default());
}

#[test]
fn a_state_object_belongs_to_its_view() {
    thread_local! {
        static MADE: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    }
    #[view]
    struct Shop {
        first: &'static str,
        reruns: i32,
        #[state(10)]
        before: i32,
        #[state_object({ MADE.set(MADE.get() + 1); Cart(vec![first], "none", 0, Default::default()) })]
        cart: Cart,
        #[state(20)]
        after: i32,
    }
    impl View for Shop {
        fn body(self) -> impl View {
            ran(format!("{}:{}:{}:{}", self.cart.items.get().join("+"), self.cart.coupon, self.before, self.after));
            ui! {
                Rectangle().onTapGesture {
                    self.cart.add("fig");
                    self.cart.coupon = "half";
                    self.cart.total += 1;
                    self.before += 1;
                    self.after += 1;
                }
            }
        }
    }
    let (reruns, shown) = (State::new(0), State::new(true));
    let mut h = show(move || shown.get().then(|| Shop("pear", reruns.get())));
    tap(&mut h, 201.0, 451.0);
    assert_eq!(update(&mut h), "pear+fig:half:11:21");
    reruns.set(1);
    assert_eq!(update(&mut h), "pear+fig:half:11:21", "the parent does not make a new one");
    assert_eq!(MADE.get(), 1);
    shown.set(false);
    update(&mut h);
    shown.set(true);
    assert_eq!(update(&mut h), "pear:none:10:20");
}

#[test]
fn bindings_lead_to_fields_of_plain_values_too() {
    #[derive(Clone, PartialEq, Default)]
    struct Address {
        city: String,
    }
    #[derive(Clone, PartialEq, Default)]
    struct User {
        name: String,
        address: Address,
    }
    #[view]
    struct Field {
        label: String,
        #[binding]
        text: String,
    }
    impl View for Field {
        fn body(self) -> impl View {
            ran(format!("{}={}", self.label, self.text));
            ui! { Rectangle().onTapGesture { self.text = format!("{}!", self.text.get()) } }
        }
    }
    #[view]
    struct Form {
        #[state(User { name: "Ann".into(), address: Address { city: "Hue".into() } })]
        user: User,
        #[state(0)]
        other: i32,
    }
    impl View for Form {
        fn body(self) -> impl View {
            ran(format!("form{}", self.other));
            ui! {
                VStack(spacing: 0) {
                    Field("name", $user.name)
                    Field("city", $user.address.city)
                    Rectangle().onTapGesture { self.other += 1 }
                }
            }
        }
    }
    let mut h = show(Form);
    tap(&mut h, 201.0, 450.0);
    assert_eq!(update(&mut h), "name=Ann city=Hue!", "both read the user");
    tap(&mut h, 201.0, 700.0);
    assert_eq!(update(&mut h), "form1", "the bindings are the same as before");
}

// Values that go up and down the tree

struct Density;
impl EnvironmentKey for Density {
    type Value = f64;
    fn default_value() -> f64 {
        1.0
    }
}
struct Names;
impl PreferenceKey for Names {
    type Value = Vec<String>;
    fn default_value() -> Vec<String> {
        vec!["none".into()]
    }
    fn reduce(value: &mut Vec<String>, next: Vec<String>) {
        value.extend(next);
    }
}

#[test]
fn environment_keys_have_defaults_and_can_be_replaced() {
    #[view]
    struct Dense {
        #[environment(Density)]
        density: f64,
    }
    impl View for Dense {
        fn body(self) -> impl View {
            ran(*self.density);
            Color::RED
        }
    }
    let density = State::new(0.5);
    let mut h = show(move || ui! { VStack { Dense() VStack { Dense() }.environment(Density, density.get()) } });
    density.set(0.25);
    assert_eq!(update(&mut h), "0.25");
    h.reuse_nothing();
    density.set(0.75);
    assert_eq!(update(&mut h), "1 0.75");
}

#[test]
fn preferences_reach_the_views_above_in_order() {
    #[view]
    struct Says {
        name: String,
        #[state(false)]
        loud: bool,
    }
    impl View for Says {
        fn body(self) -> impl View {
            ran(&self.name);
            let name = if self.loud.get() { self.name.to_uppercase() } else { self.name.clone() };
            ui! { Rectangle().preference(key: Names, value: vec![name]).onTapGesture { self.loud.toggle() } }
        }
    }
    let (heard, shown) = (State::new(Vec::new()), State::new(true));
    let mut h = show(move || {
        ui! {
            VStack(spacing: 0) {
                if shown.get() { Says("a") Says("b") }
                Says("hidden").preference(key: Names, value: vec!["c".to_string()])
            }
            .onPreferenceChange(Names) { |names| heard.set(names) }
        }
    });
    assert_eq!(heard.get(), ["a", "b", "c"]);
    tap(&mut h, 201.0, 451.0);
    assert_eq!(update(&mut h), "b");
    assert_eq!(heard.get(), ["a", "B", "c"]);
    shown.set(false);
    update(&mut h);
    assert_eq!(heard.get(), ["c"]);
}

#[test]
fn geometry_changes_are_reported_also_while_scrolling() {
    let (tall, sizes, top) = (State::new(false), State::new(Vec::new()), State::new(0.0));
    let mut h = show(move || {
        ui! {
            ScrollView {
                VStack(spacing: 0) {
                    Color.red
                        .frame(height: if tall.get() { 300.0 } else { 100.0 })
                        .onGeometryChange(of: |g| g.size.height) { |v| _ = sizes.update(|s| s.push(v)) }
                        .onGeometryChange(of: |g| g.frame.y0) { |v| top.set(v) }
                    Color.blue.frame(height: 2000)
                }
            }
        }
    });
    assert_eq!((sizes.get(), top.get()), (vec![100.0], 62.0));
    tall.set(true);
    update(&mut h);
    assert_eq!(sizes.get(), [100.0, 300.0]);
    h.wheel(Point::new(200.0, 400.0), rustui::geometry::Vec2::new(0.0, -40.0), h_time());
    update(&mut h);
    assert_eq!((sizes.get().len(), top.get()), (2, 22.0));
}

#[test]
fn visual_effects_follow_state_without_running_bodies() {
    #[view]
    struct Dragged {
        #[state(0.0)]
        x: f64,
    }
    impl View for Dragged {
        fn body(self) -> impl View {
            ran("dragged");
            ui! {
                Color.red.frame(width: 100, height: 100)
                    .onTapGesture { ran("tap") }
                    .visualEffect { |effect, g| effect.offset(x: self.x.get(), y: 0).opacity(1.0 - self.x.get() / g.frame.x1) }
                    .onAppear { X.set(Some(self.x)) }
            }
        }
    }
    thread_local! {
        static X: std::cell::Cell<Option<State<f64>>> = const { std::cell::Cell::new(None) };
    }
    let mut h = show(Dragged);
    let left = |h: &mut Host| {
        let red = Color::RED.resolve(ColorScheme::Light);
        let ops = &h.frame(h_time()).0.ops;
        let faded = ops.iter().any(|op| matches!(op, DrawOp::PushOpacity(a) if *a < 1.0));
        let x = ops
            .iter()
            .find_map(|op| if let DrawOp::FillRect { color, transform, .. } = op { (*color == red).then(|| transform.translation().x) } else { None });
        (x.unwrap(), faded)
    };
    assert_eq!(left(&mut h), (151.0, false));
    X.get().unwrap().set(120.0);
    assert!(h.needs_frame());
    assert_eq!(left(&mut h), (271.0, true));
    assert_eq!(update(&mut h), "");
    tap(&mut h, 360.0, 451.0);
    assert_eq!(RAN.take(), ["tap"], "it can be touched where it is shown");
}
