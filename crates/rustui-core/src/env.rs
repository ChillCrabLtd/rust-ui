//! Values that flow down the view tree.

use crate::accessibility::AccessibilitySettings;
use crate::attributed::AttributeContainer;
use crate::editing::{FocusLink, InputTraits};
use crate::geometry::{Insets, Size, UnitPoint};
use crate::resource::Locale;
use crate::state::{Binding, Observed};
use crate::style::*;
use crate::views::{EditMode, OpenUrlAction};
use std::any::{Any, TypeId};
use std::rc::Rc;

/// How buttons look in a list of choices, and how to close that list.
#[derive(Clone, Default)]
pub(crate) enum Rows {
    #[default]
    None,
    Menu(Rc<crate::views::MenuPane>),
    Dialog(Rc<dyn Fn()>),
    /// Icons side by side at the top of a menu.
    Palette(Rc<crate::views::MenuPane>),
    /// Revealed by swiping a row of a list.
    Swipe(Rc<crate::views::RowState>),
}

/// What modifiers around a text ask of it, apart from its font.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TextStyle {
    pub attributes: AttributeContainer,
    pub case: Option<TextCase>,
    pub line_spacing: f64,
    /// How much smaller letters may get to fit, if at all.
    pub minimum_scale: Option<f64>,
    pub truncation: TruncationMode,
    pub selectable: bool,
}

