//! What VoiceOver finds, checked against what it finds in SwiftUI.

use crate::accessibility::*;
use crate::geometry::*;
use crate::host::Host;
use crate::resource::LocalizedStringResource;
use crate::scene::DrawOp;
use crate::state::{Binding, State};
use crate::style::*;
use crate::view::*;
use crate::views::*;

fn host<V: View>(root: impl Fn() -> V + 'static) -> Host {
    let mut h = Host::new(root);
    h.resize(Size::new(400.0, 800.0), Insets::ZERO);
    h.frame(0.0);
    h
}
/// The tree without its frames.
fn read(h: &mut Host) -> String {
    let all = format!("{:?}", h.accessibility());
    all.lines().map(|l| l.rsplit_once(" (").map_or(l, |l| l.0)).collect::<Vec<_>>().join("\n")
}
#[track_caller]
fn expect<V: View>(root: impl Fn() -> V + 'static, wanted: &str) {
    let found = read(&mut host(root));
    let wanted: Vec<&str> = wanted.lines().filter(|l| !l.trim().is_empty()).collect();
    let margin = wanted.first().map_or(0, |l| l.len() - l.trim_start().len());
    assert_eq!(found, wanted.iter().map(|l| &l[margin..]).collect::<Vec<_>>().join("\n"));
}
fn act(h: &mut Host, name: &str, action: AccessibilityAction) -> Option<String> {
    let id = h.accessibility().element(name).unwrap_or_else(|| panic!("no {name} in\n{:?}", h.accessibility())).id;
    h.perform(id, action, 1.0)
}

/// A view with one state, for controls.
#[derive(Clone)]
struct With<T: 'static, F> {
    value: State<T>,
    content: F,
}
impl<T: 'static, F> Dynamic for With<T, F> {
    fn bind(&mut self, cx: &mut crate::BindCx) {
        cx.state(&mut self.value);
    }
}
impl<T: Clone + 'static, V: View, F: Fn(Binding<T>) -> V + Clone + 'static> View for With<T, F> {
    fn body(self) -> impl View {
        (self.content)(self.value.binding())
    }
}
fn with<T: Clone + 'static, V: View>(value: T, content: impl Fn(Binding<T>) -> V + Clone + 'static) -> impl View {
    With { value: State::new(value), content }
}

#[test]
fn text_and_pictures() {
    expect(
        || {
            VStack((
                Text("Hello ") + Text("world"),
                Image::system("heart.fill"),
                Label("Labelled", "wifi"),
                Text("Clear").hidden(),
                Text(""),
                Circle(),
                Circle().accessibility_label("Dot"),
                ProgressView(0.4),
                ProgressView(None),
            ))
        },
        r#"
        "Hello world" [IS_STATIC_TEXT]
        "Love" [IS_IMAGE] id="heart.fill"
        "Labelled" [IS_STATIC_TEXT]
        "Dot" []
        "" [UPDATES_FREQUENTLY] value="40%"
        "In progress" [UPDATES_FREQUENTLY]
        "#,
    );
}

#[test]
fn a_button_is_one_element() {
    expect(
        || {
            VStack((
                Button("Plain", || {}),
                Button("Off", || {}).disabled(true),
                Button(HStack((Image::system("star"), VStack((Text("One"), Text("Two"))), Image::system("chevron.right"))), || {}),
                Button(Image::system("trash"), || {}),
                Button(VStack((Text("A"), Text("B").accessibility_label("Bee"), Text("Hidden").accessibility_hidden(true))), || {}),
                Button("Btn", || {}).accessibility_label("Named").accessibility_hint("Does it"),
            ))
        },
        r#"
        "Plain" [IS_BUTTON]
        "Off" [IS_BUTTON IS_DISABLED]
        "One, Two" [IS_BUTTON]
        "Trash" [IS_BUTTON] id="trash"
        "A, Bee" [IS_BUTTON]
        "Named" [IS_BUTTON] hint="Does it"
        "#,
    );
}

#[test]
fn modifiers_apply_to_every_element_inside() {
    expect(
        || {
            VStack((
                HStack((Text("L1"), Text("L2"))).accessibility_label("Both"),
                HStack((Text("I1"), Text("I2"))).accessibility_identifier("id"),
                Text("p").accessibility_label("inner").accessibility_label("outer"),
                Text("Title").accessibility_add_traits(AccessibilityTraits::IS_HEADER),
                Text("t")
                    .accessibility_remove_traits(AccessibilityTraits::IS_STATIC_TEXT)
                    .accessibility_add_traits([AccessibilityTraits::IS_BUTTON, AccessibilityTraits::IS_SELECTED]),
                Text("Hidden").accessibility_hidden(true),
                Text("Shown").accessibility_hidden(false),
            ))
        },
        r#"
        "Both" [IS_STATIC_TEXT]
        "Both" [IS_STATIC_TEXT]
        "I1" [IS_STATIC_TEXT] id="id"
        "I2" [IS_STATIC_TEXT] id="id"
        "outer" [IS_STATIC_TEXT]
        "Title" [IS_HEADER IS_STATIC_TEXT]
        "t" [IS_BUTTON IS_SELECTED]
        "Shown" [IS_STATIC_TEXT]
        "#,
    );
}

#[test]
fn children_are_ignored_contained_or_combined() {
    use AccessibilityChildBehavior as Children;
    expect(
        || {
            VStack((
                HStack((Text("N1"), Text("N2"))).accessibility_element(Children::IGNORE).accessibility_label("Ignored"),
                HStack((Text("G1"), Text("G2"))).accessibility_element(Children::CONTAIN).accessibility_label("Group"),
                HStack((Text("S1"), Button("Sb", || {}))).accessibility_element(Children::COMBINE),
                HStack((Text("C1"), Image::system("star"), Text("C2").accessibility_value("cv"), Button("Cb", || {}), Button("Cb2", || {})))
                    .accessibility_element(Children::COMBINE),
                HStack((Image::system("star"), Image::system("heart"))).accessibility_element(Children::COMBINE),
            ))
        },
        r#"
        "Ignored" []
        Group "Group"
          "G1" [IS_STATIC_TEXT]
          "G2" [IS_STATIC_TEXT]
        "S1, Sb" [IS_BUTTON] action="Sb"
        "C1, C2, Cb" [IS_BUTTON] value="cv" action="Cb" action="Cb2"
        "Favorite, Love" [IS_IMAGE] id="star"
        "#,
    );
}

