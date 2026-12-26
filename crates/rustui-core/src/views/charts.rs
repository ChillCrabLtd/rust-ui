//! Charts in the style of Swift Charts: marks for data, and the axes, colours and
//! legend that follow from them. How they look is measured in
//! `docs/src/ios-27-metrics.md`.

use super::shapes::{smooth_rect, solid};
use super::*;
use crate::accessibility::{AccessCx, ContainerKind};
use crate::date::Date;
use crate::element::*;
use crate::env::Env;
use crate::format::{DateStyle, FormatStyle, TimeStyle};
use crate::geometry::*;
use crate::resource::{Locale, LocalizedStringResource};
use crate::scene::DrawOp;
use crate::state::Binding;
use crate::style::*;
use crate::text::{Paragraph, ShapedSpan, TextLayout, TextSystem};
use crate::view::{AnyView, View, component, primitive};
use kurbo::{Arc, Cap, Join, Stroke, StrokeOpts};
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

// Values

/// A number, a moment or a name, with what it means: `.value("Day", sale.day)`.
#[derive(Clone, Debug, PartialEq)]
pub struct PlottableValue {
    label: LocalizedStringResource,
    value: PlotValue,
}
impl PlottableValue {
    /// `.value("Day", sale.day)`: what the number is called, and the number.
    pub fn value(label: impl Into<LocalizedStringResource>, value: impl Plottable) -> Self {
        PlottableValue { label: label.into(), value: value.plot() }
    }
}
/// What a [`Plottable`] is to a chart.
#[derive(Clone, Debug, PartialEq)]
pub enum PlotValue {
    Number(f64),
    Moment(Date),
    Name(String),
}
impl PlotValue {
    /// Its place on an axis of numbers.
    fn number(&self) -> f64 {
        match self {
            PlotValue::Number(n) => *n,
            PlotValue::Moment(d) => d.seconds() as f64,
            PlotValue::Name(_) => 0.0,
        }
    }
    fn write(&self, locale: &Locale) -> String {
        match self {
            PlotValue::Number(n) => crate::format::number(*n, locale),
            PlotValue::Moment(d) => FormatStyle::date_time(DateStyle::Abbreviated, TimeStyle::Omitted).format(*d, locale),
            PlotValue::Name(name) => name.clone(),
        }
    }
}
/// What charts can show, and give back when a part of one is selected: numbers,
/// [`struct@Date`]s and names.
pub trait Plottable: Sized {
    /// A number, a word or a day.
    fn plot(self) -> PlotValue;
    /// `None` if it is not such a value.
    fn read(value: &PlotValue) -> Option<Self>;
}
macro_rules! plottable_numbers {
    ($round:expr; $($ty:ty),*) => {$(impl Plottable for $ty {
        fn plot(self) -> PlotValue {
            PlotValue::Number(self as f64)
        }
        fn read(value: &PlotValue) -> Option<Self> {
            if let PlotValue::Number(n) = value { Some($round(*n) as $ty) } else { None }
        }
    })*};
}
plottable_numbers!(f64::round; i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);
plottable_numbers!(f64::from; f32, f64);
impl Plottable for Date {
    /// A number, a word or a day.
    fn plot(self) -> PlotValue {
        PlotValue::Moment(self)
    }
    fn read(value: &PlotValue) -> Option<Self> {
        if let PlotValue::Moment(d) = value { Some(*d) } else { None }
    }
}
impl Plottable for String {
    /// A number, a word or a day.
    fn plot(self) -> PlotValue {
        PlotValue::Name(self)
    }
    fn read(value: &PlotValue) -> Option<Self> {
        if let PlotValue::Name(n) = value { Some(n.clone()) } else { None }
    }
}
impl Plottable for &str {
    /// A number, a word or a day.
    fn plot(self) -> PlotValue {
        PlotValue::Name(self.into())
    }
    /// Names that come back belong to nobody: use an `Option<String>` for them.
    fn read(_: &PlotValue) -> Option<Self> {
        None
    }
}

// Marks

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkKind {
    Bar,
    Line,
    Area,
    Point,
    Rule,
    Sector,
}
/// The shape of a point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartSymbol {
    #[default]
    Circle,
    Cross,
    Triangle,
    Square,
    Diamond,
}
impl ChartSymbol {
    pub const CIRCLE: Self = Self::Circle;
    pub const CROSS: Self = Self::Cross;
    pub const TRIANGLE: Self = Self::Triangle;
    pub const SQUARE: Self = Self::Square;
    pub const DIAMOND: Self = Self::Diamond;
    /// In the order in which different values get them.
    const ALL: [Self; 5] = [Self::Circle, Self::Cross, Self::Triangle, Self::Square, Self::Diamond];
    /// The outline around a point, about as large as a circle of this radius.
    fn path(self, at: Point, r: f64) -> BezPath {
        let around = |points: &[(f64, f64)]| {
            let mut path = BezPath::new();
            for (i, (x, y)) in points.iter().enumerate() {
                let p = at + Vec2::new(x * r, y * r);
                if i == 0 { path.move_to(p) } else { path.line_to(p) }
            }
            path.close_path();
            path
        };
        match self {
            Self::Circle => kurbo::Circle::new(at, r).to_path(0.05),
            Self::Square => around(&[(-0.88, -0.88), (0.88, -0.88), (0.88, 0.88), (-0.88, 0.88)]),
            Self::Triangle => around(&[(0.0, -1.1), (1.1, 0.8), (-1.1, 0.8)]),
            Self::Diamond => around(&[(0.0, -1.25), (1.25, 0.0), (0.0, 1.25), (-1.25, 0.0)]),
            Self::Cross => {
                let mut lines = BezPath::new();
                for d in [Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0)] {
                    lines.move_to(at + d * (r * 0.72));
                    lines.line_to(at - d * (r * 0.72));
                }
                kurbo::stroke(lines.elements().iter().copied(), &Stroke::new(r * 0.66), &StrokeOpts::default(), 0.05)
            }
        }
    }
}
/// How the points of a line are connected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InterpolationMethod {
    #[default]
    Linear,
    /// A curve through every point.
    CatmullRom,
    /// A curve that never goes above or below its points.
    Monotone,
    StepStart,
    StepCenter,
    StepEnd,
}
impl InterpolationMethod {
    pub const LINEAR: Self = Self::Linear;
    pub const CATMULL_ROM: Self = Self::CatmullRom;
    pub const MONOTONE: Self = Self::Monotone;
    pub const STEP_START: Self = Self::StepStart;
    pub const STEP_CENTER: Self = Self::StepCenter;
    pub const STEP_END: Self = Self::StepEnd;
}
/// A length in a chart: points, or a part of what there is room for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MarkDimension {
    Fixed(f64),
    Ratio(f64),
}
impl MarkDimension {
    /// In points.
    pub fn fixed(points: impl Into<f64>) -> Self {
        Self::Fixed(points.into())
    }
    /// As a share of the room, from 0 to 1.
    pub fn ratio(part: impl Into<f64>) -> Self {
        Self::Ratio(part.into())
    }
    fn of(self, whole: f64) -> f64 {
        match self {
            Self::Fixed(v) => v,
            Self::Ratio(v) => v * whole,
        }
    }
}
impl<T: Into<f64>> From<T> for MarkDimension {
    fn from(points: T) -> Self {
        Self::Fixed(points.into())
    }
}

