//! A tab bar floating over the screens it switches between.

use super::tab_bar::SIDEBAR;
use super::*;
use crate::accessibility::{AccessCx, AccessibilityAdjustmentDirection, AccessibilityTraits, combine};
use crate::animation::Animation;
use crate::element::*;
use crate::env::{Env, UserInterfaceSizeClass};
use crate::geometry::*;
use crate::resource::{Locale, LocalizedStringResource, spoken};
use crate::state::{Binding, Scope, with_animation};
use crate::style::*;
use crate::view::{AnyView, View, component, primitive};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

const BAR: f64 = 62.0;
/// Space between the bar and the edges of the screen.
const MARGIN: f64 = 21.0;
/// Space between the bar's edge and the pill that marks the selection.
const RIM: f64 = 4.0;

/// The bar's height once it has folded, and its space to the screen's edges.
const FOLDED: f64 = 48.0;
const FOLDED_MARGIN: f64 = 28.0;
/// Space between a folded bar and what is beside it.
const BESIDE: f64 = 14.0;
/// Space between the bar and the accessory above it.
const ABOVE: f64 = 8.0;
/// The most width of an accessory at the bottom of an iPad.
const ACCESSORY: f64 = 500.0;
const FOLD: Animation = Animation::spring(0.42, 0.86);

/// Collected from `.tab_item(..)` and [`Tab`]s.
#[derive(Clone, Hash)]
pub(crate) struct TabItem {
    pub title: String,
    pub icon: Symbol,
    pub searches: bool,
    pub badge: Option<String>,
    /// The title of the group it is in.
    pub section: Option<Rc<str>>,
}
/// What is showing in the current tab, for a second tap on it.
#[derive(Default)]
pub(crate) struct TabTop {
    pub scroll: RefCell<Weak<super::scroll::ScrollState>>,
    pub pages: RefCell<Weak<super::navigation::Controller>>,
}
impl TabTop {
    /// Goes back to the first page, or else to the top of the content.
    fn go_to_start(&self) {
        let pages = self.pages.borrow().upgrade();
        match pages.filter(|p| !p.is_empty()) {
            Some(p) => p.pop_to(0),
            None => self.scroll.borrow().upgrade().into_iter().for_each(|s| s.scroll_to_top()),
        }
    }
}
/// What the tabs say about themselves: their items, then who wants the bar hidden
/// or not and how many pages there are, each with the number of items by then.
#[derive(Clone, Default)]
#[allow(clippy::type_complexity)]
pub(crate) struct TabItems(pub Rc<RefCell<Vec<TabItem>>>, pub Rc<RefCell<Vec<(usize, usize, bool)>>>, pub Rc<RefCell<Vec<(usize, usize)>>>);
impl TabItems {
    /// Whether the page that a tab shows wants no bar.
    fn hides_bar(&self, tab: usize) -> bool {
        let depth = self.2.borrow().iter().rev().find(|d| d.0 == tab + 1).map_or(0, |d| d.1);
        self.1.borrow().iter().rev().find(|(t, d, _)| *t == tab + 1 && *d == depth).is_some_and(|b| b.2)
    }
}

/// One screen of a [`struct@TabView`], with its place in the bar.
#[derive(Clone)]
pub struct Tab<C> {
    title: LocalizedStringResource,
    icon: Symbol,
    searches: bool,
    badge: Option<LocalizedStringResource>,
    value: Option<Value>,
    content: C,
}
/// In `ui!`: `Tab("Home", systemImage: "house", value: Place::Home) { HomePage() }`.
#[allow(non_snake_case)]
pub fn Tab<C: View>(title: impl Into<LocalizedStringResource>, icon: impl Into<Symbol>, content: C) -> Tab<C> {
    Tab { title: title.into(), icon: icon.into(), searches: false, badge: None, value: None, content }
}
impl<C> Tab<C> {
    /// What the selection of the [`struct@TabView`] is while this tab is showing.
    pub fn value<T: 'static>(mut self, value: T) -> Self {
        self.value = Some(Rc::new(value));
        self
    }
    /// Makes this the search tab, which keeps a button of its own when the
    /// bar folds.
    pub fn searches(mut self) -> Self {
        self.searches = true;
        self
    }
    /// Shows a number or a word on the tab's icon.
    pub fn badge(mut self, badge: impl IntoBadge) -> Self {
        self.badge = badge.into_badge();
        self
    }
}
primitive!([C: View] Tab<C>, rows |this, to| {
    match this.value.clone() {
        Some(value) => to.with_tag(Some(value), |to| to.one(this)),
        None => to.one(this),
    }
}, |this, cx| {
    let title = this.title.plain(&cx.env.locale);
    let badge = this.badge.map(|b| b.plain(&cx.env.locale));
    let section = cx.env.tab_section.clone();
    cx.tell_tab(TabItem { title, icon: this.icon, searches: this.searches, badge, section });
    // Shown as one view, however many the content has.
    VStack(this.content).build(cx);
});

