//! Smaller parts of screens: labelled values, boxes, gauges, links and colours.

use super::accessibility::Unseen;
use super::controls::{LabeledRow, Number, Slider};
use super::modifiers::ElementExt;
use super::shapes::solid;
use super::*;
use crate::accessibility::{AccessCx, AccessibilityChildBehavior, AccessibilityTraits};
use crate::element::*;
use crate::env::{MakeBody, Rows as Choices};
use crate::geometry::*;
use crate::platform;
use crate::resource::LocalizedStringResource;
use crate::state::Binding;
use crate::style::*;
use crate::view::{AnyView, IntoLabel, View, component, primitive};
use peniko::color::{AlphaColor, Srgb};
use std::ops::RangeInclusive;
use std::rc::Rc;

/// A value with a label, as in rows of settings.
#[derive(Clone)]
pub struct LabeledContent<L, C> {
    label: L,
    content: C,
}
/// `content` is text or any view.
#[allow(non_snake_case)]
pub fn LabeledContent(label: impl IntoLabel, content: impl IntoLabel) -> LabeledContent<impl View, impl View> {
    LabeledContent { label: label.into_label(), content: content.into_label() }
}
primitive!([L: View, C: View] LabeledContent<L, C>, |this, cx| {
    let value = this.content.colored(Color::SECONDARY);
    LabeledRow::new(this.label, value).build(cx);
});

/// Groups views in a box with an optional title.
#[derive(Clone)]
pub struct GroupBox<C> {
    label: Option<AnyView>,
    content: C,
}
/// Pass `()` for a box without a title.
#[allow(non_snake_case)]
pub fn GroupBox<C: View>(label: impl IntoHeader, content: C) -> GroupBox<C> {
    GroupBox { label: label.into_header(), content }
}
primitive!([C: View] GroupBox<C>, |this, cx| {
    let label = this.label.map(|l| l.accessibility_add_traits(AccessibilityTraits::IS_HEADER));
    let label = label.map(|l| l.font(Font::HEADLINE).frame(Frame::new().max_width(f64::INFINITY).alignment(Alignment::LEADING)));
    let inside = VStack((label, VStack(this.content))).spacing(2.0).padding(16.0);
    inside.background(RoundedRectangle(8).fill(Color::SECONDARY_SYSTEM_BACKGROUND)).build(cx);
});

/// Buttons that belong together: side by side on one capsule, or as a line of
/// icons at the top of a menu.
#[derive(Clone)]
pub struct ControlGroup<C> {
    content: C,
}
/// Buttons that belong together.
#[allow(non_snake_case)]
pub fn ControlGroup<C: View>(content: C) -> ControlGroup<C> {
    ControlGroup { content }
}
primitive!([C: View] ControlGroup<C>, |this, cx| {
    if let Choices::Menu(menu) = cx.env.rows.clone() {
        let palette = |e: &mut crate::env::Env| {
            e.rows = Choices::Palette(menu);
            e.limit_type_size();
        };
        let kids = cx.with_env(palette, |cx| cx.collect("palette", |cx| this.content.build(cx)));
        cx.push(EqualEl { height: 56.5 }, kids);
        return cx.scope("gap", |cx| super::popups::MenuGap().build(cx));
    }
    let look = |e: &mut crate::env::Env| {
        (e.label_style, e.button_style) = (LabelStyle::IconOnly, ButtonStyle::custom(|c| {
            let fill = if c.is_pressed { Color::SYSTEM_FILL } else { Color::CLEAR };
            c.label.frame(Frame::new().max_width(f64::INFINITY).height(32)).background(Capsule().fill(fill))
        }));
        (e.foreground, e.foreground_given) = (Some(Color::PRIMARY.into()), false);
        e.limit_type_size();
    };
    let kids = cx.with_env(look, |cx| cx.collect("group", |cx| this.content.build(cx)));
    let row = Node::new(cx.id.child("equal"), EqualEl { height: 32.0 }, kids);
    cx.push(TrackEl(Color::TERTIARY_SYSTEM_FILL.resolve(cx.env.look())), vec![row]);
});
struct TrackEl([f32; 4]);
impl Element for TrackEl {
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        cx.fill(Capsule().path(cx.bounds()), solid(self.0));
        n.paint_children(cx);
    }
}
/// Gives its children the same width.
struct EqualEl {
    height: f64,
}
impl EqualEl {
    fn cell(&self, n: &Node, width: Option<f64>, cx: &mut LayoutCx) -> f64 {
        let count = n.children.len().max(1) as f64;
        match width.filter(|w| w.is_finite()) {
            Some(w) => w / count,
            None => n.children.iter().map(|c| c.measure(Proposal::new(None, self.height), cx).width + 24.0).fold(44.0, f64::max),
        }
    }
}
impl Element for EqualEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        Size::new(self.cell(n, p.width, cx) * n.children.len() as f64, self.height)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let area = Size::new(self.cell(n, Some(size.width), cx), self.height);
        for (i, c) in n.children.iter_mut().enumerate() {
            let p = Proposal::exact(area);
            let s = c.measure(p, cx);
            c.place(Point::new(area.width * i as f64, 0.0) + Alignment::CENTER.offset(area, s).to_vec2(), p, cx);
        }
    }
    fn takes_any_number(&self) -> bool {
        true
    }
}

