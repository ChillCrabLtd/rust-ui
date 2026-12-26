//! Buttons, toggles, sliders and other controls with the metrics of iOS 27.

use super::modifiers::ElementExt;
use super::shapes::solid;
use super::*;
use crate::accessibility::{AccessCx, AccessibilityAdjustmentDirection, AccessibilityChildBehavior, AccessibilityTraits};
use crate::animation::Animation;
use crate::element::*;
use crate::env::{MakeBody, Rows};
use crate::geometry::*;
use crate::platform::{ImpactWeight, SensoryFeedback, feedback};
use crate::resource::{Locale, spoken};
use crate::state::{Binding, with_animation};
use crate::style::*;
use crate::task::{Task, Tied, sleep};
use crate::view::{AnyView, IntoLabel, View, component, primitive};
use std::cell::{Cell, RefCell};
use std::ops::RangeInclusive;
use std::rc::Rc;
use std::time::Duration;

/// The parts of a button a custom style arranges.
pub struct ButtonConfiguration {
    /// What the control says.
    pub label: AnyView,
    /// Whether a finger is on it.
    pub is_pressed: bool,
}

/// How buttons look; set it with `.button_style(..)`.
#[derive(Clone, Default)]
pub enum ButtonStyle {
    /// Tinted text that dims while pressed.
    #[default]
    Automatic,
    /// Like `Automatic`, but keeps the label's own colours.
    Plain,
    Bordered,
    BorderedProminent,
    /// A capsule of Liquid Glass.
    Glass,
    /// Liquid Glass in the accent colour, for the main action.
    GlassProminent,
    Custom(Rc<dyn Fn(ButtonConfiguration) -> AnyView>),
}
impl ButtonStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const PLAIN: Self = Self::Plain;
    /// What buttons look like anyway, unless the bar or the list they are in
    /// says otherwise.
    pub const BORDERLESS: Self = Self::Automatic;
    pub const BORDERED: Self = Self::Bordered;
    pub const BORDERED_PROMINENT: Self = Self::BorderedProminent;
    pub const GLASS: Self = Self::Glass;
    pub const GLASS_PROMINENT: Self = Self::GlassProminent;
    /// A look of your own: `.buttonStyle(::custom(|c| c.label.opacity(if c.is_pressed {
    /// 0.5 } else { 1.0 })))`.
    pub fn custom<V: View>(make_body: impl Fn(ButtonConfiguration) -> V + 'static) -> Self {
        ButtonStyle::Custom(Rc::new(move |c| AnyView::new(make_body(c))))
    }
}

/// The outline of buttons that have one; set it with `.button_border_shape(..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ButtonBorderShape {
    #[default]
    Automatic,
    Capsule,
    /// With corners that go with the size of the button, or with this radius.
    RoundedRectangle(Option<f64>),
    /// For a button that is only an icon.
    Circle,
}
impl ButtonBorderShape {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const CAPSULE: Self = Self::Capsule;
    pub const ROUNDED_RECTANGLE: Self = Self::RoundedRectangle(None);
    pub const CIRCLE: Self = Self::Circle;
    /// `.roundedRectangle(radius: 4)` in `ui!`.
    pub fn rounded_rectangle(radius: impl Into<f64>) -> Self {
        Self::RoundedRectangle(Some(radius.into()))
    }
}
/// Whether holding a button runs its action again and again; set it with
/// `.button_repeat_behavior(..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonRepeatBehavior {
    /// Only steppers do.
    #[default]
    Automatic,
    Enabled,
    Disabled,
}
impl ButtonRepeatBehavior {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const ENABLED: Self = Self::Enabled;
    pub const DISABLED: Self = Self::Disabled;
}
/// Runs an action while a finger stays on a button.
#[derive(Default)]
struct Repeater {
    task: Cell<Option<Tied>>,
    /// As of when the button was last built, as the action may change that.
    action: RefCell<Option<Rc<dyn Fn()>>>,
    /// The action has run, so lifting the finger does nothing.
    ran: Cell<bool>,
}
impl Repeater {
    fn start(self: &Rc<Self>) {
        let this = Rc::downgrade(self);
        self.ran.set(false);
        self.task.set(Some(Tied(Task::new(async move {
            for i in 0.. {
                // As measured: slow for five, fast for fifteen, then faster.
                sleep(Duration::from_millis(if i < 5 {
                    500
                } else if i < 20 {
                    100
                } else {
                    50
                }))
                .await;
                let Some(this) = this.upgrade() else { return };
                this.ran.set(true);
                let action = this.action.borrow().clone();
                action.iter().for_each(|f| f());
            }
        }))));
    }
    fn stop(&self) {
        self.task.take();
    }
}