/// A view whose inputs have not changed still runs again when its environment
/// is not equal to the last one, because the views it is made of depend on it.
#[derive(Clone)]
pub struct Env {
    pub(crate) font: Font,
    pub(crate) weight: Option<FontWeight>,
    pub(crate) italic: bool,
    pub(crate) text: TextStyle,
    /// What charts look like, and the chart that marks are for.
    pub(crate) chart: Rc<crate::views::charts::ChartSettings>,
    pub(crate) chart_sink: Option<Rc<crate::views::charts::Sink>>,
    pub(crate) foreground: Option<crate::views::Fill>,
    /// The app has chosen it, which goes before the colours of controls.
    pub(crate) foreground_given: bool,
    /// Why texts and pictures are replaced by shapes, and whether they are only
    /// for the user.
    pub(crate) redaction: RedactionReasons,
    pub(crate) sensitive: bool,
    /// A colour is a background here, and reaches under bars.
    pub(crate) fills_edges: bool,
    /// What the return key does, as the title of a button shows.
    pub(crate) default_action: bool,
    pub(crate) tint: Color,
    pub(crate) scheme: ColorScheme,
    /// What the user has chosen in the system's settings.
    pub(crate) settings: AccessibilitySettings,
    pub(crate) direction: LayoutDirection,
    pub(crate) locale: Locale,
    /// Pixels per point of the screen.
    pub(crate) display_scale: f64,
    /// How much room there is here, and in the window.
    pub(crate) room: SizeClasses,
    pub(crate) window: SizeClasses,
    /// On an iPad, or in a window like one, whose menus and bars are different.
    pub(crate) pad: bool,
    /// The column of a split view this is in.
    pub(crate) split: Option<Rc<crate::views::SplitPlace>>,
    pub(crate) split_style: crate::views::NavigationSplitViewStyle,
    /// Beside or below a tab bar at the top, which bars leave room for.
    pub(crate) tab_bar_above: bool,
    /// Bars go beside the page, below the clock, as on a folding iPhone: how far
    /// down they begin.
    pub(crate) side_bars: Option<f64>,
    pub(crate) disabled: bool,
    pub(crate) line_limit: Option<usize>,
    /// Lines that text takes the space of even when it has fewer.
    pub(crate) min_lines: usize,
    pub(crate) text_alignment: TextAlignment,
    /// Direction of the innermost stack, which orients spacers and dividers.
    pub(crate) stack: Option<Axis>,
    pub(crate) in_list: bool,
    /// How far the rows of a list are moved in, as parts of a group.
    pub(crate) indent: f64,
    /// Inside a navigation bar, whose items are larger and not tinted.
    pub(crate) in_bar: bool,
    /// Among the rows of a section.
    pub(crate) in_section: bool,
    /// Above a tab bar, which leaves no screen edge below.
    pub(crate) in_tabs: bool,
    /// Inside a sheet, whose bars leave room for the grabber.
    pub(crate) in_sheet: bool,
    /// The page's background, which bars let through.
    pub(crate) backdrop: Color,
    /// Set inside menus and dialogs, whose buttons are rows.
    pub(crate) rows: Rows,
    pub(crate) control_size: ControlSize,
    pub(crate) image_scale: crate::views::ImageScale,
    pub(crate) button_border_shape: crate::views::ButtonBorderShape,
    pub(crate) button_repeat_behavior: crate::views::ButtonRepeatBehavior,
    pub(crate) button_style: crate::views::ButtonStyle,
    pub(crate) picker_style: crate::views::PickerStyle,
    pub(crate) nav: Option<crate::views::NavContext>,
    pub(crate) tab_items: Option<crate::views::TabItems>,
    /// The title of the group that tabs are in.
    pub(crate) tab_section: Option<Rc<str>>,
    /// The scroll view that a lazy container is in.
    pub(crate) scroll: Option<(Axis, Rc<crate::views::ScrollState>)>,
    /// The tab bar that folds as this content scrolls.
    pub(crate) folding: Option<Rc<crate::views::Folding>>,
    /// The list that rows and sections are in.
    pub(crate) list: Option<Rc<crate::views::ListLook>>,
    /// What the views in a row tell it.
    pub(crate) row: Option<Rc<crate::views::RowInfo>>,
    pub(crate) list_style: crate::views::ListStyle,
    pub(crate) list_row_spacing: f64,
    pub(crate) list_section_spacing: crate::views::ListSectionSpacing,
    /// Lists and text editors have nothing behind their content.
    pub(crate) scroll_background_hidden: bool,
    /// What sticks out of scroll views is seen.
    pub(crate) scroll_clip_disabled: bool,
    /// Told what the next scroll view inside does.
    pub(crate) scroll_observers: Vec<Rc<crate::views::ScrollObserver>>,
    pub(crate) tab_view_style: crate::views::TabViewStyle,
    /// Whether rows can be deleted, moved and selected.
    pub(crate) edit_mode: Option<Binding<crate::views::EditMode>>,
    /// The app keeps the edit mode itself.
    pub(crate) edit_given: bool,
    pub(crate) refresh: Option<Rc<crate::views::Refresh>>,
    /// The sheet this is in, unless something else is shown over it.
    pub(crate) sheet: Option<Rc<crate::views::SheetState>>,
    /// What a tap on the current tab brings back to its start.
    pub(crate) tab_top: Option<Rc<crate::views::TabTop>>,
    /// For the next scroll view inside.
    pub(crate) content_margins: Insets,
    pub(crate) scroll_targets: Option<crate::views::ScrollTargetBehavior>,
    pub(crate) scroll_anchor: Option<UnitPoint>,
    /// Fingers do not scroll the scroll views inside, and these show no
    /// indicators.
    pub(crate) scroll_disabled: bool,
    pub(crate) indicators_hidden: bool,
    pub(crate) scroll_position: Option<Rc<dyn crate::views::Position>>,
    pub(crate) scroll_goal: Option<Binding<crate::views::ScrollPosition>>,
    pub(crate) scroll_reader: Option<crate::views::ScrollViewProxy>,
    /// Something wants to find views by their id.
    pub(crate) scroll_ids: bool,
    /// The tint is not the default accent colour.
    pub(crate) tinted: bool,
    pub(crate) labels_hidden: bool,
    /// What the next piece of glass inside is called.
    pub(crate) glass_id: Option<crate::element::MatchKey>,
    /// How icons move, the outermost first.
    pub(crate) symbol_effects: Vec<crate::views::Moves>,
    /// At the top and at the bottom of the scroll views inside.
    pub(crate) scroll_edges: (crate::views::ScrollEdgeEffectStyle, crate::views::ScrollEdgeEffectStyle),
    pub(crate) content_transition: crate::views::ContentTransition,
    pub(crate) toggle_style: crate::views::ToggleStyle,
    pub(crate) label_style: crate::views::LabelStyle,
    pub(crate) progress_view_style: crate::views::ProgressViewStyle,
    pub(crate) gauge_style: crate::views::GaugeStyle,
    pub(crate) date_picker_style: crate::views::DatePickerStyle,
    pub(crate) menu_order: crate::views::MenuOrder,
    pub(crate) open_url: Option<crate::views::OpenUrlAction>,
    pub(crate) dismiss: Dismiss,
    /// What text fields ask of the keyboard.
    pub(crate) input: InputTraits,
    /// The actions of `.on_submit`, innermost first.
    pub(crate) submit: Vec<Rc<dyn Fn()>>,
    pub(crate) focus_links: Vec<FocusLink>,
    pub(crate) text_field_style: crate::views::TextFieldStyle,
    pub(crate) scroll_dismisses: crate::views::ScrollDismissesKeyboardMode,
    /// Values by type. Those from the app are [`Observed`], so that only the
    /// views that read one run again when it changes.
    pub(crate) custom: Rc<Vec<(TypeId, Rc<dyn Any>)>>,
}