/// Says that there is nothing to show, and perhaps what to do about it.
#[derive(Clone)]
pub struct ContentUnavailableView {
    label: AnyView,
    description: Option<AnyView>,
    actions: Option<AnyView>,
}
/// In `ui!`: `ContentUnavailableView("No mail", systemImage: "tray", description: "New
/// messages show up here.")`.
#[allow(non_snake_case)]
pub fn ContentUnavailableView(title: impl Into<LocalizedStringResource>, icon: impl Into<Symbol>) -> ContentUnavailableView {
    ContentUnavailableView::label(Label(title.into(), icon))
}
impl ContentUnavailableView {
    /// With a label of any kind, usually a [`Label`]. In `ui!`:
    /// `ContentUnavailableView { Label("Offline", systemImage: "wifi") } actions: { Button("Try again") { .. } }`.
    pub fn label(label: impl View) -> Self {
        ContentUnavailableView { label: AnyView::new(label), description: None, actions: None }
    }
    /// For a search that found nothing.
    pub fn search(text: impl Into<String>) -> Self {
        let text = text.into();
        let title = if text.is_empty() {
            LocalizedStringResource("No Results")
        } else {
            LocalizedStringResource::interpolated("No Results for “{}”", vec![text.into()])
        };
        ContentUnavailableView(title, "magnifyingglass").description("Check the spelling or try a new search.")
    }
    /// What more there is to say.
    pub fn description(mut self, description: impl IntoLabel) -> Self {
        self.description = Some(AnyView::new(description.into_label()));
        self
    }
    /// Buttons below the text.
    pub fn actions(mut self, actions: impl View) -> Self {
        self.actions = Some(AnyView::new(actions));
        self
    }
}
primitive!([] ContentUnavailableView, |this, cx| {
    let style = LabelStyle::custom(|c| {
        let icon = c.icon.font(Font::system(48)).foreground_style(Color::GRAY).padding((Edge::BOTTOM, 14.0)).accessibility_hidden(true);
        VStack((icon, c.title)).spacing(4.0)
    });
    let label = this.label.label_style(style).font(Font::TITLE2.bold()).multiline_text_alignment(TextAlignment::Center);
    let about = this.description.map(|d| d.font(Font::SUBHEADLINE).colored(Color::SECONDARY).multiline_text_alignment(TextAlignment::Center));
    let actions = this.actions.map(|a| VStack(a).padding((Edge::TOP, 16.0)));
    let all = VStack((label, about, actions)).spacing(4.0).padding((Edge::HORIZONTAL, 32.0));
    all.frame(Frame::new().max_width(f64::INFINITY).max_height(f64::INFINITY)).build(cx);
});

// Gauges