/// When a tab bar folds into a small button to make room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabBarMinimizeBehavior {
    #[default]
    Never,
    OnScrollDown,
}
impl TabBarMinimizeBehavior {
    pub const NEVER: Self = Self::Never;
    pub const ON_SCROLL_DOWN: Self = Self::OnScrollDown;
}

/// How a tab view switches between its children; set it with
/// `.tab_view_style(..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabViewStyle {
    #[default]
    Automatic,
    /// By swiping, with a dot for every page.
    Page,
    /// A sidebar on iPads, which can turn into a bar at the top and back.
    SidebarAdaptable,
}
impl TabViewStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const PAGE: Self = Self::Page;
    pub const SIDEBAR_ADAPTABLE: Self = Self::SidebarAdaptable;
}

/// Folds a tab bar as the content scrolls down, and unfolds it when that is
/// back at the top. Going to another page changes nothing.
pub(crate) struct Folding {
    folded: Binding<bool>,
    /// The tab to return to from the search tab.
    home: Cell<usize>,
}
impl Folding {
    /// Tells that a view scrolled. `down` is how far it has gone down without
    /// turning back.
    pub fn scrolled(&self, from: f64, to: f64, down: &Cell<f64>) {
        down.set(if to > from { down.get() + to - from } else { 0.0 });
        if to <= 0.0 {
            self.fold(false);
        } else if down.get() > 64.0 {
            down.set(0.0);
            self.fold(true);
        }
    }
    fn fold(&self, folded: bool) {
        if self.folded.get() != folded {
            with_animation(FOLD, || self.folded.set(folded));
        }
    }
}