impl Default for Env {
    fn default() -> Self {
        Env {
            font: Font::BODY,
            weight: None,
            italic: false,
            text: TextStyle::default(),
            chart: Rc::default(),
            chart_sink: None,
            foreground: None,
            foreground_given: false,
            redaction: RedactionReasons::default(),
            sensitive: false,
            default_action: false,
            fills_edges: false,
            tint: Color::BLUE,
            scheme: ColorScheme::Light,
            settings: AccessibilitySettings::default(),
            direction: LayoutDirection::LeftToRight,
            locale: Locale("en"),
            display_scale: 1.0,
            room: SizeClasses::default(),
            window: SizeClasses::default(),
            pad: false,
            split: None,
            split_style: Default::default(),
            tab_bar_above: false,
            side_bars: None,
            disabled: false,
            line_limit: None,
            min_lines: 1,
            text_alignment: TextAlignment::Leading,
            stack: None,
            in_list: false,
            indent: 0.0,
            in_bar: false,
            in_section: false,
            in_tabs: false,
            in_sheet: false,
            backdrop: Color::SYSTEM_BACKGROUND,
            rows: Rows::None,
            control_size: ControlSize::Regular,
            image_scale: Default::default(),
            button_border_shape: Default::default(),
            button_repeat_behavior: Default::default(),
            button_style: Default::default(),
            picker_style: Default::default(),
            nav: None,
            tab_items: None,
            tab_section: None,
            scroll: None,
            folding: None,
            list: None,
            row: None,
            list_style: Default::default(),
            list_row_spacing: 0.0,
            list_section_spacing: Default::default(),
            scroll_background_hidden: false,
            scroll_clip_disabled: false,
            scroll_observers: Vec::new(),
            tab_view_style: Default::default(),
            edit_mode: None,
            edit_given: false,
            refresh: None,
            sheet: None,
            tab_top: None,
            content_margins: Insets::ZERO,
            scroll_targets: None,
            scroll_anchor: None,
            scroll_disabled: false,
            indicators_hidden: false,
            scroll_position: None,
            scroll_goal: None,
            scroll_reader: None,
            scroll_ids: false,
            tinted: false,
            labels_hidden: false,
            glass_id: None,
            symbol_effects: Vec::new(),
            scroll_edges: Default::default(),
            content_transition: Default::default(),
            toggle_style: Default::default(),
            label_style: Default::default(),
            progress_view_style: Default::default(),
            gauge_style: Default::default(),
            date_picker_style: Default::default(),
            menu_order: Default::default(),
            open_url: None,
            dismiss: Dismiss(None),
            input: InputTraits::default(),
            submit: Vec::new(),
            focus_links: Vec::new(),
            text_field_style: Default::default(),
            scroll_dismisses: Default::default(),
            custom: Rc::default(),
        }
    }
}