/// The parts of a gauge a custom style arranges.
pub struct GaugeStyleConfiguration {
    /// From 0 to 1.
    pub value: f64,
    /// What it is about.
    pub label: AnyView,
    /// The value in words.
    pub current_value_label: Option<AnyView>,
    /// What is at the start.
    pub minimum_value_label: Option<AnyView>,
    /// What is at the end.
    pub maximum_value_label: Option<AnyView>,
}
/// How gauges look; set it with `.gauge_style(..)`.
#[derive(Clone, Default, PartialEq)]
pub enum GaugeStyle {
    #[default]
    Automatic,
    /// A thick bar with its labels around it.
    LinearCapacity,
    /// An open ring with a dot on it.
    AccessoryCircular,
    /// A ring that fills up.
    AccessoryCircularCapacity,
    /// A thin line with a dot on it.
    AccessoryLinear,
    AccessoryLinearCapacity,
    Custom(MakeBody<GaugeStyleConfiguration>),
}
impl GaugeStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const LINEAR_CAPACITY: Self = Self::LinearCapacity;
    pub const ACCESSORY_CIRCULAR: Self = Self::AccessoryCircular;
    pub const ACCESSORY_CIRCULAR_CAPACITY: Self = Self::AccessoryCircularCapacity;
    pub const ACCESSORY_LINEAR: Self = Self::AccessoryLinear;
    pub const ACCESSORY_LINEAR_CAPACITY: Self = Self::AccessoryLinearCapacity;
    /// A look of your own: `.gaugeStyle(::custom(|c| ..))`.
    pub fn custom<V: View>(make_body: impl Fn(GaugeStyleConfiguration) -> V + 'static) -> Self {
        Self::Custom(MakeBody::new(make_body))
    }
}