/// Switches between its children, each of which is a [`struct@Tab`] or has a
/// `.tab_item(..)`.
///
/// Every tab keeps its state while another one is showing.
#[derive(Clone)]
pub struct TabView<C> {
    content: C,
    selection: Option<Selection>,
    minimize: TabBarMinimizeBehavior,
    accessory: Option<AnyView>,
}
/// In `ui!`: `TabView(selection: $place) { .. }`.
#[allow(non_snake_case)]
pub fn TabView<C: View>(content: C) -> TabView<C> {
    TabView { content, selection: None, minimize: TabBarMinimizeBehavior::Never, accessory: None }
}
impl<C> TabView<C> {
    /// Connects the visible tab to a value: the one of its `Tab(.., value: ..)`
    /// or `.tag(..)`, or for a `usize` its number if tabs have no values.
    pub fn selection<T: PartialEq + Clone + 'static>(mut self, selection: impl Into<Binding<T>>) -> Self {
        let selection = selection.into();
        let read = selection.clone();
        self.selection = Some(Selection {
            find: Rc::new(move |values| {
                let now = read.get();
                if values.0.iter().all(Option::is_none) {
                    return number(&now);
                }
                values.0.iter().position(|v| v.as_ref().and_then(|v| v.downcast_ref::<T>()) == Some(&now))
            }),
            choose: Rc::new(move |i, values| {
                let value = match values.0.get(i).cloned().flatten() {
                    Some(value) => value.downcast_ref::<T>().cloned(),
                    None => numbered(i),
                };
                value.into_iter().for_each(|v| selection.set(v));
            }),
        });
        self
    }
    /// Whether the bar folds while scrolling down.
    pub fn tab_bar_minimize_behavior(mut self, behavior: TabBarMinimizeBehavior) -> Self {
        self.minimize = behavior;
        self
    }
    /// Shows `accessory` on glass above the bar, and beside it once folded.
    pub fn tab_view_bottom_accessory(mut self, accessory: impl View) -> Self {
        self.accessory = Some(AnyView::new(accessory));
        self
    }
    /// The same, only while `is_enabled` is true.
    pub fn tab_view_bottom_accessory_if(self, is_enabled: bool, accessory: impl View) -> Self {
        if is_enabled { self.tab_view_bottom_accessory(accessory) } else { self }
    }
}
/// Tabs without values go by their number, whatever its type.
fn number(value: &dyn Any) -> Option<usize> {
    macro_rules! among {
        ($($ty:ty),*) => { None$(.or_else(|| value.downcast_ref::<$ty>().and_then(|n| usize::try_from(*n).ok())))* };
    }
    among!(usize, i32, i64, u32, u64, isize, u8)
}
fn numbered<T: Clone + 'static>(i: usize) -> Option<T> {
    macro_rules! among {
        ($($ty:ty),*) => { None$(.or_else(|| (&<$ty>::try_from(i).ok()? as &dyn Any).downcast_ref::<T>().cloned()))* };
    }
    among!(usize, i32, i64, u32, u64, isize, u8)
}
/// The values of the tabs, where they have one.
struct Values(Vec<Option<Value>>);
type Value = Rc<dyn Any>;
type Find = dyn Fn(&Values) -> Option<usize>;
type Choose = dyn Fn(usize, &Values);
/// A value of any type that says which tab is showing.
#[derive(Clone)]
struct Selection {
    find: Rc<Find>,
    choose: Rc<Choose>,
}
impl Selection {
    /// By number.
    fn among(self, tabs: impl View, cx: &BuildCx) -> Binding<usize> {
        let mut rows = Rows::new(cx, false);
        rows.expands = true;
        tabs.rows(&mut rows);
        let values = Rc::new(Values(rows.into_options().into_iter().map(|(tag, _)| tag).collect()));
        let (all, Selection { find, choose }) = (values.clone(), self);
        Binding::new(move || find(&values).unwrap_or(0), move |i| choose(i, &all))
    }
}
component!([C: View] TabView<C>, |this, cx| {
    let own = cx.state(0usize);
    let selection = this.selection.map(|s| s.among(this.content.clone(), cx));
    if cx.env.tab_view_style == TabViewStyle::Page {
        let kids = cx.collect("pages", |cx| this.content.build(cx));
        let selection = selection.unwrap_or_else(|| own.binding());
        let state = (*cx.local(|| Rc::new(Pages::default()))).clone();
        let selected = selection.get();
        return cx.push(PagesEl { state, selected, selection, locale: cx.env.locale.clone() }, kids);
    }
    let folded = cx.scope("folded", |cx| cx.state(false));
    let selection = selection.unwrap_or_else(|| own.binding());
    let items = (*cx.local(TabItems::default)).clone();
    let sink = items.clone();
    let folding = (*cx.local(|| Rc::new(Folding { folded: folded.binding(), home: Cell::new(0) }))).clone();
    // iPads have the tabs at the top or at the side, where there is room.
    let up = cx.env.pad && cx.env.room.horizontal == UserInterfaceSizeClass::Regular;
    // A folding iPhone has them beside the page.
    let beside = !up && cx.env.side_bars.is_some() && !cx.env.in_sheet;
    let adapts = up && cx.env.tab_view_style == TabViewStyle::SidebarAdaptable;
    let asked = cx.scope("sidebar", |cx| cx.state(None::<bool>));
    let wide = (*cx.local(|| Rc::new(Cell::new(true)))).clone();
    let side = adapts && asked.get().unwrap_or(wide.get());
    // VoiceOver has to find every tab.
    let minimizes = !up && !beside && this.minimize == TabBarMinimizeBehavior::OnScrollDown && !cx.env.settings.voice_over;
    let folds = minimizes.then(|| folding.clone());
    let top = (*cx.local(|| Rc::new(TabTop::default()))).clone();
    // Known once the tabs are built, which depend on it a little.
    let hidden = cx.local(|| Cell::new(false));
    let shows_bar = !hidden.get();
    items.1.take();
    items.2.take();
    let mut kids = cx.with_env(
        |e| {
            (e.tab_items, e.nav, e.folding, e.in_tabs, e.tab_top) = (Some(sink), None, folds, shows_bar && !up && !beside, Some(top.clone()));
            e.tab_bar_above = up && !side && shows_bar;
        },
        |cx| cx.collect("tabs", |cx| this.content.build(cx)),
    );
    let count = kids.len();
    let selected = selection.get().min(count.saturating_sub(1));
    if hidden.replace(items.hides_bar(selected)) == shows_bar {
        cx.store.scope(cx.id).refresh();
    }
    let hidden = hidden.get();
    let items = items.0.take();
    let slide = (*cx.local(|| Rc::new(Slide::default()))).clone();
    slide.rest_at(selected as f64);
    let tint = cx.env.tint;
    let mut items_of = |key: &str, selected: bool, titled: bool| {
        cx.collect(key, |cx| {
            for (i, item) in items.iter().enumerate() {
                let (color, weight) = if selected { (tint, FontWeight::SEMIBOLD) } else { (Color::PRIMARY, FontWeight::MEDIUM) };
                let title = titled.then(|| Text(&item.title).font(Font::system(10).weight(weight)).line_limit(1));
                let icon = tab_icon(item);
                let label = VStack((icon, title)).spacing(1.0).foreground_style(color);
                cx.scope(i, |cx| label.build(cx));
            }
        })
    };
    // Each item exists in both colours, and once more without its title for
    // when the bar is folded.
    let mut labels = items_of("items", false, true);
    labels.append(&mut items_of("selected items", true, true));
    labels.append(&mut items_of("icons", false, false));
    labels.append(&mut items_of("selected icons", true, false));
    let is_folded = folded.get() && minimizes;
    let accessory = this.accessory.map(|a| {
        let bar = a.frame(Frame::new().max_width(f64::INFINITY).height(FOLDED)).glass_effect(Glass::REGULAR, Capsule());
        cx.with_env(Env::limit_type_size, |cx| cx.collect("accessory", |cx| super::VStack(bar).build(cx)))
    });
    let choice = Choice::binding(count, selection.clone());
    let search = items.iter().position(|i| i.searches);
    if search != Some(selected) {
        folding.home.set(selected);
    }
    let start = top.clone();
    let tap = move |i: usize| if selection.get() == i { start.go_to_start() } else { selection.set(i) };
    let bar = BarEl {
        choice: Choice { tap: Some(Rc::new(tap)), ..choice },
        slide,
        look: Look::new(Glass::REGULAR, cx.env.look()),
        search,
        folded: is_folded,
        hidden,
        folding,
        wide: count > 3 || search.is_some() || accessory.is_some(),
        screen: Cell::new(0.0),
    };
    if up {
        let show = move |on: bool| Rc::new(move || with_animation(FOLD, || asked.set(Some(on)))) as Rc<dyn Fn()>;
        let choose = bar.choice.tap.clone().unwrap_or(bar.choice.choose.clone());
        let titles = (*cx.scope("titles", |cx| cx.local(|| Rc::new(Slide::default())))).clone();
        kids.push(super::tab_bar::top_bar(&items, selected, titles, choose.clone(), adapts.then(|| show(true)), cx));
        if adapts {
            let pane = super::tab_bar::TabSidebar { items: Rc::new(items), selected, choose, toggle: show(false) };
            kids.append(&mut cx.collect("pane", |cx| pane.build(cx)));
        }
    } else if beside {
        let choose = bar.choice.tap.clone().unwrap_or(bar.choice.choose.clone());
        kids.push(super::tab_bar::side_bar(&items, selected, bar.slide.clone(), choose, cx));
    } else {
        kids.push(Node::new(cx.id.child("bar"), bar, labels));
    }
    kids.extend(accessory.into_iter().flatten());
    let owner = cx.store.scope(cx.id);
    cx.push(TabEl { count, selected, search, folded: is_folded, hidden, top, up, beside, adapts, side, wide, owner }, kids);
});

