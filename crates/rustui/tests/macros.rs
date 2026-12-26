//! What `ui!` and `#[view]` accept, and that it means the same as plain Rust.

use rustui::Snapshot;
use rustui::editing::TextEvent;
use rustui::geometry::Point;
use rustui::host::{Host, NextFrame};
use rustui::prelude::*;
use rustui::scene::DrawOp;

fn show<V: View>(root: impl Fn() -> V + 'static) -> Host {
    let mut h = Snapshot::default().host(root);
    settle(&mut h, 0.0);
    h
}
fn settle(h: &mut Host, from: f64) {
    let mut t = from;
    while h.frame(t).1 == NextFrame::Now && t < from + 5.0 {
        t += 1.0 / 60.0;
    }
}
fn ops(ops: &[DrawOp]) -> Vec<String> {
    let c = |c: &[f32; 4]| c.map(|v| (v * 255.0).round() as u8);
    ops.iter()
        .map(|op| match op {
            DrawOp::Fill { path, brush, transform } => format!("fill {:?} {brush:?} {transform:?}", path.elements()),
            DrawOp::FillRect { rect, color, transform } => format!("rect {rect:?} {:?} {transform:?}", c(color)),
            DrawOp::Group { .. } | DrawOp::Material { .. } | DrawOp::Texture { .. } | DrawOp::Native { .. } => "effect".into(),
            DrawOp::Stroke { path, style, transform, .. } => format!("stroke {:?} {style:?} {transform:?}", path.elements()),
            DrawOp::Glyphs { run, color, transform, .. } => format!("text {:?} {} {:?} {transform:?}", run.glyphs, run.size, c(color)),
            DrawOp::Shadow { rect, radius, blur, color, transform } => format!("shadow {rect:?} {radius} {blur} {:?} {transform:?}", c(color)),
            DrawOp::Image { rect, transform, .. } => format!("image {rect:?} {transform:?}"),
            DrawOp::PushClip { path, transform } => format!("clip {:?} {transform:?}", path.elements()),
            DrawOp::PushOpacity(a) => format!("opacity {a}"),
            DrawOp::Pop => "pop".into(),
            DrawOp::Lens { lens, content } => format!("{lens:?} {:?}", self::ops(content)),
            DrawOp::Glass(layer) => format!("{layer:?}"),
            DrawOp::ScrollEdge { rect, transform, .. } => format!("scroll edge {rect:?} {transform:?}"),
        })
        .collect()
}
#[track_caller]
fn same<A: View, B: View>(a: impl Fn() -> A + 'static, b: impl Fn() -> B + 'static) {
    let (mut a, mut b) = (show(a), show(b));
    let (a, b) = (ops(&a.frame(9.0).0.ops), ops(&b.frame(9.0).0.ops));
    assert!(a.len() > 1, "nothing was drawn");
    assert_eq!(a, b);
}

#[test]
fn glass_reads_like_swift() {
    same(
        || {
            ui! {
                GlassEffectContainer(spacing: 40) {
                    Text("A").glassEffect()
                    Text("B").glassEffect(.clear.tint(.orange).interactive(), in: .rect(cornerRadius: 12))
                    Text("C").glassEffect(in: Circle())
                    Button("D") {}.buttonStyle(.glassProminent).controlSize(.large)
                }
            }
        },
        || {
            GlassEffectContainer((
                Text("A").glass_effect(Glass::REGULAR, Capsule()),
                Text("B").glass_effect(Glass::CLEAR.tint(Color::ORANGE).interactive(), RoundedRectangle(12)),
                Text("C").glass_effect(Glass::REGULAR, GlassOutline::CIRCLE),
                Button("D", || {}).button_style(ButtonStyle::GLASS_PROMINENT).control_size(ControlSize::LARGE),
            ))
            .spacing(40)
        },
    );
}

#[test]
fn builder_syntax_matches_plain_rust() {
    same(
        || {
            ui! {
                VStack(alignment: .leading, spacing: 12) {
                    Text("Title").font(.title.bold()).foregroundStyle(.blue)
                    HStack {
                        Circle().fill(.red).frame(width: 20, height: 20)
                        Spacer(minLength: 30)
                        Text("End").fontWeight(.semibold)
                    }
                    RoundedRectangle(cornerRadius: 8)
                        .stroke(.gray.opacity(0.5), lineWidth: 2)
                        .frame(maxWidth: .infinity, minHeight: 40, alignment: .center)
                }
                .padding(.horizontal, 16)
                .padding()
                .background(Color.yellow)
                .shadow(color: .black, radius: 4, y: 2)
            }
        },
        || {
            VStack((
                Text("Title").font(Font::TITLE.bold()).foreground_style(Color::BLUE),
                HStack((
                    Circle().fill(Color::RED).frame(Frame::new().width(20).height(20)),
                    Spacer().min_length(30),
                    Text("End").font_weight(FontWeight::SEMIBOLD),
                )),
                RoundedRectangle(8)
                    .stroke(Color::GRAY.opacity(0.5), 2)
                    .frame(Frame::new().max_width(f64::INFINITY).min_height(40).alignment(Alignment::CENTER)),
            ))
            .alignment(HorizontalAlignment::LEADING)
            .spacing(12)
            .padding((Edge::HORIZONTAL, 16))
            .padding(())
            .background(Color::YELLOW)
            .shadow(Shadow::new().color(Color::BLACK).radius(4).y(2))
        },
    );
}