/// Runs an action when tapped.
#[derive(Clone)]
pub struct Button<L> {
    label: L,
    action: Rc<dyn Fn()>,
    destructive: bool,
    cancels: bool,
    /// Whether a row of a menu has a checkmark, if it can have one.
    mark: Option<bool>,
    /// Leaves the menu it is in open.
    stays_open: bool,
}
/// In `ui!`: `Button("Save") { self.save() }`, with `systemImage:` for an icon and `role:
/// .destructive` for red. For any label: `Button { .. } label: { .. }`.
#[allow(non_snake_case)]
pub fn Button(label: impl IntoLabel, action: impl FnMut() + 'static) -> Button<impl View> {
    Button { label: label.into_label(), action: super::modifiers::shared(action), destructive: false, cancels: false, mark: None, stays_open: false }
}
impl<L> Button<L> {
    /// Marks the action as one that deletes something.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
    /// Marks the action as the one that changes nothing, which alerts and dialogs
    /// put in its usual place: `role: .cancel` in `ui!`.
    pub fn cancel(mut self) -> Self {
        self.cancels = true;
        self
    }
    pub(crate) fn mark(mut self, on: bool) -> Self {
        self.mark = Some(on);
        self
    }
    pub(crate) fn stays_open(mut self) -> Self {
        self.stays_open = true;
        self
    }
}
component!([L: View] Button<L>, |this, cx| {
    let pressed = cx.state(false);
    let env = cx.env.clone();
    let tint = match (env.disabled, this.destructive) {
        (true, _) => Color::TERTIARY,
        (_, true) => Color::RED,
        // Items of a bar are not tinted.
        _ if env.in_bar => Color::PRIMARY,
        _ => env.tint,
    };
    let prominent = if this.destructive { Color::RED } else { env.tint };
    let is_pressed = pressed.get();
    let (state, action) = (pressed, this.action);
    if !matches!(env.rows, Rows::None) {
        let color = match (env.disabled, this.destructive) {
            (true, _) => Color::TERTIARY,
            (_, true) => Color::RED,
            _ => Color::PRIMARY,
        };
        let color = match env.rows {
            Rows::Swipe(_) => prominent,
            // On the glass of an alert red stands out more.
            Rows::Dialog(_) if this.destructive && !env.disabled => Color::light_dark(Color::hex(0xEE2D30), Color::hex(0xFF686B)),
            _ => color,
        };
        let (rows, stays, destructive) = (env.rows.clone(), this.stays_open, this.destructive);
        let tap = move |_| match &rows {
            Rows::Swipe(row) => {
                // Lists animate what becomes of their rows.
                with_animation(Animation::DEFAULT, || action());
                row.finish(destructive);
            }
            rows => {
                match rows {
                    Rows::Menu(menu) | Rows::Palette(menu) if !stays => menu.close(),
                    Rows::Dialog(close) => close(),
                    _ => {}
                }
                action();
            }
        };
        let press = move |down| state.set(down);
        let gesture = Gesture { tap: Some(Rc::new(tap)), tap_count: 1, press: Some(Rc::new(press)), ..Gesture::default() };
        // The checkmark says that a row is selected.
        let chosen = if this.mark == Some(true) { AccessibilityTraits::IS_SELECTED } else { AccessibilityTraits::default() };
        let row = super::popups::row(AnyView::new(this.label), &env.rows, is_pressed, color, this.mark, &env);
        return row.element(ButtonEl { gesture, disabled: env.disabled, cancels: this.cancels }).accessibility_add_traits(chosen).build(cx);
    }
    let repeater = cx.local(Repeater::default);
    let repeats = env.button_repeat_behavior == ButtonRepeatBehavior::Enabled && !env.disabled;
    let (run, held) = (action, repeater.clone());
    // Nothing is left to do once it is disabled.
    repeater.action.replace(repeats.then(|| run.clone()));
    let gesture = Gesture {
        tap: Some(Rc::new(move |_| {
            if !held.ran.take() {
                run();
            }
        })),
        tap_count: 1,
        press: Some(Rc::new(move |down| {
            state.set(down);
            if down && repeats { repeater.start() } else { repeater.stop() }
        })),
        fills_row: true,
        ..Gesture::default()
    };
    let dim = if is_pressed { 0.3 } else { 1.0 };
    let press = if is_pressed { 0.75 } else { 1.0 };
    let (across, down, height) = match env.control_size {
        _ if env.in_bar => (16.0, 7.0, 44.0),
        ControlSize::Mini | ControlSize::Small => (10.0, 5.0, 30.0),
        ControlSize::Regular => (12.0, 7.0, 36.0),
        ControlSize::Large | ControlSize::ExtraLarge => (20.0, 15.0, 52.0),
    };
    let is_small = matches!(env.control_size, ControlSize::Mini | ControlSize::Small);
    let mut font = env.font;
    if is_small && font == Font::BODY {
        font = Font::SUBHEADLINE;
    }
    let (shape, in_bar) = (env.button_border_shape, env.in_bar);
    let padded = move |v: AnyView| {
        if shape == ButtonBorderShape::Circle {
            let side = match height {
                ..=30.0 => 25.5,
                ..=36.0 => 31.0,
                ..=44.0 => 44.0,
                _ => 47.0,
            };
            return AnyView::new(v.font(font).padding(4).frame(Frame::new().min_width(side).min_height(side)));
        }
        let v = v.font(font).padding((Edge::HORIZONTAL, across)).padding((Edge::VERTICAL, down));
        // Outside of bars icons make buttons that are not as high as texts do.
        let least = Frame::new().min_width(height);
        AnyView::new(v.frame(if in_bar { least.min_height(height) } else { least }))
    };
    let outline = match (shape, env.control_size) {
        (ButtonBorderShape::RoundedRectangle(Some(radius)), _) => GlassOutline::Rect(radius),
        (ButtonBorderShape::RoundedRectangle(None), ControlSize::Regular) => GlassOutline::Rect(7.0),
        (ButtonBorderShape::RoundedRectangle(None), _) => GlassOutline::Rect(if is_small { 6.0 } else { 10.0 }),
        _ => GlassOutline::Capsule,
    };
    let label = AnyView::new(this.label);
    let label = if env.default_action && env.weight.is_none() { AnyView::new(label.font_weight(FontWeight::SEMIBOLD)) } else { label };
    // What the app says about the colour goes before all of these.
    let given = env.foreground_given;
    let faded = if env.disabled { 0.75 } else { 1.0 };
    let in_color = move |v: AnyView, color: Color| if given { AnyView::new(v.opacity(faded)) } else { AnyView::new(v.colored(color)) };
    let body = match &env.button_style {
        ButtonStyle::Automatic if given => AnyView::new(label.opacity(dim)),
        ButtonStyle::Automatic => AnyView::new(label.colored(tint).opacity(dim)),
        ButtonStyle::Plain => AnyView::new(label.opacity(dim)),
        ButtonStyle::Bordered => {
            let back = if is_pressed { Color::SYSTEM_FILL } else { Color::SECONDARY_SYSTEM_FILL };
            AnyView::new(in_color(padded(label), tint.opacity(faded)).background(outline.fill(back)))
        }
        ButtonStyle::BorderedProminent => {
            let (front, back) = if env.disabled { (Color::TERTIARY.opacity(faded), Color::SECONDARY_SYSTEM_FILL) } else { (Color::WHITE, prominent) };
            let grey = if env.tinted || env.disabled || this.destructive { None } else { Some(INACTIVE_FILL) };
            AnyView::new(in_color(padded(label), front).background(AccentFill(back.opacity(press), grey, outline)))
        }
        ButtonStyle::Glass => {
            let front = match env.disabled {
                true => Color::PRIMARY.opacity(0.31),
                _ if this.destructive => tint,
                _ => env.foreground_color().unwrap_or(Color::PRIMARY),
            };
            AnyView::new(in_color(padded(label), front).glass_effect(Glass::REGULAR.interactive(), outline))
        }
        ButtonStyle::GlassProminent if env.disabled => {
            AnyView::new(in_color(padded(label), tint).glass_effect(Glass::REGULAR, outline))
        }
        ButtonStyle::GlassProminent => {
            let glass = Glass::REGULAR.tint(prominent).interactive();
            let glass = if env.tinted || this.destructive { glass } else { glass.accent() };
            AnyView::new(in_color(padded(label), Color::WHITE).glass_effect(glass, outline))
        }
        ButtonStyle::Custom(make) => make(ButtonConfiguration { label, is_pressed }),
    };
    // Dims at once and fades back, without animating anything else on screen.
    let was_pressed = cx.shown(is_pressed);
    let fade = (was_pressed == Some(true) && !is_pressed).then_some(Animation::ease_out(0.25));
    body.element(TransactionEl::new(fade)).element(ButtonEl { gesture, disabled: env.disabled, cancels: this.cancels }).build(cx);
});

