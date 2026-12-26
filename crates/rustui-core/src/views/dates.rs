//! Picking a date and a time: with pills that open a pane, a calendar, or wheels.

use super::controls::LabeledRow;
use super::pickers::{BandEl, WHEEL, Wheel, band_color};
use super::popups::pane;
use super::*;
use crate::accessibility::{AccessibilityAdjustmentDirection, AccessibilityChildBehavior, AccessibilityTraits};
use crate::animation::{Animation, Transition};
use crate::date::{Conventions, Part, days_in};
use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::resource::{Locale, LocalizedStringResource, spoken};
use crate::state::{Binding, with_animation};
use crate::style::*;
use crate::view::{AnyView, component, primitive};
use std::ops::{Bound, RangeBounds};
use std::rc::Rc;

pub use crate::date::Date;

/// How a date picker looks; set it with `.date_picker_style(..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DatePickerStyle {
    /// The same as `Compact`.
    #[default]
    Automatic,
    /// Pills that open a calendar and a clock.
    Compact,
    Graphical,
    Wheel,
}
impl DatePickerStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const COMPACT: Self = Self::Compact;
    pub const GRAPHICAL: Self = Self::Graphical;
    pub const WHEEL: Self = Self::Wheel;
}

/// What a date picker lets the user change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DatePickerComponents {
    date: bool,
    time: bool,
}
impl DatePickerComponents {
    pub const DATE: Self = DatePickerComponents { date: true, time: false };
    pub const HOUR_AND_MINUTE: Self = DatePickerComponents { date: false, time: true };
}
impl<const N: usize> From<[DatePickerComponents; N]> for DatePickerComponents {
    fn from(all: [DatePickerComponents; N]) -> Self {
        DatePickerComponents { date: all.iter().any(|c| c.date), time: all.iter().any(|c| c.time) }
    }
}

/// Picks a date, a time, or both.
#[derive(Clone)]
pub struct DatePicker {
    title: LocalizedStringResource,
    selection: Binding<Date>,
    limits: (Date, Date),
    components: DatePickerComponents,
}
/// In `ui!`: `DatePicker("Day", selection: $day, displayedComponents: [.date])`.
#[allow(non_snake_case)]
pub fn DatePicker(title: impl Into<LocalizedStringResource>, selection: impl Into<Binding<Date>>) -> DatePicker {
    let limits = (Date(1, 1, 1), Date(9999, 12, 31).at(23, 59));
    DatePicker { title: title.into(), selection: selection.into(), limits, components: DatePickerComponents { date: true, time: true } }
}
impl DatePicker {
    /// Allows only dates in `range`. In `ui!`: `DatePicker("Day", selection: $day, in: first..=last)`.
    pub fn range(mut self, range: impl RangeBounds<Date>) -> Self {
        if let Bound::Included(d) | Bound::Excluded(d) = range.start_bound() {
            self.limits.0 = *d;
        }
        if let Bound::Included(d) | Bound::Excluded(d) = range.end_bound() {
            self.limits.1 = (*d).max(self.limits.0);
        }
        self
    }
    /// Only the day, only the time, or both.
    pub fn displayed_components(mut self, components: impl Into<DatePickerComponents>) -> Self {
        self.components = components.into();
        self
    }
}
/// A binding that stays within the limits.
fn limited(selection: Binding<Date>, (low, high): (Date, Date)) -> Binding<Date> {
    let read = selection.clone();
    Binding::new(move || read.get(), move |d: Date| selection.set(d.clamp(low, high)))
}
component!([] DatePicker, |this, cx| {
    let DatePicker { title, selection, limits, components } = this;
    let selection = limited(selection, limits);
    match cx.env.date_picker_style {
        DatePickerStyle::Automatic | DatePickerStyle::Compact => {
            let (day, time) = (selection.clone(), selection.clone());
            let day = components.date.then(|| Pill { selection: day, limits, is_time: false, beside_time: components.time });
            let time = components.time.then(|| Pill { selection: time, limits, is_time: true, beside_time: false });
            let pills = if cx.env.settings.dynamic_type_size.is_accessibility_size() {
                AnyView::new(VStack((day, time)).alignment(HorizontalAlignment::TRAILING).spacing(4.0))
            } else {
                AnyView::new(HStack((day, time)).spacing(4.0))
            };
            LabeledRow::new(Text(title), pills).build(cx);
        }
        DatePickerStyle::Graphical => {
            let time = components.time.then(|| {
                let pill = Pill { selection: selection.clone(), limits, is_time: true, beside_time: false };
                HStack((Text("Time").font(Font::HEADLINE), Spacer(), pill)).padding((Edge::HORIZONTAL, 8.0)).padding((Edge::BOTTOM, 31.0))
            });
            let calendar = components.date.then(|| Calendar { selection, limits, arrows: cx.env.tint, step: None });
            // By itself it has the space before it that a label would need.
            let before = if cx.env.in_list || cx.env.labels_hidden { 0.0 } else { 8.0 };
            let all = VStack((calendar, time)).spacing(4.0).padding((Edge::LEADING, before)).accessibility_element(AccessibilityChildBehavior::CONTAIN).accessibility_label(title);
            cx.with_env(Env::fix_type_size, |cx| all.build(cx));
        }
        DatePickerStyle::Wheel => {
            let wheels = DateWheels { selection, limits, components, month_only: false }.frame(Frame::new().max_width(320)).layout_priority(1);
            if cx.env.labels_hidden {
                return wheels.build(cx);
            }
            // Rows of a list have no room for a label beside it.
            if cx.env.in_list || cx.env.settings.dynamic_type_size.is_accessibility_size() {
                return VStack((Text(title), wheels)).alignment(HorizontalAlignment::LEADING).spacing(4.0).build(cx);
            }
            HStack((Text(title), Spacer().min_length(0), wheels)).spacing(4.0).build(cx);
        }
    }
});