/// Shows where a value is within a range.
#[derive(Clone)]
pub struct Gauge {
    value: f64,
    label: AnyView,
    current: Option<AnyView>,
    ends: (Option<AnyView>, Option<AnyView>),
}
/// In `ui!`: `Gauge(value: self.speed.get(), in: 0.0..=200.0) { Text("Speed") }`.
#[allow(non_snake_case)]
pub fn Gauge<T: Number>(value: T, range: RangeInclusive<T>, label: impl IntoLabel) -> Gauge {
    let (low, high) = (range.start().to_f64(), range.end().to_f64());
    let value = if high > low { ((value.to_f64() - low) / (high - low)).clamp(0.0, 1.0) } else { 0.0 };
    Gauge { value, label: AnyView::new(label.into_label()), current: None, ends: (None, None) }
}
impl Gauge {
    /// The value in words, in the middle or beside the bar.
    pub fn current_value_label(mut self, label: impl IntoLabel) -> Self {
        self.current = Some(AnyView::new(label.into_label()));
        self
    }
    /// What is at the start of the range.
    pub fn minimum_value_label(mut self, label: impl IntoLabel) -> Self {
        self.ends.0 = Some(AnyView::new(label.into_label()));
        self
    }
    /// What is at the end of the range.
    pub fn maximum_value_label(mut self, label: impl IntoLabel) -> Self {
        self.ends.1 = Some(AnyView::new(label.into_label()));
        self
    }
}
// VoiceOver says the label and the value, and not what is at the ends.
primitive!([] Gauge, |this, cx| {
    let value = crate::format::percent(this.value, &cx.env.locale);
    GaugeParts(this).accessibility_element(AccessibilityChildBehavior::COMBINE).accessibility_value(value).build(cx);
});
#[derive(Clone)]
struct GaugeParts(Gauge);
primitive!([] GaugeParts, |this, cx| {
    let Gauge { value, label, current, ends } = this.0;
    let quiet = |v: Option<AnyView>| v.map(|v| AnyView::new(v.accessibility_hidden(true)));
    let ends = (quiet(ends.0), quiet(ends.1));
    let mark = |kind, tint: Color| GaugeMark { kind, value, color: tint };
    let accent = if cx.env.tinted { cx.env.tint } else { Color::PRIMARY };
    let semibold = |v: Option<AnyView>| v.map(|v| v.font(Font::HEADLINE));
    match cx.env.gauge_style.clone() {
        GaugeStyle::Custom(make) => {
            let parts = GaugeStyleConfiguration { value, label, current_value_label: current, minimum_value_label: ends.0, maximum_value_label: ends.1 };
            make.0(parts).build(cx);
        }
        GaugeStyle::Automatic | GaugeStyle::LinearCapacity => {
            let bar = HStack((ends.0, mark(Mark::Bar(16.0), cx.env.tint), ends.1)).spacing(8.0);
            VStack((label, bar, current)).build(cx);
        }
        GaugeStyle::AccessoryLinearCapacity => {
            // Looks like progress.
            let bar = HStack((ends.0, ProgressView(value).accessibility_hidden(true), ends.1)).spacing(8.0);
            let current = current.map(|c| c.font(Font::CAPTION).colored(Color::SECONDARY));
            VStack((label, bar, current)).alignment(HorizontalAlignment::LEADING).spacing(4.0).build(cx);
        }
        GaugeStyle::AccessoryLinear => {
            // The value is where the start would be, if that says nothing.
            let (shown, spoken) = if ends.0.is_some() { (ends.0, current) } else { (quiet(current.clone()), current) };
            let line = HStack((semibold(shown), mark(Mark::Line, accent), semibold(ends.1))).spacing(8.0);
            // Only the line counts for its height.
            line.overlay(ZStack((label, spoken)).element(Unseen)).frame(Frame::new().height(8)).build(cx);
        }
        style => {
            let open = style == GaugeStyle::AccessoryCircular;
            let number = current.map(|c| c.font(Font::system(24).weight(FontWeight::MEDIUM)).line_limit(1).offset(0, if open { -1 } else { 0 }));
            // The opening at the bottom has room for the label, or for both ends.
            let sweep = if ends.0.is_some() || ends.1.is_some() { 240.0 } else { 270.0 };
            let below = if ends.0.is_some() || ends.1.is_some() {
                AnyView::new(HStack((ends.0, Spacer().min_length(4), ends.1)).spacing(0.0).frame(Frame::new().width(36)))
            } else {
                AnyView::new(label.clone().accessibility_hidden(true))
            };
            let below = open.then(|| below.font(Font::system(11).weight(FontWeight::MEDIUM)).line_limit(1).offset(0, -2.33));
            let ring = mark(if open { Mark::OpenRing(sweep) } else { Mark::Ring }, accent);
            let ring = ring.overlay(ZStack(label).element(Unseen));
            ring.overlay(number).overlay_aligned(Alignment::BOTTOM, below).frame(Frame::new().width(58).height(58)).build(cx);
        }
    }
});
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Bar(f64),
    Line,
    Ring,
    /// How many degrees of it are there.
    OpenRing(f64),
}
#[derive(Clone)]
struct GaugeMark {
    kind: Mark,
    value: f64,
    color: Color,
}
primitive!([] GaugeMark, |this, cx| {
    let scheme = cx.env.look();
    let track = if matches!(this.kind, Mark::Bar(_)) { Color::TERTIARY_SYSTEM_FILL } else { this.color.opacity(0.35) };
    cx.push(GaugeEl { kind: this.kind, value: this.value, color: this.color.resolve(scheme), track: track.resolve(scheme) }, vec![]);
});
struct GaugeEl {
    kind: Mark,
    value: f64,
    color: [f32; 4],
    track: [f32; 4],
}
impl Element for GaugeEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let width = p.width.unwrap_or(200.0);
        match self.kind {
            Mark::Bar(height) => Size::new(width, height),
            Mark::Line => Size::new(width, 8.0),
            _ => Size::new(58.0, 58.0),
        }
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.push(self.value);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (size, value) = (cx.size, cx.data[0].clamp(0.0, 1.0));
        let capsule = |r: Rect| r.to_rounded_rect(r.height().min(r.width()) / 2.0).to_path(0.05);
        let line = |x0: f64, x1: f64, h: f64| Rect::new(x0, (size.height - h) / 2.0, x1, (size.height + h) / 2.0);
        match self.kind {
            Mark::Bar(h) => {
                cx.fill(capsule(line(0.0, size.width, h)), solid(self.track));
                if value > 0.0 {
                    let end = (size.width * value).max(h);
                    let (from, to) = if n.rtl { (size.width - end, size.width) } else { (0.0, end) };
                    cx.fill(capsule(line(from, to, h)), solid(self.color));
                }
            }
            Mark::Line => {
                // The line leaves a gap around the dot.
                let (h, gap) = (8.0, 8.0);
                let x = h / 2.0 + (size.width - h) * if n.rtl { 1.0 - value } else { value };
                let mut hole = cx.bounds().inflate(0.0, 4.0).to_path(0.1);
                hole.extend(kurbo::Circle::new((x, size.height / 2.0), gap).to_path(0.05).reverse_subpaths());
                cx.push_clip(hole);
                cx.fill(capsule(line(0.0, size.width, h)), solid(self.color));
                cx.pop();
                cx.fill(kurbo::Circle::new((x, size.height / 2.0), h / 2.0).to_path(0.05), solid(self.color));
            }
            Mark::Ring | Mark::OpenRing(_) => {
                let (width, center) = (5.5, Point::new(size.width / 2.0, size.height / 2.0));
                let radius = size.width.min(size.height) / 2.0 - width / 2.0;
                let arc = |from: f64, sweep: f64| {
                    let arc = kurbo::Arc::new(center, (radius, radius), from.to_radians(), sweep.to_radians(), 0.0).to_path(0.02);
                    let style = kurbo::Stroke::new(width).with_caps(kurbo::Cap::Round);
                    kurbo::stroke(arc.elements().iter().copied(), &style, &kurbo::StrokeOpts::default(), 0.02)
                };
                if self.kind == Mark::Ring {
                    cx.fill(arc(0.0, 360.0), solid(self.track));
                    return cx.fill(arc(-90.0, (360.0 * value).max(0.01)), solid(self.color));
                }
                let sweep = if let Mark::OpenRing(sweep) = self.kind { sweep } else { 360.0 };
                let start = 270.0 - sweep / 2.0;
                let at = (start + sweep * value).to_radians();
                let dot = center + Vec2::new(at.cos(), at.sin()) * radius;
                let mut hole = cx.bounds().inflate(4.0, 4.0).to_path(0.1);
                hole.extend(kurbo::Circle::new(dot, 5.2).to_path(0.05).reverse_subpaths());
                cx.push_clip(hole);
                cx.fill(arc(start, sweep), solid(self.color));
                cx.pop();
                cx.fill(kurbo::Circle::new(dot, width / 2.0).to_path(0.05), solid(self.color));
            }
        }
    }
}