/// What the default accent colour becomes behind a sheet, an alert or a
/// popover. As on iOS, text keeps its colour, and so does any other tint.
const INACTIVE_FILL: Color = Color::light_dark(Color::hex(0xA0A0A0), Color::hex(0x727272));
pub(crate) const INACTIVE_GLASS: Color = Color::light_dark(Color::hex(0xBDBDBD), Color::hex(0x616161));

fn blend(a: [f32; 4], b: [f32; 4], t: f64) -> [f32; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0) as f32)
}
/// What becomes of a slider's colour, whatever it is.
fn greyed([r, g, b, a]: [f32; 4], dark: bool) -> [f32; 4] {
    let linear = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let light = 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
    let light = if light <= 0.003_130_8 { light * 12.92 } else { 1.055 * light.powf(1.0 / 2.4) - 0.055 };
    let v = if dark { 0.02 } else { 0.18 } + 0.8 * light;
    [v, v, v, a]
}
/// A button in the accent colour, and what it fades to behind something else.
#[derive(Clone)]
struct AccentFill(Color, Option<Color>, GlassOutline);
primitive!([] AccentFill, |this, cx| {
    let scheme = cx.env.look();
    cx.push(AccentEl { color: this.0.resolve(scheme), grey: this.1.map(|g| g.resolve(scheme)), outline: this.2 }, vec![]);
});
struct AccentEl {
    color: [f32; 4],
    grey: Option<[f32; 4]>,
    outline: GlassOutline,
}
impl Element for AccentEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.color.map(f64::from));
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let color = std::array::from_fn(|i| cx.data[i] as f32);
        let color = self.grey.map_or(color, |g| blend(color, g, cx.behind));
        cx.fill(self.outline.path(cx.bounds()), solid(color));
    }
    fn is_opaque(&self) -> bool {
        true
    }
}

/// The parts of a toggle a custom style arranges.
pub struct ToggleStyleConfiguration {
    /// What the control says.
    pub label: AnyView,
    /// The value, to be read and changed.
    pub is_on: Binding<bool>,
}
/// How toggles look; set it with `.toggle_style(..)`.
#[derive(Clone, Default, PartialEq)]
pub enum ToggleStyle {
    #[default]
    Automatic,
    Switch,
    /// A button that is filled while the value is on.
    Button,
    Custom(MakeBody<ToggleStyleConfiguration>),
}
impl ToggleStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const SWITCH: Self = Self::Switch;
    pub const BUTTON: Self = Self::Button;
    /// A look of your own.
    pub fn custom<V: View>(make_body: impl Fn(ToggleStyleConfiguration) -> V + 'static) -> Self {
        Self::Custom(MakeBody::new(make_body))
    }
}

