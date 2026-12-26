//! What the types of views look like. The compiler reads them often, and long
//! ones take it minutes and gigabytes.

use rustui::accessibility::*;
use rustui::attributed::LineStyle;
use rustui::geometry::Insets;
use rustui::prelude::*;

#[view]
#[derive(PartialEq)]
struct Page {}
impl View for Page {
    fn body(self) -> impl View {
        Text("a")
    }
}

struct Key;
impl PreferenceKey for Key {
    type Value = i32;
    fn default_value() -> i32 {
        0
    }
    fn reduce(value: &mut i32, next: i32) {
        *value += next;
    }
}
impl LayoutValueKey for Key {
    type Value = i32;
    fn default_value() -> i32 {
        0
    }
}
impl EnvironmentKey for Key {
    type Value = i32;
    fn default_value() -> i32 {
        0
    }
}

/// How often the view that is modified is named in the type that comes out.
fn times<V: View>(_: V) -> usize {
    std::any::type_name::<V>().matches("Page").count()
}

/// With two of them in there, ten modifiers would make a thousand. A closure
/// names all the types of the function that it is in, so a modifier must not
/// have one in the type that it returns.
#[test]
fn modifiers_name_their_view_once() {
    let on = || Binding::constant(false);
    let one = || Binding::constant(None::<i32>);
    let space = Namespace::default();
    let mut wrong = Vec::new();
    let mut tried = Vec::new();
    macro_rules! once {
        ($($name:ident($($arg:expr),*);)*) => {$(
            tried.push(stringify!($name));
            if times(Page().$name($($arg),*)) != 1 {
                wrong.push(stringify!($name));
            }
        )*};
    }
    once! {
        padding(4); frame(Frame::new()); fixed_size(); fixed_size_axes(true, false); layout_priority(1); z_index(1);
        aspect_ratio(1, ContentMode::FIT); scaled_to_fit(); scaled_to_fill(); position(1, 1);
        container_relative_frame(Axis::Horizontal); container_relative_part(Axis::Horizontal, 3, 1, 8);
        safe_area_inset(Edge::BOTTOM, Text("a")); safe_area_inset_with(Edge::BOTTOM, HorizontalAlignment::CENTER, 8, Text("a")); safe_area_padding(4);
        alignment_guide(HorizontalAlignment::LEADING, |_| 1.0); layout_value(Key, 1);
        grid_cell_columns(2); grid_cell_anchor(Alignment::TOP); grid_column_alignment(HorizontalAlignment::LEADING);
        ignores_safe_area(); ignores_safe_area_edges(Edge::TOP);
        background(Color::RED); background_aligned(Alignment::TOP, Color::RED); overlay(Color::RED); overlay_aligned(Alignment::TOP, Color::RED);
        glass_effect(Glass::REGULAR, Capsule()); glass_effect_id(1, space); content_shape(Circle()); clip_shape(Circle()); clipped(); corner_radius(4);
        shadow(Shadow::new()); border(Color::RED, 1); opacity(0.5); hidden(); offset(1, 1);
        scale_effect(2); scale_effect_anchor(2, Alignment::TOP); scale_effect_xy(1, 2, Alignment::TOP);
        rotation_effect(1); rotation_effect_anchor(1, Alignment::TOP); rotation_3d_effect(1, (0, 1, 0)); rotation_3d_effect_with(1, (0, 1, 0), Alignment::TOP, 0, 1);
        blur(1); brightness(1); contrast(1); saturation(1); grayscale(1); hue_rotation(1); color_invert(); color_multiply(Color::RED);
        blend_mode(BlendMode::MULTIPLY); compositing_group(); mask(Circle()); mask_aligned(Alignment::TOP, Circle());
        font(Font::BODY); underline_style(LineStyle::SINGLE);
        chart_foreground_style_scale([("a", Color::RED)]); chart_x_selection(one()); chart_angle_selection(one());
        environment(1); environment_value(Key, 1); disabled(true);
        on_geometry_change(|g| g.size.width, |_| {}); visual_effect(|e, _| e); preference(Key, 1); on_preference_change(Key, |_| {});
        on_submit(|| {}); focused(on()); focused_equals(one(), 1);
        gesture(TapGesture()); high_priority_gesture(TapGesture()); simultaneous_gesture(TapGesture());
        on_tap_gesture(|| {}); on_tap_gesture_count(2, || {}); on_long_press_gesture(|| {}); on_long_press_gesture_with(1, 1, || {}, |_| {});
        keyboard_shortcut(KeyboardShortcut::DEFAULT_ACTION); keyboard_shortcut_with("s", [EventModifiers::COMMAND]); on_hover(|_| {}); hover_effect(HoverEffect::LIFT);
        allows_hit_testing(false); draggable(1); draggable_preview(1, Text("a")); drop_destination(|_: Vec<i32>, _| true, |_| {});
        symbol_effect(SymbolEffect::PULSE, true); symbol_effect_value(SymbolEffect::BOUNCE, 1);
        sensory_feedback(SensoryFeedback::Success, 1); sensory_feedback_for(1, |_, _| None);
        on_appear(|| {}); on_disappear(|| {}); on_open_url(|_| {}); task(|| async {}); task_id(1, || async {}); on_change(1, |_, _| {});
        list_row_background(Color::RED); list_row_separator(Visibility::Hidden); list_row_separator_edges(Visibility::Hidden, Edge::TOP); list_row_insets(Insets::ZERO);
        swipe_actions(HorizontalEdge::Leading, true, Text("a")); delete_disabled(true); move_disabled(true); tag(1); badge(1);
        edit_mode(Binding::constant(EditMode::Active)); refreshable(|| async {});
        scroll_target_behavior(ScrollTargetBehavior::Paging); scroll_target_layout(); scroll_position(one()); scroll_position_anchor(one(), Alignment::TOP);
        scroll_position_goal(Binding::constant(ScrollPosition::default())); default_scroll_anchor(Alignment::TOP);
        on_scroll_geometry_change(|g| g.content_offset.y, |_, _| {}); on_scroll_phase_change(|_, _| {}); on_scroll_phase_change_with(|_, _, _| {}); content_margins(4);
        id(1); equatable(); animation(Animation::DEFAULT, 1); transition(Transition::OPACITY);
        matched_geometry_effect(1, space); matched_geometry_effect_with(1, space, MatchedGeometryProperties::Frame, Alignment::TOP, true);
        navigation_transition(NavigationTransition::AUTOMATIC); matched_transition_source(1, space);
        scroll_edge_effect_style(ScrollEdgeEffectStyle::SOFT, Edge::TOP); scroll_transition(|e, _| e);
        navigation_split_view_column_width(200); navigation_title("a"); navigation_subtitle("a"); toolbar_title_menu(Text("a"));
        toolbar_background(Color::RED, ToolbarPlacement::NavigationBar); toolbar_background_visibility(Visibility::Visible, ToolbarPlacement::NavigationBar);
        toolbar_color_scheme(ColorScheme::Dark, ToolbarPlacement::NavigationBar); navigation_bar_title_display_mode(TitleDisplayMode::Inline);
        preferred_color_scheme(ColorScheme::Dark); searchable(Binding::constant(String::new()), "a"); searchable_presented(Binding::constant(String::new()), on(), "a");
        search_suggestions(Text("a")); search_completion("a"); search_scopes(Binding::constant(1), Text("a"));
        search_scopes_activation(Binding::constant(1), SearchScopeActivation::Automatic, Text("a")); toolbar(Text("a"));
        toolbar_visibility(Visibility::Hidden, ToolbarPlacement::TabBar); navigation_bar_back_button_hidden(true); tab_item("a", "star");
        sheet(on(), || Text("a")); sheet_dismissed(on(), || {}, || Text("a")); sheet_item(one(), |_| Text("a"));
        full_screen_cover(on(), || Text("a")); full_screen_cover_dismissed(on(), || {}, || Text("a")); full_screen_cover_item(one(), |_| Text("a"));
        presentation_detents([PresentationDetent::MEDIUM]); presentation_detents_selection([PresentationDetent::MEDIUM], Binding::constant(PresentationDetent::MEDIUM));
        presentation_drag_indicator(Visibility::Hidden); presentation_background(Color::RED); presentation_corner_radius(4); interactive_dismiss_disabled(true);
        navigation_destination(|_: i32| Text("a")); navigation_destination_presented(on(), || Text("a")); navigation_destination_item(one(), |_| Text("a"));
        alert_with("a", on(), Text("a"), Text("a")); confirmation_dialog("a", on(), Text("a"), Text("a"));
        confirmation_dialog_with("a", on(), Visibility::Visible, Text("a"), Text("a")); popover(on(), Text("a"));
        context_menu(Text("a")); context_menu_with_preview(Text("a"), Text("b")); alert("a", on(), "b", []);

        accessibility_label("a"); accessibility_value("a"); accessibility_hint("a"); accessibility_identifier("a"); accessibility_hidden(true);
        accessibility_element(AccessibilityChildBehavior::Combine); accessibility_add_traits(AccessibilityTraits::IS_BUTTON);
        accessibility_remove_traits(AccessibilityTraits::IS_BUTTON); accessibility_sort_priority(1); accessibility_action(AccessibilityActionKind::Escape, || {});
        accessibility_action_named("a", || {}); accessibility_adjustable_action(|_| {}); accessibility_focused(on()); accessibility_focused_equals(one(), 1);

        photos_picker(on(), Binding::constant(None::<PhotosPickerItem>), None, None); file_importer(on(), [UTType::PDF], |_| {});
        file_importer_multiple(on(), [UTType::PDF], true, |_| {}); file_exporter(on(), "a", UTType::PLAIN_TEXT, "b", |_| {});
        quick_look_preview(Binding::constant(None)); on_notification_response(|_| {});
    }
    assert!(wrong.is_empty(), "these name their view more than once: {wrong:?}");

    // Those without `self` in their type are animators, which make their views later.
    tried.extend(["phase_animator", "keyframe_animator"]);
    let sources = [
        (include_str!("../../rustui-core/src/views/modifiers.rs"), "pub trait ViewExt"),
        (include_str!("../../rustui-core/src/views/accessibility.rs"), "pub trait AccessibilityExt"),
        (include_str!("../src/system.rs"), "pub trait SystemExt"),
    ];
    for (source, start) in sources {
        let part = &source[source.find(start).unwrap()..];
        let part = &part[..part.find("\n}\n").unwrap()];
        for name in part.split("\n    fn ").skip(1).map(|f| f.split(['(', '<']).next().unwrap()) {
            assert!(tried.contains(&name), "`{name}` is not tried here");
        }
    }
}