// Links

/// Opens an address. Read it with `#[environment] open_url: OpenUrlAction` and
/// call `open_url.call("https://..")`, or handle addresses yourself with
/// `.environment(OpenUrlAction::new(|url| ..))`.
#[derive(Clone, Default)]
pub struct OpenUrlAction(Option<OpenUrl>);
type OpenUrl = Rc<dyn Fn(&str)>;
impl OpenUrlAction {
    /// Opens addresses in another way, for the views that get it with `.environment(..)`.
    pub fn new(open: impl Fn(&str) + 'static) -> Self {
        OpenUrlAction(Some(Rc::new(open)))
    }
    /// Opens an address.
    pub fn call(&self, url: impl AsRef<str>) {
        match &self.0 {
            Some(open) => open(url.as_ref()),
            None => platform::open_url(url.as_ref()),
        }
    }
}
impl PartialEq for OpenUrlAction {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        }
    }
}
/// Opens a web page, or the app that an address belongs to.
#[derive(Clone)]
pub struct Link<L> {
    label: L,
    destination: String,
}
/// Opens an address when tapped: `Link("Help", destination: "https://example.com")`.
#[allow(non_snake_case)]
pub fn Link(label: impl IntoLabel, destination: impl Into<String>) -> Link<impl View> {
    Link { label: label.into_label(), destination: destination.into() }
}
primitive!([L: View] Link<L>, |this, cx| {
    let (open, url) = (cx.env.open_url.clone().unwrap_or_default(), this.destination);
    let link = Button(this.label, move || open.call(&url)).accessibility_remove_traits(AccessibilityTraits::IS_BUTTON);
    link.accessibility_add_traits(AccessibilityTraits::IS_LINK).build(cx);
});
/// Shows the system's sheet for sharing text, an address, a file or a picture:
/// `ShareLink(item: "https://..")`, `ShareLink("Export", item: path)`,
/// `ShareLink(items: vec![first, second])` with images.
#[allow(non_snake_case)]
pub fn ShareLink(label: impl IntoLabel, items: impl platform::IntoShareItems) -> impl View {
    let items = items.into_items();
    Button(label.into_label_with("square.and.arrow.up"), move || platform::share(&items))
}
/// The label of a [`ShareLink`] that has none.
#[doc(hidden)]
#[allow(non_snake_case)]
pub fn ShareLabel() -> impl View {
    Label("Share…", "square.and.arrow.up")
}

// Colours

