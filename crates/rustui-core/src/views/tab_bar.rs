//! The tabs of an iPad: a bar at the top of the screen, or a sidebar.

use super::tabs::TabItem;
use super::*;
use crate::accessibility::{AccessCx, AccessibilityTraits};
use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::scene::DrawOp;
use crate::style::*;
use crate::view::{AnyView, View, component, primitive};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Height of the bar, and of the pill in it that marks the selection.
pub(super) const TOP: f64 = 46.0;
const RIM: f64 = 4.0;
/// Space beside the title of a tab.
const BESIDE: f64 = 15.75;
pub(super) const SIDEBAR: f64 = 280.0;
const ROW: f64 = 48.0;

/// Groups tabs under a title in the sidebar of
/// `.tabViewStyle(.sidebarAdaptable)`. The bar at the top of an iPad shows the
/// group as one tab, and an iPhone shows all of them.
#[derive(Clone)]
pub struct TabSection<C> {
    title: LocalizedStringResource,
    content: C,
}
/// In `ui!`: `TabSection("Library") { Tab(..) { .. } .. }`.
#[allow(non_snake_case)]
pub fn TabSection<C: View>(title: impl Into<LocalizedStringResource>, content: C) -> TabSection<C> {
    TabSection { title: title.into(), content }
}
primitive!([C: View] TabSection<C>, rows |this, to| {
    this.content.rows(to);
}, |this, cx| {
    let title = this.title.plain(&cx.env.locale);
    cx.with_env(|e| e.tab_section = Some(title.into()), |cx| this.content.build(cx));
});

/// An entry of the bar: a tab, or all tabs of a section.
struct Entry {
    title: String,
    /// Shown instead of the title.
    icon: Option<Symbol>,
    badge: Option<String>,
    tabs: Vec<usize>,
}
fn entries(items: &[TabItem]) -> Vec<Entry> {
    let mut all: Vec<(Option<Rc<str>>, Entry)> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if let Some((Some(section), entry)) = all.last_mut()
            && item.section.as_ref() == Some(section)
        {
            entry.tabs.push(i);
            continue;
        }
        let title = item.section.as_deref().unwrap_or(&item.title).to_string();
        let badge = item.badge.clone().filter(|_| item.section.is_none());
        all.push((item.section.clone(), Entry { title, icon: item.searches.then(|| item.icon.clone()), badge, tabs: vec![i] }));
    }
    all.into_iter().map(|e| e.1).collect()
}

/// Builds the bar at the top. `toggle` shows the sidebar, if there is one.
pub(super) fn top_bar(items: &[TabItem], selected: usize, slide: Rc<Slide>, choose: Rc<dyn Fn(usize)>, toggle: Option<Rc<dyn Fn()>>, cx: &mut BuildCx) -> Node {
    let entries = entries(items);
    let at = entries.iter().position(|e| e.tabs.contains(&selected)).unwrap_or(0);
    slide.rest_at(at as f64);
    let first = toggle.is_some();
    let tint = cx.env.tint;
    let mut kids = cx.collect("toggle", |cx| {
        toggle.map(|t| sidebar_button("sidebar.leading", t)).build(cx);
    });
    for (key, color, weight) in [("titles", Color::PRIMARY, FontWeight::MEDIUM), ("selected titles", tint, FontWeight::SEMIBOLD)] {
        kids.append(&mut cx.with_env(Env::limit_type_size, |cx| {
            cx.collect(key, |cx| {
                for (i, e) in entries.iter().enumerate() {
                    let badge = e.badge.clone().map(|b| {
                        let text = Text(b.clone()).font(Font::system(12).weight(FontWeight::MEDIUM)).foreground_style(Color::WHITE).line_limit(1);
                        let text = text.padding((Edge::HORIZONTAL, 4.0)).frame(Frame::new().min_width(20.5).height(20.5));
                        text.background(Capsule().fill(Color::RED)).fixed_size().offset(12, -10).accessibility_label("").accessibility_value(b)
                    });
                    let label = match e.icon.clone() {
                        Some(icon) => AnyView::new(Image::symbol(icon).font(Font::system(17).weight(FontWeight::MEDIUM)).accessibility_label(e.title.clone())),
                        None => AnyView::new(Text(&e.title).font(Font::system(17).weight(weight)).line_limit(1)),
                    };
                    let label = label.foreground_style(color).overlay_aligned(Alignment::TOP_TRAILING, badge);
                    cx.scope(i, |cx| label.build(cx));
                }
            })
        }));
    }
    let tabs: Vec<Vec<usize>> = entries.iter().map(|e| e.tabs.clone()).collect();
    // A tab in a section stays the one it was.
    let tap = move |i: usize| {
        if let Some(tabs) = tabs.get(i) {
            choose(if tabs.contains(&selected) { selected } else { tabs[0] });
        }
    };
    let choice = Choice { count: entries.len(), choose: Rc::new(tap), tap: None };
    let look = Look::new(Glass::REGULAR, cx.env.look());
    Node::new(cx.id.child("top bar"), TopBarEl { choice, slide, look, first, cells: RefCell::default() }, kids)
}