/// The date or the time on a grey pill, which opens a pane to change it.
#[derive(Clone)]
struct Pill {
    selection: Binding<Date>,
    limits: (Date, Date),
    is_time: bool,
    beside_time: bool,
}
component!([] Pill, |this, cx| {
    let open = cx.state(false);
    let date = this.selection.get();
    let locale = cx.env.locale.clone();
    let text = if this.is_time { date.formatted_time(&locale) } else { date.formatted_date(&locale) };
    let color = match (cx.env.disabled, open.get()) {
        (true, _) => Color::TERTIARY,
        (_, true) => cx.env.tint,
        _ => Color::PRIMARY,
    };
    let label = Text(text).font(Font::BODY).foreground_style(color).line_limit(1).padding((Edge::HORIZONTAL, 12.0));
    // Times are a little higher, and a day beside one is as high.
    let around = if this.is_time || this.beside_time { 15.667 } else { 14.0 };
    let label = label.frame(Frame::new().height(cx.env.scaled(Font::BODY).lines.height + around)).background(Capsule().fill(Color::TERTIARY_SYSTEM_FILL));
    let button = Button(label, move || open.set(true)).button_style(ButtonStyle::custom(|c| c.label.opacity(if c.is_pressed { 0.5 } else { 1.0 })));
    let (selection, limits, is_time) = (this.selection, this.limits, this.is_time);
    let content = PaneContent { selection, limits, is_time };
    pane(button, open.binding(), content).build(cx);
});
#[derive(Clone)]
struct PaneContent {
    selection: Binding<Date>,
    limits: (Date, Date),
    is_time: bool,
}
primitive!([] PaneContent, |this, cx| {
    cx.with_env(Env::fix_type_size, |cx| FixedPane(this).build(cx));
});
#[derive(Clone)]
struct FixedPane(PaneContent);
primitive!([] FixedPane, |this, cx| {
    let PaneContent { selection, limits, is_time } = this.0;
    if is_time {
        let wheels = DateWheels { selection, limits, components: DatePickerComponents::HOUR_AND_MINUTE, month_only: false };
        let locale = cx.env.locale.clone();
        let width = if Conventions::of(&locale).twelve_hours { 262.0 } else { 232.0 };
        return wheels.padding((Edge::HORIZONTAL, 7.0)).frame(Frame::new().width(width).height(205)).build(cx);
    }
    let calendar = Calendar { selection, limits, arrows: Color::PRIMARY, step: Some(45.67) };
    calendar.padding((Edge::HORIZONTAL, 10.67)).frame(Frame::new().width(320).height(334).alignment(Alignment::TOP)).build(cx);
});