impl Env {
    /// The environment for content shown over the screen: appearance, language
    /// and custom values carry over, text styling and containers do not.
    pub(crate) fn detached(&self, dismiss: Dismiss) -> Self {
        Env {
            tint: self.tint,
            tinted: self.tinted,
            open_url: self.open_url.clone(),
            scheme: self.scheme,
            settings: self.settings,
            direction: self.direction,
            locale: self.locale.clone(),
            display_scale: self.display_scale,
            room: self.window,
            window: self.window,
            pad: self.pad,
            side_bars: self.side_bars,
            custom: self.custom.clone(),
            redaction: self.redaction,
            sensitive: self.sensitive,
            dismiss,
            ..Env::default()
        }
    }
    /// Whether values of this type are part of every view's environment.
    pub(crate) fn is_builtin(key: TypeId) -> bool {
        Env::default().builtin(key).is_some()
    }
    fn builtin(&self, key: TypeId) -> Option<Rc<dyn Any>> {
        fn give<T: 'static>(key: TypeId, value: T) -> Option<Rc<dyn Any>> {
            (key == TypeId::of::<T>()).then(|| Rc::new(value) as Rc<dyn Any>)
        }
        let s = &self.settings;
        give(key, self.locale.clone())
            .or_else(|| give(key, self.scheme))
            .or_else(|| give(key, self.open_url.clone().unwrap_or_default()))
            .or_else(|| give(key, self.look().contrast))
            .or_else(|| give(key, self.direction))
            .or_else(|| give(key, s.dynamic_type_size))
            .or_else(|| give(key, self.redaction))
            .or_else(|| give(key, Keyed::<HorizontalSizeClass>(self.room.horizontal)))
            .or_else(|| give(key, Keyed::<VerticalSizeClass>(self.room.vertical)))
            .or_else(|| give(key, if s.bold_text { LegibilityWeight::Bold } else { LegibilityWeight::Regular }))
            .or_else(|| give(key, Keyed::<AccessibilityReduceMotion>(s.reduce_motion)))
            .or_else(|| give(key, Keyed::<AccessibilityReduceTransparency>(s.reduce_transparency)))
            .or_else(|| give(key, Keyed::<AccessibilityVoiceOverEnabled>(s.voice_over)))
    }
    pub(crate) fn insert(&mut self, value: Rc<dyn Any>, key: TypeId) {
        if self.builtin(key).is_some() {
            let get = |into: &mut bool, value: Option<&bool>| value.into_iter().for_each(|v| *into = *v);
            let s = &mut self.settings;
            self.locale = value.downcast_ref::<Locale>().unwrap_or(&self.locale).clone();
            self.scheme = *value.downcast_ref().unwrap_or(&self.scheme);
            self.open_url = value.downcast_ref::<OpenUrlAction>().cloned().or(self.open_url.take());
            self.direction = *value.downcast_ref().unwrap_or(&self.direction);
            self.redaction = *value.downcast_ref().unwrap_or(&self.redaction);
            s.dynamic_type_size = *value.downcast_ref().unwrap_or(&s.dynamic_type_size);
            s.increase_contrast = value.downcast_ref().map_or(s.increase_contrast, |c: &ColorSchemeContrast| *c == ColorSchemeContrast::Increased);
            s.bold_text = value.downcast_ref().map_or(s.bold_text, |w: &LegibilityWeight| *w == LegibilityWeight::Bold);
            self.room.horizontal = value.downcast_ref::<Keyed<HorizontalSizeClass>>().map_or(self.room.horizontal, |k| k.0);
            self.room.vertical = value.downcast_ref::<Keyed<VerticalSizeClass>>().map_or(self.room.vertical, |k| k.0);
            get(&mut s.reduce_motion, value.downcast_ref::<Keyed<AccessibilityReduceMotion>>().map(|k| &k.0));
            get(&mut s.reduce_transparency, value.downcast_ref::<Keyed<AccessibilityReduceTransparency>>().map(|k| &k.0));
            get(&mut s.voice_over, value.downcast_ref::<Keyed<AccessibilityVoiceOverEnabled>>().map(|k| &k.0));
            return;
        }
        let custom = Rc::make_mut(&mut self.custom);
        custom.retain(|(k, _)| *k != key);
        custom.push((key, value));
    }
    pub(crate) fn custom<T: 'static>(&self) -> Option<Rc<T>> {
        let key = TypeId::of::<T>();
        let builtin = if key == TypeId::of::<Dismiss>() {
            Some(Rc::new(self.dismiss.clone()) as Rc<dyn Any>)
        } else if key == TypeId::of::<EditMode>() {
            Some(Rc::new(self.edit_mode()) as Rc<dyn Any>)
        } else {
            self.builtin(key)
        };
        let value = builtin.or_else(|| self.custom.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()))?;
        match value.downcast::<Observed<Rc<T>>>() {
            Ok(given) => Some(given.with(Rc::clone)),
            Err(value) => value.downcast().ok(),
        }
    }
    /// Reading it makes a view run again when it changes.
    pub(crate) fn edit_mode(&self) -> EditMode {
        self.edit_mode.as_ref().map_or(EditMode::Inactive, Binding::get)
    }
    /// How colours and materials look here.
    pub(crate) fn look(&self) -> Appearance {
        let contrast = if self.settings.increase_contrast { ColorSchemeContrast::Increased } else { ColorSchemeContrast::Standard };
        let AccessibilitySettings { reduce_transparency, reduce_motion, .. } = self.settings;
        Appearance { scheme: self.scheme, contrast, reduce_transparency, reduce_motion, direction: self.direction, elevated: self.in_sheet, tint: self.tint }
    }
    /// The colour of text here, or the first one of a gradient.
    pub(crate) fn foreground_color(&self) -> Option<Color> {
        self.foreground.as_ref().and_then(crate::views::Fill::first_color)
    }
    /// Whether texts and pictures are shapes here.
    pub(crate) fn is_redacted(&self) -> bool {
        let reason = if self.sensitive { RedactionReasons::PRIVACY } else { RedactionReasons::PLACEHOLDER };
        self.redaction.contains(reason)
    }
    /// A font at the user's text size and weight.
    pub(crate) fn scaled(&self, font: Font) -> Font {
        let weight = if self.settings.bold_text { LegibilityWeight::Bold } else { LegibilityWeight::Regular };
        font.scaled(self.settings.dynamic_type_size, weight)
    }
    /// Keeps the text of bars from outgrowing them.
    pub(crate) fn limit_type_size(&mut self) {
        let size = &mut self.settings.dynamic_type_size;
        *size = (*size).min(DynamicTypeSize::XxxLarge);
    }
    /// For what stays as it is, such as a calendar.
    pub(crate) fn fix_type_size(&mut self) {
        self.settings.dynamic_type_size = DynamicTypeSize::Large;
    }
    pub(crate) fn resolved_font(&self) -> Font {
        let mut font = self.font;
        if let Some(w) = self.weight {
            font.weight = w;
        }
        font.italic |= self.italic;
        self.scaled(self.text.attributes.font_over(font))
    }
}