#[test]
fn control_flow_builds_the_chosen_branch() {
    for n in 0..4 {
        same(
            move || {
                ui! {
                    VStack {
                        let label = n * 10;
                        if n > 2 { Text("many") } else if n == 2 { Text("two") } else { Text("few") }
                        if let Some(x) = (n == 1).then_some(7) { Text("got {x}") }
                        match n {
                            0 => Text("zero")
                            1 | 2 => { Text("some") }
                            _ => Color.green
                        }
                        for i in 0..n { Text("{i} of {label:>3}") }
                    }
                }
            },
            move || {
                VStack((
                    Text(if n > 2 {
                        "many"
                    } else if n == 2 {
                        "two"
                    } else {
                        "few"
                    }),
                    (n == 1).then(|| Text("got 7")),
                    match n {
                        0 => Either::Left(Text("zero")),
                        1 | 2 => Either::Left(Text("some")),
                        _ => Either::Right(Color::GREEN),
                    },
                    ForEach(0..n, move |i| Text(format!("{i} of {:>3}", n * 10))),
                ))
            },
        );
    }
}

#[view]
struct Editor {
    title: String,
    #[state(1)]
    count: i32,
    #[state("draft")]
    name: String,
    #[state]
    open: bool,
    #[binding]
    total: i32,
}
impl View for Editor {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 0) {
                Button("a") {
                    self.count += 2;
                    self.count *= 10;
                    self.total = self.count.get();
                    self.name = "{literal}";
                }
                .frame(width: 100, height: 50)
                Button {
                    // The same fields again: closures must not steal them.
                    if self.count == 30 { self.name = self.title.clone() }
                    withAnimation(.linear(duration: 0.1)) { self.open = !self.open.get() }
                } label: {
                    Text("b").frame(width: 100, height: 50)
                }
                Text("{self.title}/{self.name}/{self.count}/{self.open}")
                Child($count, $total)
            }
        }
    }
}

#[view]
struct Child {
    #[binding]
    count: i32,
    #[binding]
    total: i32,
}
impl View for Child {
    fn body(self) -> impl View {
        ui! { Button("c") { self.count -= 1; self.total += self.count.get() } }
    }
}

#[test]
fn property_wrappers_connect_actions_to_text() {
    let total = State::new(0);
    let mut h = show(move || Editor("T", total));
    // The stack is centred between the safe areas: 50 + 50 + 22 + 22 tall.
    let top = 62.0 + (874.0 - 62.0 - 34.0 - 144.0) / 2.0;
    let mut t = 10.0;
    let mut press = |h: &mut Host, y: f64| {
        h.pointer_down(Point::new(201.0, top + y), t);
        h.pointer_up(Point::new(201.0, top + y), t + 0.1);
        settle(h, t + 0.1);
        t += 10.0;
    };
    press(&mut h, 25.0);
    assert_eq!(total.get(), 30);
    press(&mut h, 75.0);
    press(&mut h, 133.0);
    assert_eq!(total.get(), 59);
    let drawn = ops(&h.frame(99.0).0.ops);
    let text = |s: &'static str| ops(&show(move || Text(s)).frame(1.0).0.ops).into_iter().find(|o| o.starts_with("text")).map(|o| o.matches("Glyph").count());
    let longest = drawn.iter().filter(|o| o.starts_with("text")).map(|o| o.matches("Glyph").count()).max();
    assert_eq!(longest, text("T/T/29/true"));
}

#[test]
fn braces_can_be_escaped() {
    same(|| ui! { Text("{{x}} {1 + 1}") }, || Text("{x} 2"));
}

#[test]
fn menus_and_dialogs_read_like_swift() {
    let open = State::new(false);
    same(
        move || {
            ui! {
                VStack {
                    Menu("More") { Button("Copy", systemImage: "doc.on.doc") {} }
                    Text("Ask").padding(4).background(.yellow, in: .rect(cornerRadius: 8))
                        .confirmationDialog("Sure?", isPresented: open, titleVisibility: .visible) {
                            Button("Delete", role: .destructive) {}
                        } message: {
                            Text("Really?")
                        }
                }
            }
        },
        move || {
            let ask = Text("Ask").padding(4).background(GlassOutline::rect(8).fill(Color::YELLOW));
            let ask = ask.confirmation_dialog_with("Sure?", open, Visibility::Visible, Button("Delete", || {}).destructive(), Text("Really?"));
            VStack((Menu("More", Button(Label("Copy", "doc.on.doc"), || {})), ask))
        },
    );
}

