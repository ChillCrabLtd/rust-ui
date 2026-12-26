//! Pickers in all their styles, and the wheel that some of them turn.

use super::controls::LabeledRow;
use super::glass::{Choice, Slide, labels, marker};
use super::lazy::RowView;
use super::scroll::ScrollState;
use super::shapes::solid;
use super::*;
use crate::accessibility::{AccessCx, AccessibilityAdjustmentDirection, AccessibilityTraits, ContainerKind, combine};
use crate::element::*;
use crate::env::{Dismiss, Rows as Choices};
use crate::geometry::*;
use crate::resource::{LocalizedStringResource, spoken};
use crate::state::Binding;
use crate::style::*;
use crate::text::{Paragraph, ShapedSpan};
use crate::view::{AnyView, ForEachBy, View, component};
use std::cell::Cell;
use std::rc::Rc;

/// How a picker presents its options; set it with `.picker_style(..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickerStyle {
    /// A menu, or a list of choices when it is in a menu already.
    #[default]
    Automatic,
    Segmented,
    /// Segments on glass, for the scopes of a search.
    #[doc(hidden)]
    Scopes,
    /// One row per option with a checkmark, for use in lists.
    Inline,
    /// The choice as a button that opens a menu.
    Menu,
    Wheel,
    /// The choice as a link to a page with the options.
    NavigationLink,
}
impl PickerStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const SEGMENTED: Self = Self::Segmented;
    pub const INLINE: Self = Self::Inline;
    pub const MENU: Self = Self::Menu;
    pub const WHEEL: Self = Self::Wheel;
    pub const NAVIGATION_LINK: Self = Self::NavigationLink;
}

/// Selects one of several values.
pub struct Picker<T: 'static> {
    title: LocalizedStringResource,
    selection: Binding<T>,
    /// Views that say with `.tag(..)` which value they stand for.
    options: AnyView,
}
impl<T> Clone for Picker<T> {
    fn clone(&self) -> Self {
        Picker { title: self.title.clone(), selection: self.selection.clone(), options: self.options.clone() }
    }
}
/// `options` are views with a `.tag(..)` each, or a `ForEach`, whose ids are the
/// values unless its views have tags.
#[allow(non_snake_case)]
pub fn Picker<T: PartialEq + Clone>(title: impl Into<LocalizedStringResource>, selection: impl Into<Binding<T>>, options: impl View) -> Picker<T> {
    Picker { title: title.into(), selection: selection.into(), options: AnyView::new(options) }
}
/// A [`struct@Picker`] without a title, from pairs of a value and its text. In `ui!`:
/// `Picker(selection: $size, options: [(0, "Small"), (1, "Large")])`.
#[allow(non_snake_case)]
pub fn PickerOptions<T: PartialEq + Clone, S: Into<LocalizedStringResource>>(
    selection: impl Into<Binding<T>>,
    options: impl IntoIterator<Item = (T, S)>,
) -> Picker<T> {
    let options: Vec<_> = options.into_iter().map(|(v, s)| Text(s.into()).tag(v)).collect();
    Picker("".to_string(), selection, options)
}