/// Switches a value on and off.
#[derive(Clone)]
pub struct Toggle<L> {
    label: L,
    is_on: Binding<bool>,
}
/// In `ui!`: `Toggle("Sound", isOn: $sound)`.
#[allow(non_snake_case)]
pub fn Toggle(label: impl IntoLabel, is_on: impl Into<Binding<bool>>) -> Toggle<impl View> {
    Toggle { label: label.into_label(), is_on: is_on.into() }
}
component!([L: View] Toggle<L>, |this, cx| {
    let is_on = this.is_on;
    if let Rows::Menu(_) = cx.env.rows {
        let on = is_on.get();
        return Button(this.label, move || is_on.set(!on)).mark(on).build(cx);
    }
    match cx.env.toggle_style.clone() {
        ToggleStyle::Custom(make) => make.0(ToggleStyleConfiguration { label: AnyView::new(this.label), is_on }).build(cx),
        ToggleStyle::Button => {
            let on = is_on.get();
            let (tint, disabled) = (cx.env.tint, cx.env.disabled);
            // As large as a button with a border, in the tint, on a hint of it when on.
            let style = ButtonStyle::custom(move |c| {
                let color = if disabled { Color::TERTIARY } else { tint };
                let back = if on { tint.opacity(if disabled { 0.09 } else { 0.18 }) } else { Color::CLEAR };
                BorderlessPadding(AnyView::new(c.label.colored(color).opacity(if c.is_pressed { 0.3 } else { 1.0 })), back)
            });
            let button = Button(this.label, move || is_on.set(!on)).button_style(style);
            button.accessibility_value(if on { "1" } else { "0" }.to_string()).accessibility_add_traits(AccessibilityTraits::IS_TOGGLE).build(cx);
        }
        _ => LabeledRow { overhang: 3.0, stacks: false, ..LabeledRow::new(this.label, Switch(is_on)) }.build(cx),
    }
});

/// A label with the space that a button with a border has around it, in front of
/// a colour.
#[derive(Clone)]
struct BorderlessPadding(AnyView, Color);
primitive!([] BorderlessPadding, |this, cx| {
    let (across, down, font) = match cx.env.control_size {
        ControlSize::Mini | ControlSize::Small => (10.0, 5.0, Font::SUBHEADLINE),
        ControlSize::Regular => (12.0, 7.0, cx.env.font),
        ControlSize::Large | ControlSize::ExtraLarge => (20.0, 15.0, cx.env.font),
    };
    this.0.font(font).padding((Edge::HORIZONTAL, across)).padding((Edge::VERTICAL, down)).background(Capsule().fill(this.1)).build(cx);
});

/// A control at the end of a row, after what it is for.
#[derive(Clone)]
pub(crate) struct LabeledRow<L, C> {
    pub label: L,
    pub control: C,
    /// How far the control reaches above and below a line of text.
    pub overhang: f64,
    /// Spoken with the control, if it does not say this itself.
    pub value: Option<Binding<f64>>,
    /// Large text puts the control below its label.
    pub stacks: bool,
}
impl<L: View, C: View> LabeledRow<L, C> {
    pub fn new(label: L, control: C) -> Self {
        LabeledRow { label, control, overhang: 0.0, value: None, stacks: true }
    }
}
primitive!([L: View, C: View] LabeledRow<L, C>, |this, cx| {
    let stacks = this.stacks && cx.env.settings.dynamic_type_size.is_accessibility_size();
    // Rows of a list stay as high as their text.
    let slack = if cx.env.in_list && !stacks { -this.overhang } else { 0.0 };
    let value = this.value.map(|v| crate::format::number(v.get(), &cx.env.locale)).unwrap_or_default();
    let control = this.control.padding((Edge::VERTICAL, slack));
    if cx.env.labels_hidden {
        // VoiceOver still says what the control is for.
        let label = ZStack(this.label).element(Unseen);
        return HStack((label, control)).spacing(0.0).element(LabeledEl { value }).build(cx);
    }
    if stacks {
        return VStack((this.label, control)).alignment(HorizontalAlignment::LEADING).spacing(8.0).element(LabeledEl { value }).build(cx);
    }
    HStack((this.label, Spacer(), control)).element(LabeledEl { value }).build(cx);
});

/// A number that sliders and steppers can change.
pub trait Number: Copy + PartialOrd + 'static {
    #[doc(hidden)]
    fn to_f64(self) -> f64;
    #[doc(hidden)]
    fn from_f64(value: f64) -> Self;
}
macro_rules! numbers {
    ($($ty:ty: |$v:ident| $round:expr),*) => {$(impl Number for $ty {
        fn to_f64(self) -> f64 {
            self as f64
        }
        fn from_f64($v: f64) -> Self {
            $round as $ty
        }
    })*};
}
numbers!(f32: |v| v, f64: |v| v, i8: |v| v.round(), i16: |v| v.round(), i32: |v| v.round(), i64: |v| v.round(), isize: |v| v.round());
numbers!(u8: |v| v.round(), u16: |v| v.round(), u32: |v| v.round(), u64: |v| v.round(), usize: |v| v.round());
fn as_f64<T: Number>(value: Binding<T>) -> Binding<f64> {
    let read = value.clone();
    Binding::new(move || read.get().to_f64(), move |v| value.set(T::from_f64(v)))
}