/// Children: perhaps the button for the sidebar, then every title in its ordinary
/// colour, then as selected.
struct TopBarEl {
    choice: Choice,
    slide: Rc<Slide>,
    look: Look,
    first: bool,
    /// The start and the width of every tab.
    cells: RefCell<Vec<(f64, f64)>>,
}
impl TopBarEl {
    fn lead(&self) -> f64 {
        RIM + if self.first { 56.0 } else { 0.0 }
    }
    fn widths(&self, n: &Node, cx: &mut LayoutCx) -> Vec<f64> {
        let first = usize::from(self.first);
        n.children[first..first + self.choice.count].iter().map(|c| (c.measure(Proposal::UNSPECIFIED, cx).width + 2.0 * BESIDE).ceil()).collect()
    }
    /// The place of the marker between two tabs.
    fn pill(&self, at: f64) -> Rect {
        let cells = self.cells.borrow();
        let last = cells.len().saturating_sub(1);
        let (i, share) = ((at.max(0.0) as usize).min(last), at - at.floor());
        let Some((a, b)) = cells.get(i).zip(cells.get((i + 1).min(last))) else { return Rect::ZERO };
        let mix = |a: f64, b: f64| a + (b - a) * share;
        Rect::from_origin_size((mix(a.0, b.0), RIM), (mix(a.1, b.1), TOP - 2.0 * RIM))
    }
}
impl Element for TopBarEl {
    fn measure(&self, n: &Node, _: Proposal, cx: &mut LayoutCx) -> Size {
        Size::new(self.lead() + self.widths(n, cx).iter().sum::<f64>() + RIM, TOP)
    }
    fn place(&self, n: &mut Node, _: Size, _: Proposal, cx: &mut LayoutCx) {
        let mut x = self.lead();
        let mut cells = Vec::new();
        for w in self.widths(n, cx) {
            cells.push((x, w));
            x += w;
        }
        let first = usize::from(self.first);
        for (i, c) in n.children.iter_mut().enumerate() {
            let s = c.measure(Proposal::UNSPECIFIED, cx);
            let middle = if i < first { self.lead() / 2.0 } else { cells.get((i - first) % self.choice.count.max(1)).map_or(0.0, |c| c.0 + c.1 / 2.0) };
            c.place(Point::new(middle - s.width / 2.0, (TOP - s.height) / 2.0), Proposal::UNSPECIFIED, cx);
        }
        self.cells.replace(cells);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (at, lift) = self.slide.step(cx);
        let width = cx.size.width;
        let turn = |r: Rect| if n.rtl { Rect::new(width - r.x1, r.y0, width - r.x0, r.y1) } else { r };
        let pill = turn(self.pill(at));
        let give = self.slide.give(cx, pill.width(), pill.height(), self.look.still);
        let mark = Some((pill, 1.0 - lift.clamp(0.0, 1.0) as f32));
        cx.glass(Look { light: 0.06 * lift as f32, mark, ..self.look }, cx.bounds(), TOP / 2.0, None);
        let (toggle, titles) = n.children.split_at(usize::from(self.first));
        toggle.iter().for_each(|c| c.paint(cx));
        let (plain, chosen) = titles.split_at(self.choice.count);
        labels(cx, pill, (Vec2::new(8.0, 6.0) + give) * lift, lift, 0.2, plain, chosen);
    }
    fn child_takes_hits(&self, _: &Node, index: usize) -> bool {
        index < usize::from(self.first)
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut bar = cx.element(n);
        bar.container = Some(crate::accessibility::ContainerKind::Group);
        bar.traits = AccessibilityTraits::IS_TAB_BAR;
        let selected = Some(self.slide.target().round() as usize);
        let width = cx.size.width;
        let cell = |i: usize| {
            let r = self.pill(i as f64);
            if n.rtl { Rect::new(width - r.x1, r.y0, width - r.x0, r.y1) } else { r }
        };
        bar.children = cx.collect(|cx| {
            let first = usize::from(self.first);
            n.access_some(0..first, cx);
            self.choice.access(n, first, selected, AccessibilityTraits::default(), cell, cx);
        });
        cx.push(bar);
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let centers: Vec<f64> = self.cells.borrow().iter().map(|c| c.0 + c.1 / 2.0).collect();
        let (rtl, width) = (n.rtl, n.frame.width());
        // Between the middles of two tabs is between their numbers.
        let position = move |x: f64| {
            let x = if rtl { width - x } else { x };
            match centers.iter().position(|c| *c > x) {
                Some(0) => 0.0,
                None => centers.len() as f64 - 1.0,
                Some(i) => i as f64 - (centers[i] - x) / (centers[i] - centers[i - 1]),
            }
        };
        Some(self.choice.gesture(&self.slide, true, position))
    }
    fn is_opaque(&self) -> bool {
        true
    }
}