/// The options taken apart, and which one is selected.
struct Options {
    views: Vec<RowView>,
    selected: Option<usize>,
    choose: Rc<dyn Fn(usize)>,
}
impl Options {
    fn current(&self) -> Option<RowView> {
        self.selected.map(|i| self.views[i].clone())
    }
    /// A row for each option, with a checkmark on the selected one.
    fn rows(&self, tint: Color, then: Rc<dyn Fn()>) -> impl View + use<> {
        let (selected, choose) = (self.selected, self.choose.clone());
        let views: Vec<(usize, RowView)> = self.views.iter().cloned().enumerate().collect();
        ForEachBy(
            views,
            |v| v.0,
            move |(i, view)| {
                let (check, chosen) = if selected == Some(i) {
                    let check = Image::system("checkmark").font_weight(FontWeight::SEMIBOLD).foreground_style(tint);
                    (Some(check.accessibility_hidden(true)), AccessibilityTraits::IS_SELECTED)
                } else {
                    (None, AccessibilityTraits::default())
                };
                let (choose, then) = (choose.clone(), then.clone());
                let pick = move || {
                    choose(i);
                    then();
                };
                Button(HStack((view, Spacer(), check)), pick).button_style(ButtonStyle::Plain).accessibility_add_traits(chosen)
            },
        )
    }
    /// The same for menus.
    fn menu_rows(&self) -> impl View + use<> {
        let (selected, choose) = (self.selected, self.choose.clone());
        let views: Vec<(usize, RowView)> = self.views.iter().cloned().enumerate().collect();
        let rows = ForEachBy(
            views,
            |v| v.0,
            move |(i, view)| {
                let choose = choose.clone();
                Button(view, move || choose(i)).mark(selected == Some(i))
            },
        );
        (super::popups::MenuGap(), rows, super::popups::MenuGap())
    }
}

