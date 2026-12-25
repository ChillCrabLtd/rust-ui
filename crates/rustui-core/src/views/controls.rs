//! Buttons, toggles, sliders and other controls with the metrics of iOS 27.

use super::shapes::solid;
use super::*;
use crate::animation::Animation;
use crate::element::*;
use crate::env::Rows;
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::state::Binding;
use crate::style::*;
use crate::view::{AnyView, IntoLabel, View, component, primitive};
use std::cell::Cell;
use std::ops::RangeInclusive;
use std::rc::Rc;

/// The parts of a button a custom style arranges.
pub struct ButtonConfiguration {
    pub label: AnyView,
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
    pub const BORDERED: Self = Self::Bordered;
    pub const BORDERED_PROMINENT: Self = Self::BorderedProminent;
    pub const GLASS: Self = Self::Glass;
    pub const GLASS_PROMINENT: Self = Self::GlassProminent;
    pub fn custom<V: View>(make_body: impl Fn(ButtonConfiguration) -> V + 'static) -> Self {
        ButtonStyle::Custom(Rc::new(move |c| AnyView::new(make_body(c))))
    }
}

/// Runs an action when tapped.
#[derive(Clone)]
pub struct Button<L> {
    label: L,
    action: Rc<dyn Fn()>,
    destructive: bool,
}
#[allow(non_snake_case)]
pub fn Button(label: impl IntoLabel, action: impl FnMut() + 'static) -> Button<impl View> {
    Button { label: label.into_label(), action: super::modifiers::shared(action), destructive: false }
}
impl<L> Button<L> {
    /// Marks the action as one that deletes something.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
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
    if let Rows::Menu(close) | Rows::Dialog(close) = &env.rows {
        let color = match (env.disabled, this.destructive) {
            (true, _) => Color::TERTIARY,
            (_, true) => Color::RED,
            _ => Color::PRIMARY,
        };
        let close = close.clone();
        let tap = move |_| {
            close();
            action();
        };
        let press = move |down| state.set(down);
        let gesture = Gesture { tap: Some(Rc::new(tap)), tap_count: 1, press: Some(Rc::new(press)), ..Gesture::default() };
        return super::popups::row(AnyView::new(this.label), &env.rows, is_pressed, color).element(GestureEl(gesture)).build(cx);
    }
    let gesture = Gesture {
        tap: Some(Rc::new(move |_| action())),
        tap_count: 1,
        press: Some(Rc::new(move |down| {
            state.set(down);
        })),
        fills_row: true,
        ..Gesture::default()
    };
    let dim = if is_pressed { 0.3 } else { 1.0 };
    let press = if is_pressed { 0.75 } else { 1.0 };
    let (across, down, height) = match env.control_size {
        _ if env.in_bar => (16.0, 7.0, 44.0),
        ControlSize::Small => (10.0, 5.0, 30.0),
        ControlSize::Regular => (12.0, 7.0, 36.0),
        ControlSize::Large => (20.0, 15.0, 52.0),
    };
    let mut font = env.font;
    if env.control_size == ControlSize::Small && font == Font::BODY {
        font = Font::SUBHEADLINE;
    }
    let padded = move |v: AnyView| {
        v.font(font).padding((Edge::HORIZONTAL, across)).padding((Edge::VERTICAL, down)).frame(Frame::new().min_width(height).min_height(height))
    };
    let label = AnyView::new(this.label);
    let body = match &env.button_style {
        ButtonStyle::Automatic => AnyView::new(label.foreground_style(tint).opacity(dim)),
        ButtonStyle::Plain => AnyView::new(label.opacity(dim)),
        ButtonStyle::Bordered => {
            let back = if is_pressed { Color::FILL } else { Color::TERTIARY_FILL };
            AnyView::new(padded(label).foreground_style(tint).background(Capsule().fill(back)))
        }
        ButtonStyle::BorderedProminent => {
            let (front, back) = if env.disabled { (Color::TERTIARY, Color::TERTIARY_FILL) } else { (Color::WHITE, prominent) };
            AnyView::new(padded(label).foreground_style(front).background(Capsule().fill(back.opacity(press))))
        }
        ButtonStyle::Glass => {
            let front = if env.disabled || this.destructive { tint } else { env.foreground.unwrap_or(Color::PRIMARY) };
            AnyView::new(padded(label).foreground_style(front).glass_effect(Glass::REGULAR.interactive(), Capsule()))
        }
        ButtonStyle::GlassProminent if env.disabled => {
            AnyView::new(padded(label).foreground_style(tint).glass_effect(Glass::REGULAR, Capsule()))
        }
        ButtonStyle::GlassProminent => {
            AnyView::new(padded(label).foreground_style(Color::WHITE).glass_effect(Glass::REGULAR.tint(prominent).interactive(), Capsule()))
        }
        ButtonStyle::Custom(make) => make(ButtonConfiguration { label, is_pressed }),
    };
    // Dims at once and fades back, without animating anything else on screen.
    let was_pressed = cx.shown(is_pressed);
    let fade = (was_pressed == Some(true) && !is_pressed).then_some(Animation::ease_out(0.25));
    body.element(TransactionEl::new(fade)).element(GestureEl(gesture)).build(cx);
});