#[derive(Clone)]
struct Switch(Binding<bool>);
component!([] Switch, |this, cx| {
    let scheme = cx.env.look();
    let on = this.0.get();
    let slide = (*cx.local(|| Rc::new(Slide::default()))).clone();
    slide.rest_at(if on { 1.0 } else { 0.0 });
    let tracks = [Color::TERTIARY.resolve(scheme), Color::GREEN.resolve(scheme)];
    cx.push(SwitchEl { on, value: this.0, tracks, faded: cx.env.disabled, slide }, vec![]);
});
struct SwitchEl {
    on: bool,
    value: Binding<bool>,
    /// Colours when off and when on.
    tracks: [[f32; 4]; 2],
    faded: bool,
    slide: Rc<Slide>,
}
/// What a toggle feels like.
const SWITCHED: SensoryFeedback = SensoryFeedback::Impact(ImpactWeight::Light, 1.0);
/// How far the knob of a toggle travels.
const TRAVEL: f64 = 22.0;
impl Element for SwitchEl {
    fn measure(&self, _: &Node, _: Proposal, _: &mut LayoutCx) -> Size {
        // The track is wider than the space it takes, as on iOS.
        Size::new(TRACK.width - 2.0, TRACK.height)
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (at, lift) = self.slide.step(cx);
        let mut color = [0.0; 4];
        for (i, c) in color.iter_mut().enumerate() {
            let (off, on) = (self.tracks[0][i], self.tracks[1][i]);
            *c = off + (on - off) * at.clamp(0.0, 1.0) as f32;
        }
        if self.faded {
            cx.push_opacity(0.5);
        }
        let (start, at) = if n.rtl { (cx.size.width - TRACK.width, 1.0 - at) } else { (0.0, at) };
        cx.fill(super::shapes::capsule(Rect::from_origin_size((start, 0.0), TRACK)), solid(color));
        knob(cx, Rect::from_origin_size((start + 2.0 + TRAVEL * at, 2.0), KNOB), lift, 0.0);
        if self.faded {
            cx.pop();
        }
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut e = cx.element(n);
        e.value = if self.on { "1" } else { "0" }.into();
        e.traits = AccessibilityTraits::IS_BUTTON | AccessibilityTraits::IS_TOGGLE;
        if self.faded {
            e.traits.insert(AccessibilityTraits::IS_DISABLED);
        } else {
            let (value, on) = (self.value.clone(), self.on);
            e.activate = Some(Rc::new(move || value.set(!on)));
        }
        cx.push(e);
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let on = self.on;
        let side = if n.rtl { -1.0 } else { 1.0 };
        let start = if on { 1.0 } else { 0.0 };
        let at = move |v: DragValue| (start + v.translation.x * side / TRAVEL).clamp(0.0, 1.0);
        let (tapped, dragged) = (self.value.clone(), self.value.clone());
        let (pressed, moved, ended) = (self.slide.clone(), self.slide.clone(), self.slide.clone());
        Some(Gesture {
            tap: Some(Rc::new(move |_| {
                feedback(SWITCHED);
                tapped.set(!on);
            })),
            tap_count: 1,
            track: Some(Rc::new(move |p| pressed.press(p.is_some()))),
            drag: Some(Drag {
                axis: Some(Axis::Horizontal),
                min_distance: 4.0,
                leading_edge: None,
                accepts: None,
                in_window: false,
                changed: Rc::new(move |v| moved.drag_to(at(v))),
                ended: Rc::new(move |v| {
                    let was = on;
                    let on = at(v) > 0.5;
                    if on != was {
                        feedback(SWITCHED);
                    }
                    ended.release();
                    ended.rest_at(if on { 1.0 } else { 0.0 });
                    dragged.set(on);
                    ended.refresh();
                }),
            }),
            ..Gesture::default()
        })
    }
}

const TRACK: Size = Size::new(63.0, 28.0);
const KNOB: Size = Size::new(37.0, 24.0);