/// Between the bar beside the page and the edges of the screen.
pub(super) const SIDE_RIM: f64 = 24.0;
/// Its width, the distance of its tabs, and the size of the marker.
const SIDE_WIDTH: f64 = 48.0;
const SIDE_STEP: f64 = 50.0;
const SIDE_PILL: Size = Size::new(44.0, 58.0);

/// The icons of the tabs below each other, beside the page.
pub(super) fn side_bar(items: &[TabItem], selected: usize, slide: Rc<Slide>, choose: Rc<dyn Fn(usize)>, cx: &mut BuildCx) -> Node {
    slide.rest_at(selected as f64);
    let tint = cx.env.tint;
    let mut kids = Vec::new();
    for (key, color) in [("icons", Color::PRIMARY), ("selected icons", tint)] {
        kids.append(&mut cx.collect(key, |cx| {
            for (i, item) in items.iter().enumerate() {
                let badge = item.badge.clone().map(|b| {
                    let text = Text(b.clone()).font(Font::system(12).weight(FontWeight::MEDIUM)).foreground_style(Color::WHITE).line_limit(1);
                    let text = text.padding((Edge::HORIZONTAL, 4.0)).frame(Frame::new().min_width(20.33).height(20.33));
                    text.background(Capsule().fill(Color::RED)).fixed_size().offset(12, -10).accessibility_label("").accessibility_value(b)
                });
                let icon = Image::symbol(super::image::filled(&item.icon)).font(Font::system(20)).accessibility_label(item.title.clone());
                cx.scope(i, |cx| icon.foreground_style(color).overlay_aligned(Alignment::TOP_TRAILING, badge).build(cx));
            }
        }));
    }
    let choice = Choice { count: items.len(), choose, tap: None };
    Node::new(cx.id.child("side bar"), SideBarEl { choice, slide, look: Look::new(Glass::REGULAR, cx.env.look()) }, kids)
}
/// Children: every icon in its ordinary colour, then as selected.
struct SideBarEl {
    choice: Choice,
    slide: Rc<Slide>,
    look: Look,
}
impl SideBarEl {
    fn pill(&self, at: f64) -> Rect {
        let rim = (SIDE_WIDTH - SIDE_PILL.width) / 2.0;
        Rect::from_origin_size((rim, rim + SIDE_STEP * at), SIDE_PILL)
    }
}
impl Element for SideBarEl {
    fn measure(&self, _: &Node, _: Proposal, _: &mut LayoutCx) -> Size {
        Size::new(SIDE_WIDTH, SIDE_STEP * self.choice.count as f64 + 12.0)
    }
    fn place(&self, n: &mut Node, _: Size, _: Proposal, cx: &mut LayoutCx) {
        for (i, c) in n.children.iter_mut().enumerate() {
            let s = c.measure(Proposal::UNSPECIFIED, cx);
            let middle = self.pill((i % self.choice.count.max(1)) as f64).center();
            c.place(middle - s.to_vec2() / 2.0, Proposal::UNSPECIFIED, cx);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (at, lift) = self.slide.step(cx);
        let pill = self.pill(at);
        let give = self.slide.give(cx, SIDE_STEP, pill.width(), self.look.still);
        let mark = Some((pill, 1.0 - lift.clamp(0.0, 1.0) as f32));
        cx.glass(Look { light: 0.06 * lift as f32, mark, ..self.look }, cx.bounds(), SIDE_WIDTH / 2.0, None);
        let (plain, chosen) = n.children.split_at(self.choice.count);
        // It gives the other way, as it moves up and down.
        labels(cx, pill, (Vec2::new(6.0, 8.0) + Vec2::new(give.y, give.x)) * lift, lift, 0.2, plain, chosen);
    }
    fn child_takes_hits(&self, _: &Node, _: usize) -> bool {
        false
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut bar = cx.element(n);
        bar.container = Some(crate::accessibility::ContainerKind::Group);
        bar.traits = AccessibilityTraits::IS_TAB_BAR;
        let selected = Some(self.slide.target().round() as usize);
        // Cells that do not overlap, unlike the marker.
        let cell = |i: usize| Rect::from_origin_size((0.0, 6.0 + SIDE_STEP * i as f64), (SIDE_WIDTH, SIDE_STEP));
        bar.children = cx.collect(|cx| self.choice.access(n, 0, selected, AccessibilityTraits::default(), cell, cx));
        cx.push(bar);
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        Some(self.choice.gesture_along(Axis::Vertical, &self.slide, true, |y| (y - 6.0) / SIDE_STEP - 0.5))
    }
    fn is_opaque(&self) -> bool {
        true
    }
}

/// Shows or hides the sidebar of tabs.
fn sidebar_button(icon: &'static str, toggle: Rc<dyn Fn()>) -> impl View {
    let icon = Image::system(icon).font(Font::system(18)).foreground_style(Color::PRIMARY);
    let button = Button(icon.frame(Frame::new().width(44).height(44)), move || toggle()).button_style(ButtonStyle::custom(|c| c.label));
    button.accessibility_identifier("ToggleSidebar")
}

/// The tabs one below the other on a pane at the side.
#[derive(Clone)]
pub(super) struct TabSidebar {
    pub items: Rc<Vec<TabItem>>,
    pub selected: usize,
    pub choose: Rc<dyn Fn(usize)>,
    pub toggle: Rc<dyn Fn()>,
}
component!([] TabSidebar, |this, cx| {
    let mut rows: Vec<AnyView> = Vec::new();
    let mut section: Option<Rc<str>> = None;
    let closed = cx.state(Vec::<Rc<str>>::new());
    let tint = cx.env.tint;
    for (i, item) in this.items.iter().enumerate() {
        if item.section != section {
            section.clone_from(&item.section);
            if let Some(title) = section.clone() {
                let is_closed = closed.with(|c| c.contains(&title));
                let arrow = Image::system(if is_closed { "chevron.forward" } else { "chevron.down" }).font(Font::system(13).weight(FontWeight::SEMIBOLD));
                let label = HStack((Text(title.to_string()).font_weight(FontWeight::MEDIUM), Spacer(), arrow)).foreground_style(Color::SECONDARY);
                let label = label.padding(EdgeInsets(10, 16, 0, 16)).frame(Frame::new().height(ROW + 10.0));
                let toggle = move || {
                    let title = title.clone();
                    crate::state::with_animation(crate::animation::Animation::DEFAULT, || {
                        closed.update(|c| if c.contains(&title) { c.retain(|t| *t != title) } else { c.push(title) });
                    });
                };
                rows.push(AnyView::new(Button(label, toggle).button_style(ButtonStyle::custom(|c| c.label)).accessibility_add_traits(AccessibilityTraits::IS_HEADER)));
            }
        }
        if item.section.as_ref().is_some_and(|s| closed.with(|c| c.contains(s))) {
            continue;
        }
        let on = i == this.selected;
        let icon = Image::symbol(item.icon.clone()).font(Font::system(19)).foreground_style(tint);
        let title = Text(&item.title).font_weight(if on { FontWeight::MEDIUM } else { FontWeight::REGULAR }).line_limit(1);
        let badge = item.badge.clone().map(|b| Text(b).foreground_style(Color::SECONDARY));
        let label = HStack((icon.frame(Frame::new().width(28)), title, Spacer(), badge)).spacing(10.0).padding((Edge::HORIZONTAL, 16.0));
        let fill = if on { Color::light_dark(Color::BLACK.opacity(0.085), Color::WHITE.opacity(0.13)) } else { Color::CLEAR };
        let label = label.frame(Frame::new().max_width(f64::INFINITY).height(ROW)).background(Capsule().fill(fill));
        let choose = this.choose.clone();
        let button = Button(label, move || choose(i)).button_style(ButtonStyle::custom(|c| c.label));
        rows.push(if on { AnyView::new(button.accessibility_add_traits(AccessibilityTraits::IS_SELECTED)) } else { AnyView::new(button) });
    }
    let toggle = this.toggle;
    let icon = Image::system("rectangle.topthird.inset").font(Font::system(20)).foreground_style(Color::PRIMARY);
    let label = icon.frame(Frame::new().width(44).height(44)).glass_effect(Glass::REGULAR.interactive(), Circle());
    let button = Button(label, move || toggle()).button_style(ButtonStyle::custom(|c| c.label)).accessibility_identifier("ToggleSidebar");
    let bar = HStack((Spacer(), button)).padding((Edge::TRAILING, 10.0));
    let list = ScrollView(VStack(rows).spacing(0.0).padding((Edge::LEADING, 20.0)).padding((Edge::TRAILING, 16.0)));
    let list = list.content_margins(EdgeInsets(53, 0, 20, 0));
    let all = ZStack((list, bar)).alignment(Alignment::TOP);
    let kids = cx.collect("rows", |cx| all.build(cx));
    let look = cx.env.look();
    cx.push(PaneEl { frost: super::shapes::sidebar_frost(look), bleed: Cell::new(Insets::ZERO) }, kids);
});
/// The pane that a sidebar is on, from the top of the screen to the bottom.
struct PaneEl {
    frost: crate::scene::Frost,
    bleed: Cell<Insets>,
}
impl Element for PaneEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let o = cx.overflow(size, Edge::ALL);
        self.bleed.set(if cx.rtl { Insets { x0: 0.0, x1: o.x0, ..o } } else { Insets { x1: 0.0, ..o } });
        n.children.iter_mut().for_each(|c| c.place(Point::ZERO, Proposal::exact(size), cx));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (o, size) = (self.bleed.get(), cx.size);
        let area = Rect::new(-o.x0, -o.y0, size.width + o.x1, size.height + o.y1);
        cx.scene.ops.push(DrawOp::Material { path: area.to_path(0.1), material: self.frost, transform: cx.transform });
        n.paint_children(cx);
    }
    fn is_opaque(&self) -> bool {
        true
    }
}
