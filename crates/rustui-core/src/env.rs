//! Values that flow down the view tree.

use crate::editing::{FocusLink, InputTraits};
use crate::resource::Locale;
use crate::state::Observed;
use crate::style::*;
use crate::views::PresentationDetent;
use std::any::{Any, TypeId};
use std::cell::Cell;
use std::rc::Rc;

/// How buttons look in a list of choices, and how to close that list.
#[derive(Clone, Default)]
pub(crate) enum Rows {
    #[default]
    None,
    Menu(Rc<dyn Fn()>),
    Dialog(Rc<dyn Fn()>),
}

/// A view whose inputs have not changed still runs again when its environment
/// is not equal to the last one, because the views it is made of depend on it.
#[derive(Clone)]
pub struct Env {
    pub(crate) font: Font,
    pub(crate) weight: Option<FontWeight>,
    pub(crate) italic: bool,
    pub(crate) foreground: Option<Color>,
    pub(crate) tint: Color,
    pub(crate) scheme: ColorScheme,
    pub(crate) locale: Locale,
    /// Pixels per point of the screen.
    pub(crate) display_scale: f64,
    pub(crate) disabled: bool,
    pub(crate) line_limit: Option<usize>,
    /// Lines that text takes the space of even when it has fewer.
    pub(crate) min_lines: usize,
    pub(crate) text_alignment: TextAlignment,
    /// Direction of the innermost stack, which orients spacers and dividers.
    pub(crate) stack: Option<Axis>,
    pub(crate) in_list: bool,
    /// Inside a navigation bar, whose items are larger and not tinted.
    pub(crate) in_bar: bool,
    /// Above a tab bar, which leaves no screen edge below.
    pub(crate) in_tabs: bool,
    /// Inside a sheet, whose bars leave room for the grabber.
    pub(crate) in_sheet: bool,
    /// The page's background, which bars let through.
    pub(crate) backdrop: Color,
    /// Set inside menus and dialogs, whose buttons are rows.
    pub(crate) rows: Rows,
    pub(crate) control_size: ControlSize,
    pub(crate) button_style: crate::views::ButtonStyle,
    pub(crate) picker_style: crate::views::PickerStyle,
    pub(crate) nav: Option<crate::views::NavContext>,
    pub(crate) tab_items: Option<crate::views::TabItems>,
    /// The scroll view that a lazy container is in.
    pub(crate) scroll: Option<(Axis, Rc<crate::views::ScrollState>)>,
    /// The tab bar that folds as this content scrolls.
    pub(crate) folding: Option<Rc<crate::views::Folding>>,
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
            foreground: None,
            tint: Color::BLUE,
            scheme: ColorScheme::Light,
            locale: Locale("en"),
            display_scale: 1.0,
            disabled: false,
            line_limit: None,
            min_lines: 1,
            text_alignment: TextAlignment::Leading,
            stack: None,
            in_list: false,
            in_bar: false,
            in_tabs: false,
            in_sheet: false,
            backdrop: Color::SYSTEM_BACKGROUND,
            rows: Rows::None,
            control_size: ControlSize::Regular,
            button_style: Default::default(),
            picker_style: Default::default(),
            nav: None,
            tab_items: None,
            scroll: None,
            folding: None,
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
            scheme: self.scheme,
            locale: self.locale.clone(),
            display_scale: self.display_scale,
            custom: self.custom.clone(),
            dismiss,
            ..Env::default()
        }
    }
    /// Whether values of this type are part of every view's environment.
    pub(crate) fn is_builtin(key: TypeId) -> bool {
        key == TypeId::of::<Locale>() || key == TypeId::of::<ColorScheme>()
    }
    pub(crate) fn insert(&mut self, value: Rc<dyn Any>, key: TypeId) {
        if let Some(locale) = value.downcast_ref::<Locale>() {
            self.locale = locale.clone();
            return;
        }
        if let Some(scheme) = value.downcast_ref::<ColorScheme>() {
            self.scheme = *scheme;
            return;
        }
        let custom = Rc::make_mut(&mut self.custom);
        custom.retain(|(k, _)| *k != key);
        custom.push((key, value));
    }
    pub(crate) fn custom<T: 'static>(&self) -> Option<Rc<T>> {
        let key = TypeId::of::<T>();
        let builtin: Option<Rc<dyn Any>> = if key == TypeId::of::<Dismiss>() {
            Some(Rc::new(self.dismiss.clone()))
        } else if key == TypeId::of::<ColorScheme>() {
            Some(Rc::new(self.scheme))
        } else if key == TypeId::of::<Locale>() {
            Some(Rc::new(self.locale.clone()))
        } else {
            None
        };
        let value = builtin.or_else(|| self.custom.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()))?;
        match value.downcast::<Observed<Rc<T>>>() {
            Ok(given) => Some(given.with(Rc::clone)),
            Err(value) => value.downcast().ok(),
        }
    }
    pub(crate) fn resolved_font(&self) -> Font {
        let mut font = self.font;
        if let Some(w) = self.weight {
            font.weight = w;
        }
        font.italic |= self.italic;
        font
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
    /// Whether what a view tells the containers above it goes to the same ones.
    pub(crate) fn same_containers(&self, other: &Env) -> bool {
        let detent = |e: &Env| e.custom.iter().find(|(k, _)| *k == TypeId::of::<Cell<PresentationDetent>>()).map(|(_, v)| Rc::as_ptr(v).cast::<()>());
        same(self.nav_info(), other.nav_info())
            && same(self.tab_items.as_ref().map(|t| &t.0), other.tab_items.as_ref().map(|t| &t.0))
            && detent(self) == detent(other)
    }
}
impl PartialEq for Env {
    fn eq(&self, other: &Env) -> bool {
        // Names every field, so that a new one cannot be forgotten here.
        let Env {
            font,
            weight,
            italic,
            foreground,
            tint,
            scheme,
            locale,
            display_scale,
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
            in_bar,
            in_tabs,
            in_sheet,
            backdrop,
            rows,
            control_size,
            button_style,
            picker_style,
            nav: _,
            tab_items: _,
            scroll,
            folding,
            dismiss,
            custom,
        } = self;
        self.same_containers(other)
            && (font, weight, italic, foreground, tint, scheme) == (&other.font, &other.weight, &other.italic, &other.foreground, &other.tint, &other.scheme)
            && (locale, display_scale) == (&other.locale, &other.display_scale)
            && (disabled, line_limit, text_alignment, stack, in_list)
                == (&other.disabled, &other.line_limit, &other.text_alignment, &other.stack, &other.in_list)
            && (in_bar, in_tabs, in_sheet, backdrop, control_size) == (&other.in_bar, &other.in_tabs, &other.in_sheet, &other.backdrop, &other.control_size)
            && (min_lines, input, focus_links) == (&other.min_lines, &other.input, &other.focus_links)
            && (text_field_style, scroll_dismisses) == (&other.text_field_style, &other.scroll_dismisses)
            && submit.len() == other.submit.len()
            && submit.iter().zip(&other.submit).all(|(a, b)| Rc::ptr_eq(a, b))
            && (rows, button_style, picker_style, dismiss) == (&other.rows, &other.button_style, &other.picker_style, &other.dismiss)
            && scroll.as_ref().map(|s| s.0) == other.scroll.as_ref().map(|s| s.0)
            && same(scroll.as_ref().map(|s| &s.1), other.scroll.as_ref().map(|s| &s.1))
            && same(folding.as_ref(), other.folding.as_ref())
            && custom.len() == other.custom.len()
            && custom.iter().zip(&*other.custom).all(|(a, b)| a.0 == b.0 && Rc::ptr_eq(&a.1, &b.1))
    }
}
impl PartialEq for Rows {
    fn eq(&self, other: &Rows) -> bool {
        match (self, other) {
            (Rows::None, Rows::None) => true,
            (Rows::Menu(a), Rows::Menu(b)) | (Rows::Dialog(a), Rows::Dialog(b)) => Rc::ptr_eq(a, b),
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
    type Value: Clone + PartialEq + 'static;
    fn default_value() -> Self::Value;
}
/// The value for a key, stored by a type of its own.
#[derive(Clone)]
pub(crate) struct Keyed<K: EnvironmentKey>(pub K::Value);
impl<K: EnvironmentKey> PartialEq for Keyed<K> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

/// Closes the enclosing sheet or pops the enclosing navigation page.
///
/// Read it with `#[environment] dismiss: Dismiss` and call `dismiss.call()`.
#[derive(Clone)]
pub struct Dismiss(pub(crate) Option<Rc<dyn Fn()>>);
impl Dismiss {
    pub fn call(&self) {
        if let Some(f) = &self.0 {
            f();
        }
    }
}