/// Switches a value on and off.
#[allow(non_snake_case)]
pub fn Toggle(label: impl IntoLabel, is_on: impl Into<Binding<bool>>) -> impl View {
    LabeledRow { label: label.into_label(), control: Switch(is_on.into()), overhang: 3.0 }
}

#[derive(Clone)]
struct LabeledRow<L, C> {
    label: L,
    control: C,
    /// How far the control reaches above and below a line of text.
    overhang: f64,
}
primitive!([L: View, C: View] LabeledRow<L, C>, |this, cx| {
    // Rows of a list stay as high as their text.
    let slack = if cx.env.in_list { -this.overhang } else { 0.0 };
    HStack((this.label, Spacer(), this.control.padding((Edge::VERTICAL, slack)))).build(cx);
});

#[derive(Clone)]
struct Switch(Binding<bool>);
component!([] Switch, |this, cx| {
    let scheme = cx.env.scheme;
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
/// How far the knob of a toggle travels.
const TRAVEL: f64 = 22.0;
impl Element for SwitchEl {
    fn measure(&self, _: &Node, _: Proposal, _: &mut LayoutCx) -> Size {
        // The track is wider than the space it takes, as on iOS.
        Size::new(TRACK.width - 2.0, TRACK.height)
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let (at, lift) = self.slide.step(cx);
        let mut color = [0.0; 4];
        for (i, c) in color.iter_mut().enumerate() {
            let (off, on) = (self.tracks[0][i], self.tracks[1][i]);
            *c = off + (on - off) * at.clamp(0.0, 1.0) as f32;
        }
        color[3] *= if self.faded { 0.5 } else { 1.0 };
        cx.fill(Rect::from_origin_size(Point::ZERO, TRACK).to_rounded_rect(14.0).to_path(0.05), solid(color));
        knob(cx, Rect::from_origin_size((2.0 + TRAVEL * at, 2.0), KNOB), lift);
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        let on = self.on;
        let start = if on { 1.0 } else { 0.0 };
        let at = move |v: DragValue| (start + v.translation.x / TRAVEL).clamp(0.0, 1.0);
        let (tapped, dragged) = (self.value.clone(), self.value.clone());
        let (pressed, moved, ended) = (self.slide.clone(), self.slide.clone(), self.slide.clone());
        Some(Gesture {
            tap: Some(Rc::new(move |_| tapped.set(!on))),
            tap_count: 1,
            track: Some(Rc::new(move |p| pressed.press(p.is_some()))),
            drag: Some(Drag {
                axis: Some(Axis::Horizontal),
                min_distance: 4.0,
                leading_edge: None,
                changed: Rc::new(move |v| moved.drag_to(at(v))),
                ended: Rc::new(move |v| {
                    let on = at(v) > 0.5;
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
    range: RangeInclusive<f64>,
    step: Option<f64>,
}
#[allow(non_snake_case)]
pub fn Slider(value: impl Into<Binding<f64>>, range: RangeInclusive<f64>) -> Slider {
    Slider { value: value.into(), range, step: None }
}
impl Slider {
    pub fn step(mut self, step: impl Into<f64>) -> Self {
        self.step = Some(step.into());
        self
    }
}
component!([] Slider, |this, cx| {
    let grabbed = cx.local(|| Cell::new(None::<f64>));
    let touch = (*cx.local(|| Rc::new(Touch::default()))).clone();
    let scheme = cx.env.scheme;
    let track = Color::PRIMARY.opacity(0.1).resolve(scheme);
    cx.push(
        SliderEl { fraction: this.fraction(), slider: this, grabbed, touch, tint: cx.env.tint.resolve(scheme), track },
        vec![],
    );
});
struct SliderEl {
    /// The value as a fraction of the range.
    fraction: f64,
    slider: Slider,
    /// The fraction at the start of the current drag.
    grabbed: Rc<Cell<Option<f64>>>,
    touch: Rc<Touch>,
    tint: [f32; 4],
    track: [f32; 4],
}
impl Slider {
    fn fraction(&self) -> f64 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        if hi > lo { ((self.value.get() - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 }
    }
}
impl Element for SliderEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        Size::new(p.width.unwrap_or(200.0).max(KNOB.width), 31.0)
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.push(self.fraction);
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let w = cx.size.width;
        let x = (w - KNOB.width) * cx.data[0];
        let bar = |end: f64| Rect::new(0.0, 12.5, end, 18.5).to_rounded_rect(3.0).to_path(0.05);
        let lift = self.touch.step(cx);
        cx.fill(bar(w), solid(self.track));
        cx.fill(bar(x + KNOB.width / 2.0), solid(self.tint));
        knob(cx, Rect::from_origin_size((x, 3.5), KNOB), lift);
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let travel = (n.frame.width() - KNOB.width).max(1.0);
        let (lo, hi) = (*self.slider.range.start(), *self.slider.range.end());
        let (value, step, grabbed, current) = (self.slider.value.clone(), self.slider.step, self.grabbed.clone(), self.fraction);
        let done = self.grabbed.clone();
        Some(Gesture {
            drag: Some(Drag {
                axis: Some(Axis::Horizontal),
                min_distance: 1.0,
                leading_edge: None,
                changed: Rc::new(move |v| {
                    let start = grabbed.get().unwrap_or(current);
                    grabbed.set(Some(start));
                    let mut x = lo + (start + v.translation.x / travel).clamp(0.0, 1.0) * (hi - lo);
                    if let Some(step) = step.filter(|s| *s > 0.0) {
                        x = (lo + ((x - lo) / step).round() * step).min(hi);
                    }
                    value.set(x);
                }),
                ended: Rc::new(move |_| done.set(None)),
            }),
            ..self.touch.gesture()
        })
    }
}

/// Increments and decrements a value.
#[allow(non_snake_case)]
pub fn Stepper(label: impl IntoLabel, value: impl Into<Binding<i32>>, range: RangeInclusive<i32>) -> impl View {
    LabeledRow { label: label.into_label(), control: StepperButtons { value: value.into(), range }, overhang: 5.0 }
}
#[derive(Clone)]
struct StepperButtons {
    value: Binding<i32>,
    range: RangeInclusive<i32>,
}
component!([] StepperButtons, |this, cx| {
    let v = this.value.get();
    let half = |icon: &'static str, next: i32, enabled: bool| {
        let value = this.value.clone();
        let label = Image::system(icon).font(Font::system(15)).font_weight(FontWeight::MEDIUM).frame(Frame::new().width(46).height(32));
        Button(label, move || value.set(next)).disabled(!enabled)
    };
    let divider = Color::TERTIARY.frame(Frame::new().width(1).height(18));
    HStack((half("minus", v.saturating_sub(1), v > *this.range.start()), divider, half("plus", v.saturating_add(1), v < *this.range.end())))
        .spacing(0.0)
        .tint(Color::PRIMARY)
        .button_style(ButtonStyle::Automatic)
        .background(Capsule().fill(Color::TERTIARY_FILL))
        .build(cx);
});

/// How a picker presents its options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickerStyle {
    #[default]
    Segmented,
    /// One row per option with a checkmark, for use in lists.
    Inline,
}
impl PickerStyle {
    pub const SEGMENTED: Self = Self::Segmented;
    pub const INLINE: Self = Self::Inline;
}

/// Selects one of several values.
#[derive(Clone)]
pub struct Picker<T: 'static> {
    selection: Binding<T>,
    options: Vec<(T, LocalizedStringResource)>,
}
/// `options` pairs each value with its title.
#[allow(non_snake_case)]
pub fn Picker<T: PartialEq + Clone, S: Into<LocalizedStringResource>>(
    selection: impl Into<Binding<T>>,
    options: impl IntoIterator<Item = (T, S)>,
) -> Picker<T> {
    Picker { selection: selection.into(), options: options.into_iter().map(|(v, s)| (v, s.into())).collect() }
}
component!([T: PartialEq + Clone + 'static] Picker<T>, |this, cx| {
    let selection = this.selection;
    let current = selection.get();
    let selected = this.options.iter().position(|(v, _)| *v == current);
    match cx.env.picker_style {
        PickerStyle::Inline => {
            for (i, (value, title)) in this.options.into_iter().enumerate() {
                let selection = selection.clone();
                let check = (selected == Some(i)).then(|| Image::system("checkmark").font_weight(FontWeight::SEMIBOLD).foreground_style(cx.env.tint));
                let row = HStack((Text(title), Spacer(), check));
                let button = Button(row, move || selection.set(value.clone())).button_style(ButtonStyle::Plain);
                cx.scope(i, |cx| button.build(cx));
            }
        }
        PickerStyle::Segmented => {
            let count = this.options.len();
            let titles: Vec<_> = this
                .options
                .iter()
                .enumerate()
                .map(|(i, (_, title))| {
                    let weight = if selected == Some(i) { FontWeight::MEDIUM } else { FontWeight::REGULAR };
                    Text(title.clone()).font(Font::FOOTNOTE).font_weight(weight).line_limit(1)
                })
                .collect();
            let kids = cx.collect("segments", |cx| titles.build(cx));
            let values: Vec<T> = this.options.into_iter().map(|o| o.0).collect();
            let choose: Rc<dyn Fn(usize)> = Rc::new(move |i| {
                if let Some(v) = values.get(i) {
                    selection.set(v.clone());
                }
            });
            let slide = (*cx.local(|| Rc::new(Slide::default()))).clone();
            if let Some(i) = selected {
                slide.rest_at(i as f64);
            }
            let scheme = cx.env.scheme;
            let pill = Color::light_dark(Color::WHITE, Color::hex(0x69696F)).resolve(scheme);
            let track = Color::TERTIARY_FILL.resolve(scheme);
            cx.push(SegmentsEl { selected: selected.is_some(), choice: Choice { count, choose }, slide, pill, track }, kids);
        }
    }
});
struct SegmentsEl {
    selected: bool,
    choice: Choice,
    slide: Rc<Slide>,
    pill: [f32; 4],
    track: [f32; 4],
}
impl SegmentsEl {
    fn cell(&self, width: f64) -> f64 {
        width / self.choice.count.max(1) as f64
    }
}
impl Element for SegmentsEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let widest = n.children.iter().map(|c| c.measure(Proposal::UNSPECIFIED, cx).width).fold(0.0, f64::max);
        let natural = (widest + 24.0) * self.choice.count as f64;
        Size::new(p.width.map_or(natural, |w| if w.is_finite() { w } else { natural.max(w) }), 32.0)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let w = self.cell(size.width);
        for (i, c) in n.children.iter_mut().enumerate() {
            let p = Proposal::new(w - 8.0, 32.0);
            let s = c.measure(p, cx);
            c.place(Point::new(w * i as f64 + (w - s.width) / 2.0, (32.0 - s.height) / 2.0), p, cx);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let w = self.cell(cx.size.width);
        cx.fill(cx.bounds().to_rounded_rect(16.0).to_path(0.05), solid(self.track));
        if !self.selected {
            return n.paint_children(cx);
        }
        let (at, lift) = self.slide.step(cx);
        let give = self.slide.give(cx, w, 28.0);
        let pill = Rect::new(w * at + 2.0, 2.0, w * (at + 1.0) - 2.0, 30.0);
        marker(cx, pill, lift, self.pill);
        labels(cx, pill, (Vec2::new(11.8, 8.2) + give) * lift, lift, 0.0, &n.children, &n.children);
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let w = self.cell(n.frame.width());
        Some(self.choice.gesture(&self.slide, false, move |x| x / w - 0.5))
    }
}

/// Progress of a task: a bar when the value is known, a spinner otherwise.
#[derive(Clone)]
pub struct ProgressView {
    value: Option<f64>,
}
/// Pass `None` for a spinner, or `Some(0.0..=1.0)` for a bar.
#[allow(non_snake_case)]
pub fn ProgressView(value: impl Into<Option<f64>>) -> ProgressView {
    ProgressView { value: value.into() }
}
primitive!([] ProgressView, |this, cx| {
    let scheme = cx.env.scheme;
    match this.value {
        Some(v) => cx.push(BarEl { value: v.clamp(0.0, 1.0), tint: cx.env.tint.resolve(scheme), track: Color::FILL.resolve(scheme) }, vec![]),
        None => cx.push(SpinnerEl(Color::GRAY.resolve(scheme)), vec![]),
    }
});
struct BarEl {
    value: f64,
    tint: [f32; 4],
    track: [f32; 4],
}
impl Element for BarEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        Size::new(p.width.unwrap_or(200.0), 4.0)
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.push(self.value);
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let bar = |w: f64| Rect::new(0.0, 0.0, w, 4.0).to_rounded_rect(2.0).to_path(0.05);
        cx.fill(bar(cx.size.width), solid(self.track));
        if cx.data[0] > 0.0 {
            cx.fill(bar((cx.size.width * cx.data[0]).max(4.0)), solid(self.tint));
        }
    }
}
struct SpinnerEl([f32; 4]);
impl Element for SpinnerEl {
    fn measure(&self, _: &Node, _: Proposal, _: &mut LayoutCx) -> Size {
        Size::new(20.0, 20.0)
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let step = (now() * 8.0) as usize % 8;
        for i in 0..8 {
            let age = (step + 8 - i) % 8;
            let mut c = self.0;
            c[3] *= 1.0 - age as f32 * 0.11;
            let t = Affine::translate((10.0, 10.0)) * Affine::rotate(std::f64::consts::TAU * i as f64 / 8.0);
            let blade = Rect::new(-1.25, -9.5, 1.25, -4.5).to_rounded_rect(1.25).to_path(0.05);
            cx.with_transform(t, |cx| cx.fill(blade, solid(c)));
        }
        cx.wake_at(((now() * 8.0).floor() + 1.0) / 8.0 + 0.001);
    }
}