component!([T: PartialEq + Clone + 'static] Picker<T>, |this, cx| {
    let mut rows = Rows::new(cx, false);
    rows.expands = true;
    this.options.rows(&mut rows);
    let (mut views, mut values) = (Vec::new(), Vec::new());
    for (tag, view) in rows.into_options() {
        views.push(view);
        values.push(tag.and_then(|t| t.downcast_ref::<T>().cloned()));
    }
    let current = this.selection.get();
    let selected = values.iter().position(|v| v.as_ref() == Some(&current));
    let selection = this.selection;
    let choose = move |i: usize| {
        if let Some(Some(v)) = values.get(i) {
            selection.set(v.clone());
        }
    };
    let options = Options { views, selected, choose: Rc::new(choose) };
    let tint = cx.env.tint;
    let name = this.title.plain(&cx.env.locale);
    let title = (!name.is_empty()).then(|| Text(this.title.clone()));
    let in_menu = matches!(cx.env.rows, Choices::Menu(_));
    let style = match cx.env.picker_style {
        PickerStyle::Automatic if in_menu => PickerStyle::Inline,
        PickerStyle::Automatic => PickerStyle::Menu,
        s => s,
    };
    // The options are not pickers themselves, and have their own look.
    let options_env = |e: &mut crate::env::Env| e.picker_style = PickerStyle::Automatic;
    match style {
        PickerStyle::Inline if in_menu => options.menu_rows().build(cx),
        PickerStyle::Inline => {
            let rows = options.rows(tint, Rc::new(|| {}));
            // By itself in a list it is a section with its title above.
            let titled = cx.env.in_list && !cx.env.in_section && !cx.env.labels_hidden;
            match title.filter(|_| titled) {
                Some(title) => cx.with_env(options_env, |cx| Section(title, rows).build(cx)),
                None => cx.with_env(options_env, |cx| rows.build(cx)),
            }
        }
        PickerStyle::Menu if in_menu => Menu(Text(this.title), options.menu_rows()).build(cx),
        PickerStyle::Automatic | PickerStyle::Menu => {
            let in_list = cx.env.in_list;
            let color = if in_list { Color::SECONDARY } else { tint };
            let arrows = Image::system("chevron.up.chevron.down").font(Font::FOOTNOTE.weight(FontWeight::MEDIUM));
            // The menu starts a little above the text.
            let label = HStack((options.current(), arrows)).spacing(4.0).foreground_style(color).line_limit(1).padding((Edge::VERTICAL, 8.0));
            let label = label.padding((Edge::HORIZONTAL, if in_list { 0.0 } else { 12.0 }));
            let menu = Menu(label, options.menu_rows()).menu_order(MenuOrder::Fixed).tint(color).button_style(ButtonStyle::Automatic);
            // Outside of lists the title is only spoken.
            let hidden = cx.env.labels_hidden || !in_list || title.is_none();
            cx.with_env(|e| e.labels_hidden = hidden, |cx| LabeledRow { overhang: 8.0, ..LabeledRow::new(title, menu) }.build(cx));
        }
        PickerStyle::NavigationLink => {
            let value = options.current().map(|v| v.foreground_style(Color::SECONDARY));
            let label = LabeledRow::new(title.filter(|_| !cx.env.labels_hidden), value);
            let (name, rows) = (this.title, OptionsPage { views: options.views, selected: options.selected, choose: options.choose });
            NavigationLink(label, move || rows.clone().navigation_title(name.clone()).navigation_bar_title_display_mode(TitleDisplayMode::Inline)).build(cx);
        }
        PickerStyle::Wheel => {
            let kids = cx.with_env(|e| (e.font, e.stack) = (Font::system(20), None), |cx| {
                cx.collect("wheel", |cx| {
                    for (i, v) in options.views.iter().enumerate() {
                        cx.scope(i, |cx| super::HStack(v.clone()).build(cx));
                    }
                })
            });
            let state = (*cx.local(|| Rc::new(WheelState::default()))).clone();
            let count = options.views.len() as i64;
            let choose = options.choose;
            state.show(options.selected.unwrap_or(0) as i64, (0, count), None, VIEW_TURN);
            let color = Color::PRIMARY.resolve(cx.env.look());
            let look = WheelLook { color, area: None, alignment: Alignment::CENTER };
            let el = WheelEl { state, name, disabled: cx.env.disabled, content: WheelContent::Views, choose: Rc::new(move |_, i| choose(i as usize)), look };
            let wheel = Node::new(cx.id.child("wheel el"), el, kids);
            let band = BandEl(band_color(cx), VIEW_BAND);
            cx.push(band, vec![wheel]);
        }
        PickerStyle::Segmented | PickerStyle::Scopes => {
            let count = options.views.len();
            let titles = cx.with_env(|e| (e.font, e.in_list) = (Font::FOOTNOTE.fixed(), false), |cx| {
                cx.collect("segments", |cx| {
                    for (i, v) in options.views.iter().enumerate() {
                        let weight = if options.selected == Some(i) { FontWeight::MEDIUM } else { FontWeight::REGULAR };
                        cx.scope(i, |cx| super::HStack(v.clone()).font_weight(weight).line_limit(1).build(cx));
                    }
                })
            });
            let slide = (*cx.local(|| Rc::new(Slide::default()))).clone();
            if let Some(i) = options.selected {
                slide.rest_at(i as f64);
            }
            let scheme = cx.env.look();
            let (pill, track) = match style {
                PickerStyle::Scopes => (Color::TERTIARY_SYSTEM_FILL, Color::CLEAR),
                _ => (Color::light_dark(Color::WHITE, Color::hex(0x5A5A5F)), Color::TERTIARY_SYSTEM_FILL),
            };
            let (pill, track) = (pill.resolve(scheme), track.resolve(scheme));
            let choice = Choice { count, choose: options.choose, tap: None };
            let (still, disabled) = (scheme.reduce_motion, cx.env.disabled);
            let large = matches!(cx.env.control_size, ControlSize::Large | ControlSize::ExtraLarge);
            let height = if large && style == PickerStyle::Segmented { LARGE_SEGMENTS } else { SEGMENTS };
            let room = if style == PickerStyle::Scopes { height } else { height - 1.0 };
            cx.push(SegmentsEl { room, height, name, still, disabled, selected: options.selected, choice, slide, pill, track }, titles);
        }
    }
});

/// The page that a picker in the style of a link leads to.
#[derive(Clone)]
struct OptionsPage {
    views: Vec<RowView>,
    selected: Option<usize>,
    choose: Rc<dyn Fn(usize)>,
}
component!([] OptionsPage, |this, cx| {
    let back = cx.env.dismiss.clone();
    let options = Options { views: this.views, selected: this.selected, choose: this.choose };
    let back: Rc<dyn Fn()> = Rc::new(move || Dismiss::call(&back));
    List(options.rows(cx.env.tint, back)).picker_style(PickerStyle::Automatic).build(cx);
});