/// Picks a number from a range by dragging.
#[derive(Clone)]
pub struct Slider {
    value: Binding<f64>,
    range: (f64, f64),
    step: Option<f64>,
    ends: (Option<AnyView>, Option<AnyView>),
    label: Option<AnyView>,
    editing: Option<Rc<dyn Fn(bool)>>,
}
/// In `ui!`: `Slider(value: $volume, in: 0.0..=1.0, step: 0.1)`.
#[allow(non_snake_case)]
pub fn Slider<T: Number>(value: impl Into<Binding<T>>, range: RangeInclusive<T>) -> Slider {
    let range = (range.start().to_f64(), range.end().to_f64());
    Slider { value: as_f64(value.into()), range, step: None, ends: (None, None), label: None, editing: None }
}
impl Slider {
    /// How far apart the values are.
    pub fn step(mut self, step: impl Number) -> Self {
        self.step = Some(step.to_f64());
        self
    }
    /// What it is for. This is only spoken: `Slider(value: $volume, in: 0..=10) { Text("Volume") }`.
    pub fn label(mut self, label: impl View) -> Self {
        self.label = Some(AnyView::new(label));
        self
    }
    /// What is at the start.
    pub fn minimum_value_label(mut self, label: impl View) -> Self {
        self.ends.0 = Some(AnyView::new(label));
        self
    }
    /// What is at the end.
    pub fn maximum_value_label(mut self, label: impl View) -> Self {
        self.ends.1 = Some(AnyView::new(label));
        self
    }
    /// Tells when a finger starts and stops moving the thumb.
    pub fn on_editing_changed(mut self, action: impl Fn(bool) + 'static) -> Self {
        self.editing = Some(Rc::new(action));
        self
    }
}
primitive!([] Slider, |this, cx| {
    let label = ZStack(this.label.take()).element(Unseen);
    let ends = std::mem::take(&mut this.ends);
    let track = HStack((label, SliderTrack(this))).spacing(0.0).element(LabeledEl { value: String::new() });
    match ends {
        (None, None) => track.build(cx),
        (low, high) => HStack((low, track, high)).spacing(8.0).build(cx),
    }
});
#[derive(Clone)]
struct SliderTrack(Slider);
component!([] SliderTrack, |this, cx| {
    let this = this.0;
    let grabbed = cx.local(|| Cell::new(None::<f64>));
    let touch = (*cx.local(|| Rc::new(Touch::default()))).clone();
    let scheme = cx.env.look();
    let track = Color::PRIMARY.opacity(0.1).resolve(scheme);
    let tint = cx.env.tint.resolve(scheme);
    let grey = greyed(tint, scheme.scheme == ColorScheme::Dark);
    let (disabled, locale) = (cx.env.disabled, cx.env.locale.clone());
    cx.push(SliderEl { fraction: this.fraction(), slider: this, grabbed, touch, tint, grey, track, disabled, locale }, vec![]);
});
struct SliderEl {
    /// The value as a fraction of the range.
    fraction: f64,
    slider: Slider,
    /// The fraction at the start of the current drag.
    grabbed: Rc<Cell<Option<f64>>>,
    touch: Rc<Touch>,
    tint: [f32; 4],
    /// Its colour behind a sheet or an alert.
    grey: [f32; 4],
    track: [f32; 4],
    disabled: bool,
    locale: Locale,
}
impl Slider {
    fn fraction(&self) -> f64 {
        let (lo, hi) = self.range;
        if hi > lo { ((self.value.get() - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 }
    }
    /// The value as VoiceOver says it: SwiftUI has percentages for ranges that
    /// look like one, and else the number.
    fn spoken_value(&self, locale: &Locale) -> String {
        let (lo, hi) = self.range;
        if hi - lo == 1.0 || hi - lo == 100.0 { crate::format::percent(self.fraction(), locale) } else { crate::format::number(self.value.get(), locale) }
    }
    /// A tenth of the range, but no part of a step.
    fn adjust(&self, direction: AccessibilityAdjustmentDirection) {
        let (lo, hi) = self.range;
        let mut by = (hi - lo) / 10.0;
        if let Some(step) = self.step.filter(|s| *s > 0.0) {
            by = (by / step).round().max(1.0) * step;
        }
        let by = if direction == AccessibilityAdjustmentDirection::Increment { by } else { -by };
        self.value.set((self.value.get() + by).clamp(lo, hi));
    }
}
impl Element for SliderEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        Size::new(p.width.unwrap_or(200.0).max(KNOB.width), 31.0)
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.push(self.fraction);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let w = cx.size.width;
        let x = (w - KNOB.width) * cx.data[0];
        let turn = |r: Rect| if n.rtl { Rect::new(w - r.x1, r.y0, w - r.x0, r.y1) } else { r };
        let bar = |end: f64| turn(Rect::new(0.0, 12.5, end, 18.5)).to_rounded_rect(3.0).to_path(0.05);
        let lift = self.touch.step(cx);
        if self.disabled {
            cx.push_opacity(0.5);
        }
        cx.fill(bar(w), solid(self.track));
        cx.fill(bar(x + KNOB.width / 2.0), solid(blend(self.tint, self.grey, cx.behind)));
        knob(cx, turn(Rect::from_origin_size((x, 3.5), KNOB)), lift, 0.125);
        if self.disabled {
            cx.pop();
        }
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut e = cx.element(n);
        e.value = self.slider.spoken_value(&self.locale);
        if self.disabled {
            e.traits.insert(AccessibilityTraits::IS_DISABLED);
        } else {
            let slider = self.slider.clone();
            e.adjust = Some(Rc::new(move |direction| slider.adjust(direction)));
        }
        let knob = (cx.size.width - KNOB.width) * self.fraction + KNOB.width / 2.0;
        let knob = if n.rtl { cx.size.width - knob } else { knob };
        e.point = Some(e.frame.origin() + Vec2::new(knob, cx.size.height / 2.0));
        cx.push(e);
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let travel = (n.frame.width() - KNOB.width).max(1.0) * if n.rtl { -1.0 } else { 1.0 };
        let (lo, hi) = self.slider.range;
        let (value, step, grabbed, current) = (self.slider.value.clone(), self.slider.step, self.grabbed.clone(), self.fraction);
        let done = self.grabbed.clone();
        let (begins, ends) = (self.slider.editing.clone(), self.slider.editing.clone());
        Some(Gesture {
            drag: Some(Drag {
                axis: Some(Axis::Horizontal),
                min_distance: 1.0,
                leading_edge: None,
                accepts: None,
                in_window: false,
                changed: Rc::new(move |v| {
                    if let Some(f) = begins.as_ref().filter(|_| grabbed.get().is_none()) {
                        f(true);
                    }
                    let start = grabbed.get().unwrap_or(current);
                    grabbed.set(Some(start));
                    let mut x = lo + (start + v.translation.x / travel).clamp(0.0, 1.0) * (hi - lo);
                    if let Some(step) = step.filter(|s| *s > 0.0) {
                        x = (lo + ((x - lo) / step).round() * step).min(hi);
                    }
                    if value.get() != x {
                        // Steps can be felt, and so can the ends.
                        if step.is_some() || x == lo || x == hi {
                            feedback(SensoryFeedback::Selection);
                        }
                        value.set(x);
                    }
                }),
                ended: Rc::new(move |_| {
                    done.set(None);
                    ends.iter().for_each(|f| f(false));
                }),
            }),
            ..self.touch.gesture()
        })
    }
}