/// How far pages have been swiped.
#[derive(Default)]
struct Pages {
    scroll: Rc<super::scroll::ScrollState>,
    /// The page that was selected when it was painted last.
    shown: Cell<Option<usize>>,
    /// A finger turned pages, and the selection is still to be told.
    turned: Cell<bool>,
}
struct PagesEl {
    state: Rc<Pages>,
    selected: usize,
    selection: Binding<usize>,
    locale: Locale,
}
impl PagesEl {
    /// How far the pages are moved. They go to the left, or in some languages to
    /// the right.
    fn shift(&self, n: &Node) -> Affine {
        let offset = self.state.scroll.offset.get();
        Affine::translate((if n.rtl { offset } else { -offset }, 0.0))
    }
}
impl Element for PagesEl {
    /// The page that is showing, and the dots, which turn pages.
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let count = n.children.len();
        if count == 0 {
            return;
        }
        let selected = self.selected.min(count - 1);
        n.access_some([selected], cx);
        let size = cx.size;
        let mut e = cx.element_at(n.id.child("dots"), Rect::new(0.0, size.height - 40.0, size.width, size.height - 10.0));
        e.value = spoken("Page {0} of {1}", &self.locale, &[&(selected + 1).to_string(), &count.to_string()]);
        e.traits = AccessibilityTraits::UPDATES_FREQUENTLY;
        let selection = self.selection.clone();
        e.adjust = Some(Rc::new(move |direction| match direction {
            AccessibilityAdjustmentDirection::Increment if selected + 1 < count => selection.set(selected + 1),
            AccessibilityAdjustmentDirection::Decrement if selected > 0 => selection.set(selected - 1),
            _ => {}
        }));
        cx.push(e);
    }
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let scroll = &self.state.scroll;
        if scroll.viewport.replace(size.width) != size.width {
            // Shows the same page at the new width.
            self.state.shown.set(None);
        }
        scroll.max.set(size.width * n.children.len().saturating_sub(1) as f64);
        let p = Proposal::exact(size);
        for (i, c) in n.children.iter_mut().enumerate() {
            let s = c.measure(p, cx);
            c.place(Point::new(size.width * i as f64, 0.0) + Alignment::CENTER.offset(size, s).to_vec2(), p, cx);
        }
    }
    fn child_transform(&self, n: &Node, _: Size, _: &[f64]) -> Affine {
        self.shift(n)
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (state, scroll, width) = (&self.state, &self.state.scroll, cx.size.width.max(1.0));
        let last = n.children.len().saturating_sub(1);
        let selected = self.selected.min(last);
        match state.shown.replace(Some(selected)) {
            None => scroll.offset.set(selected as f64 * width),
            Some(s) if s != selected && !state.turned.get() => scroll.glide_to(selected as f64 * width),
            _ => {}
        }
        scroll.land_on_next(width);
        let moving = scroll.step();
        cx.animating |= moving;
        let page = ((scroll.offset.get() / width).round().max(0.0) as usize).min(last);
        if !moving && !scroll.is_held() && state.turned.replace(false) && page != self.selected {
            let selection = self.selection.clone();
            state.shown.set(Some(page));
            cx.store.noticed.borrow_mut().push(Rc::new(move || selection.set(page)));
        }
        cx.push_clip(cx.bounds().inflate(0.0, 200.0).to_path(0.1));
        cx.with_transform(self.shift(n), |cx| n.paint_children(cx));
        cx.pop();
        if last > 0 {
            let start = width / 2.0 - DOT_STEP * last as f64 / 2.0;
            for i in 0..=last {
                let at = Point::new(start + DOT_STEP * i as f64, cx.size.height - 25.0);
                let shown = if n.rtl { last - i } else { i } == page;
                let color = [1.0, 1.0, 1.0, if shown { 1.0 } else { 0.4 }];
                cx.fill(kurbo::Circle::new(at, 3.8).to_path(0.05), super::shapes::solid(color));
            }
        }
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn clips_hits(&self) -> bool {
        true
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let way = if n.rtl { -1.0 } else { 1.0 };
        let (a, b, c) = (self.state.clone(), self.state.clone(), self.state.clone());
        Some(Gesture {
            drag: Some(Drag {
                axis: Some(Axis::Horizontal),
                min_distance: 10.0,
                leading_edge: None,
                accepts: None,
                in_window: false,
                changed: Rc::new(move |v| {
                    a.turned.set(true);
                    a.scroll.drag(v.translation.x * way);
                }),
                ended: Rc::new(move |v| b.scroll.release(v.velocity.x * way)),
            }),
            touch_down: Some(Rc::new(move || {
                if c.scroll.halt() {
                    c.turned.set(true);
                }
            })),
            ..Gesture::default()
        })
    }
    fn allows_transition(&self) -> bool {
        false
    }
}
/// The distance between the dots below pages.
const DOT_STEP: f64 = 18.0;