/// How high segments are drawn.
const SEGMENTS: f64 = 32.0;
const LARGE_SEGMENTS: f64 = 49.0;
struct SegmentsEl {
    /// The room they take, which is a point less by themselves.
    room: f64,
    height: f64,
    name: String,
    still: bool,
    disabled: bool,
    selected: Option<usize>,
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
    fn starts_line(&self) -> bool {
        true
    }
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let widest = n.children.iter().map(|c| c.measure(Proposal::UNSPECIFIED, cx).width).fold(0.0, f64::max);
        let natural = (widest + 20.0) * self.choice.count as f64;
        Size::new(p.width.map_or(natural, |w| if w.is_finite() { w } else { natural.max(w) }), self.room)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let w = self.cell(size.width);
        for (i, c) in n.children.iter_mut().enumerate() {
            let p = Proposal::new(w - 8.0, self.height);
            let s = c.measure(p, cx);
            c.place(Point::new(w * i as f64 + (w - s.width) / 2.0, (self.height - s.height) / 2.0), p, cx);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let w = self.cell(cx.size.width);
        cx.fill(super::shapes::capsule(Rect::new(0.0, 0.0, cx.size.width, self.height)), solid(self.track));
        if self.selected.is_none() {
            return n.paint_children(cx);
        }
        let (at, lift) = self.slide.step(cx);
        let give = self.slide.give(cx, w, self.height - 4.0, self.still);
        let at = if n.rtl { self.choice.count as f64 - 1.0 - at } else { at };
        let pill = Rect::new(w * at + 2.0, 2.0, w * (at + 1.0) - 2.0, self.height - 2.0);
        marker(cx, pill, lift, self.pill);
        labels(cx, pill, (Vec2::new(11.8, 8.2) + give) * lift, lift, 0.0, &n.children, &n.children);
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let w = self.cell(cx.size.width);
        let last = self.choice.count.saturating_sub(1);
        let place = move |i: usize| if n.rtl { last.saturating_sub(i) as f64 } else { i as f64 };
        let cell = move |i: usize| Rect::new(w * place(i), 0.0, w * (place(i) + 1.0), self.height);
        let state = if self.disabled { AccessibilityTraits::IS_DISABLED } else { AccessibilityTraits::default() };
        for mut group in cx.collect(|cx| cx.container(n, ContainerKind::Group, |cx| self.choice.access(n, 0, self.selected, state, cell, cx))) {
            group.label.clone_from(&self.name);
            cx.push(group);
        }
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let w = self.cell(n.frame.width());
        let (rtl, total) = (n.rtl, n.frame.width());
        Some(self.choice.gesture(&self.slide, false, move |x| if rtl { total - x } else { x } / w - 0.5))
    }
}

// Wheels

/// Height of a wheel and of each of its rows.
pub(crate) const WHEEL: f64 = 216.0;
const TURN: f64 = 32.0;
/// The angle between two rows on the cylinder.
const ANGLE: f64 = 0.3726;
const WHEEL_FONT: f64 = 21.0;
/// How much larger the row in the middle is.
const MAGNIFIED: f64 = 23.5 / WHEEL_FONT;
pub(crate) const BAND: f64 = 34.0;
/// The same for pickers of the app's own views, which are the same size all over.
const VIEW_TURN: f64 = 31.0;
const VIEW_BAND: f64 = 32.0;
/// How much is left of the colour of a row that cannot be selected.
const NOT_ALLOWED: f32 = 0.23;

/// A band across the middle of one or several wheels.
pub(crate) struct BandEl(pub [f32; 4], pub f64);
pub(crate) fn band_color(cx: &BuildCx) -> [f32; 4] {
    Color::light_dark(Color::BLACK.opacity(0.043), Color::WHITE.opacity(0.1)).resolve(cx.env.look())
}
impl Element for BandEl {
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let middle = cx.size.height / 2.0;
        let band = Rect::new(9.0, middle - self.1 / 2.0, cx.size.width - 9.0, middle + self.1 / 2.0);
        cx.fill(super::shapes::capsule(band), solid(self.0));
        n.paint_children(cx);
    }
}