/// Increments and decrements a value.
#[derive(Clone)]
pub struct Stepper<L> {
    label: L,
    /// Returns the actions for less and more, when they are possible.
    actions: Rc<dyn Fn(f64) -> [Option<StepAction>; 2]>,
    step: f64,
    editing: Option<Rc<dyn Fn(bool)>>,
    /// The number it changes, if it is known.
    value: Option<Binding<f64>>,
}
type StepAction = Rc<dyn Fn()>;
/// In `ui!`: `Stepper("{self.guests} guests", value: $guests, in: 1..=9)`.
#[allow(non_snake_case)]
pub fn Stepper<T: Number>(label: impl IntoLabel, value: impl Into<Binding<T>>, range: RangeInclusive<T>) -> Stepper<impl View> {
    let (value, low, high) = (as_f64(value.into()), range.start().to_f64(), range.end().to_f64());
    let shown = value.clone();
    let actions = move |step: f64| {
        let now = value.get();
        [(-step, now > low), (step, now < high)].map(|(by, possible)| {
            let value = value.clone();
            possible.then(|| Rc::new(move || value.set((now + by).clamp(low, high))) as StepAction)
        })
    };
    Stepper { label: label.into_label(), actions: Rc::new(actions), step: 1.0, editing: None, value: Some(shown) }
}
/// A [`struct@Stepper`] without limits: in `ui!`, `Stepper("Size", value: $size)`.
#[allow(non_snake_case)]
pub fn StepperUnbounded<T: Number>(label: impl IntoLabel, value: impl Into<Binding<T>>) -> Stepper<impl View> {
    Stepper(label, value, T::from_f64(f64::NEG_INFINITY)..=T::from_f64(f64::INFINITY))
}
/// A [`struct@Stepper`] that runs actions of your own: in `ui!`,
/// `Stepper("Size", onIncrement: { .. }, onDecrement: { .. })`.
#[allow(non_snake_case)]
pub fn StepperActions(label: impl IntoLabel, on_increment: impl FnMut() + 'static, on_decrement: impl FnMut() + 'static) -> Stepper<impl View> {
    let (more, less) = (super::modifiers::shared(on_increment), super::modifiers::shared(on_decrement));
    Stepper { label: label.into_label(), actions: Rc::new(move |_| [Some(less.clone()), Some(more.clone())]), step: 1.0, editing: None, value: None }
}
impl<L> Stepper<L> {
    /// How far apart the values are.
    pub fn step(mut self, step: impl Number) -> Self {
        self.step = step.to_f64();
        self
    }
    /// Tells before and after a button changes the value.
    pub fn on_editing_changed(mut self, action: impl Fn(bool) + 'static) -> Self {
        self.editing = Some(Rc::new(action));
        self
    }
}
primitive!([L: View] Stepper<L>, |this, cx| {
    let control = StepperButtons { actions: this.actions, step: this.step, editing: this.editing };
    LabeledRow { overhang: 5.0, value: this.value, stacks: false, ..LabeledRow::new(this.label, control) }.build(cx);
});
#[derive(Clone)]
struct StepperButtons {
    actions: Rc<dyn Fn(f64) -> [Option<StepAction>; 2]>,
    step: f64,
    editing: Option<Rc<dyn Fn(bool)>>,
}
component!([] StepperButtons, |this, cx| {
    let [less, more] = (this.actions)(this.step);
    let locale = cx.env.locale.clone();
    let half = |icon: &'static str, name: &'static str, action: Option<StepAction>| {
        let label = Image::system(icon).font(Font::system(16)).font_weight(FontWeight::SEMIBOLD).frame(Frame::new().width(46).height(32));
        let label = label.accessibility_label(spoken(name, &locale, &[])).accessibility_identifier(name);
        let (possible, editing) = (action.is_some(), this.editing.clone());
        let run = move || {
            editing.iter().for_each(|f| f(true));
            action.iter().for_each(|f| f());
            editing.iter().for_each(|f| f(false));
        };
        Button(label, run).disabled(!possible)
    };
    let repeat = match cx.env.button_repeat_behavior {
        ButtonRepeatBehavior::Automatic => ButtonRepeatBehavior::Enabled,
        asked => asked,
    };
    let divider = Color::TERTIARY.frame(Frame::new().width(1).height(24));
    HStack((half("minus", "Decrement", less), divider, half("plus", "Increment", more)))
        .spacing(0.0)
        .tint(Color::PRIMARY)
        .button_style(ButtonStyle::Automatic)
        .button_repeat_behavior(repeat)
        .background(Capsule().fill(Color::light_dark(Color::TERTIARY_SYSTEM_FILL, Color::hex(0x767680).opacity(0.15))))
        .build(cx);
});

/// The parts of a progress view a custom style arranges.
pub struct ProgressViewStyleConfiguration {
    /// From 0 to 1, or `None` when it is not known.
    pub fraction_completed: Option<f64>,
    /// What is going on.
    pub label: Option<AnyView>,
    /// How far it is, in words.
    pub current_value_label: Option<AnyView>,
}
/// How progress views look; set it with `.progress_view_style(..)`.
#[derive(Clone, Default, PartialEq)]
pub enum ProgressViewStyle {
    /// A bar when the value is known, and a spinner otherwise.
    #[default]
    Automatic,
    Linear,
    /// A spinner, or a ring that fills up.
    Circular,
    Custom(MakeBody<ProgressViewStyleConfiguration>),
}
impl ProgressViewStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const LINEAR: Self = Self::Linear;
    pub const CIRCULAR: Self = Self::Circular;
    /// A look of your own.
    pub fn custom<V: View>(make_body: impl Fn(ProgressViewStyleConfiguration) -> V + 'static) -> Self {
        Self::Custom(MakeBody::new(make_body))
    }
}