#[test]
fn a_higher_priority_is_read_first() {
    let mut h = host(|| VStack((Text("Second"), Text("Last").accessibility_sort_priority(-1), Text("First").accessibility_sort_priority(2))));
    let tree = h.accessibility();
    assert_eq!(tree.elements().iter().map(|e| &e.label[..]).collect::<Vec<_>>(), ["First", "Second", "Last"]);
}

#[test]
fn controls_have_values_and_can_be_changed() {
    let mut h = host(|| {
        with((true, 0.4, 2, 1), |v: Binding<(bool, f64, i32, i32)>| {
            VStack((
                Toggle("Wi-Fi", v.__field(|v| &v.0, |v| &mut v.0)),
                Slider(v.__field(|v| &v.1, |v| &mut v.1), 0.0..=1.0).accessibility_label("Volume"),
                Stepper("Guests", v.__field(|v| &v.2, |v| &mut v.2), 1..=3),
                PickerOptions(v.__field(|v| &v.3, |v| &mut v.3), [(0, "Small"), (1, "Large")]).picker_style(PickerStyle::Segmented),
            ))
        })
    });
    let before = r#""Wi-Fi" [IS_BUTTON IS_TOGGLE] value="1"
"Volume" [] value="40%"
"Guests, Decrement" [IS_BUTTON] value="2" id="Decrement"
"Guests, Increment" [IS_BUTTON] value="2" id="Increment"
Group ""
  "Small" [IS_BUTTON]
  "Large" [IS_BUTTON IS_SELECTED]"#;
    assert_eq!(read(&mut h), before);
    act(&mut h, "Wi-Fi", AccessibilityAction::Activate).unwrap();
    act(&mut h, "Volume", AccessibilityAction::Adjust(AccessibilityAdjustmentDirection::Increment)).unwrap();
    act(&mut h, "Increment", AccessibilityAction::Activate).unwrap();
    act(&mut h, "Small", AccessibilityAction::Activate).unwrap();
    let after = r#""Wi-Fi" [IS_BUTTON IS_TOGGLE] value="0"
"Volume" [] value="50%"
"Guests, Decrement" [IS_BUTTON] value="3" id="Decrement"
"Guests, Increment" [IS_BUTTON IS_DISABLED] value="3" id="Increment"
Group ""
  "Small" [IS_BUTTON IS_SELECTED]
  "Large" [IS_BUTTON]"#;
    assert_eq!(read(&mut h), after);
    assert_eq!(act(&mut h, "Increment", AccessibilityAction::Activate), None);
    assert!(h.needs_frame());
}

#[test]
fn a_row_with_one_thing_in_it_is_as_large_as_the_row() {
    let mut h = host(|| with(true, |on| List(Section("Values", (Toggle("Wi-Fi", on), Text("Text"), HStack((Text("Two"), Spacer(), Text("things"))))))));
    let tree = h.accessibility();
    let frame = |name: &str| tree.element(name).unwrap().frame;
    assert_eq!((frame("Wi-Fi").width(), frame("Wi-Fi").height().round()), (368.0, 54.0));
    assert_eq!(frame("Text").width(), 368.0);
    assert!(frame("Two").width() < 100.0);
    assert!(tree.element("Wi-Fi").unwrap().point.unwrap().x > 300.0);
    assert!(tree.element("Values").unwrap().traits.contains(AccessibilityTraits::IS_HEADER));
}