/// How far a wheel has been turned, in points along its rim.
#[derive(Default)]
pub(crate) struct WheelState {
    scroll: Rc<ScrollState>,
    /// The number of the row at offset 0, and how many rows there are.
    first: Cell<i64>,
    count: Cell<i64>,
    /// How far apart the rows are.
    turn: Cell<f64>,
    /// What was selected when it was built last.
    selected: Cell<Option<i64>>,
    /// A finger turned it, and the selection is still to be told.
    turned: Cell<bool>,
    /// The row in the middle when it was last painted.
    near: Cell<i64>,
}
impl WheelState {
    /// Turns to a row, at once the first time. If the rows repeat, it is the
    /// nearest that says the same.
    pub fn show(&self, index: i64, (first, count): (i64, i64), cycle: Option<i64>, turn: f64) {
        let near = self.selected.get().unwrap_or(index);
        let index = match cycle.map(|c| (c, (index - near).rem_euclid(c))) {
            Some((c, ahead)) => near + if ahead > c / 2 { ahead - c } else { ahead },
            None => index,
        };
        self.turn.set(turn);
        let moved = self.first.replace(first) != first;
        self.count.set(count);
        self.scroll.max.set((count - 1).max(0) as f64 * turn);
        self.scroll.viewport.set(WHEEL);
        if self.selected.replace(Some(index)) == Some(index) && !moved {
            return;
        }
        let to = (index - first) as f64 * turn;
        if !self.scroll.painted.get() {
            self.scroll.offset.set(to);
        } else if (self.scroll.offset.get() - to).abs() > 0.5 && !self.turned.get() {
            self.scroll.glide_to(to);
        }
    }
}
/// What a [`Wheel`] shows for a row.
pub(crate) type WheelText = Rc<dyn Fn(i64) -> String>;
/// Rows of text on a wheel, for numbers from a range.
#[derive(Clone)]
pub(crate) struct Wheel {
    /// What it is for, to be spoken.
    pub name: &'static str,
    /// The number of the row that is selected now.
    pub index: Rc<dyn Fn() -> i64>,
    pub range: std::ops::Range<i64>,
    /// After so many rows they repeat, on and on.
    pub cycle: Option<i64>,
    pub text: WheelText,
    /// Rows that cannot be selected are pale, and the wheel turns back from them.
    pub allows: Rc<dyn Fn(i64) -> bool>,
    /// Gets the number of the row that was selected before, and of the new one.
    pub choose: Rc<dyn Fn(i64, i64)>,
    pub width: f64,
    /// Where the text can be, from the leading edge.
    pub text_area: (f64, f64),
    pub alignment: Alignment,
}
/// How often the rows of a wheel without an end are there in each direction.
const ROUNDS: i64 = 200;
component!([] Wheel, |this, cx| {
    let state = (*cx.local(|| Rc::new(WheelState::default()))).clone();
    let range = this.cycle.map_or(this.range, |c| -ROUNDS * c..ROUNDS * c);
    let rows = (range.start, range.end - range.start);
    state.show((this.index)(), rows, this.cycle, TURN);
    let area = Some((this.width, this.text_area));
    let look = WheelLook { color: Color::PRIMARY.resolve(cx.env.look()), area, alignment: this.alignment };
    let name = spoken(this.name, &cx.env.locale, &[]);
    let (wheel, index, cycle, choose) = (state.clone(), this.index, this.cycle, this.choose);
    let choose = move |from, to| {
        choose(from, to);
        // If that row could not be selected, nothing may have changed.
        wheel.show(index(), rows, cycle, TURN);
    };
    let content = WheelContent::Text(this.text, this.allows);
    cx.push(WheelEl { state, name, disabled: cx.env.disabled, content, choose: Rc::new(choose), look }, vec![]);
});