#[test]
fn text_fields_read_like_swift() {
    #[derive(Clone, Copy, PartialEq)]
    enum Field {
        Name,
        Mail,
    }
    #[view]
    struct Form {
        #[state]
        name: String,
        #[state]
        mail: String,
        #[focus_state]
        field: Option<Field>,
        #[focus_state]
        writing: bool,
    }
    impl View for Form {
        fn body(self) -> impl View {
            ui! {
                VStack {
                    TextField("Name", text: $name)
                        .focused($field, equals: Field::Name)
                        .submitLabel(.next)
                        .onSubmit { self.field = Some(Field::Mail) }
                    TextField("Mail", text: $mail)
                        .focused($field, equals: Field::Mail)
                        .keyboardType(.emailAddress)
                        .textContentType(.emailAddress)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .onSubmit { self.writing = true }
                    TextField("Message", text: $mail, axis: .vertical).lineLimit(1..=3).focused($writing).textFieldStyle(.roundedBorder)
                    TextEditor(text: $mail)
                    Button("Stop") { self.field = None }
                }
                .scrollDismissesKeyboard(.interactively)
            }
        }
    }
    let mut h = show(Form);
    let traits = |h: &Host| h.focused_field().map(|e| (e.traits().keyboard, e.traits().multiline));
    h.pointer_down(Point::new(200.0, 72.0), 9.0);
    h.pointer_up(Point::new(200.0, 72.0), 9.1);
    h.frame(9.2);
    assert_eq!(traits(&h), Some((KeyboardType::Default, false)));
    for expected in [(KeyboardType::EmailAddress, false), (KeyboardType::Default, true)] {
        h.text_event(TextEvent::Submit, 10.0);
        h.frame(10.0);
        assert_eq!(traits(&h), Some(expected));
    }
}

#[test]
fn accessibility_reads_like_swift() {
    use rustui::accessibility::{AccessibilityAction, AccessibilityAdjustmentDirection as Direction};
    #[view]
    struct Rated {
        #[state(3)]
        stars: i32,
        #[state]
        done: String,
        #[accessibility_focus_state]
        heard: bool,
        #[environment]
        size: DynamicTypeSize,
        #[environment(AccessibilityReduceMotion)]
        still: bool,
    }
    impl View for Rated {
        fn body(self) -> impl View {
            ui! {
                VStack {
                    HStack { Text("A") Text("B") }
                        .accessibilityElement(children: .combine)
                        .accessibilityAddTraits([.isHeader, .isSelected])
                        .accessibilityRemoveTraits(.isStaticText)
                        .accessibilitySortPriority(-1)
                    Circle()
                        .accessibilityElement()
                        .accessibilityLabel("Rating")
                        .accessibilityValue("{self.stars} of 5")
                        .accessibilityIdentifier("rating")
                        .accessibilityFocused($heard)
                        .accessibilityAdjustableAction { |direction| self.stars += if direction == Direction::Increment { 1 } else { -1 } }
                        .accessibilityAction { self.done = "default" }
                        .accessibilityAction(.escape) { self.done = "escape" }
                        .accessibilityAction(named: "Reset") { self.done = "reset" }
                    Text("{self.done}, {*self.size:?}, {*self.still}").accessibilityIdentifier("done").accessibilityHint("Hint")
                    Text("Small").dynamicTypeSize(.small)
                    Text("Limited").dynamicTypeSize(.small ..= .xxLarge)
                    Text("Hidden").accessibilityHidden(true)
                    Text(1234.5, format: .currency(code: "USD"))
                    Text(1234, format: .number.grouping(false))
                }
            }
        }
    }
    let mut h = show(Rated);
    let tree = format!("{:?}", h.accessibility());
    for line in [
        "\"Rating\" [IS_BUTTON] value=\"3 of 5\" id=\"rating\" action=\"Reset\"",
        "\", Large, false\" [IS_STATIC_TEXT] hint=\"Hint\" id=\"done\"",
        "\"Small\" [IS_STATIC_TEXT]",
        "\"$1,234.50\"",
        "\"1234\"",
        "\"A, B\" [IS_HEADER IS_SELECTED]",
    ] {
        assert!(tree.contains(line), "no {line} in\n{tree}");
    }
    assert!(!tree.contains("Hidden"));
    let rating = h.accessibility().element("rating").unwrap().id;
    for (action, expected) in [
        (AccessibilityAction::Adjust(Direction::Increment), "4 of 5"),
        (AccessibilityAction::Activate, "default,"),
        (AccessibilityAction::Escape, "escape,"),
        (AccessibilityAction::Custom(0), "reset,"),
    ] {
        h.perform(rating, action, 9.0).unwrap();
        assert!(format!("{:?}", h.accessibility()).contains(expected), "{action:?}");
    }
}

#[test]
fn views_of_an_app_have_labels_too() {
    #[view]
    struct Pair<T: std::fmt::Display + Clone + 'static> {
        first_name: String,
        // As some of RustUI's own views have.
        spacing: T,
    }
    impl<T: std::fmt::Display + Clone + 'static> View for Pair<T> {
        fn body(self) -> impl View {
            Text(format!("{} {}", self.first_name, self.spacing))
        }
    }
    same(|| ui! { Pair(firstName: "A", spacing: 4) }, || Text("A 4"));
    same(|| ui! { Pair("A", spacing: 4).padding(8) }, || Text("A 4").padding(8));
}