struct TabEl {
    /// Screens come first among the children, then the bar, then perhaps an
    /// accessory.
    count: usize,
    selected: usize,
    search: Option<usize>,
    folded: bool,
    /// Whether the page that shows wants no bar.
    hidden: bool,
    top: Rc<TabTop>,
    /// The bar is at the top of the screen, or a pane at the side that comes
    /// after it.
    up: bool,
    /// It is beside the page, below the clock.
    beside: bool,
    adapts: bool,
    side: bool,
    /// The window is wider than high.
    wide: Rc<Cell<bool>>,
    owner: Scope,
}
impl TabEl {
    fn place_beside(&self, n: &mut Node, size: Size, cx: &mut LayoutCx) {
        let around = cx.overflow(size, Edge::ALL);
        let around = if cx.rtl { Insets { x0: around.x1, x1: around.x0, ..around } } else { around };
        let (screens, rest) = n.children.split_at_mut(self.count);
        let Some((bar, accessory)) = rest.split_first_mut() else { return };
        let above = if accessory.is_empty() || self.hidden { 0.0 } else { FOLDED + 8.0 };
        let screen = Size::new(size.width, size.height - above);
        cx.with_safe(Rect { y1: cx.safe.y1 - above, ..cx.safe }, |cx| {
            for c in screens {
                let p = Proposal::exact(screen);
                let s = c.measure(p, cx);
                c.place(Alignment::CENTER.offset(screen, s), p, cx);
            }
        });
        let s = bar.measure(Proposal::UNSPECIFIED, cx);
        let rim = super::tab_bar::SIDE_RIM;
        let x = if around.x1 >= around.x0 { size.width + around.x1 - rim - s.width } else { rim - around.x0 };
        // At the edge of the screen, where the keyboard covers it.
        bar.place(Point::new(x, size.height + around.y1 - rim - s.height), Proposal::UNSPECIFIED, cx);
        for a in accessory {
            let w = size.width - 2.0 * MARGIN;
            a.place(Point::new(MARGIN, size.height - FOLDED), Proposal::exact(Size::new(w, FOLDED)), cx);
        }
    }
    fn place_up(&self, n: &mut Node, size: Size, cx: &mut LayoutCx) {
        let around = cx.overflow(size, Edge::ALL);
        let (safe, full) = (cx.safe, cx.full);
        let wide = full.width() > full.height();
        if self.wide.replace(wide) != wide {
            self.owner.refresh();
        }
        let start = if self.side { SIDEBAR } else { 0.0 };
        let screen = Size::new(size.width - start, size.height);
        let (screens, rest) = n.children.split_at_mut(self.count);
        let Some((bar, rest)) = rest.split_first_mut() else { return };
        let p = Proposal::exact(screen);
        // What is beside the sidebar goes on below it.
        cx.with_safe(Rect { x0: safe.x0 + start, ..safe }, |cx| {
            for c in screens {
                let s = c.measure(p, cx);
                c.place(Point::new(start, 0.0) + Alignment::CENTER.offset(screen, s).to_vec2(), p, cx);
            }
        });
        let w = bar.measure(Proposal::UNSPECIFIED, cx).width;
        bar.place(Point::new((size.width - w) / 2.0, -1.0), Proposal::UNSPECIFIED, cx);
        let (pane, accessory) = rest.split_at_mut(usize::from(self.adapts));
        for c in pane {
            let x = if self.side { 0.0 } else { -SIDEBAR - around.x0 - 80.0 };
            let mine = Rect { x0: cx.origin.x + x, x1: cx.origin.x + x + SIDEBAR, ..safe };
            cx.full = Rect { x0: mine.x0 - around.x0, x1: mine.x1, ..full };
            cx.with_safe(mine, |cx| c.place(Point::new(x, 0.0), Proposal::exact(Size::new(SIDEBAR, size.height)), cx));
            cx.full = full;
        }
        let covered = if around.y1 > 0.0 { cx.keyboard } else { 0.0 };
        for a in accessory {
            let w = (screen.width - 2.0 * MARGIN).min(ACCESSORY);
            let y = size.height + around.y1 - covered - MARGIN - FOLDED;
            a.place(Point::new(start + (screen.width - w) / 2.0, y), Proposal::exact(Size::new(w, FOLDED)), cx);
        }
    }
}
impl Element for TabEl {
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        // What is painted now registers itself.
        self.top.scroll.take();
        self.top.pages.take();
        if !self.up {
            return n.paint_children(cx);
        }
        let side = cx.data[0];
        let (screens, rest) = n.children.split_at(self.count);
        screens[self.selected].paint(cx);
        let Some((bar, rest)) = rest.split_first() else { return };
        if side < 1.0 && !self.hidden {
            cx.push_opacity(1.0 - side);
            bar.paint(cx);
            cx.pop();
        }
        rest.iter().for_each(|c| c.paint(cx));
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.up.then_some(if self.side { 1.0 } else { 0.0 }));
    }
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        if self.up {
            return self.place_up(n, size, cx);
        }
        if self.beside {
            return self.place_beside(n, size, cx);
        }
        let around = cx.overflow(size, Edge::ALL);
        // The keyboard covers the bar rather than raising it.
        let covered = if around.y1 > 0.0 { cx.keyboard } else { 0.0 };
        let inset = around.y1 - covered;
        // Thin system bars fit beside the glass; tall ones need their own room.
        let margin = if inset > 40.0 { inset + 4.0 } else { MARGIN };
        let top = (size.height + around.y1 - margin - BAR).max(0.0);
        let (screens, rest) = n.children.split_at_mut(self.count);
        let Some((bar, accessory)) = rest.split_first_mut() else { return };
        // Screens draw under the bar, but keep what matters above it.
        let clear = top - if accessory.is_empty() { 0.0 } else { ABOVE + FOLDED };
        let screen = Size::new(size.width, if self.hidden { size.height } else { clear.min(size.height) });
        let safe = if self.hidden { cx.safe } else { Rect { y1: cx.origin.y + screen.height, ..cx.safe } };
        let keyboard = if self.hidden { cx.keyboard } else { clear - screen.height };
        let keyboard = std::mem::replace(&mut cx.keyboard, keyboard);
        cx.with_safe(safe, |cx| {
            for c in screens {
                let p = Proposal::exact(screen);
                let s = c.measure(p, cx);
                c.place(Alignment::CENTER.offset(screen, s), p, cx);
            }
        });
        cx.keyboard = keyboard;
        let p = Proposal::new(size.width - 2.0 * MARGIN, BAR);
        let w = bar.measure(p, cx).width;
        bar.place(Point::new((size.width - w) / 2.0, top), p, cx);
        for a in accessory {
            let r = if self.folded {
                let y = top + (BAR - FOLDED) / 2.0;
                let left = FOLDED_MARGIN + FOLDED + BESIDE;
                let right = if self.search.is_some() { left } else { FOLDED_MARGIN };
                Rect::new(left, y, size.width - right, y + FOLDED)
            } else {
                Rect::new(MARGIN, top - ABOVE - FOLDED, size.width - MARGIN, top - ABOVE)
            };
            a.place(r.origin(), Proposal::exact(r.size()), cx);
        }
    }
    fn child_visible(&self, _: &Node, index: usize) -> bool {
        match index.checked_sub(self.count) {
            None => index == self.selected,
            Some(0) if self.beside => !self.hidden,
            Some(0) => !self.up || !(self.side || self.hidden),
            Some(1) if self.adapts => self.side,
            Some(_) => !self.hidden,
        }
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        cx.screen(("tab", self.selected));
        if self.up {
            // From the top to the bottom.
            let bars = (self.count..n.children.len()).filter(|i| self.child_visible(n, *i));
            return n.access_some(bars.chain([self.selected]), cx);
        }
        n.access_children(cx);
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn allows_transition(&self) -> bool {
        false
    }
}