enum WheelContent {
    Views,
    /// With which rows can be selected.
    Text(WheelText, Rc<dyn Fn(i64) -> bool>),
}
struct WheelLook {
    color: [f32; 4],
    /// The width, and the part of it that has the text.
    area: Option<(f64, (f64, f64))>,
    alignment: Alignment,
}
struct WheelEl {
    state: Rc<WheelState>,
    name: String,
    disabled: bool,
    content: WheelContent,
    choose: Rc<dyn Fn(i64, i64)>,
    look: WheelLook,
}
impl WheelEl {
    /// Paints a row whose middle is at the origin.
    fn paint_row(&self, n: &Node, row: i64, magnified: bool, alpha: f64, cx: &mut PaintCx) {
        match &self.content {
            WheelContent::Views => {
                let Some(c) = n.children.get(row as usize) else { return };
                cx.push_opacity(alpha);
                cx.with_transform(Affine::translate(-c.frame.center().to_vec2()), |cx| c.paint(cx));
                cx.pop();
            }
            WheelContent::Text(text, allows) => {
                let font = Font::system(if magnified { WHEEL_FONT * MAGNIFIED } else { WHEEL_FONT }).monospaced_digit();
                let layout = cx.text.layout(&[ShapedSpan::new(text(self.state.first.get() + row), font)], None, &Paragraph::new(1, TextAlignment::Leading));
                let width = cx.size.width;
                let (start, end) = self.look.area.map_or((0.0, width), |a| a.1);
                let x = start + (end - start - layout.size.width) * self.look.alignment.0;
                let x = if n.rtl { width - x - layout.size.width } else { x } - width / 2.0;
                let mut color = self.look.color;
                color[3] *= alpha as f32 * if allows(self.state.first.get() + row) { 1.0 } else { NOT_ALLOWED };
                for run in &layout.runs {
                    let transform = cx.transform * Affine::translate((x, -layout.size.height / 2.0));
                    cx.scene.ops.push(crate::scene::DrawOp::Glyphs { run: run.clone(), color, gradient: None, transform });
                }
            }
        }
    }
}
impl WheelEl {
    fn band(&self) -> f64 {
        if matches!(self.content, WheelContent::Views) { VIEW_BAND } else { BAND }
    }
    /// The row in the middle, once it rests.
    fn row(&self) -> i64 {
        let scroll = &self.state.scroll;
        self.state.selected.get().map_or((scroll.offset.get() / self.state.turn.get()).round() as i64, |s| s - self.state.first.get())
    }
}
impl Element for WheelEl {
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let (row, count, first) = (self.row(), self.state.count.get(), self.state.first.get());
        let mut e = cx.element(n);
        e.label.clone_from(&self.name);
        e.value = match &self.content {
            WheelContent::Text(text, _) => text(first + row),
            WheelContent::Views => combine(cx.element(n), cx.collect(|cx| n.access_some((row as usize)..(row as usize + 1).min(n.children.len()), cx))).label,
        };
        if self.disabled {
            e.traits.insert(AccessibilityTraits::IS_DISABLED);
        } else {
            let choose = self.choose.clone();
            e.adjust = Some(Rc::new(move |direction| {
                let to = if direction == AccessibilityAdjustmentDirection::Increment { row + 1 } else { row - 1 };
                if (0..count).contains(&to) {
                    choose(first + row, first + to);
                }
            }));
        }
        cx.push(e);
    }
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let width = self.look.area.map(|a| a.0).or(p.width.filter(|w| w.is_finite())).unwrap_or(320.0);
        Size::new(width, p.height.filter(|h| h.is_finite()).map_or(WHEEL, |h| h.clamp(0.0, WHEEL)))
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        for c in &mut n.children {
            let p = Proposal::new(size.width - 24.0, self.state.turn.get());
            let s = c.measure(p, cx);
            c.place(Alignment::CENTER.offset(size, s), p, cx);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (state, scroll) = (&self.state, &self.state.scroll);
        scroll.land_on_multiples(self.state.turn.get());
        scroll.painted.set(true);
        let moving = scroll.step();
        cx.animating |= moving;
        let at = scroll.offset.get() / self.state.turn.get();
        if !moving && !scroll.is_held() && state.turned.replace(false) {
            let row = state.first.get() + at.round() as i64;
            let from = state.selected.replace(Some(row));
            if from != Some(row) {
                let choose = self.choose.clone();
                cx.store.noticed.borrow_mut().push(Rc::new(move || choose(from.unwrap_or(row), row)));
            }
        }
        let (size, last) = (cx.size, state.count.get() - 1);
        let middle = Vec2::new(size.width / 2.0, size.height / 2.0);
        let near = at.round() as i64;
        // Every row that goes by under a finger can be felt.
        if state.near.replace(near) != near && state.turned.get() {
            crate::platform::feedback(crate::platform::SensoryFeedback::Selection);
        }
        let rows = (near - 4).max(0)..=(near + 4).min(last);
        // Long names of days can start before the wheel.
        let all = cx.bounds().inflate(14.0, 0.0);
        cx.push_clip(all.to_path(0.1));
        let band = Rect { y0: middle.y - self.band() / 2.0, y1: middle.y + self.band() / 2.0, ..all };
        // Around the band, rows lie on a cylinder and fade towards its edges.
        let mut around = all.to_path(0.1);
        around.extend(band.to_path(0.1).reverse_subpaths());
        cx.push_clip(around);
        for row in rows.clone() {
            let turn = (row as f64 - at) * ANGLE;
            if turn.abs() < std::f64::consts::FRAC_PI_2 {
                let place = Affine::translate(middle + Vec2::new(0.0, self.state.turn.get() / ANGLE * turn.sin()))
                    * Affine::scale_non_uniform(1.0 - 0.03 * turn.abs(), turn.cos());
                cx.with_transform(place, |cx| self.paint_row(n, row, false, 0.12 + 0.26 * turn.cos(), cx));
            }
        }
        cx.pop();
        cx.push_clip(band.to_path(0.1));
        for row in rows {
            let y = (row as f64 - at) * self.state.turn.get();
            if y.abs() < self.state.turn.get() {
                cx.with_transform(Affine::translate(middle + Vec2::new(0.0, y)), |cx| self.paint_row(n, row, true, 1.0, cx));
            }
        }
        cx.pop();
        cx.pop();
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn clips_hits(&self) -> bool {
        true
    }
    /// The rows are only drawn, wherever they are placed.
    fn child_takes_hits(&self, _: &Node, _: usize) -> bool {
        false
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let (a, b, c, d, e) = (self.state.clone(), self.state.clone(), self.state.clone(), self.state.clone(), self.state.clone());
        let middle = n.frame.height() / 2.0;
        Some(Gesture {
            tap: Some(Rc::new(move |p| {
                let rows = (((p.y - middle) / (d.turn.get() / ANGLE)).clamp(-1.0, 1.0).asin() / ANGLE).round();
                let to = (d.scroll.offset.get() / d.turn.get()).round() + rows;
                d.turned.set(true);
                d.scroll.glide_to(to.clamp(0.0, (d.count.get() - 1).max(0) as f64) * d.turn.get());
            })),
            tap_count: 1,
            drag: Some(Drag {
                axis: Some(Axis::Vertical),
                min_distance: 4.0,
                leading_edge: None,
                accepts: None,
                in_window: false,
                changed: Rc::new(move |v| {
                    a.turned.set(true);
                    a.scroll.drag(v.translation.y);
                }),
                ended: Rc::new(move |v| b.scroll.release(v.velocity.y)),
            }),
            wheel: Some(Rc::new(move |v| {
                c.turned.set(true);
                c.scroll.wheel(v.y);
                c.scroll.release(0.0);
            })),
            touch_down: Some(Rc::new(move || {
                if e.scroll.halt() {
                    e.turned.set(true);
                }
            })),
            ..Gesture::default()
        })
    }
}