fn same<T: ?Sized>(a: Option<&Rc<T>>, b: Option<&Rc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (a, b) => a.is_none() && b.is_none(),
    }
}
impl Env {
    fn nav_info(&self) -> Option<&Rc<crate::views::NavInfo>> {
        self.nav.as_ref().map(|n| &n.info)
    }
    pub(crate) fn same_row(&self, other: &Env) -> bool {
        same(self.row.as_ref(), other.row.as_ref())
    }
    pub(crate) fn same_chart(&self, other: &Env) -> bool {
        same(self.chart_sink.as_ref(), other.chart_sink.as_ref())
    }
    pub(crate) fn same_tabs(&self, other: &Env) -> bool {
        same(self.tab_items.as_ref().map(|t| &t.0), other.tab_items.as_ref().map(|t| &t.0))
    }
    /// Whether what a view tells the containers above it goes to the same ones.
    pub(crate) fn same_containers(&self, other: &Env) -> bool {
        same(self.nav_info(), other.nav_info())
            && same(self.tab_items.as_ref().map(|t| &t.0), other.tab_items.as_ref().map(|t| &t.0))
            && same(self.sheet.as_ref(), other.sheet.as_ref())
    }
}
impl PartialEq for Env {
    fn eq(&self, other: &Env) -> bool {
        // Names every field, so that a new one cannot be forgotten here.
        let Env {
            font,
            weight,
            italic,
            text,
            chart,
            chart_sink,
            foreground,
            foreground_given,
            redaction,
            sensitive,
            default_action,
            fills_edges,
            tint,
            scheme,
            settings,
            direction,
            locale,
            display_scale,
            room,
            window,
            pad,
            split,
            split_style,
            tab_bar_above,
            side_bars,
            disabled,
            line_limit,
            min_lines,
            input,
            submit,
            focus_links,
            text_field_style,
            scroll_dismisses,
            text_alignment,
            stack,
            in_list,
            indent,
            in_bar,
            in_section,
            in_tabs,
            in_sheet,
            backdrop,
            rows,
            control_size,
            image_scale,
            button_border_shape,
            button_repeat_behavior,
            button_style,
            picker_style,
            nav: _,
            tab_items: _,
            tab_section,
            scroll,
            folding,
            row,
            sheet: _,
            list,
            list_style,
            list_row_spacing,
            list_section_spacing,
            scroll_background_hidden,
            scroll_clip_disabled,
            scroll_observers,
            tab_view_style,
            edit_mode,
            edit_given,
            refresh,
            tab_top,
            content_margins,
            scroll_targets,
            scroll_anchor,
            scroll_disabled,
            indicators_hidden,
            scroll_position,
            scroll_goal,
            scroll_reader,
            scroll_ids,
            tinted,
            labels_hidden,
            glass_id,
            symbol_effects,
            scroll_edges,
            content_transition,
            toggle_style,
            label_style,
            progress_view_style,
            gauge_style,
            date_picker_style,
            menu_order,
            open_url,
            dismiss,
            custom,
        } = self;
        self.same_containers(other)
            && (text, indent) == (&other.text, &other.indent)
            && (Rc::ptr_eq(chart, &other.chart) || chart == &other.chart)
            && same(chart_sink.as_ref(), other.chart_sink.as_ref())
            && (font, weight, italic, foreground, tint, scheme) == (&other.font, &other.weight, &other.italic, &other.foreground, &other.tint, &other.scheme)
            && (foreground_given, redaction, sensitive, default_action, fills_edges)
                == (&other.foreground_given, &other.redaction, &other.sensitive, &other.default_action, &other.fills_edges)
            && (list_row_spacing, list_section_spacing, scroll_background_hidden, scroll_clip_disabled)
                == (&other.list_row_spacing, &other.list_section_spacing, &other.scroll_background_hidden, &other.scroll_clip_disabled)
            && scroll_observers.len() == other.scroll_observers.len()
            && scroll_observers.iter().zip(&other.scroll_observers).all(|(a, b)| Rc::ptr_eq(a, b))
            && (locale, display_scale, settings, direction) == (&other.locale, &other.display_scale, &other.settings, &other.direction)
            && (room, window, pad, tab_bar_above, split_style) == (&other.room, &other.window, &other.pad, &other.tab_bar_above, &other.split_style)
            && (tab_section, side_bars) == (&other.tab_section, &other.side_bars)
            && same(split.as_ref(), other.split.as_ref())
            && (disabled, line_limit, text_alignment, stack, in_list)
                == (&other.disabled, &other.line_limit, &other.text_alignment, &other.stack, &other.in_list)
            && (in_bar, in_section, in_tabs, in_sheet, backdrop) == (&other.in_bar, &other.in_section, &other.in_tabs, &other.in_sheet, &other.backdrop)
            && (control_size, image_scale) == (&other.control_size, &other.image_scale)
            && (min_lines, input, focus_links) == (&other.min_lines, &other.input, &other.focus_links)
            && (text_field_style, scroll_dismisses) == (&other.text_field_style, &other.scroll_dismisses)
            && submit.len() == other.submit.len()
            && submit.iter().zip(&other.submit).all(|(a, b)| Rc::ptr_eq(a, b))
            && (rows, button_style, picker_style, dismiss) == (&other.rows, &other.button_style, &other.picker_style, &other.dismiss)
            && scroll.as_ref().map(|s| s.0) == other.scroll.as_ref().map(|s| s.0)
            && same(scroll.as_ref().map(|s| &s.1), other.scroll.as_ref().map(|s| &s.1))
            && same(folding.as_ref(), other.folding.as_ref())
            && same(list.as_ref(), other.list.as_ref())
            && same(row.as_ref(), other.row.as_ref())
            && (list_style, tab_view_style, edit_given, content_margins)
                == (&other.list_style, &other.tab_view_style, &other.edit_given, &other.content_margins)
            && match (edit_mode, &other.edit_mode) {
                (Some(a), Some(b)) => a.same_source(b),
                (a, b) => a.is_none() && b.is_none(),
            }
            && same(refresh.as_ref(), other.refresh.as_ref())
            && same(tab_top.as_ref(), other.tab_top.as_ref())
            && same(scroll_position.as_ref(), other.scroll_position.as_ref())
            && match (scroll_goal, &other.scroll_goal) {
                (Some(a), Some(b)) => a.same_source(b),
                (a, b) => a.is_none() && b.is_none(),
            }
            && match (scroll_reader, &other.scroll_reader) {
                (Some(a), Some(b)) => a.same(b),
                (a, b) => a.is_none() && b.is_none(),
            }
            && (scroll_anchor, scroll_disabled, indicators_hidden) == (&other.scroll_anchor, &other.scroll_disabled, &other.indicators_hidden)
            && (scroll_targets, scroll_ids, tinted, labels_hidden, content_transition, glass_id, symbol_effects)
                == (
                    &other.scroll_targets,
                    &other.scroll_ids,
                    &other.tinted,
                    &other.labels_hidden,
                    &other.content_transition,
                    &other.glass_id,
                    &other.symbol_effects,
                )
            && (toggle_style, label_style, progress_view_style) == (&other.toggle_style, &other.label_style, &other.progress_view_style)
            && menu_order == &other.menu_order
            && (button_border_shape, button_repeat_behavior) == (&other.button_border_shape, &other.button_repeat_behavior)
            && (gauge_style, date_picker_style, open_url, scroll_edges) == (&other.gauge_style, &other.date_picker_style, &other.open_url, &other.scroll_edges)
            && custom.len() == other.custom.len()
            && custom.iter().zip(&*other.custom).all(|(a, b)| a.0 == b.0 && Rc::ptr_eq(&a.1, &b.1))
    }
}
impl PartialEq for Rows {
    fn eq(&self, other: &Rows) -> bool {
        match (self, other) {
            (Rows::None, Rows::None) => true,
            (Rows::Menu(a), Rows::Menu(b)) | (Rows::Palette(a), Rows::Palette(b)) => Rc::ptr_eq(a, b),
            (Rows::Dialog(a), Rows::Dialog(b)) => Rc::ptr_eq(a, b),
            (Rows::Swipe(a), Rows::Swipe(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}
impl PartialEq for crate::views::ButtonStyle {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Custom(a), Self::Custom(b)) => Rc::ptr_eq(a, b),
            (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b),
        }
    }
}
impl PartialEq for Dismiss {
    fn eq(&self, other: &Self) -> bool {
        same(self.0.as_ref(), other.0.as_ref())
    }
}

/// A value in the environment that has a default, like SwiftUI's
/// `EnvironmentKey`.
///
/// ```ignore
/// struct Density;
/// impl EnvironmentKey for Density {
///     type Value = f64;
///     fn default_value() -> f64 { 1.0 }
/// }
/// ```
///
/// Read it with `#[environment(Density)] density: f64`, and supply another with
/// `.environment_value(Density, 0.8)`, or `.environment(Density, 0.8)` in `ui!`.
pub trait EnvironmentKey: 'static {
    /// The type of the value.
    type Value: Clone + PartialEq + 'static;
    /// What views get if no view around them sets it.
    fn default_value() -> Self::Value;
}
macro_rules! settings {
    ($($(#[$doc:meta])* $name:ident),*) => {$(
        $(#[$doc])*
        pub struct $name;
        impl EnvironmentKey for $name {
            type Value = bool;
            fn default_value() -> bool {
                false
            }
        }
    )*};
}
settings! {
    /// Whether the user wants less movement: fade instead of moving things
    /// around. Read it with `#[environment(AccessibilityReduceMotion)] still: bool`.
    AccessibilityReduceMotion,
    /// Whether the user wants no transparent backgrounds. Glass obeys it.
    AccessibilityReduceTransparency,
    /// Whether VoiceOver is running.
    AccessibilityVoiceOverEnabled
}

/// How much room there is in one direction, on iPhones, iPads and in windows of
/// any size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UserInterfaceSizeClass {
    /// As across an iPhone, or down one that lies on its side.
    #[default]
    Compact,
    Regular,
}
impl UserInterfaceSizeClass {
    pub const COMPACT: Self = Self::Compact;
    pub const REGULAR: Self = Self::Regular;
}
/// How much room there is across. Read it with
/// `#[environment(HorizontalSizeClass)] width: UserInterfaceSizeClass`.
pub struct HorizontalSizeClass;
/// The same from top to bottom.
pub struct VerticalSizeClass;
impl EnvironmentKey for HorizontalSizeClass {
    type Value = UserInterfaceSizeClass;
    /// What views get if no view around them sets it.
    fn default_value() -> UserInterfaceSizeClass {
        UserInterfaceSizeClass::Compact
    }
}
impl EnvironmentKey for VerticalSizeClass {
    type Value = UserInterfaceSizeClass;
    /// What views get if no view around them sets it.
    fn default_value() -> UserInterfaceSizeClass {
        UserInterfaceSizeClass::Regular
    }
}
/// Both directions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SizeClasses {
    /// Regular where there is room for columns.
    pub horizontal: UserInterfaceSizeClass,
    /// Compact on a phone that is held sideways.
    pub vertical: UserInterfaceSizeClass,
}
impl Default for SizeClasses {
    fn default() -> Self {
        SizeClasses { horizontal: UserInterfaceSizeClass::Compact, vertical: UserInterfaceSizeClass::Regular }
    }
}
impl SizeClasses {
    /// What iOS would say about a window of this size.
    pub fn of(window: Size) -> Self {
        use UserInterfaceSizeClass::{Compact, Regular};
        // The largest iPhones have room across when they lie on their side.
        let across = window.width >= 640.0 && window.height >= 480.0 || window.width >= 900.0;
        SizeClasses { horizontal: if across { Regular } else { Compact }, vertical: if window.height >= 480.0 { Regular } else { Compact } }
    }
}