/// The icon of a tab with its badge.
pub(super) fn tab_icon(item: &TabItem) -> impl View + use<> {
    let icon = Image::symbol(super::image::filled(&item.icon)).font(Font::system(18).weight(FontWeight::MEDIUM)).image_scale(ImageScale::Large);
    let badge = item.badge.clone().map(|b| {
        let text = Text(b.clone()).font(Font::system(13)).foreground_style(Color::WHITE).line_limit(1).padding((Edge::HORIZONTAL, 6.0));
        let pill = text.frame(Frame::new().min_width(20.33).height(20.33)).background(Capsule().fill(Color::RED)).fixed_size();
        // It starts a little before the icon ends.
        let start = pill.offset(-4.5, -4.7).frame(Frame::new().width(0).alignment(Alignment::LEADING));
        start.accessibility_label("").accessibility_value(b)
    });
    icon.overlay_aligned(Alignment::TOP_TRAILING, badge).element(OnLine)
}
/// Puts icons on one line, however high they are.
struct OnLine;
impl OnLine {
    const HEIGHT: f64 = 28.0;
    const BASELINE: f64 = 20.0;
}
impl Element for OnLine {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        Size::new(n.children[0].measure(p, cx).width, Self::HEIGHT)
    }
    fn place(&self, n: &mut Node, _: Size, p: Proposal, cx: &mut LayoutCx) {
        let s = n.children[0].measure(p, cx);
        let y = Self::BASELINE - n.children[0].first_baseline(s, cx);
        n.children[0].place(Point::new(0.0, y), p, cx);
    }
}