/// Picks a colour, from a grid or by its components.
#[derive(Clone)]
pub struct ColorPicker<L> {
    label: L,
    selection: Binding<Color>,
    opacity: bool,
}
/// In `ui!`: `ColorPicker("Colour", selection: $color)`.
#[allow(non_snake_case)]
pub fn ColorPicker(label: impl IntoLabel, selection: impl Into<Binding<Color>>) -> ColorPicker<impl View> {
    ColorPicker { label: label.into_label(), selection: selection.into(), opacity: true }
}
impl<L> ColorPicker<L> {
    /// Whether the colour can let something through.
    pub fn supports_opacity(mut self, supports: bool) -> Self {
        self.opacity = supports;
        self
    }
}
component!([L: View] ColorPicker<L>, |this, cx| {
    let open = cx.state(false);
    let color = this.selection.get();
    let (selection, opacity) = (this.selection, this.opacity);
    let well = Button(Well(color), move || open.set(true)).button_style(ButtonStyle::Plain);
    let name = platform::color_name(color.resolve(cx.env.look()));
    let well = well.sheet(open, move || ColorSheet { selection: selection.clone(), opacity }).accessibility_value(name);
    LabeledRow { overhang: 1.0, ..LabeledRow::new(this.label, well) }.build(cx);
});
/// A colour in a ring of all hues.
#[derive(Clone)]
struct Well(Color);
primitive!([] Well, |this, cx| {
    cx.push(WellEl(this.0.resolve(cx.env.look())), vec![]);
});
struct WellEl([f32; 4]);
impl Element for WellEl {
    fn measure(&self, _: &Node, _: Proposal, _: &mut LayoutCx) -> Size {
        Size::new(28.0, 28.0)
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let center = Point::new(14.0, 14.0);
        let hues: Vec<AlphaColor<Srgb>> = (0..=12).map(|i| AlphaColor::new(hsb(f64::from(i) / 12.0, 0.75, 1.0))).collect();
        let sweep = peniko::Gradient::new_sweep(center, 0.0, std::f32::consts::TAU).with_stops(&hues[..]);
        let ring = kurbo::Circle::new(center, 12.5).to_path(0.02);
        cx.stroke(ring, 3.0, peniko::Brush::Gradient(sweep));
        cx.fill(kurbo::Circle::new(center, 9.2).to_path(0.05), solid(self.0));
    }
    fn is_opaque(&self) -> bool {
        true
    }
}
fn hsb(hue: f64, saturation: f64, brightness: f64) -> [f32; 4] {
    let part = |n: f64| {
        let k = (n + hue * 6.0).rem_euclid(6.0);
        (brightness * (1.0 - saturation * k.min(4.0 - k).clamp(0.0, 1.0))) as f32
    };
    [part(5.0), part(3.0), part(1.0), 1.0]
}
#[derive(Clone)]
struct ColorSheet {
    selection: Binding<Color>,
    opacity: bool,
}
component!([] ColorSheet, |this, cx| {
    let tab = cx.state(0);
    let color = this.selection.get().resolve(cx.env.look());
    let part = |i: usize| {
        let (read, write) = (this.selection.clone(), this.selection.clone());
        let scheme = cx.env.look();
        let set = move |v: f64| {
            let mut c = write.get().resolve(scheme);
            c[i] = v as f32;
            write.set(Color::rgb(c[0], c[1], c[2]).opacity(f64::from(c[3])));
        };
        Slider(Binding::new(move || f64::from(read.get().resolve(scheme)[i]), set), 0.0..=1.0)
    };
    let line = |name: &'static str, i: usize| {
        let value = if i == 3 { format!("{:.0}%", color[i] * 100.0) } else { format!("{:.0}", color[i] * 255.0) };
        let title = Text(name).font(Font::FOOTNOTE.weight(FontWeight::SEMIBOLD)).foreground_style(Color::SECONDARY).accessibility_hidden(true);
        let number = Text(value).font(Font::BODY.monospaced_digit()).frame(Frame::new().min_width(56).alignment(Alignment::TRAILING)).accessibility_hidden(true);
        VStack((title, HStack((part(i).accessibility_label(name), number)).spacing(12.0))).alignment(HorizontalAlignment::LEADING).spacing(6.0)
    };
    let chosen = this.selection.clone();
    let alpha = f64::from(color[3]);
    let grid = (tab.get() == 0).then(|| ColorGrid { current: color, choose: Rc::new(move |c| chosen.set(c.opacity(alpha))) });
    let sliders = (tab.get() == 1).then(|| VStack((line("Red", 0), line("Green", 1), line("Blue", 2))).spacing(18.0));
    let content = VStack((
        Text("Colors").font(Font::HEADLINE).frame(Frame::new().min_height(44)).accessibility_add_traits(AccessibilityTraits::IS_HEADER),
        PickerOptions(tab, [(0, "Grid"), (1, "Sliders")]).picker_style(PickerStyle::Segmented),
        grid,
        sliders,
        this.opacity.then(|| line("Opacity", 3)),
        Spacer(),
    ));
    content.spacing(20.0).padding((Edge::HORIZONTAL, 20.0)).padding((Edge::TOP, 12.0)).presentation_detents(PresentationDetent::Height(520.0)).build(cx);
});
/// Greys in the first of ten rows, and twelve hues from dark to light below.
#[derive(Clone)]
struct ColorGrid {
    current: [f32; 4],
    choose: Rc<dyn Fn(Color)>,
}
fn grid_color(column: usize, row: usize) -> [f32; 4] {
    if row == 0 {
        let v = 1.0 - column as f32 / 11.0;
        return [v, v, v, 1.0];
    }
    let hue = (column as f64 / 12.0 + 0.53).fract();
    match row {
        1..=4 => hsb(hue, 1.0, 0.3 + 0.175 * row as f64),
        _ => hsb(hue, 1.0 - 0.17 * (row - 4) as f64, 1.0),
    }
}
primitive!([] ColorGrid, |this, cx| {
    cx.push(GridEl { current: this.current, choose: this.choose }, vec![]);
});
struct GridEl {
    current: [f32; 4],
    choose: Rc<dyn Fn(Color)>,
}
impl GridEl {
    fn is_current(&self, color: [f32; 4]) -> bool {
        color.iter().zip(&self.current).take(3).all(|(a, b)| (a - b).abs() < 0.004)
    }
}
impl Element for GridEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let width = p.width.filter(|w| w.is_finite()).unwrap_or(360.0);
        Size::new(width, width / 12.0 * 10.0)
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let side = cx.size.width / 12.0;
        cx.push_clip(super::shapes::smooth_rect(cx.bounds(), [10.0; 4]));
        let mut chosen = None;
        for row in 0..10 {
            for column in 0..12 {
                let r = Rect::from_origin_size((column as f64 * side, row as f64 * side), (side + 0.5, side + 0.5));
                let color = grid_color(column, row);
                cx.fill_rect(r, color);
                if self.is_current(color) {
                    chosen = Some(r);
                }
            }
        }
        cx.pop();
        if let Some(r) = chosen {
            cx.stroke(r.to_rounded_rect(3.0).to_path(0.05), 3.0, solid([1.0; 4]));
        }
    }
    fn is_opaque(&self) -> bool {
        true
    }
    /// An element for each colour.
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let side = cx.size.width / 12.0;
        let cells = (0..120).map(|i| {
            let (row, column) = (i / 12, i % 12);
            let color = grid_color(column, row);
            let mut e = cx.element_at(n.id.child(i), Rect::from_origin_size((column as f64 * side, row as f64 * side), (side, side)));
            e.label = platform::color_name(color);
            e.traits = AccessibilityTraits::IS_BUTTON;
            if self.is_current(color) {
                e.traits.insert(AccessibilityTraits::IS_SELECTED);
            }
            let choose = self.choose.clone();
            e.activate = Some(Rc::new(move || choose(Color::rgb(color[0], color[1], color[2]))));
            e
        });
        cells.collect::<Vec<_>>().into_iter().for_each(|e| cx.push(e));
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let (choose, side) = (self.choose.clone(), n.frame.width() / 12.0);
        let pick = Rc::new(move |p: Point| {
            let at = |v: f64, last: usize| (v / side).max(0.0).min(last as f64) as usize;
            let [r, g, b, _] = grid_color(at(p.x, 11), at(p.y, 9));
            choose(Color::rgb(r, g, b));
        });
        let (tap, drag) = (pick.clone(), pick);
        let drag = Drag {
            axis: None,
            min_distance: 1.0,
            leading_edge: None,
            accepts: None,
            in_window: false,
            changed: Rc::new(move |v| drag(v.location)),
            ended: Rc::new(|_| {}),
        };
        Some(Gesture { tap: Some(Rc::new(move |p| tap(p))), tap_count: 1, drag: Some(drag), ..Gesture::default() })
    }
}