/// The value for a key, stored by a type of its own.
#[derive(Clone)]
pub(crate) struct Keyed<K: EnvironmentKey>(pub K::Value);
impl<K: EnvironmentKey> PartialEq for Keyed<K> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

/// What the app's window is doing, read with `#[environment] phase: ScenePhase`.
/// Watch it with `.onChange(of: *self.phase) { |_, phase| .. }` to save things
/// before the app goes to the background.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScenePhase {
    /// Out of sight. The system may end the app at any time from now on.
    Background,
    /// In sight, but something else gets the touches, such as a call.
    Inactive,
    #[default]
    Active,
}
impl ScenePhase {
    pub const BACKGROUND: Self = Self::Background;
    pub const INACTIVE: Self = Self::Inactive;
    pub const ACTIVE: Self = Self::Active;
}

/// A closure that makes the view for a custom style. Two are the same only if
/// one is a copy of the other.
pub struct MakeBody<C>(pub(crate) Rc<dyn Fn(C) -> crate::view::AnyView>);
impl<C> Clone for MakeBody<C> {
    fn clone(&self) -> Self {
        MakeBody(self.0.clone())
    }
}
impl<C> PartialEq for MakeBody<C> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl<C: 'static> MakeBody<C> {
    pub(crate) fn new<V: crate::view::View>(make: impl Fn(C) -> V + 'static) -> Self {
        MakeBody(Rc::new(move |c| crate::view::AnyView::new(make(c))))
    }
}

