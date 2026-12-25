//! Values that flow down the view tree.

use crate::resource::Locale;
use crate::style::*;
use std::any::{Any, TypeId};
use std::rc::Rc;

/// How buttons look in a list of choices, and how to close that list.
#[derive(Clone, Default)]
pub(crate) enum Rows {
    #[default]
    None,
    Menu(Rc<dyn Fn()>),
    Dialog(Rc<dyn Fn()>),
}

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
    /// The tab bar that folds as this content scrolls.
    pub(crate) folding: Option<Rc<crate::views::Folding>>,
    pub(crate) dismiss: Dismiss,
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
            folding: None,
            dismiss: Dismiss(None),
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
        builtin.or_else(|| self.custom.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()))?.downcast().ok()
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