/// Children: every item in its ordinary colour, then as selected, then both
/// again as icons only.
struct BarEl {
    choice: Choice,
    slide: Rc<Slide>,
    look: Look,
    /// The search tab.
    search: Option<usize>,
    folded: bool,
    /// Out of sight below the screen.
    hidden: bool,
    folding: Rc<Folding>,
    /// Whether the bar spreads over the width of the screen.
    wide: bool,
    /// Width of the screen.
    screen: Cell<f64>,
}
impl BarEl {
    /// The distance between items, and the width of the pill.
    fn cells(&self, room: f64) -> (f64, f64) {
        let gaps = self.choice.count.saturating_sub(1) as f64;
        let (step, pill) = (86.0, 94.0);
        // A few items keep together; more spread over the width.
        if !self.wide && step * gaps + pill + 2.0 * RIM < room {
            return (step, pill);
        }
        let pill = (room - 2.0 * RIM + 13.33 * gaps) / (gaps + 1.0);
        (pill - 13.33, pill)
    }
    /// The buttons of a folded bar: what is selected, and search.
    fn buttons(&self, size: Size, rtl: bool) -> (Rect, Option<Rect>) {
        let left = FOLDED_MARGIN - (self.screen.get() - size.width) / 2.0;
        let y = (BAR - FOLDED) / 2.0;
        let circle = |x: f64| Rect::from_origin_size((x, y), (FOLDED, FOLDED));
        let (home, search) = (circle(left), circle(size.width - left - FOLDED));
        let (home, search) = if rtl { (search, home) } else { (home, search) };
        (home, self.search.map(|_| search))
    }
    fn paint_folding(&self, n: &Node, f: f64, cx: &mut PaintCx) {
        let size = cx.size;
        let (step, width) = self.cells(size.width + 0.01);
        let (home, search) = self.buttons(size, n.rtl);
        let turn = |r: Rect| if n.rtl { Rect::new(size.width - r.x1, r.y0, size.width - r.x0, r.y1) } else { r };
        let mix = |a: Rect, b: Rect| Rect::new(a.x0 + (b.x0 - a.x0) * f, a.y0 + (b.y0 - a.y0) * f, a.x1 + (b.x1 - a.x1) * f, a.y1 + (b.y1 - a.y1) * f);
        let bar = Rect::from_origin_size(Point::ZERO, size);
        let at = self.slide.position();
        let chosen = at.round() as usize;
        // Search leaves the bar as a drop of its own.
        let mut shapes = vec![mix(bar, home)];
        if let (Some(to), Some(i)) = (search, self.search) {
            let cell = Rect::from_origin_size((RIM + step * i as f64, RIM), (width, BAR - 2.0 * RIM));
            shapes.push(mix(turn(cell), to));
        }
        let shapes = shapes.into_iter().map(|r| crate::scene::GlassShape {
            rect: r,
            radius: r.height() / 2.0,
            corners: None,
            transform: cx.transform,
            tint: [0.0; 4],
            glow: 0.0,
            glow_at: Point::ZERO,
        });
        let pill = turn(Rect::from_origin_size((RIM + step * at, RIM), (width, BAR - 2.0 * RIM)));
        cx.push_glass(Look { mark: Some((pill, (1.0 - 2.0 * f).clamp(0.0, 1.0) as f32)), ..self.look }, shapes.collect(), 12.0 * (1.0 - f));
        let count = self.choice.count;
        for i in 0..count {
            let target = match search {
                Some(to) if self.search == Some(i) => Some(to),
                _ => (i == self.folding.home.get()).then_some(home),
            };
            let set = if i == chosen { count } else { 0 };
            let (Some(full), Some(icon)) = (n.children.get(set + i), n.children.get(2 * count + set + i)) else { continue };
            let show = |cx: &mut PaintCx, node: &Node, alpha: f64, by: Vec2| {
                if alpha > 0.0 {
                    cx.push_opacity(alpha);
                    cx.with_transform(Affine::translate(by), |cx| node.paint(cx));
                    cx.pop();
                }
            };
            // Titles fade first; icons travel to their buttons.
            let from = icon.frame.center();
            let by = target.map_or(Vec2::ZERO, |t| (t.center() - from) * f);
            show(cx, full, (1.0 - 2.5 * f).clamp(0.0, 1.0), by);
            if target.is_some() {
                show(cx, icon, (2.5 * f).clamp(0.0, 1.0), by);
            }
        }
    }
}
impl Element for BarEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let room = p.width.unwrap_or(360.0);
        let (step, pill) = self.cells(room);
        Size::new(step * self.choice.count.saturating_sub(1) as f64 + pill + 2.0 * RIM, BAR)
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        self.screen.set(p.width.map_or(size.width, |w| w + 2.0 * MARGIN));
        let (step, pill) = self.cells(size.width + 0.01);
        for (i, c) in n.children.iter_mut().enumerate() {
            let p = Proposal::new(pill - 8.0, BAR);
            let s = c.measure(p, cx);
            let middle = RIM + step * (i % self.choice.count) as f64 + pill / 2.0;
            c.place(Point::new(middle - s.width / 2.0, 10.0), p, cx);
        }
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend([self.folded, self.hidden].map(|on| if on { 1.0 } else { 0.0 }));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (f, away) = (cx.data[0], cx.data[1]);
        if away > 0.0 {
            // It sinks, and is gone before it could be seen through the edge.
            if away < 1.0 {
                cx.data[1] = 0.0;
                cx.push_opacity(1.0 - away);
                cx.with_transform(Affine::translate((0.0, (BAR + MARGIN) * away)), |cx| self.paint(n, cx));
                cx.pop();
            }
            return;
        }
        if f > 0.001 {
            return self.paint_folding(n, f, cx);
        }
        let (step, width) = self.cells(cx.size.width + 0.01);
        let (rtl, all) = (n.rtl, cx.size.width);
        let (at, lift) = self.slide.step(cx);
        let give = self.slide.give(cx, step, BAR - 2.0 * RIM, self.look.still);
        // The whole bar swells while it is held.
        let c = cx.size.to_vec2() / 2.0;
        let grow = if self.look.still { 0.0 } else { 15.0 * lift };
        let swell = Affine::translate(c) * Affine::scale(1.0 + grow / cx.size.width.max(1.0)) * Affine::translate(-c);
        cx.with_transform(swell, |cx| {
            let x = RIM + step * at;
            let pill = Rect::from_origin_size((if rtl { all - x - width } else { x }, RIM), (width, BAR - 2.0 * RIM));
            let mark = Some((pill, 1.0 - lift.clamp(0.0, 1.0) as f32));
            cx.glass(Look { light: 0.06 * lift as f32, mark, ..self.look }, cx.bounds(), BAR / 2.0, None);
            let count = self.choice.count.min(n.children.len() / 2);
            let (plain, rest) = n.children.split_at(count);
            labels(cx, pill, (Vec2::new(8.0, 7.5) + give) * lift, lift, 0.2, plain, &rest[..count.min(rest.len())]);
        });
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        if self.hidden {
            return;
        }
        let size = cx.size;
        let mut bar = cx.element(n);
        bar.container = Some(crate::accessibility::ContainerKind::Group);
        bar.traits = AccessibilityTraits::IS_TAB_BAR;
        let selected = Some(self.slide.target().round() as usize);
        bar.children = cx.collect(|cx| {
            if !self.folded {
                let (step, width) = self.cells(size.width + 0.01);
                let cell = |i: usize| {
                    let x = RIM + step * i as f64;
                    Rect::from_origin_size((if n.rtl { size.width - x - width } else { x }, RIM), (width, BAR - 2.0 * RIM))
                };
                return self.choice.access(n, 0, selected, AccessibilityTraits::default(), cell, cx);
            }
            let (home, search) = self.buttons(size, n.rtl);
            for (area, i) in [(Some(home), Some(self.folding.home.get())), (search, self.search)] {
                let (Some(area), Some(i)) = (area, i) else { continue };
                let Some(label) = n.children.get(i) else { continue };
                let parts = cx.collect(|cx| n.access_some([i], cx));
                let mut e = combine(cx.element_at(label.id, area), parts);
                e.traits = AccessibilityTraits::IS_BUTTON;
                if selected == Some(i) {
                    e.traits.insert(AccessibilityTraits::IS_SELECTED);
                }
                let (choose, folding) = (self.choice.choose.clone(), self.folding.clone());
                e.activate = Some(Rc::new(move || {
                    choose(i);
                    folding.fold(false);
                }));
                cx.push(e);
            }
        });
        cx.push(bar);
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        if self.hidden {
            return None;
        }
        let size = n.frame.size();
        if self.folded {
            let (home, search) = self.buttons(size, n.rtl);
            let (folding, choose, index) = (self.folding.clone(), self.choice.choose.clone(), self.search);
            let tap = move |p: Point| match (search, index) {
                (Some(r), Some(i)) if r.contains(p) => {
                    choose(i);
                    folding.fold(false);
                }
                _ if home.contains(p) => {
                    choose(folding.home.get());
                    folding.fold(false);
                }
                _ => {}
            };
            return Some(Gesture { tap: Some(Rc::new(tap)), tap_count: 1, ..Gesture::default() });
        }
        let (step, pill) = self.cells(size.width + 0.01);
        let rtl = n.rtl;
        Some(self.choice.gesture(&self.slide, true, move |x| (if rtl { size.width - x } else { x } - RIM - pill / 2.0) / step))
    }
    fn is_opaque(&self) -> bool {
        !self.folded && !self.hidden
    }
}