/// A month as a grid of days.
#[derive(Clone)]
struct Calendar {
    selection: Binding<Date>,
    limits: (Date, Date),
    arrows: Color,
    /// Height of a week, or as much as a day is wide.
    step: Option<f64>,
}
/// Height of the title and the names of the weekdays, down to the first week.
const ABOVE_DAYS: f64 = 88.33;
component!([] Calendar, |this, cx| {
    let selected = this.selection.get();
    // The first day of the month that is showing.
    let month = cx.scope("month", |cx| cx.state(Date(selected.year(), selected.month(), 1)));
    let turning = cx.scope("turning", |cx| cx.state(false));
    // Goes to the month of a date that was set elsewhere.
    let followed = cx.local(|| std::cell::Cell::new(selected));
    if !followed.replace(selected).is_same_day(&selected) {
        month.set(Date(selected.year(), selected.month(), 1));
    }
    let (locale, tint) = (cx.env.locale.clone(), cx.env.tint);
    let (low, high) = this.limits;
    let first = month.get();
    let wheels = turning.get();
    let title = (
        Text(first.month_and_year(&locale)).font(Font::HEADLINE).foreground_style(if wheels { tint } else { Color::PRIMARY }),
        Image::system(if wheels { "chevron.down" } else { "chevron.forward" }).font(Font::system(13).weight(FontWeight::BOLD)).foreground_style(tint),
    );
    let title = HStack(title).spacing(4.0).frame(Frame::new().min_height(37.67));
    let title = Button(title, move || with_animation(Animation::SMOOTH, || turning.toggle())).button_style(ButtonStyle::Plain);
    // The arrows are part of it for VoiceOver.
    let turn_page = move |direction| {
        let there = month.get().adding_months(if direction == AccessibilityAdjustmentDirection::Increment { 1 } else { -1 });
        if there.adding_months(1) > low && there <= high {
            month.set(there);
        }
    };
    let title = title.accessibility_label(spoken("Month", &locale, &[])).accessibility_value(first.month_and_year(&locale));
    let title = title.accessibility_hint(spoken("Double-tap to change month and year", &locale, &[])).accessibility_adjustable_action(turn_page);
    let turn = |icon: &'static str, by: i64, possible: bool| {
        let color = if possible { this.arrows } else { Color::TERTIARY };
        let label = Image::system(icon).font(Font::system(20).weight(FontWeight::SEMIBOLD)).foreground_style(color).frame(Frame::new().width(43.33).height(37.67));
        let go = move || with_animation(Animation::SMOOTH, || month.set(month.get().adding_months(by)));
        Button(label, go).button_style(ButtonStyle::Plain).disabled(!possible)
    };
    let last = first.adding_months(1).adding_days(-1);
    let arrows = (!wheels).then(|| HStack((turn("chevron.backward", -1, first > low), turn("chevron.forward", 1, last.at(23, 59) < high))).spacing(0.0).accessibility_hidden(true));
    let header = HStack((title.padding((Edge::LEADING, 10.0)), Spacer(), arrows.padding((Edge::TRAILING, -7.0))));
    let header = header.frame(Frame::new().height(37.67)).padding(EdgeInsets(16, 0, 0, 0));

    let content = if wheels {
        AnyView::new(DateWheels { selection: month.binding(), limits: this.limits, components: DatePickerComponents::DATE, month_only: true })
    } else {
        AnyView::new(Days { month: first, selected, selection: this.selection.clone(), limits: this.limits, locale, step: this.step }.id(first.days()))
    };
    VStack((header, content.transition(Transition::OPACITY))).spacing(0.0).build(cx);
});