#[test]
fn what_a_row_can_do_is_offered_as_actions() {
    let root = || {
        with(vec![1, 2, 3], |items| {
            let (delete, reorder) = (items.clone(), items.clone());
            let mail = Text("Mail").swipe_actions(HorizontalEdge::Trailing, true, (Button("Delete", || {}), Button("Flag", || {})));
            let mail = mail.swipe_actions(HorizontalEdge::Leading, true, Button("Read", || {}));
            let all = ForEach(items.get(), |i| Text(format!("Item {i}")));
            let all = all.on_delete(move |at: IndexSet| delete.update(|v| v.remove_at(&at))).on_move(move |from: IndexSet, to| {
                reorder.update(|v| v.move_to(&from, to));
            });
            NavigationStack(List((mail, all)).toolbar(EditButton()))
        })
    };
    let mut h = host(root);
    let found = read(&mut h);
    let line = |name: &str, found: &str| {
        found.lines().find(|l| l.contains(&format!("{name:?}"))).unwrap_or_else(|| panic!("no {name} in\n{found}")).trim().to_string()
    };
    assert_eq!(line("Mail", &found), r#""Mail" [IS_STATIC_TEXT] action="Read" action="Flag" action="Delete""#);
    assert_eq!(line("Item 1", &found), r#""Item 1" [IS_STATIC_TEXT] action="Delete" action="Move down""#);

    let action = |h: &mut Host, name: &str, action: &str| {
        let i = h.accessibility().element(name).unwrap().actions.iter().position(|a| a.0 == action).unwrap();
        act(h, name, AccessibilityAction::Custom(i)).unwrap();
        for i in 2..90 {
            h.frame(f64::from(i) / 30.0);
        }
    };
    let order = |h: &mut Host| read(h).lines().filter(|l| l.contains("\"Item")).map(|l| l.trim()[6..7].to_string()).collect::<String>();
    action(&mut h, "Item 1", "Move down");
    assert_eq!(order(&mut h), "213");
    action(&mut h, "Item 3", "Move up");
    assert_eq!(order(&mut h), "231");
    action(&mut h, "Item 3", "Delete");
    assert_eq!(order(&mut h), "21");

    act(&mut h, "Edit", AccessibilityAction::Activate).unwrap();
    h.frame(5.0);
    let found = read(&mut h);
    assert_eq!(line("Item 2", &found), r#""Item 2" [IS_STATIC_TEXT] action="Delete""#);
    assert_eq!(line("Reorder Item 2", &found), r#""Reorder Item 2" [] action="Move down""#);
}

#[test]
fn rows_say_whether_they_are_selected_and_what_their_badge_is() {
    let root = || {
        with(Some(2), |chosen| {
            List((ForEach([1, 2], |i| Text(format!("Row {i}")).tag(i)), Text("Inbox").badge(3), Button("Sent", || {}).badge("New"))).selection(chosen)
        })
    };
    let mut h = host(root);
    act(&mut h, "Row 1", AccessibilityAction::Activate).unwrap();
    h.frame(1.0);
    assert_eq!(
        read(&mut h),
        r#"
Scroll ""
  "Row 1" [IS_SELECTED IS_STATIC_TEXT]
  "Row 2" [IS_STATIC_TEXT]
  "Inbox" [IS_STATIC_TEXT] value="3"
  "Sent" [IS_BUTTON] value="New""#
            .trim_start()
    );
}

#[test]
fn pickers_of_every_style() {
    let day = Date(2026, 3, 18).at(14, 5);
    expect(
        || {
            with(1, |n| {
                let options = || (Text("Small").tag(0), Text("Medium").tag(1));
                List((
                    Picker("Size", n.clone(), options()),
                    Picker("Link", n.clone(), options()).picker_style(PickerStyle::NavigationLink),
                    Picker("Wheel", n.clone(), options()).picker_style(PickerStyle::Wheel),
                    Picker("Inline", n, options()).picker_style(PickerStyle::Inline),
                ))
            })
        },
        r#"
        Scroll ""
          "Size, Medium" [IS_BUTTON]
          "Link, Medium" [IS_BUTTON]
          "Wheel" [] value="Medium"
          "Inline" [IS_HEADER IS_STATIC_TEXT]
          "Small" [IS_BUTTON]
          "Medium" [IS_BUTTON IS_SELECTED]
        "#,
    );
    expect(
        move || {
            with(day, |d| {
                VStack((
                    DatePicker("Due", d.clone()),
                    DatePicker("Day", d.clone()).displayed_components(DatePickerComponents::DATE).labels_hidden(),
                    DatePicker("Start", d).displayed_components(DatePickerComponents::DATE).date_picker_style(DatePickerStyle::Wheel),
                ))
            })
        },
        r#"
        "Due, Mar 18, 2026" [IS_BUTTON]
        "Due, 2:05\u{202f}PM" [IS_BUTTON]
        "Day, Mar 18, 2026" [IS_BUTTON]
        "Start" [IS_STATIC_TEXT]
        "Month" [] value="March"
        "Day" [] value="18"
        "Year" [] value="2026"
        "#,
    );
}

#[test]
fn a_calendar_turns_its_pages_and_names_its_days() {
    let day = Date(2026, 3, 18);
    let mut h =
        host(move || with(day, |d| DatePicker("Due", d).displayed_components(DatePickerComponents::DATE).date_picker_style(DatePickerStyle::Graphical)));
    let found = read(&mut h);
    assert!(found.contains(r#""Month" [IS_BUTTON] value="March 2026" hint="Double-tap to change month and year""#), "{found}");
    assert!(found.contains(r#""Wednesday, March 18" [IS_BUTTON IS_SELECTED]"#), "{found}");
    act(&mut h, "Month", AccessibilityAction::Adjust(AccessibilityAdjustmentDirection::Increment)).unwrap();
    h.frame(2.0);
    act(&mut h, "Friday, April 3", AccessibilityAction::Activate).unwrap();
    h.frame(3.0);
    assert!(read(&mut h).contains(r#""Friday, April 3" [IS_BUTTON IS_SELECTED]"#));
}

#[test]
fn gauges_and_boxes_speak_as_one() {
    expect(
        || {
            let gauge = || Gauge(40, 0..=200, "Heat").current_value_label("40 degrees").minimum_value_label("lo").maximum_value_label("hi");
            VStack((
                gauge(),
                gauge().gauge_style(GaugeStyle::AccessoryCircular),
                gauge().gauge_style(GaugeStyle::AccessoryLinear),
                ProgressView(0.3).label("Loading"),
                ProgressView(None).label("Waiting"),
                LabeledContent("Name", "Ann"),
                GroupBox("Box", Text("Inside")),
                Link("Website", "https://example.com"),
            ))
        },
        r#"
        "Heat, 40 degrees" [IS_STATIC_TEXT] value="20%"
        "Heat, 40 degrees" [IS_STATIC_TEXT] value="20%"
        "Heat, 40 degrees" [IS_STATIC_TEXT] value="20%"
        "Loading" [IS_STATIC_TEXT UPDATES_FREQUENTLY] value="30%"
        "Waiting" [IS_STATIC_TEXT UPDATES_FREQUENTLY]
        "Name, Ann" [IS_STATIC_TEXT]
        "Box" [IS_HEADER IS_STATIC_TEXT]
        "Inside" [IS_STATIC_TEXT]
        "Website" [IS_LINK]
        "#,
    );
}

#[test]
fn a_colour_has_a_name() {
    let mut h = host(|| with(Color::rgb(1.0, 0.0, 0.0), |c| ColorPicker("Tint", c)));
    assert_eq!(read(&mut h), r##""Tint" [IS_BUTTON] value="#FF0000""##);
    act(&mut h, "Tint", AccessibilityAction::Activate).unwrap();
    for i in 2..40 {
        h.frame(f64::from(i) / 30.0);
    }
    act(&mut h, "#FFFFFF", AccessibilityAction::Activate).unwrap();
    h.frame(2.0);
    assert!(read(&mut h).contains(r##""#FFFFFF" [IS_BUTTON IS_SELECTED]"##), "{}", read(&mut h));
}

#[test]
fn pages_and_sheets_can_be_changed_without_dragging() {
    let mut h = host(|| with(0usize, |page| TabView((Text("One"), Text("Two"))).selection(page).tab_view_style(TabViewStyle::Page)));
    assert_eq!(read(&mut h), "\"One\" [IS_STATIC_TEXT]\n\"\" [UPDATES_FREQUENTLY] value=\"Page 1 of 2\"");
    let dots = h.accessibility().elements()[1].id;
    h.perform(dots, AccessibilityAction::Adjust(AccessibilityAdjustmentDirection::Increment), 1.0).unwrap();
    assert!(read(&mut h).starts_with("\"Two\""));

    let sheet = || Text("Inside").presentation_detents([PresentationDetent::Medium, PresentationDetent::Large]);
    let mut h = host(move || with(true, move |on| Text("Behind").sheet(on, sheet)));
    for i in 1..60 {
        h.frame(f64::from(i) / 30.0);
    }
    let grabber = |h: &mut Host| read(h).lines().find(|l| l.contains("Grabber")).unwrap().trim().to_string();
    let half = r#""Sheet Grabber" [IS_BUTTON] value="Half screen" hint="Double tap to expand the sheet." id="SheetGrabber""#;
    assert_eq!(grabber(&mut h), half);
    act(&mut h, "Sheet Grabber", AccessibilityAction::Activate).unwrap();
    assert!(grabber(&mut h).contains(r#"value="Expanded""#));
    act(&mut h, "Sheet Grabber", AccessibilityAction::Activate).unwrap();
    assert_eq!(grabber(&mut h), half);
}

#[test]
fn a_page_starts_with_its_bar_and_changes_the_screen() {
    let mut h = host(|| {
        NavigationStack(
            List(NavigationLink("Open", || Text("Inside").navigation_title("Second"))).navigation_title("First").toolbar(Button(Label("Add", "plus"), || {})),
        )
    });
    let first = h.accessibility().screen;
    let bar = r#""Add" [IS_BUTTON]
"First" [IS_HEADER IS_STATIC_TEXT]
Scroll ""
  "Open" [IS_BUTTON]"#;
    assert_eq!(read(&mut h), bar);
    act(&mut h, "Open", AccessibilityAction::Activate).unwrap();
    let page = r#""Back" [IS_BUTTON] id="BackButton"
"Second" [IS_HEADER IS_STATIC_TEXT]
"Inside" [IS_STATIC_TEXT]"#;
    assert_eq!(read(&mut h), page);
    assert_ne!(h.accessibility().screen, first);
    act(&mut h, "Inside", AccessibilityAction::Escape).unwrap();
    for i in 0..60 {
        h.frame(1.0 + f64::from(i) / 60.0);
    }
    assert_eq!(read(&mut h), bar);
    assert_eq!(h.accessibility().screen, first);
}

#[test]
fn tabs_are_named_and_say_which_is_chosen() {
    let mut h = host(|| TabView((Text("One").tab_item("Home", "house"), Text("Two").tab_item("Settings", "gearshape"))));
    let tabs = |a: &str, b: &str, page: &str| format!("{page:?} [IS_STATIC_TEXT]\nGroup \"\"\n  \"Home\" [IS_BUTTON{a}]\n  \"Settings\" [IS_BUTTON{b}]");
    assert_eq!(read(&mut h), tabs(" IS_SELECTED", "", "One"));
    let screen = h.accessibility().screen;
    act(&mut h, "Settings", AccessibilityAction::Activate).unwrap();
    assert_eq!(read(&mut h), tabs("", " IS_SELECTED", "Two"));
    assert_ne!(h.accessibility().screen, screen);
}

#[test]
fn what_is_presented_hides_the_rest_and_can_be_left() {
    for kind in 0..4 {
        let mut h = host(move || {
            with(false, move |open| {
                let start = open.clone();
                let button = Button("Open", move || start.set(true));
                match kind {
                    0 => AnyView(button.sheet(open, || Text("Inside"))),
                    1 => AnyView(button.alert("Inside", open, "", [])),
                    2 => AnyView(button.popover(open, Text("Inside"))),
                    _ => AnyView(button.confirmation_dialog("Inside", open, Button("Yes", || {}), Text("Inside"))),
                }
            })
        });
        act(&mut h, "Open", AccessibilityAction::Activate).unwrap();
        let tree = h.accessibility();
        assert!(tree.element("Open").is_none() && tree.element("Inside").is_some(), "{tree:?}");
        assert_eq!(tree.nodes[0].container, Some(ContainerKind::Modal));
        assert_eq!(tree.element("Dismiss popup").is_some(), kind != 1);
        act(&mut h, "Inside", AccessibilityAction::Escape).unwrap();
        assert!(h.accessibility().element("Open").is_some());
    }
}

#[test]
fn menus_open_and_offer_their_items() {
    let mut h = host(|| {
        VStack((
            Menu("Menu", (Button(Label("Copy", "doc.on.doc"), || {}), Divider(), Button("Delete", || {}))),
            Text("Hold").context_menu(Button("Share", || {})),
        ))
    });
    let closed = r#""Menu" [IS_BUTTON]
"Hold" [IS_STATIC_TEXT] action="Show context menu""#;
    assert_eq!(read(&mut h), closed);
    act(&mut h, "Menu", AccessibilityAction::Activate).unwrap();
    let elements = |h: &mut Host| h.accessibility().elements().iter().map(|e| e.label.clone()).collect::<Vec<_>>();
    assert_eq!(elements(&mut h), ["Copy", "Delete", "Dismiss popup"]);
    act(&mut h, "Copy", AccessibilityAction::Activate).unwrap();
    act(&mut h, "Hold", AccessibilityAction::Custom(0)).unwrap();
    assert_eq!(elements(&mut h), ["Share", "Dismiss popup"]);
}

#[test]
fn custom_actions_run() {
    let mut h = host(|| {
        with(0, |n: Binding<i32>| {
            let (a, b, c, d) = (n.clone(), n.clone(), n.clone(), n.clone());
            Text(n.get().to_string())
                .accessibility_identifier("count")
                .accessibility_action(AccessibilityActionKind::DEFAULT, move || a.set(1))
                .accessibility_action_named("Archive", move || b.set(2))
                .accessibility_adjustable_action(move |d| c.set(if d == AccessibilityAdjustmentDirection::Increment { 3 } else { 4 }))
                .accessibility_action(AccessibilityActionKind::ESCAPE, move || d.set(5))
        })
    });
    use AccessibilityAction as A;
    let wanted = [(A::Activate, "1"), (A::Custom(0), "2"), (A::Adjust(AccessibilityAdjustmentDirection::Increment), "3"), (A::Escape, "5")];
    for (action, label) in wanted {
        act(&mut h, "count", action).unwrap();
        assert_eq!(h.accessibility().element("count").unwrap().label, label);
    }
    assert_eq!(act(&mut h, "count", A::MagicTap), None);
}

#[test]
fn lists_scroll_by_page_and_to_what_is_not_visible() {
    let mut h = host(|| List(ForEach(0..200, |i| Text(format!("Row {i}")))));
    let labels = |h: &mut Host| h.accessibility().elements().iter().map(|e| e.label.clone()).collect::<Vec<_>>();
    let last = labels(&mut h).last().unwrap().clone();
    assert!(h.accessibility().element(&last).unwrap().frame.y0 > 800.0);
    act(&mut h, &last, AccessibilityAction::ScrollToVisible).unwrap();
    for i in 0..120 {
        h.frame(1.0 + f64::from(i) / 60.0);
    }
    let frame = h.accessibility().element(&last).unwrap().frame;
    assert!(frame.y0 >= 0.0 && frame.y1 <= 800.0, "{frame:?}");
    assert_ne!(labels(&mut h).last().unwrap(), &last);
    let said = act(&mut h, &last, AccessibilityAction::ScrollPage(None, true)).unwrap();
    assert!(said.starts_with("Page 3 of 1"), "{said}");
    assert_eq!(act(&mut h, &last, AccessibilityAction::ScrollPage(Some(Axis::Horizontal), true)), None);
}

#[test]
fn fields_say_what_they_hold_but_not_passwords() {
    let mut h = host(|| with("secret".to_string(), |text| VStack((TextField("Name", text.clone()), SecureField("Password", text)))));
    let fields = r#""Name" [] value="secret"
"Password" [] value="••••••""#;
    assert_eq!(read(&mut h), fields);
    act(&mut h, "Name", AccessibilityAction::Activate).unwrap();
    assert_eq!(h.focused_field().unwrap().selection(), 6..6);
}

#[test]
fn voice_over_and_its_state_follow_each_other() {
    let mut h = host(|| {
        with(None::<i32>, |on| {
            let go = on.clone();
            VStack((
                Text(format!("{:?}", on.get())).accessibility_identifier("state"),
                Text("One").accessibility_focused_equals(on.clone(), 1),
                Text("Two").accessibility_focused_equals(on, 2),
                Button("Go", move || go.set(Some(2))),
            ))
        })
    });
    let state = |h: &mut Host| h.accessibility().element("state").unwrap().label.clone();
    act(&mut h, "One", AccessibilityAction::Focus(true)).unwrap();
    assert_eq!(state(&mut h), "Some(1)");
    act(&mut h, "One", AccessibilityAction::Focus(false)).unwrap();
    assert_eq!(state(&mut h), "None");
    assert_eq!(h.accessibility().wanted_focus(None), None);
    act(&mut h, "Go", AccessibilityAction::Activate).unwrap();
    let two = h.accessibility().element("Two").unwrap().id;
    assert_eq!((h.accessibility().wanted_focus(None), h.accessibility().wanted_focus(Some(two))), (Some(two), None));
}

#[test]
fn announcements_wait_for_the_shell() {
    let mut h = host(|| Text("Hello"));
    AccessibilityNotification::Announcement("Saved").post();
    AccessibilityNotification::Announcement(LocalizedStringResource("Done".to_string())).post();
    assert!(h.needs_frame());
    let said: Vec<String> = h.take_accessibility_notifications().into_iter().map(|n| n.1).collect();
    assert_eq!(said, ["Saved", "Done"]);
    assert!(h.take_accessibility_notifications().is_empty());
}

#[test]
fn items_of_a_bar_are_as_large_as_their_glass() {
    let mut h = host(|| {
        with(0, |n: Binding<i32>| {
            let (add, edit) = (n.clone(), n.clone());
            let items = (Button(Label("Add", "plus"), move || add.set(1)), Button(Label("Edit", "pencil"), move || edit.set(2)));
            NavigationStack(Text(n.get().to_string()).accessibility_identifier("n").navigation_title("Page").toolbar(items))
        })
    });
    for (name, count) in [("Add", "1"), ("Edit", "2")] {
        let frame = h.accessibility().element(name).unwrap().frame;
        assert!(frame.width() >= 40.0 && frame.height() == 44.0, "{frame:?}");
        let corner = Point::new(frame.x0 + 4.0, frame.y0 + 8.0);
        h.pointer_down(corner, 1.0);
        h.pointer_up(corner, 1.1);
        h.frame(1.2);
        assert_eq!(h.accessibility().element("n").unwrap().label, count);
    }
}

fn host_with<V: View>(settings: AccessibilitySettings, root: impl Fn() -> V + 'static) -> Host {
    let mut h = Host::new(root);
    h.resize(Size::new(400.0, 800.0), Insets::ZERO);
    h.set_accessibility_settings(settings);
    h.frame(0.0);
    h
}
fn sized<V: View>(size: DynamicTypeSize, root: impl Fn() -> V + 'static) -> Host {
    host_with(AccessibilitySettings { dynamic_type_size: size, ..Default::default() }, root)
}
fn height(h: &mut Host, name: &str) -> f64 {
    h.accessibility().element(name).unwrap_or_else(|| panic!("no {name}")).frame.height()
}

#[test]
fn text_follows_the_size_the_user_wants() {
    let view = || {
        VStack((
            Text("Body"),
            Text("Fixed").font(Font::system(17)),
            Text("Limited").dynamic_type_size(..=DynamicTypeSize::XLarge),
            Text("Set").dynamic_type_size(DynamicTypeSize::Small),
            Text("At least").dynamic_type_size(DynamicTypeSize::Accessibility1..),
        ))
    };
    for (size, heights) in [(DynamicTypeSize::Large, [67.0, 61.0, 67.0, 60.0, 110.0]), (DynamicTypeSize::Accessibility5, [207.0, 61.0, 75.0, 60.0, 207.0])] {
        let mut h = sized(size, view);
        assert_eq!(["Body", "Fixed", "Limited", "Set", "At least"].map(|n| (height(&mut h, n) * 3.0).round()), heights, "{size:?}");
    }
    let mut h = host(view);
    h.set_accessibility_settings(AccessibilitySettings { dynamic_type_size: DynamicTypeSize::XxxLarge, ..Default::default() });
    h.frame(1.0);
    assert_eq!((height(&mut h, "Body") * 3.0).round(), 91.0);
}

#[test]
fn rows_grow_with_their_text_but_bars_do_not() {
    let view = || {
        let row = Section("Header", (Text("Row"), Text("A longer row that has to wrap")));
        let list = List(row).navigation_title("Title").toolbar(Button("Edit", || {}));
        TabView(NavigationStack(list).tab_item("Home", "house"))
    };
    let (mut usual, mut large) = (host(view), sized(DynamicTypeSize::Accessibility5, view));
    assert_eq!([&mut usual, &mut large].map(|h| height(h, "Row").round()), [54.0, 99.0]);
    assert!(height(&mut large, "A longer row that has to wrap") > 150.0);
    for name in ["Edit", "Home"] {
        assert_eq!(height(&mut usual, name), height(&mut large, name), "{name}");
    }
    assert_eq!([&mut usual, &mut large].map(|h| (height(h, "Title") * 3.0).round()), [128.0, 151.0]);
}

#[test]
fn alerts_and_menus_fit_the_screen_with_the_largest_text() {
    let long = "This takes a good many lines when the text is as large as it gets, and more than the screen has";
    let mut h = sized(DynamicTypeSize::Accessibility5, move || {
        with(true, move |open| Text("Behind").alert("Title", open, long, [AlertButton::cancel("Cancel"), AlertButton::destructive("Delete", || {})]))
    });
    let tree = h.accessibility();
    let scroll = tree.nodes[0].children[0].frame;
    assert!(scroll.y0 >= 0.0 && scroll.y1 <= 800.0, "{tree:?}");
    let (a, b) = (tree.element("Cancel").unwrap().frame, tree.element("Delete").unwrap().frame);
    assert!(a.y0 > b.y1 && a.width() > 300.0, "each button has a line of its own, and the one that cancels is last");
}

#[test]
fn settings_are_in_the_environment() {
    #[derive(Clone)]
    struct Reader {
        size: crate::state::Environment<DynamicTypeSize>,
        contrast: crate::state::Environment<ColorSchemeContrast>,
        weight: crate::state::Environment<LegibilityWeight>,
        still: crate::state::Environment<bool>,
        opaque: crate::state::Environment<bool>,
        heard: crate::state::Environment<bool>,
    }
    impl Dynamic for Reader {
        fn bind(&mut self, cx: &mut crate::BindCx) {
            cx.environment(&mut self.size);
            cx.environment(&mut self.contrast);
            cx.environment(&mut self.weight);
            cx.environment_key(crate::AccessibilityReduceMotion, &mut self.still);
            cx.environment_key(crate::AccessibilityReduceTransparency, &mut self.opaque);
            cx.environment_key(crate::AccessibilityVoiceOverEnabled, &mut self.heard);
        }
    }
    impl View for Reader {
        fn body(self) -> impl View {
            Text(format!("{:?} {:?} {:?} {} {} {}", *self.size, *self.contrast, *self.weight, *self.still, *self.opaque, *self.heard))
        }
    }
    let reader = || Reader {
        size: Default::default(),
        contrast: Default::default(),
        weight: Default::default(),
        still: Default::default(),
        opaque: Default::default(),
        heard: Default::default(),
    };
    let label = |h: &mut Host, i: usize| h.accessibility().elements()[i].label.clone();
    let view = move || {
        let changed = reader()
            .environment(LegibilityWeight::Regular)
            .environment(ColorSchemeContrast::Standard)
            .environment_value(crate::AccessibilityReduceMotion, false)
            .dynamic_type_size(DynamicTypeSize::Small);
        VStack((reader(), changed))
    };
    let mut h = host(view);
    assert_eq!(label(&mut h, 0), "Large Standard Regular false false false");
    let dynamic_type_size = DynamicTypeSize::XLarge;
    h.set_accessibility_settings(AccessibilitySettings {
        dynamic_type_size,
        reduce_motion: true,
        reduce_transparency: true,
        increase_contrast: true,
        bold_text: true,
        voice_over: true,
    });
    h.frame(1.0);
    assert_eq!(label(&mut h, 0), "XLarge Increased Bold true true true");
    assert_eq!(label(&mut h, 1), "Small Standard Regular false true true");
}

#[test]
fn glass_becomes_opaque_and_stops_stretching() {
    use crate::scene::DrawOp;
    let glass = |settings| {
        let mut h = host_with(settings, || Text("Glass").padding(20).glass_effect(Glass::REGULAR.interactive(), Capsule()));
        let count = |h: &mut Host, t: f64, f: fn(&DrawOp) -> bool| h.frame(t).0.ops.iter().filter(|op| f(op)).count();
        let clear = count(&mut h, 0.1, |op| matches!(op, DrawOp::Glass(_)));
        let lines = count(&mut h, 0.1, |op| matches!(op, DrawOp::Stroke { .. }));
        h.pointer_down(Point::new(200.0, 400.0), 0.2);
        h.frame(0.2);
        let text = h.frame(0.5).0.ops.iter().find_map(|op| if let DrawOp::Glyphs { transform, .. } = op { Some(transform.as_coeffs()[0]) } else { None });
        (clear, lines, text.unwrap() > 1.01)
    };
    let usual = AccessibilitySettings::default();
    assert_eq!(glass(usual), (1, 0, true));
    assert_eq!(glass(AccessibilitySettings { reduce_transparency: true, ..usual }), (0, 1, true));
    assert_eq!(glass(AccessibilitySettings { increase_contrast: true, ..usual }), (1, 1, true));
    assert_eq!(glass(AccessibilitySettings { reduce_motion: true, ..usual }), (1, 0, false));
}

#[test]
fn nothing_shows_through_bars_and_pinned_headers() {
    use crate::scene::DrawOp;
    for reduce_transparency in [false, true] {
        let settings = AccessibilitySettings { reduce_transparency, ..AccessibilitySettings::default() };
        for style in [ListStyle::Plain, ListStyle::InsetGrouped] {
            let mut h = host_with(settings, move || {
                NavigationStack(List(Section("Head", ForEach(0..40, |i| Text(format!("Row {i}"))))).list_style(style).navigation_title("Title"))
            });
            h.frame(0.1);
            h.wheel(Point::new(200.0, 400.0), Vec2::new(0.0, -400.0), 0.2);
            h.frame(0.3);
            let blurs = h.frame(2.0).0.ops.iter().any(|op| matches!(op, DrawOp::ScrollEdge { .. } | DrawOp::Glass(_)));
            assert_eq!(blurs, !reduce_transparency, "{style:?}");
        }
    }
}

#[test]
fn the_tab_bar_does_not_fold_under_voice_over() {
    let folds = |voice_over| {
        let page = |name: &'static str| List(ForEach(0..100, |i| Text(format!("Row {i}")))).tab_item(name, "house");
        let mut h = host_with(AccessibilitySettings { voice_over, ..Default::default() }, move || {
            TabView((page("One"), page("Two"))).tab_bar_minimize_behavior(TabBarMinimizeBehavior::OnScrollDown)
        });
        for i in 0..20 {
            h.wheel(Point::new(200.0, 300.0), Vec2::new(0.0, -30.0), f64::from(i) / 60.0);
            h.frame(f64::from(i) / 60.0);
        }
        h.accessibility().element("Two").is_none()
    };
    assert_eq!((folds(false), folds(true)), (true, false));
}

fn right_to_left<V: View>(root: impl Fn() -> V + 'static) -> Host {
    host(move || root().environment(LayoutDirection::RightToLeft))
}
fn frames(h: &mut Host) -> Vec<(String, Rect)> {
    h.accessibility().elements().iter().map(|e| (e.label.clone(), e.frame)).collect()
}

#[test]
fn everything_is_the_other_way_round() {
    let view = || {
        let row = HStack((Text("A"), Text("Longer"), Spacer(), Text("C"))).padding((Edge::LEADING, 30.0));
        let values = with((true, 0.3, 1), |v: Binding<(bool, f64, i32)>| {
            let slider = Slider(v.__field(|v| &v.1, |v| &mut v.1), 0.0..=1.0).accessibility_label("Slider");
            let picker = PickerOptions(v.__field(|v| &v.2, |v| &mut v.2), [(0, "One"), (1, "Two"), (2, "Three")]).picker_style(PickerStyle::Segmented);
            VStack((Toggle("Toggle", v.__field(|v| &v.0, |v| &mut v.0)), slider, picker))
        });
        let placed = VStack((Text("Moved").offset(40, 0), Text("Put").position(40, 10).frame(Frame::new().height(20)))).alignment(HorizontalAlignment::LEADING);
        let page = List((row, values, placed, NavigationLink("Open", || Text("Inside").navigation_title("Second"))));
        let items = (Button("Left", || {}), Button(Label("Add", "plus"), || {}), Button(Label("Edit", "pencil"), || {}));
        let first = NavigationStack(page.navigation_title("Title").toolbar(items));
        TabView((first.tab_item("Home", "house"), Text("Other").tab_item("Other", "star"), Text("Last").tab_item("Last", "star")))
    };
    let (mut left, mut right) = (host(view), right_to_left(view));
    let (a, b) = (frames(&mut left), frames(&mut right));
    assert_eq!(a.len(), b.len());
    for ((name, a), (other, b)) in a.iter().zip(&b) {
        let turned = Rect::new(400.0 - b.x1, b.y0, 400.0 - b.x0, b.y1);
        assert!(
            name == other && (a.origin() - turned.origin()).hypot() < 0.01 && (a.size() - turned.size()).to_vec2().hypot() < 0.01,
            "{name}: {a:?} and {b:?}"
        );
    }
    let mut arabic = Host::new(view);
    arabic.resize(Size::new(400.0, 800.0), Insets::ZERO);
    arabic.locale = crate::resource::Locale("ar");
    arabic.frame(0.0);
    let c: Vec<Rect> = frames(&mut arabic).iter().map(|f| f.1).collect();
    assert_eq!(c.len(), b.len());
    assert!(c.iter().zip(&b).all(|(c, b)| (c.x0 - b.1.x0).abs() < 0.01), "{c:?}\n{b:?}");
}

#[test]
fn a_view_can_have_a_direction_of_its_own() {
    let inner = || HStack((Text("A"), Spacer(), Text("B"))).frame(Frame::new().width(200));
    let mut h = right_to_left(move || HStack((inner().environment(LayoutDirection::LeftToRight), Spacer(), Text("C"))));
    let x: Vec<f64> = frames(&mut h).iter().map(|f| f.1.x0).collect();
    assert_eq!(x[0], 200.0);
    assert!(x[1] > 380.0 && x[2] == 0.0, "{x:?}");
}

#[test]
fn fingers_move_controls_the_other_way() {
    let drag = |h: &mut Host, from: Point, by: f64, t: f64| {
        h.pointer_down(from, t);
        for i in 1..=5 {
            h.pointer_move(from + Vec2::new(by * f64::from(i) / 5.0, 0.0), t + 0.02 * f64::from(i));
        }
        h.pointer_up(from + Vec2::new(by, 0.0), t + 0.3);
        for i in 0..60 {
            h.frame(t + 0.3 + f64::from(i) / 60.0);
        }
    };
    let value = |h: &mut Host, name: &str| h.accessibility().element(name).unwrap().value.clone();
    let mut h = right_to_left(|| {
        with((false, 0.0, Vec2::ZERO), |v: Binding<(bool, f64, Vec2)>| {
            let moved = v.__field(|v| &v.2, |v| &mut v.2);
            let at = moved.get();
            let ball =
                Text("Ball").offset(at.x, at.y).gesture(crate::gesture::Gesture::on_changed(crate::gesture::DragGesture(), move |d| moved.set(d.translation)));
            VStack((
                Toggle("Toggle", v.__field(|v| &v.0, |v| &mut v.0)),
                Slider(v.__field(|v| &v.1, |v| &mut v.1), 0.0..=1.0).accessibility_label("Slider"),
                ball,
            ))
        })
    });
    let touch = |h: &mut Host, name: &str| h.accessibility().element(name).unwrap().point.unwrap();
    let at = touch(&mut h, "Slider");
    assert!(at.x > 370.0, "{at:?}");
    drag(&mut h, at, -181.5, 1.0);
    assert_eq!(value(&mut h, "Slider"), "50%");
    let at = touch(&mut h, "Toggle");
    drag(&mut h, at, -30.0, 3.0);
    assert_eq!(value(&mut h, "Toggle"), "1");
    let ball = |h: &mut Host| h.accessibility().element("Ball").unwrap().frame;
    let before = ball(&mut h);
    drag(&mut h, before.center(), 60.0, 5.0);
    assert_eq!(ball(&mut h).x0, before.x0 + 60.0);
}

#[test]
fn going_back_and_scrolling_start_from_the_right() {
    let mut h = right_to_left(|| NavigationStack(Button("Here", || {}).overlay(NavigationLink("Open", || Text("Inside").navigation_title("Second")))));
    act(&mut h, "Open", AccessibilityAction::Activate).unwrap();
    (0..60).for_each(|i| _ = h.frame(1.0 + f64::from(i) / 60.0));
    let swipe = |h: &mut Host, from: f64, by: f64, t: f64| {
        h.pointer_down(Point::new(from, 400.0), t);
        (1..=5).for_each(|i| h.pointer_move(Point::new(from + by * f64::from(i) / 5.0, 400.0), t + 0.01 * f64::from(i)));
        h.pointer_up(Point::new(from + by, 400.0), t + 0.06);
        (0..60).for_each(|i| _ = h.frame(t + 0.06 + f64::from(i) / 60.0));
        h.accessibility().element("Inside").is_none()
    };
    assert!(!swipe(&mut h, 5.0, 300.0, 3.0), "the left edge is not where one goes back");
    assert!(swipe(&mut h, 395.0, -300.0, 5.0));

    let mut h = right_to_left(|| ScrollView(LazyHStack(ForEach(0..200, |i| Text(format!("{i}")).frame(Frame::new().width(50))))).axis(Axis::Horizontal));
    let x = |h: &mut Host, name: &str| h.accessibility().element(name).map(|e| e.frame.center().x);
    assert_eq!(x(&mut h, "0"), Some(375.0));
    h.wheel(Point::new(200.0, 400.0), Vec2::new(1000.0, 0.0), 1.0);
    h.frame(1.1);
    assert!(x(&mut h, "0").is_none(), "what is far away is not kept");
    let seen = x(&mut h, "20").unwrap();
    assert!((0.0..400.0).contains(&seen), "{seen}");
    let last = frames(&mut h).pop().unwrap();
    assert!(last.1.x1 < 0.0, "{last:?}");
    act(&mut h, &last.0, AccessibilityAction::ScrollToVisible).unwrap();
    (0..120).for_each(|i| _ = h.frame(2.0 + f64::from(i) / 60.0));
    let seen = x(&mut h, &last.0).unwrap();
    assert!((0.0..=400.0).contains(&seen), "{seen}");
}

#[test]
fn rows_are_swiped_the_other_way() {
    let log = State::new(String::new());
    let mut h = right_to_left(move || {
        let row = Text("Mail").swipe_actions(HorizontalEdge::Leading, true, Button("Read", move || log.set("read")));
        List(row.swipe_actions(HorizontalEdge::Trailing, true, Button("Delete", move || log.set("deleted"))))
    });
    let row = h.accessibility().element("Mail").unwrap().frame.center();
    for (by, wanted, t) in [(-190.0, "read", 1.0), (190.0, "deleted", 4.0)] {
        h.pointer_down(row, t);
        for i in 1..=10 {
            h.pointer_move(row + Vec2::new(by * f64::from(i) / 5.0, 0.0), t + 0.02 * f64::from(i));
            h.frame(t + 0.02 * f64::from(i));
        }
        h.pointer_up(row + Vec2::new(by * 2.0, 0.0), t + 0.3);
        for i in 0..60 {
            h.frame(t + 0.3 + f64::from(i) / 30.0);
        }
        assert_eq!(log.get(), wanted);
    }
}

#[test]
fn what_opens_over_the_screen_has_the_direction_of_its_view() {
    let sheet = || HStack((Text("First"), Text("Second")));
    let mut h = host(move || with(true, move |on| Text("Behind").sheet(on, sheet)).environment(LayoutDirection::RightToLeft));
    h.frame(5.0);
    let all = frames(&mut h);
    let at = |name: &str| all.iter().find(|f| f.0 == name).unwrap().1.x0;
    assert!(at("First") > at("Second"));
}

#[test]
fn links_open_the_way_the_app_wants() {
    let opened = State::new(String::new());
    let mut h = host(move || Link("Website", "https://example.com").environment(OpenUrlAction::new(move |url| opened.set(url))));
    act(&mut h, "Website", AccessibilityAction::Activate).unwrap();
    assert_eq!(opened.get(), "https://example.com");
}

#[test]
fn a_scroll_view_says_how_far_it_is() {
    let mut h = host(|| ScrollView(VStack(ForEach(0..40, |i| Text(format!("Row {i}")).frame(Frame::new().height(50)))).spacing(0.0)));
    let progress = |h: &mut Host| {
        let (tree, mut found) = (h.accessibility(), None);
        tree.nodes.iter().for_each(|n| n.walk(&mut |n| found = found.or(n.scroll_progress())));
        found.unwrap()
    };
    assert_eq!(progress(&mut h), (0.0, 1200.0));
    act(&mut h, "Row 1", AccessibilityAction::ScrollPage(None, true)).unwrap();
    (0..200).for_each(|i| _ = h.frame(1.0 + f64::from(i) / 60.0));
    assert!(progress(&mut h).0 > 400.0);
}

#[test]
fn an_element_can_be_outlined() {
    let mut h = host(|| Text("One"));
    let one = h.accessibility().element("One").unwrap().clone();
    let drawn = h.scene().ops.len();
    h.outline(one.id, [0.0, 1.0, 0.0, 1.0], 4.0);
    let ops = &h.scene().ops;
    assert_eq!(ops.len(), drawn + 1);
    let DrawOp::Stroke { path, style, .. } = &ops[drawn] else { panic!("no line") };
    assert_eq!(kurbo::Shape::bounding_box(path).inset(style.width / 2.0), one.frame);
    h.frame(1.0);
    assert_eq!(h.scene().ops.len(), drawn);
}