/// Why texts and pictures are shown as shapes, for `.redacted(reason: ..)`. Read
/// it with `#[environment] reasons: RedactionReasons`, for views that show
/// something else then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RedactionReasons(u8);
impl RedactionReasons {
    /// The real content is not there yet.
    pub const PLACEHOLDER: Self = Self(1);
    /// Others may be looking. Only what is `.privacySensitive()` is hidden.
    pub const PRIVACY: Self = Self(2);
    /// The content is out of date. It changes nothing by itself.
    pub const INVALIDATED: Self = Self(4);
    /// Whether these include all of the others.
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
    /// Whether there is none.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}
impl FromIterator<RedactionReasons> for RedactionReasons {
    fn from_iter<I: IntoIterator<Item = Self>>(all: I) -> Self {
        all.into_iter().fold(Self::default(), |a, b| a | b)
    }
}
impl std::ops::BitOr for RedactionReasons {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Closes the enclosing sheet or pops the enclosing navigation page.
///
/// Read it with `#[environment] dismiss: Dismiss` and call `dismiss.call()`.
#[derive(Clone)]
pub struct Dismiss(pub(crate) Option<Rc<dyn Fn()>>);
impl Dismiss {
    /// Closes the sheet or the page that this view is on. Does nothing elsewhere.
    pub fn call(&self) {
        if let Some(f) = &self.0 {
            f();
        }
    }
}