/// A piece of data in a [`struct@Chart`]. In `ui!`:
/// `BarMark(x: .value("Day", s.day), y: .value("Cups", s.cups)).foregroundStyle(.teal)`.
#[derive(Clone)]
pub struct ChartMark {
    kind: MarkKind,
    x: Option<PlottableValue>,
    y: Option<PlottableValue>,
    x_end: Option<PlottableValue>,
    y_end: Option<PlottableValue>,
    angle: Option<PlottableValue>,
    color: Option<Color>,
    color_by: Option<PlottableValue>,
    symbol: Option<ChartSymbol>,
    symbol_by: Option<PlottableValue>,
    position_by: Option<PlottableValue>,
    series: Option<PlottableValue>,
    opacity: f64,
    corner_radius: Option<f64>,
    line: Option<StrokeStyle>,
    interpolation: InterpolationMethod,
    annotation: Option<Annotation>,
    width: Option<MarkDimension>,
    /// Of a slice: inner and outer.
    radii: (MarkDimension, MarkDimension),
    angular_inset: f64,
}
/// A view beside a mark: on which side, and where along it.
#[derive(Clone)]
struct Annotation {
    position: Alignment,
    alignment: Alignment,
    content: AnyView,
}
macro_rules! marks {
    ($($(#[$doc:meta])* $name:ident $kind:ident;)*) => {$(
        $(#[$doc])*
        #[allow(non_snake_case)]
        pub fn $name() -> ChartMark {
            ChartMark::new(MarkKind::$kind)
        }
    )*};
}
marks! {
    /// A bar from zero, or from `.y(..)` to `.y_end(..)`. Bars at the same place
    /// are put on top of each other, or side by side with `.position_by(..)`.
    BarMark Bar;
    /// A point of a line. Marks with the same `.foreground_style_by(..)` make one line.
    LineMark Line;
    /// A point of the edge of an area above zero, or above the areas before it.
    AreaMark Area;
    /// A dot, or another symbol.
    PointMark Point;
    /// A line across the chart, or from one value to another.
    RuleMark Rule;
    /// A slice of a pie as large as `.angle(..)`.
    SectorMark Sector;
}
macro_rules! values {
    ($($(#[$doc:meta])* $name:ident $field:ident;)*) => {$(
        $(#[$doc])*
        pub fn $name(mut self, value: PlottableValue) -> Self {
            self.$field = Some(value);
            self
        }
    )*};
}
impl ChartMark {
    fn new(kind: MarkKind) -> Self {
        ChartMark {
            kind,
            x: None,
            y: None,
            x_end: None,
            y_end: None,
            angle: None,
            color: None,
            color_by: None,
            symbol: None,
            symbol_by: None,
            position_by: None,
            series: None,
            opacity: 1.0,
            corner_radius: None,
            line: None,
            interpolation: InterpolationMethod::Linear,
            annotation: None,
            width: None,
            radii: (MarkDimension::Ratio(0.0), MarkDimension::Ratio(1.0)),
            angular_inset: 0.0,
        }
    }
    values! {
        /// Where it is across: `x: .value("Day", s.day)` in `ui!`.
        x x;
        /// How high it is: `y: .value("Cups", s.cups)` in `ui!`.
        y y;
        /// Where it starts, for a bar or a line from one value to another.
        x_start x;
        /// Where it ends.
        x_end x_end;
        /// Where it starts, for a bar or an area from one value to another.
        y_start y;
        /// Where it ends.
        y_end y_end;
        /// How large a sector is, compared with the others.
        angle angle;
        /// Which line a point belongs to, without giving the line a colour.
        series series;
        /// A colour for every different value, which the legend explains. In `ui!`:
        /// `.foregroundStyle(by: .value("Kind", s.kind))`.
        foreground_style_by color_by;
        /// The same with shapes, for points.
        symbol_by symbol_by;
        /// Puts bars beside each other instead of on top.
        position_by position_by;
    }
    /// The colour of the mark.
    pub fn foreground_style(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
    /// The shape of a point. It puts points on a line.
    pub fn symbol(mut self, symbol: ChartSymbol) -> Self {
        self.symbol = Some(symbol);
        self
    }
    /// How much of the mark is seen.
    pub fn opacity(mut self, opacity: impl Into<f64>) -> Self {
        self.opacity = opacity.into();
        self
    }
    /// Rounds the corners of a bar or a sector.
    pub fn corner_radius(mut self, radius: impl Into<f64>) -> Self {
        self.corner_radius = Some(radius.into());
        self
    }
    /// How the line is drawn: `.lineStyle(StrokeStyle(lineWidth: 3, dash: [6, 4]))`.
    pub fn line_style(mut self, style: StrokeStyle) -> Self {
        self.line = Some(style);
        self
    }
    /// How the line goes from point to point.
    pub fn interpolation_method(mut self, method: InterpolationMethod) -> Self {
        self.interpolation = method;
        self
    }
    /// Shows a view beside the mark. In `ui!`:
    /// `.annotation(position: .top, alignment: .trailing) { Text("Goal") }`.
    pub fn annotation(mut self, position: Alignment, alignment: Alignment, content: impl View) -> Self {
        self.annotation = Some(Annotation { position, alignment, content: AnyView::new(content) });
        self
    }
    /// How wide a bar is; 70% of its place by itself.
    pub fn width(mut self, width: impl Into<MarkDimension>) -> Self {
        self.width = Some(width.into());
        self
    }
    /// Leaves out the middle of a pie: `.inner_radius(MarkDimension::ratio(0.6))`.
    pub fn inner_radius(mut self, radius: impl Into<MarkDimension>) -> Self {
        self.radii.0 = radius.into();
        self
    }
    /// How far a sector reaches.
    pub fn outer_radius(mut self, radius: impl Into<MarkDimension>) -> Self {
        self.radii.1 = radius.into();
        self
    }
    /// Space beside a slice of a pie.
    pub fn angular_inset(mut self, inset: impl Into<f64>) -> Self {
        self.angular_inset = inset.into();
        self
    }
}
/// The marks of a chart, gathered while it is built.
#[derive(Default)]
pub(crate) struct Sink(RefCell<Vec<ChartMark>>);
primitive!([] ChartMark, |this, cx| {
    let Some(sink) = cx.env.chart_sink.clone() else {
        debug_assert!(false, "a mark is only shown in a `Chart`");
        return;
    };
    cx.tell_chart(move |_| sink.0.borrow_mut().push(this.clone()));
});

// Settings

/// What modifiers around a chart ask for. Pairs are for the axes, x and y.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct ChartSettings {
    pub axis_hidden: [bool; 2],
    pub legend_hidden: bool,
    pub labels: [Option<LocalizedStringResource>; 2],
    pub domains: [Option<(f64, f64)>; 2],
    pub colors: Vec<(String, Color)>,
    pub selection: Option<ChartSelection>,
    pub angle_selection: Option<ChartSelection>,
}
type SetSelection = dyn Fn(Option<&PlotValue>);
type SameSource = dyn Fn(&dyn Any) -> bool;
/// A binding for the value that is touched, whatever its type.
#[derive(Clone)]
pub(crate) struct ChartSelection {
    set: Rc<SetSelection>,
    same: Rc<SameSource>,
    source: Rc<dyn Any>,
}
impl PartialEq for ChartSelection {
    fn eq(&self, other: &Self) -> bool {
        (self.same)(&*other.source)
    }
}
impl ChartSelection {
    pub fn new<T: Plottable + PartialEq + Clone + 'static>(binding: Binding<Option<T>>) -> Self {
        let (mine, write) = (binding.clone(), binding.clone());
        let set = move |value: Option<&PlotValue>| {
            let value = value.and_then(T::read);
            if write.get() != value {
                write.set(value);
            }
        };
        let same = move |other: &dyn Any| other.downcast_ref::<Binding<Option<T>>>().is_some_and(|o| mine.same_source(o));
        ChartSelection { set: Rc::new(set), same: Rc::new(same), source: Rc::new(binding) }
    }
}

// Scales

/// The colours of different values, in this order.
const COLORS: [Color; 7] = [Color::BLUE, Color::GREEN, Color::ORANGE, Color::PURPLE, Color::RED, Color::CYAN, Color::YELLOW];
const GRID: Color = Color::light_dark(Color::hex(0xC6C6C8), Color::hex(0x38383A));
const HAIRLINE: f64 = 0.5;
/// Between the plot and what is written beside it.
const GAP: f64 = 4.0;
/// Diameter of a point.
const DOT: f64 = 8.0;
/// How many steps an axis of numbers has at most.
const STEPS: f64 = 5.0;
/// The part of its place that a bar fills.
const BAR: f64 = 0.7;

/// What an axis shows, and where.
#[derive(Clone, Debug, PartialEq)]
enum Scale {
    /// Names share the axis equally.
    Names(Vec<String>),
    /// From one number to another, and whether they are moments.
    Numbers(f64, f64, bool),
}
impl Scale {
    /// For all values on an axis. Numbers begin at zero unless a domain is given,
    /// and end at a round one where they are what is `measured`.
    fn of(values: impl Iterator<Item = PlotValue>, domain: Option<(f64, f64)>, measured: bool) -> Self {
        let mut names: Vec<String> = Vec::new();
        let (mut low, mut high, mut moments) = (f64::INFINITY, f64::NEG_INFINITY, false);
        for v in values {
            match v {
                PlotValue::Name(n) if names.contains(&n) => {}
                PlotValue::Name(n) => names.push(n),
                v => {
                    moments |= matches!(v, PlotValue::Moment(_));
                    (low, high) = (low.min(v.number()), high.max(v.number()));
                }
            }
        }
        if !names.is_empty() {
            return Scale::Names(names);
        }
        if let Some((a, b)) = domain {
            return Scale::Numbers(a, b, moments);
        }
        if low > high {
            return Scale::Numbers(0.0, 1.0, false);
        }
        if !moments {
            (low, high) = (low.min(0.0), high.max(0.0));
            if measured && high > low {
                let step = round_step((high - low) / STEPS);
                (low, high) = ((low / step + 1e-9).floor() * step, (high / step - 1e-9).ceil() * step);
            }
        }
        Scale::Numbers(low, if low == high { high + 1.0 } else { high }, moments)
    }
    fn count(&self) -> usize {
        if let Scale::Names(names) = self { names.len() } else { 0 }
    }
    /// The part of the axis for a value, from 0 to 1.
    fn at(&self, value: &PlotValue) -> f64 {
        match (self, value) {
            (Scale::Names(names), PlotValue::Name(n)) => (names.iter().position(|o| o == n).unwrap_or(0) as f64 + 0.5) / names.len() as f64,
            (Scale::Numbers(a, b, _), v) if b > a => (v.number() - a) / (b - a),
            _ => 0.0,
        }
    }
    /// The value at a part of the axis.
    fn value(&self, part: f64) -> PlotValue {
        let part = part.clamp(0.0, 1.0);
        match self {
            Scale::Names(names) => PlotValue::Name(names[((part * names.len() as f64) as usize).min(names.len() - 1)].clone()),
            Scale::Numbers(a, b, true) => PlotValue::Moment(Date::from_seconds((a + (b - a) * part) as i64)),
            Scale::Numbers(a, b, false) => PlotValue::Number(a + (b - a) * part),
        }
    }
    /// What is written beside the axis, with the part of it where that belongs.
    fn ticks(&self, locale: &Locale) -> Vec<(f64, String)> {
        match *self {
            Scale::Names(ref names) => names.iter().map(|n| (self.at(&PlotValue::Name(n.clone())), n.clone())).collect(),
            Scale::Numbers(a, b, false) => {
                let step = round_step((b - a) / STEPS);
                let (first, last) = ((a / step - 1e-6).ceil() as i64, (b / step + 1e-6).floor() as i64);
                let digits = (-step.log10().floor()).max(0.0) as i32;
                // Written with these digits, 0.30000000000000004 is 0.3.
                let write = |v: f64| FormatStyle::NUMBER.fraction_length(0..=digits).format(v, locale);
                (first..=last).take(50).map(|i| i as f64 * step).map(|v| (self.at(&PlotValue::Number(v)), write(v))).collect()
            }
            Scale::Numbers(a, b, true) => {
                let ticks = moments(a, b, locale).into_iter();
                ticks.map(|(at, text)| ((at - a) / (b - a), text)).collect()
            }
        }
    }
}
/// The smallest of 1, 2, 5, 10, 20 and so on that is not smaller.
fn round_step(least: f64) -> f64 {
    if !(least.is_finite() && least > 0.0) {
        return 1.0;
    }
    let power = 10f64.powf(least.log10().floor());
    [1.0, 2.0, 5.0].into_iter().map(|m| m * power).find(|s| *s >= least * (1.0 - 1e-9)).unwrap_or(power * 10.0)
}
/// The starts of hours, days, months or years, whichever are few enough.
fn moments(a: f64, b: f64, locale: &Locale) -> Vec<(f64, String)> {
    const DAY: f64 = 86_400.0;
    let least = (b - a) / STEPS;
    let every = |step: f64, write: &dyn Fn(Date) -> String| {
        let first = (a / step).ceil() * step;
        let count = ((b - first) / step).floor() as i64;
        (0..=count).map(|i| first + i as f64 * step).map(|t| (t, write(Date::from_seconds(t as i64)))).collect()
    };
    if least < DAY / 2.0 {
        let hours = [1.0, 2.0, 3.0, 6.0].into_iter().find(|h| h * 3600.0 >= least).unwrap_or(12.0);
        return every(hours * 3600.0, &|d| d.formatted_time(locale));
    }
    if least < 20.0 * DAY {
        let days = [1.0, 2.0, 7.0].into_iter().find(|d| d * DAY >= least).unwrap_or(14.0);
        return every(days * DAY, &|d| d.month_and_day(locale));
    }
    let months = [1, 2, 3, 6, 12, 24, 60, 120].into_iter().find(|m| *m as f64 * 30.4 * DAY >= least).unwrap_or(240);
    let start = Date::from_seconds(a as i64);
    let first = i64::from(start.year()) * 12 + i64::from(start.month()) - 1;
    let first = first.div_euclid(months) * months;
    let day = |i: i64| crate::date::Date((first + i * months).div_euclid(12) as i32, (first + i * months).rem_euclid(12) as u8 + 1, 1);
    let days = (0..).map(day).take_while(|d| d.seconds() as f64 <= b).filter(|d| d.seconds() as f64 >= a);
    days.map(|d| (d.seconds() as f64, if months < 12 { d.short_month(locale) } else { d.year().to_string() })).collect()
}

// The chart

/// Shows data as marks. In `ui!`:
///
/// ```ignore
/// Chart(sales) { |s| BarMark(x: .value("Day", s.day), y: .value("Cups", s.cups)) }
///     .frame(height: 200)
/// ```
///
/// Marks of different kinds go together: `Chart { ForEach(..) { .. } RuleMark(y: ..) }`.
/// `.chart_x_axis(..)`, `.chart_legend(..)` and other modifiers change the rest.
#[derive(Clone)]
pub struct Chart<C> {
    marks: C,
}
/// In `ui!`: `Chart(sales) { |s| BarMark(x: .value("Day", s.day), y: .value("Cups",
/// s.cups)) }`, or marks of any kind in braces.
#[allow(non_snake_case)]
pub fn Chart<C: View>(marks: C) -> Chart<C> {
    Chart { marks }
}
component!([C: View] Chart<C>, |this, cx| {
    let sink = (*cx.local(|| Rc::new(Sink::default()))).clone();
    sink.0.take();
    let own = sink.clone();
    cx.with_env(|e| e.chart_sink = Some(own), |cx| cx.collect("marks", |cx| this.marks.build(cx)));
    let marks = sink.0.take();
    let (mut nodes, mut annotated) = (Vec::new(), Vec::new());
    for (i, a) in marks.iter().enumerate().filter_map(|(i, m)| Some((i, m.annotation.clone()?))) {
        nodes.append(&mut cx.collect(("annotation", i), |cx| ZStack(a.content).build(cx)));
        annotated.push(i);
    }
    let el = ChartEl::new(marks, annotated, &cx.env);
    cx.push(el, nodes);
});

/// Where a mark is: parts of the plot from its bottom left, or of a full turn.
#[derive(Clone, Copy, Default, Debug)]
struct Place {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}
/// A mark once the axes are known.
struct Placed {
    place: Place,
    color: [f32; 4],
    symbol: Option<ChartSymbol>,
    /// Which line or area it is a point of.
    series: usize,
    /// Nothing is on top of it.
    is_end: bool,
}
/// What is written around the plot.
struct Around {
    plot: Rect,
    /// Beside each axis, with parts of it.
    labels: [Vec<(f64, Rc<TextLayout>)>; 2],
    /// Which entries of the legend are in each of its rows.
    legend: Vec<Vec<usize>>,
    /// Height of a line of text.
    line: f64,
}

struct ChartEl {
    marks: Vec<ChartMark>,
    placed: Vec<Placed>,
    scales: [Scale; 2],
    /// Bars go to the right instead of up.
    sideways: bool,
    legend: Vec<([f32; 4], ChartSymbol, String)>,
    settings: Rc<ChartSettings>,
    titles: [Option<String>; 2],
    font: Font,
    locale: Locale,
    label: [f32; 4],
    grid: [f32; 4],
    backdrop: [f32; 4],
    /// The marks with a view beside them, in the order of the children.
    annotated: Vec<usize>,
    /// The plot, and the height of a line, as of the last layout.
    plot: Cell<(Rect, f64)>,
}
impl ChartEl {
    fn new(marks: Vec<ChartMark>, annotated: Vec<usize>, env: &Env) -> Self {
        let (settings, look) = (env.chart.clone(), env.look());
        let number = |all: &mut Vec<PlotValue>, v: &PlotValue| {
            all.iter().position(|o| o == v).unwrap_or_else(|| {
                all.push(v.clone());
                all.len() - 1
            })
        };
        // Each different value gets the next colour, or the next symbol.
        let (mut groups, mut shapes, mut lines) = (Vec::new(), Vec::new(), Vec::new());
        let color_of = |i: usize, v: &PlotValue| {
            let own = settings.colors.iter().find(|c| *v == PlotValue::Name(c.0.clone()));
            own.map_or(COLORS[i % COLORS.len()], |c| c.1)
        };
        let accent = if env.tinted { env.tint } else { COLORS[0] };
        let place = |m: &ChartMark| {
            let by = m.color_by.as_ref().map(|v| color_of(number(&mut groups, &v.value), &v.value));
            let mut color = m.color.or(by).unwrap_or(accent).resolve(look);
            color[3] *= m.opacity as f32;
            let shape = m.symbol_by.as_ref().map(|v| ChartSymbol::ALL[number(&mut shapes, &v.value) % ChartSymbol::ALL.len()]);
            let line = (m.kind, m.series.as_ref().or(m.color_by.as_ref()).map(|v| v.value.clone()));
            let series = lines.iter().position(|l| *l == line).unwrap_or_else(|| {
                lines.push(line);
                lines.len() - 1
            });
            Placed { place: Place::default(), color, symbol: m.symbol.or(shape), series, is_end: true }
        };
        let mut placed: Vec<Placed> = marks.iter().map(place).collect();
        let entry = |(i, v): (usize, &PlotValue)| {
            let first = marks.iter().zip(&placed).find(|(m, _)| m.color_by.as_ref().is_some_and(|c| c.value == *v));
            let symbol = first.and_then(|(m, p)| m.symbol_by.as_ref().and(p.symbol));
            (color_of(i, v).resolve(look), symbol.unwrap_or_default(), v.write(&env.locale))
        };
        let legend = if settings.legend_hidden { Vec::new() } else { groups.iter().enumerate().map(entry).collect() };

        let is_name = |v: &Option<PlottableValue>| matches!(v, Some(PlottableValue { value: PlotValue::Name(_), .. }));
        let sideways = marks.iter().any(|m| m.kind == MarkKind::Bar && is_name(&m.y) && !is_name(&m.x));
        stack(&marks, &mut placed, sideways);
        let scales = [true, false].map(|along_x| {
            let values = marks.iter().zip(&placed).flat_map(|(m, p)| ends(m, along_x, p.place, sideways));
            Scale::of(values, settings.domains[usize::from(!along_x)], sideways == along_x)
        });
        place_marks(&marks, &mut placed, &scales, sideways);
        ChartEl {
            marks,
            placed,
            scales,
            sideways,
            legend,
            titles: [0, 1].map(|i| settings.labels[i].as_ref().map(|l| l.plain(&env.locale))),
            font: env.scaled(Font::CAPTION2),
            locale: env.locale.clone(),
            label: Color::SECONDARY.resolve(look),
            grid: GRID.resolve(look),
            backdrop: env.backdrop.resolve(look),
            settings,
            annotated,
            plot: Cell::default(),
        }
    }
    fn is_pie(&self) -> bool {
        self.marks.iter().any(|m| m.kind == MarkKind::Sector)
    }
    fn write(&self, text: &str, cx: &mut TextSystem) -> Rc<TextLayout> {
        cx.layout(&[ShapedSpan::new(text.into(), self.font)], None, &Paragraph::new(1, TextAlignment::Leading))
    }
    fn paint_text(&self, layout: &TextLayout, x: f64, y: f64, cx: &mut PaintCx) {
        let transform = cx.transform * Affine::translate((x, y));
        cx.scene.ops.extend(layout.runs.iter().map(|run| DrawOp::Glyphs { run: run.clone(), color: self.label, gradient: None, transform }));
    }

    fn arrange(&self, size: Size, text: &mut TextSystem) -> Around {
        let line = text.line_height(self.font);
        let mut legend: Vec<Vec<usize>> = Vec::new();
        let mut used = f64::INFINITY;
        for (i, (.., name)) in self.legend.iter().enumerate() {
            let width = DOT + 5.0 + self.write(name, text).size.width;
            if used + width > size.width {
                legend.push(Vec::new());
                used = 0.0;
            }
            legend.last_mut().into_iter().for_each(|row| row.push(i));
            used += width + DOT;
        }
        let mut plot = Rect::from_origin_size(Point::ZERO, size);
        if !legend.is_empty() {
            plot.y1 -= legend.len() as f64 * line + 7.0;
        }
        let mut labels = [Vec::new(), Vec::new()];
        if !self.is_pie() {
            plot.y1 -= if self.titles[0].is_some() { line + 5.0 } else { 0.0 };
            plot.y0 += if self.titles[1].is_some() { line + 5.0 } else { 0.0 };
            for (i, labels) in labels.iter_mut().enumerate().filter(|(i, _)| !self.settings.axis_hidden[*i]) {
                *labels = self.scales[i].ticks(&self.locale).into_iter().map(|(at, t)| (at, self.write(&t, text))).collect();
            }
            plot.y1 -= if labels[0].is_empty() { 0.0 } else { line + 7.0 };
            // Names are inside the plot, above their bars.
            if self.scales[1].count() == 0 {
                plot.x1 -= labels[1].iter().map(|l| l.1.size.width + GAP).fold(0.0, f64::max);
            }
        }
        Around { plot, labels, legend, line }
    }

    /// The rectangle of a bar. Those that go to the right are read from top to
    /// bottom, and leave room for their names.
    fn bar(&self, i: usize, plot: Rect, p: Place, line: f64) -> Rect {
        let mut r = Rect::from_points(on_plot(plot, p.x0, p.y0), on_plot(plot, p.x1, p.y1));
        let count = self.scales[1].count();
        if count > 0 {
            let step = plot.height() / count as f64;
            let head = if self.settings.axis_hidden[1] { 0.0 } else { line.min(step * 0.6) };
            let row = ((p.y0 + p.y1) / 2.0 * count as f64).floor();
            let y = |v: f64| plot.y0 + step * row + head + (v * count as f64 - row) * (step - head);
            (r.y0, r.y1) = (y(p.y0), y(p.y1));
        }
        if let Some(MarkDimension::Fixed(w)) = self.marks[i].width {
            let c = r.center();
            if self.sideways { (r.y0, r.y1) = (c.y - w / 2.0, c.y + w / 2.0) } else { (r.x0, r.x1) = (c.x - w / 2.0, c.x + w / 2.0) }
        }
        r
    }
    /// Where a mark is on screen, for what goes beside it.
    fn frame(&self, i: usize, plot: Rect, line: f64) -> Rect {
        let (m, p) = (&self.marks[i], self.placed[i].place);
        match m.kind {
            MarkKind::Bar => self.bar(i, plot, p, line),
            MarkKind::Sector => {
                let (inner, outer) = radii(plot, m);
                let at = plot.center() + Vec2::from_angle((p.x0 + p.x1) / 2.0 * TAU - FRAC_PI_2) * ((outer + inner) / 2.0);
                Rect::from_center_size(at, (0.0, 0.0))
            }
            MarkKind::Rule => Rect::from_points(on_plot(plot, p.x0, p.y0), on_plot(plot, p.x1, p.y1)),
            _ => Rect::from_center_size(on_plot(plot, p.x1, p.y1), (DOT, DOT)),
        }
    }

    fn paint_axes(&self, Around { plot, labels: [x, y], line, .. }: &Around, cx: &mut PaintCx) {
        let across = |cx: &mut PaintCx, y: f64| cx.fill_rect(Rect::new(plot.x0, y - HAIRLINE / 2.0, plot.x1, y + HAIRLINE / 2.0), self.grid);
        let rows = self.scales[1].count();
        if rows > 0 && !y.is_empty() {
            let step = plot.height() / rows as f64;
            (0..=rows).for_each(|i| across(cx, plot.y0 + step * i as f64));
            y.iter().enumerate().for_each(|(i, l)| self.paint_text(&l.1, plot.x0 + GAP, plot.y0 + step * i as f64 + 1.0, cx));
        } else {
            for (at, label) in y {
                let y = on_plot(*plot, 0.0, *at).y;
                across(cx, y);
                self.paint_text(label, plot.x1 + GAP, y - label.size.height / 2.0, cx);
            }
        }
        if x.is_empty() {
            return;
        }
        let down = |cx: &mut PaintCx, part: f64| {
            let x = plot.x0 + plot.width() * part;
            let mut path = BezPath::new();
            path.move_to((x, plot.y0));
            path.line_to((x, plot.y1 + line + 5.0));
            cx.stroke_styled(path, Stroke::new(HAIRLINE).with_dashes(0.0, [2.0, 2.0]).with_caps(Cap::Butt), solid(self.grid));
        };
        let columns = self.scales[0].count();
        if columns > 0 {
            (0..=columns).for_each(|i| down(cx, i as f64 / columns as f64));
            // When there are too many names, some are left out.
            let widest = x.iter().map(|l| l.1.size.width).fold(0.0, f64::max);
            let every = ((widest + GAP) * columns as f64 / plot.width().max(1.0)).ceil().max(1.0) as usize;
            for (at, label) in x.iter().step_by(every) {
                self.paint_text(label, plot.x0 + plot.width() * at - label.size.width / 2.0, plot.y1 + GAP, cx);
            }
            return;
        }
        let mut free = f64::NEG_INFINITY;
        for (at, label) in x {
            down(cx, *at);
            let start = plot.x0 + plot.width() * at + GAP;
            if start > free && start + label.size.width <= plot.x1 + 1.0 {
                self.paint_text(label, start, plot.y1 + GAP, cx);
                free = start + label.size.width + GAP;
            }
        }
    }
    fn paint_legend(&self, around: &Around, size: Size, cx: &mut PaintCx) {
        let line = around.line;
        let top = size.height - around.legend.len() as f64 * line;
        for (row, entries) in around.legend.iter().enumerate() {
            let (mut x, y) = (0.0, top + row as f64 * line);
            for (color, symbol, name) in entries.iter().map(|i| &self.legend[*i]) {
                cx.fill(symbol.path(Point::new(x + DOT / 2.0, y + line / 2.0), DOT / 2.0), solid(*color));
                let text = self.write(name, cx.text);
                self.paint_text(&text, x + DOT + 5.0, y, cx);
                x += DOT + 5.0 + text.size.width + DOT;
            }
        }
    }
    fn paint_line(&self, i: usize, path: BezPath, width: f64, cx: &mut PaintCx) {
        let plain = || Stroke::new(width).with_caps(Cap::Round).with_join(Join::Round);
        let style = self.marks[i].line.as_ref().map_or_else(plain, StrokeStyle::stroke);
        cx.stroke_styled(path, style, solid(self.placed[i].color));
    }
    /// A line or an area through all the points of a series.
    fn paint_series(&self, plot: Rect, first: usize, places: &[Place], cx: &mut PaintCx) {
        let (mark, look) = (&self.marks[first], &self.placed[first]);
        let mut own: Vec<usize> = (first..self.marks.len()).filter(|i| self.placed[*i].series == look.series).collect();
        if mark.kind == MarkKind::Line {
            let points: Vec<Point> = own.iter().map(|i| on_plot(plot, places[*i].x1, places[*i].y1)).collect();
            self.paint_line(first, connect(&points, mark.interpolation), 2.0, cx);
            for (at, i) in points.iter().zip(&own) {
                let Some(symbol) = self.placed[*i].symbol else { continue };
                // Rings, through which the line does not show.
                cx.fill(symbol.path(*at, DOT / 2.0), solid(self.placed[*i].color));
                if symbol != ChartSymbol::Cross {
                    cx.fill(symbol.path(*at, DOT / 2.0 - 2.0), solid(self.backdrop));
                }
            }
            return;
        }
        // Areas go from left to right along the top, and back.
        own.sort_by(|a, b| places[*a].x0.total_cmp(&places[*b].x0));
        let top: Vec<Point> = own.iter().map(|i| on_plot(plot, places[*i].x1, places[*i].y1)).collect();
        let bottom: Vec<Point> = own.iter().rev().map(|i| on_plot(plot, places[*i].x0, places[*i].y0)).collect();
        let mut path = connect(&top, mark.interpolation);
        path.line_to(bottom[0]);
        path.extend(connect(&bottom, mark.interpolation).into_iter().skip(1));
        path.close_path();
        cx.fill(path, solid(look.color));
    }
    fn paint_mark(&self, i: usize, around: &Around, place: Place, cx: &mut PaintCx) {
        let (mark, placed, plot) = (&self.marks[i], &self.placed[i], around.plot);
        match mark.kind {
            MarkKind::Bar => {
                let r = self.bar(i, plot, place, around.line);
                let radius = mark.corner_radius.unwrap_or(2.0).min(r.width().min(r.height()));
                // Only the end is round, and only if nothing is on top.
                let end = if placed.is_end { radius } else { 0.0 };
                let back = if self.sideways { place.x1 < place.x0 } else { place.y1 < place.y0 };
                let corners = match (self.sideways, back) {
                    (false, false) => [end, end, 0.0, 0.0],
                    (false, true) => [0.0, 0.0, end, end],
                    (true, false) => [0.0, end, end, 0.0],
                    (true, true) => [end, 0.0, 0.0, end],
                };
                cx.fill(smooth_rect(r, corners), solid(placed.color));
            }
            MarkKind::Point => {
                let symbol = placed.symbol.unwrap_or_default();
                cx.fill(symbol.path(on_plot(plot, place.x1, place.y1), DOT / 2.0), solid(placed.color));
            }
            MarkKind::Rule => {
                let mut path = BezPath::new();
                path.move_to(on_plot(plot, place.x0, place.y0));
                path.line_to(on_plot(plot, place.x1, place.y1));
                self.paint_line(i, path, 1.0, cx);
            }
            MarkKind::Sector => {
                if let Some(path) = sector(plot, place, mark) {
                    cx.fill(path, solid(placed.color));
                }
            }
            MarkKind::Line | MarkKind::Area => {}
        }
    }
}
fn on_plot(plot: Rect, x: f64, y: f64) -> Point {
    Point::new(plot.x0 + plot.width() * x, plot.y1 - plot.height() * y)
}

/// Sums up bars and areas at the same place, one on the other, along the axis of
/// what is measured.
fn stack(marks: &[ChartMark], placed: &mut [Placed], sideways: bool) {
    struct Sum {
        at: (MarkKind, PlotValue, Option<PlotValue>),
        /// Above and below zero, with the last mark there.
        ends: [(f64, Option<usize>); 2],
    }
    let mut sums: Vec<Sum> = Vec::new();
    for (i, m) in marks.iter().enumerate().filter(|(_, m)| matches!(m.kind, MarkKind::Bar | MarkKind::Area)) {
        let (at, value, end) = if sideways { (&m.y, &m.x, &m.x_end) } else { (&m.x, &m.y, &m.y_end) };
        let (Some(at), Some(value)) = (at, value) else { continue };
        let v = value.value.number();
        let (from, to) = match end {
            Some(end) => (v, end.value.number()),
            None => {
                let at = (m.kind, at.value.clone(), m.position_by.as_ref().map(|p| p.value.clone()));
                let k = sums.iter().position(|s| s.at == at).unwrap_or_else(|| {
                    sums.push(Sum { at, ends: [(0.0, None); 2] });
                    sums.len() - 1
                });
                let (from, last) = sums[k].ends[usize::from(v < 0.0)];
                sums[k].ends[usize::from(v < 0.0)] = (from + v, Some(i));
                last.into_iter().for_each(|last| placed[last].is_end = false);
                (from, from + v)
            }
        };
        placed[i].place = if sideways { Place { x0: from, x1: to, ..Place::default() } } else { Place { y0: from, y1: to, ..Place::default() } };
    }
}
/// The values of a mark along an axis.
fn ends(m: &ChartMark, along_x: bool, stacked: Place, sideways: bool) -> Vec<PlotValue> {
    if sideways == along_x && matches!(m.kind, MarkKind::Bar | MarkKind::Area) {
        let (a, b) = if along_x { (stacked.x0, stacked.x1) } else { (stacked.y0, stacked.y1) };
        return vec![PlotValue::Number(a), PlotValue::Number(b)];
    }
    let (a, b) = if along_x { (&m.x, &m.x_end) } else { (&m.y, &m.y_end) };
    a.iter().chain(b).map(|v| v.value.clone()).collect()
}
/// Turns values into parts of the plot.
fn place_marks(marks: &[ChartMark], placed: &mut [Placed], [x, y]: &[Scale; 2], sideways: bool) {
    let part = |m: &ChartMark| m.angle.as_ref().map_or(0.0, |a| a.value.number().max(0.0));
    let total: f64 = marks.iter().map(part).sum::<f64>().max(1e-9);
    let mut turned = 0.0;
    let (across, along) = if sideways { (y, x) } else { (x, y) };
    let place_of = |m: &ChartMark| if sideways { &m.y } else { &m.x }.as_ref().map(|v| across.at(&v.value));
    // Bars at numbers are as wide as the space between them allows.
    let mut places: Vec<f64> = marks.iter().filter(|m| m.kind == MarkKind::Bar).filter_map(place_of).collect();
    places.sort_by(f64::total_cmp);
    let nearest = places.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 1e-9).fold(0.2, f64::min);
    let room = if across.count() > 0 { 1.0 / across.count() as f64 } else { nearest };
    let mut beside: Vec<&PlotValue> = Vec::new();
    for v in marks.iter().filter_map(|m| m.position_by.as_ref()) {
        if !beside.contains(&&v.value) {
            beside.push(&v.value);
        }
    }
    for (m, p) in marks.iter().zip(placed) {
        let at = |scale: &Scale, v: &Option<PlottableValue>, or: f64| {
            // Names beside the chart go from top to bottom.
            let place = |v| if std::ptr::eq(scale, y) && scale.count() > 0 { 1.0 - scale.at(v) } else { scale.at(v) };
            v.as_ref().map_or(or, |v| place(&v.value))
        };
        p.place = match m.kind {
            MarkKind::Sector => {
                let start = turned;
                turned += part(m) / total;
                Place { x0: start, x1: turned, y0: 0.0, y1: 1.0 }
            }
            MarkKind::Bar | MarkKind::Area => {
                let (from, to) = if sideways { (p.place.x0, p.place.x1) } else { (p.place.y0, p.place.y1) };
                let [from, to] = [from, to].map(|v| along.at(&PlotValue::Number(v)));
                let mut middle = place_of(m).unwrap_or(0.5);
                let mut width = if m.kind == MarkKind::Bar { room * BAR } else { 0.0 };
                if let Some(i) = m.position_by.as_ref().and_then(|v| beside.iter().position(|b| **b == v.value)) {
                    let each = width / beside.len() as f64;
                    middle += each * (i as f64 + 0.5) - width / 2.0;
                    width = each * BAR;
                }
                if let Some(MarkDimension::Ratio(r)) = m.width {
                    width *= r / BAR;
                }
                let (a, b) = (middle - width / 2.0, middle + width / 2.0);
                if sideways { Place { x0: from, x1: to, y0: a, y1: b } } else { Place { x0: a, x1: b, y0: from, y1: to } }
            }
            MarkKind::Rule => {
                let (x0, y0) = (at(x, &m.x, 0.0), at(y, &m.y, 0.0));
                // Without another end it goes all the way.
                Place { x0, y0, x1: at(x, &m.x_end, if m.x.is_some() { x0 } else { 1.0 }), y1: at(y, &m.y_end, if m.y.is_some() { y0 } else { 1.0 }) }
            }
            MarkKind::Line | MarkKind::Point => {
                let (x, y) = (at(x, &m.x, 0.0), at(y, &m.y, 0.0));
                Place { x0: x, x1: x, y0: y, y1: y }
            }
        };
    }
}

/// A path through points.
fn connect(points: &[Point], method: InterpolationMethod) -> BezPath {
    let mut path = BezPath::new();
    let Some(&first) = points.first() else { return path };
    path.move_to(first);
    let last = points.len() - 1;
    // How steep the curve is at a point, for a curve without new peaks.
    let steepness = |i: usize| {
        let between = |a: Point, b: Point| if (b.x - a.x).abs() < 1e-9 { 0.0 } else { (b.y - a.y) / (b.x - a.x) };
        match i {
            0 => between(points[0], points[1]),
            i if i == last => between(points[i - 1], points[i]),
            i => {
                let (l, r) = (between(points[i - 1], points[i]), between(points[i], points[i + 1]));
                if l * r <= 0.0 { 0.0 } else { 2.0 * l * r / (l + r) }
            }
        }
    };
    for i in 1..points.len() {
        let (a, b) = (points[i - 1], points[i]);
        match method {
            InterpolationMethod::Linear => path.line_to(b),
            InterpolationMethod::CatmullRom => {
                let (before, after) = (points[i.saturating_sub(2)], points[(i + 1).min(last)]);
                path.curve_to(a + (b - before) / 6.0, b - (after - a) / 6.0, b);
            }
            InterpolationMethod::Monotone => {
                let third = (b.x - a.x) / 3.0;
                path.curve_to(a + Vec2::new(third, steepness(i - 1) * third), b - Vec2::new(third, steepness(i) * third), b);
            }
            InterpolationMethod::StepStart | InterpolationMethod::StepCenter | InterpolationMethod::StepEnd => {
                let x = match method {
                    InterpolationMethod::StepStart => a.x,
                    InterpolationMethod::StepEnd => b.x,
                    _ => (a.x + b.x) / 2.0,
                };
                path.line_to((x, a.y));
                path.line_to((x, b.y));
                path.line_to(b);
            }
        }
    }
    path
}
/// The inner and the outer radius of a slice.
fn radii(area: Rect, m: &ChartMark) -> (f64, f64) {
    let outer = m.radii.1.of(area.width().min(area.height()) / 2.0).max(0.0);
    (m.radii.0.of(outer).clamp(0.0, outer), outer)
}
fn sector(area: Rect, place: Place, m: &ChartMark) -> Option<BezPath> {
    let (inner, outer) = radii(area, m);
    let (start, sweep) = (place.x0 * TAU - FRAC_PI_2, (place.x1 - place.x0) * TAU);
    if sweep < 1e-6 || outer <= inner {
        return None;
    }
    let c = area.center();
    if sweep > TAU - 1e-6 {
        let hole = kurbo::Circle::new(c, inner).to_path(0.05).reverse_subpaths();
        return Some(kurbo::Circle::new(c, outer).to_path(0.05).into_iter().chain(hole).collect());
    }
    // The space beside a slice is as wide at the middle as at the edge, which
    // cuts off its tip.
    let inset = m.angular_inset;
    let inner = inner.max(if inset > 0.0 { inset / (sweep.min(TAU / 2.0) / 2.0).sin() } else { 0.0 });
    let gap = |r: f64| if r > 0.0 { (inset / r).clamp(0.0, 1.0).asin() } else { 0.0 };
    let at = |r: f64, a: f64| c + Vec2::from_angle(a) * r;
    let end = start + sweep;
    let length = |r: f64| ((sweep - 2.0 * gap(r)) * r).max(0.0);
    let corner = m.corner_radius.unwrap_or(0.0).min((outer - inner) / 2.0).max(0.0);
    let (big, small) = (corner.min(length(outer) / 2.0), corner.min(length(inner) / 2.0));
    let turn = |r: f64, by: f64| if r > 0.0 { by / r } else { 0.0 };
    let arc = |path: &mut BezPath, r: f64, from: f64, to: f64| {
        Arc::new(c, (r, r), from, to - from, 0.0).append_iter(0.05).for_each(|e| path.push(e));
    };
    let mut path = BezPath::new();
    path.move_to(at(outer - big, start + gap(outer - big)));
    path.quad_to(at(outer, start + gap(outer)), at(outer, start + gap(outer) + turn(outer, big)));
    arc(&mut path, outer, start + gap(outer) + turn(outer, big), end - gap(outer) - turn(outer, big));
    path.quad_to(at(outer, end - gap(outer)), at(outer - big, end - gap(outer - big)));
    if inner > 0.0 {
        path.line_to(at(inner + small, end - gap(inner + small)));
        path.quad_to(at(inner, end - gap(inner)), at(inner, end - gap(inner) - turn(inner, small)));
        arc(&mut path, inner, end - gap(inner) - turn(inner, small), start + gap(inner) + turn(inner, small));
        path.quad_to(at(inner, start + gap(inner)), at(inner + small, start + gap(inner + small)));
    } else {
        path.line_to(c);
    }
    path.close_path();
    Some(path)
}

impl Element for ChartEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    /// Data goes from left to right in every language.
    fn mirrors(&self) -> bool {
        false
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let Around { plot, line, .. } = self.arrange(size, cx.text);
        self.plot.set((plot, line));
        for (c, i) in n.children.iter_mut().zip(&self.annotated) {
            let (m, r) = (&self.marks[*i], self.frame(*i, plot, line));
            let Some(Annotation { position: p, alignment: a, .. }) = &m.annotation else { continue };
            let s = c.measure(Proposal::UNSPECIFIED, cx);
            let (left, top) = (r.width() - s.width, r.height() - s.height);
            let at = match m.kind {
                MarkKind::Sector => r.center() - s.to_vec2() / 2.0,
                // Above or below, and otherwise to one side.
                _ if p.1 != 0.5 => Point::new(r.x0 + left * a.0, if p.1 < 0.5 { r.y0 - s.height } else { r.y1 }),
                _ if p.0 != 0.5 => Point::new(if p.0 < 0.5 { r.x0 - s.width - GAP } else { r.x1 + GAP }, r.y0 + top * a.1),
                _ => Point::new(r.x0 + left * a.0, r.y0 + top * a.1),
            };
            c.place(at, Proposal::UNSPECIFIED, cx);
        }
    }
    /// Marks grow and move when the data changes.
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.placed.iter().flat_map(|p| [p.place.x0, p.place.y0, p.place.x1, p.place.y1]));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let size = cx.size;
        let around = self.arrange(size, cx.text);
        let places: Vec<Place> = cx.data.as_chunks::<4>().0.iter().map(|[x0, y0, x1, y1]| Place { x0: *x0, y0: *y0, x1: *x1, y1: *y1 }).collect();
        self.paint_legend(&around, size, cx);
        if !self.is_pie() {
            self.paint_axes(&around, cx);
            if let Some(title) = &self.titles[0] {
                let text = self.write(title, cx.text);
                let below = if around.labels[0].is_empty() { 0.0 } else { around.line + 7.0 };
                self.paint_text(&text, 0.0, around.plot.y1 + below + 5.0, cx);
            }
            if let Some(title) = &self.titles[1] {
                let text = self.write(title, cx.text);
                self.paint_text(&text, size.width - text.size.width, 0.0, cx);
            }
        }
        // In the order of the data. A line is where its first point is.
        let mut done: Vec<usize> = Vec::new();
        for (i, (m, p)) in self.marks.iter().zip(&self.placed).enumerate() {
            let Some(place) = places.get(i) else { return };
            if !matches!(m.kind, MarkKind::Line | MarkKind::Area) {
                self.paint_mark(i, &around, *place, cx);
            } else if !done.contains(&p.series) {
                done.push(p.series);
                self.paint_series(around.plot, i, &places, cx);
            }
        }
        n.paint_children(cx);
    }
    /// A finger that rests or moves sideways selects a value. Moving up and down
    /// still scrolls.
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        let plot = self.plot.get().0;
        let pie = self.is_pie();
        let selection = if pie { &self.settings.angle_selection } else { &self.settings.selection }.clone()?;
        let scale = self.scales[0].clone();
        let total: f64 = self.marks.iter().filter_map(|m| m.angle.as_ref()).map(|a| a.value.number().max(0.0)).sum();
        let find = move |p: Point| {
            if pie {
                let turned = ((p - plot.center()).atan2() + FRAC_PI_2).rem_euclid(TAU) / TAU;
                return PlotValue::Number(turned * total);
            }
            scale.value((p.x - plot.x0) / plot.width().max(1.0))
        };
        let end = selection.clone();
        let drag = Drag {
            axis: Some(Axis::Horizontal),
            min_distance: 4.0,
            leading_edge: None,
            accepts: None,
            in_window: false,
            changed: Rc::new(move |v| (selection.set)(Some(&find(v.location)))),
            ended: Rc::new(move |_| (end.set)(None)),
        };
        Some(Gesture { hold: Some((0.2, drag.clone())), drag: Some(drag), ..Gesture::default() })
    }
    fn is_opaque(&self) -> bool {
        true
    }
    /// One element for every place along the chart, or for every slice.
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let (plot, line) = self.plot.get();
        cx.container(n, ContainerKind::Group, |cx| {
            let mut found: Vec<(PlotValue, Rect, Vec<String>)> = Vec::new();
            for (i, m) in self.marks.iter().enumerate() {
                let (at, value) = match m.kind {
                    MarkKind::Rule => continue,
                    MarkKind::Sector => (&m.color_by, &m.angle),
                    _ if self.sideways => (&m.y, &m.x),
                    _ => (&m.x, &m.y),
                };
                let Some(value) = value else { continue };
                let at = at.as_ref().map_or(PlotValue::Number(i as f64 + 1.0), |a| a.value.clone());
                let text = value.value.write(&self.locale);
                let text = match m.color_by.as_ref().filter(|b| b.value != at) {
                    Some(by) => format!("{}: {text}", by.value.write(&self.locale)),
                    None => text,
                };
                if let Some(same) = found.iter_mut().find(|f| f.0 == at) {
                    same.2.push(text);
                    continue;
                }
                let r = self.frame(i, plot, line);
                let area = match m.kind {
                    MarkKind::Sector => r.inflate(15.0, 15.0),
                    _ if self.sideways => {
                        let step = plot.height() / self.scales[1].count().max(1) as f64;
                        Rect::from_center_size((plot.center().x, r.center().y), (plot.width(), step))
                    }
                    _ => {
                        let columns = self.scales[0].count();
                        let width = if columns > 0 { plot.width() / columns as f64 } else { r.width().max(30.0) };
                        Rect::from_center_size((r.center().x, plot.center().y), (width, plot.height()))
                    }
                };
                found.push((at, area.intersect(plot), vec![text]));
            }
            for (i, (at, area, values)) in found.into_iter().enumerate() {
                let mut e = cx.element_at(n.id.child((TypeId::of::<Sink>(), i)), area);
                (e.label, e.value) = (at.write(&self.locale), values.join(", "));
                cx.push(e);
            }
            n.access_children(cx);
        });
    }
}