/// Progress of a task: a bar when the value is known, a spinner otherwise.
#[derive(Clone)]
pub struct ProgressView {
    value: Option<f64>,
    label: Option<AnyView>,
    current: Option<AnyView>,
}
/// Pass `None` for a spinner, or `Some(0.0..=1.0)` for a bar.
#[allow(non_snake_case)]
pub fn ProgressView(value: impl Into<Option<f64>>) -> ProgressView {
    ProgressView { value: value.into(), label: None, current: None }
}
impl ProgressView {
    /// What is going on.
    pub fn label(mut self, label: impl IntoLabel) -> Self {
        self.label = Some(AnyView::new(label.into_label()));
        self
    }
    /// How far it is, in words.
    pub fn current_value_label(mut self, label: impl IntoLabel) -> Self {
        self.current = Some(AnyView::new(label.into_label()));
        self
    }
    /// The value at which the work is done, 1 by default.
    pub fn total(mut self, total: impl Number) -> Self {
        self.value = self.value.map(|v| v / total.to_f64());
        self
    }
}
#[derive(Clone)]
struct Progress(Option<f64>);
primitive!([] Progress, |this, cx| {
    let scheme = cx.env.look();
    let tint = cx.env.tint.resolve(scheme);
    match this.0 {
        Some(v) => {
            let grey = if cx.env.tinted { tint } else { INACTIVE_FILL.resolve(scheme) };
            cx.push(BarEl { locale: cx.env.locale.clone(), value: v.clamp(0.0, 1.0), tint, grey, track: Color::SYSTEM_FILL.resolve(scheme) }, vec![]);
        }
        None => {
            let radius = match cx.env.control_size {
                ControlSize::Mini | ControlSize::Small => 7.0,
                ControlSize::Regular => 10.0,
                ControlSize::Large | ControlSize::ExtraLarge => 17.5,
            };
            cx.push(SpinnerEl(Color::SECONDARY.resolve(scheme), radius, cx.env.locale.clone()), vec![]);
        }
    }
});
primitive!([] ProgressView, |this, cx| {
    let value = this.value;
    let round = match cx.env.progress_view_style.clone() {
        ProgressViewStyle::Custom(make) => {
            return make.0(ProgressViewStyleConfiguration { fraction_completed: value, label: this.label, current_value_label: this.current }).build(cx);
        }
        ProgressViewStyle::Circular => true,
        ProgressViewStyle::Linear => false,
        ProgressViewStyle::Automatic => value.is_none(),
    };
    let current = this.current.map(|c| c.font(Font::CAPTION).colored(Color::SECONDARY));
    if round {
        let ring = value.map(|v| {
            let v = v.clamp(0.0, 1.0);
            ZStack((Circle().stroke(Color::SYSTEM_FILL, 3), Circle().trim(0.0, v).stroke(cx.env.tint, 3).rotation_effect(-90))).frame(Frame::new().width(24).height(24))
        });
        let label = this.label.map(|l| l.colored(Color::SECONDARY));
        // A label says better what is in progress.
        let spinner = value.is_none().then(|| Progress(None).accessibility_hidden(label.is_some()));
        let text = value.map(|v| crate::format::percent(v.clamp(0.0, 1.0), &cx.env.locale)).unwrap_or_default();
        let all = VStack((spinner, ring, label, current)).spacing(8).accessibility_element(AccessibilityChildBehavior::COMBINE);
        return all.accessibility_value(text).accessibility_add_traits(AccessibilityTraits::UPDATES_FREQUENTLY).build(cx);
    }
    let bar = Progress(Some(value.unwrap_or(0.0)));
    match (&this.label, &current) {
        (None, None) => bar.build(cx),
        _ => {
            let all = VStack((this.label, bar, current)).alignment(HorizontalAlignment::LEADING).spacing(4);
            all.accessibility_element(AccessibilityChildBehavior::COMBINE).build(cx);
        }
    }
});
struct BarEl {
    locale: Locale,
    value: f64,
    tint: [f32; 4],
    /// Its colour behind a sheet or an alert.
    grey: [f32; 4],
    track: [f32; 4],
}
impl Element for BarEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        Size::new(p.width.unwrap_or(200.0), 4.0)
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.push(self.value);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let all = cx.size.width;
        let bar = |w: f64| Rect::from_origin_size((if n.rtl { all - w } else { 0.0 }, 0.0), (w, 4.0)).to_rounded_rect(2.0).to_path(0.05);
        cx.fill(bar(cx.size.width), solid(self.track));
        if cx.data[0] > 0.0 {
            cx.fill(bar((cx.size.width * cx.data[0]).max(4.0)), solid(blend(self.tint, self.grey, cx.behind)));
        }
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut e = cx.element(n);
        e.value = crate::format::percent(self.value, &self.locale);
        e.traits.insert(AccessibilityTraits::UPDATES_FREQUENTLY);
        cx.push(e);
    }
}
/// Its colour and how far it reaches from its middle.
struct SpinnerEl([f32; 4], f64, Locale);
impl Element for SpinnerEl {
    fn measure(&self, _: &Node, _: Proposal, _: &mut LayoutCx) -> Size {
        // The large one has a little space around it.
        let side = (2.0 * self.1 / 0.95).round().min(2.0 * self.1 + 2.0);
        let side = if self.1 > 10.0 { side } else { 2.0 * self.1 };
        Size::new(side, side)
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        spinner(cx, Point::new(self.1, self.1), self.1, self.0);
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut e = cx.element(n);
        e.label = spoken("In progress", &self.2, &[]);
        e.traits.insert(AccessibilityTraits::UPDATES_FREQUENTLY);
        cx.push(e);
    }
}
/// Eight blades that take turns.
pub(crate) fn spinner(cx: &mut PaintCx, center: Point, radius: f64, color: [f32; 4]) {
    let step = (now() * 8.0) as usize % 8;
    blades(cx, center, radius, color, |i| (0.847 - ((step + 8 - i) % 8) as f64 * 0.143).max(0.273));
    cx.wake_at(((now() * 8.0).floor() + 1.0) / 8.0 + 0.001);
}
pub(crate) fn blades(cx: &mut PaintCx, center: Point, radius: f64, color: [f32; 4], strength: impl Fn(usize) -> f64) {
    let (inner, half) = (radius * 0.333, radius * 0.13);
    for i in 0..8 {
        let mut c = color;
        c[3] *= strength(i) as f32;
        if c[3] > 0.0 {
            let t = Affine::translate(center.to_vec2()) * Affine::rotate(std::f64::consts::TAU * i as f64 / 8.0);
            let blade = Rect::new(-half, -radius, half, -inner).to_rounded_rect(half).to_path(0.05);
            cx.with_transform(t, |cx| cx.fill(blade, solid(c)));
        }
    }
}