/// The names of the weekdays and the days of one month.
#[derive(Clone)]
struct Days {
    month: Date,
    selected: Date,
    selection: Binding<Date>,
    limits: (Date, Date),
    locale: Locale,
    step: Option<f64>,
}
primitive!([] Days, |this, cx| {
    let start = Conventions::of(&this.locale).first_weekday;
    let before = (this.month.weekday() - start).rem_euclid(7);
    let count = i64::from(days_in(this.month.year(), this.month.month()));
    let today = Date::now();
    let tint = cx.env.tint;
    let mut cells = Vec::new();
    for i in 0..7 {
        // A week that starts on a Monday.
        let name = Date(2024, 1, 1).adding_days(start + i).weekday_name(&this.locale).to_uppercase();
        cells.push(AnyView::new(Text(name).font(Font::FOOTNOTE.weight(FontWeight::SEMIBOLD)).foreground_style(Color::SECONDARY).line_limit(1).accessibility_hidden(true)));
    }
    for i in 0..count {
        let day = this.month.adding_days(i);
        let selected = this.selected.is_same_day(&day);
        let possible = day.at(23, 59) >= this.limits.0 && day <= this.limits.1;
        let is_today = today.is_same_day(&day);
        let color = match () {
            _ if !possible => Color::TERTIARY,
            _ if selected && is_today => Color::WHITE,
            _ if selected => Color::SYSTEM_BACKGROUND,
            _ if is_today => tint,
            _ => Color::PRIMARY,
        };
        let weight = if selected { FontWeight::SEMIBOLD } else { FontWeight::REGULAR };
        let fill = match (selected, is_today) {
            (true, false) => Some(Color::PRIMARY),
            (true, true) => Some(tint),
            (false, true) => Some(tint.opacity(0.13)),
            _ => None,
        };
        let mark = fill.map(|f| Circle().fill(f).frame(Frame::new().max_width(44).max_height(44)));
        let number = Text((i + 1).to_string()).font(Font::system(20).weight(weight)).foreground_style(color);
        let cell = number.frame(Frame::new().max_width(f64::INFINITY).max_height(f64::INFINITY)).background(mark);
        let (selection, now) = (this.selection.clone(), this.selected);
        let pick = move || selection.set(now.on(day.year(), day.month(), day.day()));
        let name = day.spoken_day(&this.locale);
        let name = if is_today { format!("{}, {name}", LocalizedStringResource("Today").resolve(&this.locale)) } else { name };
        let chosen = if selected { AccessibilityTraits::IS_SELECTED } else { AccessibilityTraits::default() };
        let cell = Button(cell, pick).button_style(ButtonStyle::custom(|c| c.label)).disabled(!possible);
        cells.push(AnyView::new(cell.accessibility_label(name).accessibility_add_traits(chosen)));
    }
    let kids = cx.collect("days", |cx| {
        for (i, cell) in cells.into_iter().enumerate() {
            cx.scope(i, |cx| cell.build(cx));
        }
    });
    cx.push(DaysEl { before: before as usize, weeks: (before + count + 6) as usize / 7, step: this.step }, kids);
});
struct DaysEl {
    /// Empty cells at the start.
    before: usize,
    weeks: usize,
    step: Option<f64>,
}
impl DaysEl {
    /// The width and the height of a day. Months of six weeks take no more room
    /// than others.
    fn cell(&self, width: f64) -> Size {
        let step = self.step.unwrap_or(width / 7.0);
        Size::new(width / 7.0, if self.weeks > 5 { step * 5.0 / 6.0 } else { step })
    }
}
/// Height of the title above the days.
const TITLE: f64 = 16.0 + 37.67;
impl Element for DaysEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let width = p.width.filter(|w| w.is_finite()).unwrap_or(320.0);
        Size::new(width, ABOVE_DAYS - TITLE + 5.0 * self.step.unwrap_or(width / 7.0))
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let cell = self.cell(size.width);
        for (i, c) in n.children.iter_mut().enumerate() {
            let (column, y, height) = match i.checked_sub(7) {
                None => (i, 16.0, 17.67),
                Some(day) => ((day + self.before) % 7, ABOVE_DAYS - TITLE + cell.height * ((day + self.before) / 7) as f64, cell.height),
            };
            let area = Size::new(cell.width, height);
            let p = Proposal::exact(area);
            let s = c.measure(p, cx);
            c.place(Point::new(column as f64 * cell.width, y) + Alignment::CENTER.offset(area, s).to_vec2(), p, cx);
        }
    }
}

/// Wheels for the parts of a date and a time, in the order of the language.
#[derive(Clone)]
struct DateWheels {
    selection: Binding<Date>,
    limits: (Date, Date),
    components: DatePickerComponents,
    /// Only the month and the year.
    month_only: bool,
}
primitive!([] DateWheels, |this, cx| {
    let DateWheels { selection, limits, components, month_only } = this;
    let locale = cx.env.locale.clone();
    let now = selection.get();
    let ways = Conventions::of(&locale);
    // Whether a part of the time is within the limits, if only in part.
    let some = move |from: Date, to: Date| from <= limits.1 && to >= limits.0;
    let all_day = |d: Date| (d.at(0, 0), d.at(23, 59));
    // `is` tells the row of a date, and `to` the date that a row leads to.
    let wheel = |name, is: fn(Date) -> i64, to: Rc<dyn Fn(Date, i64, i64) -> Date>, allows: Rc<dyn Fn(i64) -> bool>, text: Rc<dyn Fn(i64) -> String>| {
        let (read, write) = (selection.clone(), selection.clone());
        Wheel {
            name,
            index: Rc::new(move || is(read.get())),
            range: 0..1,
            cycle: None,
            text,
            allows,
            choose: Rc::new(move |from, i| write.set(to(write.get(), from, i))),
            width: 0.0,
            text_area: (0.0, 29.0),
            alignment: Alignment::TRAILING,
        }
    };
    let mut wheels: Vec<Wheel> = Vec::new();
    if components.date && components.time {
        // One wheel for the day, as there are three more.
        let names = locale.clone();
        let today = Date::now().days();
        let text = move |i: i64| if i == today { LocalizedStringResource("Today").resolve(&names) } else { Date::from_days(i).short_day(&names).replace(',', "") };
        let day = wheel("Day", |d| d.days(), Rc::new(|d, _, i| d.adding_days(i - d.days())), Rc::new(|_| true), Rc::new(text));
        wheels.push(Wheel { range: limits.0.days()..limits.1.days() + 1, width: 133.0, text_area: (0.0, 125.0), ..day });
    } else if components.date {
        for part in ways.order {
            let is_first = wheels.is_empty();
            wheels.push(match part {
                Part::Day if month_only => continue,
                Part::Day => {
                    // All months have 31 here, and those that do not exist are pale.
                    let day = |i: i64| (i - 1).rem_euclid(31) as u8 + 1;
                    let allows = move |i| {
                        let (from, to) = all_day(now.on(now.year(), now.month(), day(i)));
                        day(i) <= days_in(now.year(), now.month()) && some(from, to)
                    };
                    let to = move |d: Date, _, i| d.on(d.year(), d.month(), day(i));
                    let days = wheel("Day", |d| d.day().into(), Rc::new(to), Rc::new(allows), Rc::new(move |i| day(i).to_string()));
                    Wheel { cycle: Some(31), width: 49.0, ..days }
                }
                Part::Month => {
                    let names = locale.clone();
                    let month = |i: i64| (i - 1).rem_euclid(12) as u8 + 1;
                    let allows = move |i| {
                        let first = Date(now.year(), month(i), 1);
                        some(first, Date(now.year(), month(i), 31).at(23, 59))
                    };
                    let to = move |d: Date, _, i| d.on(d.year(), month(i), d.day());
                    let text = move |i| Date(2024, month(i), 1).month_name(&names);
                    let months = wheel("Month", |d| d.month().into(), Rc::new(to), Rc::new(allows), Rc::new(text));
                    let text_area = (if is_first { 0.0 } else { 9.0 }, 133.0);
                    Wheel { cycle: Some(12), width: 133.0, text_area, alignment: Alignment::LEADING, ..months }
                }
                Part::Year => {
                    let allows = move |i| some(Date(i as i32, 1, 1), Date(i as i32, 12, 31).at(23, 59));
                    let to = |d: Date, _, i| d.on(i as i32, d.month(), d.day());
                    let years = wheel("Year", |d| d.year().into(), Rc::new(to), Rc::new(allows), Rc::new(|i| i.to_string()));
                    let (first, last) = (limits.0.year().min(1), limits.1.year().max(9999));
                    Wheel { range: first.into()..i64::from(last) + 1, width: 75.0, text_area: (0.0, 75.0), alignment: Alignment::CENTER, ..years }
                }
            });
        }
    }
    if components.time {
        let twelve = ways.twelve_hours;
        // The wheel goes on from 11 at night to 12, which is in the morning.
        let to = |d: Date, from: i64, i: i64| d.at((i64::from(d.hour()) + i - from).rem_euclid(24) as u8, d.minute());
        let allows = move |i: i64| {
            let hour = (i64::from(now.hour()) / 12 * 12 * i64::from(twelve) + i.rem_euclid(if twelve { 12 } else { 24 })) as u8;
            some(now.at(hour, 0), now.at(hour, 59))
        };
        let text = move |i: i64| match i.rem_euclid(if twelve { 12 } else { 24 }) {
            0 if twelve => "12".into(),
            h if twelve => h.to_string(),
            h => format!("{h:02}"),
        };
        let hours = wheel("Hour", |d| d.hour().into(), Rc::new(to), Rc::new(allows), Rc::new(text));
        let width = match (components.date, twelve) {
            (false, false) => 59.0,
            (false, true) => 55.0,
            (true, false) => 49.0,
            (true, true) => 45.0,
        };
        wheels.push(Wheel { cycle: Some(if twelve { 12 } else { 24 }), width, ..hours });
        let to = |d: Date, _, i: i64| d.at(d.hour(), i.rem_euclid(60) as u8);
        let allows = move |i: i64| {
            let there = now.at(now.hour(), i.rem_euclid(60) as u8);
            some(there, there)
        };
        let minutes = wheel("Minute", |d| d.minute().into(), Rc::new(to), Rc::new(allows), Rc::new(|i| format!("{:02}", i.rem_euclid(60))));
        wheels.push(Wheel { cycle: Some(60), width: 50.0, text_area: (0.0, 50.0), alignment: Alignment::CENTER, ..minutes });
        if twelve {
            let halves = Conventions::halves(&locale);
            let to = |d: Date, _, i: i64| d.at(d.hour() % 12 + 12 * i as u8, d.minute());
            let allows = move |i: i64| some(now.at(12 * i as u8, 0), now.at(12 * i as u8 + 11, 59));
            let half = wheel("", |d| (d.hour() / 12).into(), Rc::new(to), Rc::new(allows), Rc::new(move |i| halves[(i as usize).min(1)].clone()));
            let width = if components.date { 51.0 } else { 65.0 };
            wheels.push(Wheel { range: 0..2, width, text_area: (0.0, width), alignment: Alignment::CENTER, ..half });
        }
    }
    let row = HStack(wheels).spacing(5.0);
    let kids = cx.collect("wheels", |cx| row.frame(Frame::new().max_width(f64::INFINITY).max_height(WHEEL)).build(cx));
    let band = BandEl(band_color(cx), super::pickers::BAND);
    cx.push(band, kids);
});
