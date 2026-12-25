//! Hierarchical navigation with iOS's floating bar items, push animation and
//! edge swipe.

use super::*;
use crate::accessibility::{AccessCx, AccessibilityTraits};
use crate::animation::Animation;
use crate::element::*;
use crate::env::Dismiss;
use crate::geometry::*;
use crate::scene::DrawOp;
use crate::state::{Binding, Scope, request_repaint};
use crate::style::*;
use crate::view::{AnyView, IntoLabel, View, component, primitive};
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Height of the bar; its items are shorter and sit at the top of it.
const BAR: f64 = 54.0;
const ITEM: f64 = 44.0;
/// Space beside the content of a page; wide phones have more.
pub(crate) fn page_margin(width: f64) -> f64 {
    if width >= 414.0 { 20.0 } else { 16.0 }
}
/// Space above the bar's items in a sheet.
const SHEET_LEAD: f64 = 16.0;
const LARGE: f64 = 52.0;
const PUSH: Animation = Animation::spring(0.42, 1.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleDisplayMode {
    Large,
    Inline,
}
impl TitleDisplayMode {
    pub const LARGE: Self = Self::Large;
    pub const INLINE: Self = Self::Inline;
}

/// What a page tells its navigation bar.
#[derive(Default)]
pub(crate) struct NavInfo {
    /// Height of the large title, which scrolling collapses.
    pub large: Cell<f64>,
    pub title: RefCell<String>,
    pub inline: Cell<bool>,
    pub toolbar: RefCell<Option<AnyView>>,
    pub search: RefCell<Option<Search>>,
    /// Offset of the page's scroll view.
    pub scroll: Cell<f64>,
    /// What the page scrolls over.
    pub backdrop: Cell<[f32; 4]>,
    /// The content blurs what is under the bar itself, together with a header
    /// that rests below it.
    pub edge_done: Cell<bool>,
}

#[derive(Clone)]
pub(crate) struct NavContext {
    pub info: Rc<NavInfo>,
    controller: Rc<Controller>,
}

/// A value in a navigation path, whatever its type.
#[derive(Clone)]
pub struct PathValue {
    value: Rc<dyn Any>,
    same: fn(&dyn Any, &dyn Any) -> bool,
    name: &'static str,
}
impl PathValue {
    fn new<T: PartialEq + 'static>(value: T) -> Self {
        let same = |a: &dyn Any, b: &dyn Any| a.downcast_ref::<T>().is_some_and(|a| Some(a) == b.downcast_ref::<T>());
        PathValue { value: Rc::new(value), same, name: std::any::type_name::<T>() }
    }
}
impl PartialEq for PathValue {
    fn eq(&self, other: &Self) -> bool {
        (self.same)(&*self.value, &*other.value)
    }
}

/// The pages on a [`NavigationStack`] as values, which can be of any types.
/// When they all have the same type, a `Vec` of it does as well.
#[derive(Clone, Default, PartialEq)]
pub struct NavigationPath {
    values: Vec<PathValue>,
}
impl NavigationPath {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn append(&mut self, value: impl PartialEq + 'static) {
        self.values.push(PathValue::new(value));
    }
    /// Goes back by one page, if there is one.
    pub fn remove_last(&mut self) {
        self.values.pop();
    }
    pub fn clear(&mut self) {
        self.values.clear();
    }
    pub fn count(&self) -> usize {
        self.values.len()
    }
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}
/// What `NavigationStack(path: ..)` accepts.
pub trait NavigationData: Clone + 'static {
    #[doc(hidden)]
    fn values(&self) -> Vec<PathValue>;
    #[doc(hidden)]
    fn cut(&mut self, count: usize);
    /// Returns false for a value of a type that does not fit.
    #[doc(hidden)]
    fn push_value(&mut self, value: PathValue) -> bool;
}
impl NavigationData for NavigationPath {
    fn values(&self) -> Vec<PathValue> {
        self.values.clone()
    }
    fn cut(&mut self, count: usize) {
        self.values.truncate(count);
    }
    fn push_value(&mut self, value: PathValue) -> bool {
        self.values.push(value);
        true
    }
}
impl<T: Clone + PartialEq + 'static> NavigationData for Vec<T> {
    fn values(&self) -> Vec<PathValue> {
        self.iter().cloned().map(PathValue::new).collect()
    }
    fn cut(&mut self, count: usize) {
        self.truncate(count);
    }
    fn push_value(&mut self, value: PathValue) -> bool {
        let value = value.value.downcast_ref::<T>().cloned();
        let fits = value.is_some();
        self.extend(value);
        fits
    }
}
/// A binding to a path of any type.
#[derive(Clone)]
struct PathBinding {
    values: Rc<dyn Fn() -> Vec<PathValue>>,
    cut: Rc<dyn Fn(usize)>,
    push: Rc<dyn Fn(PathValue) -> bool>,
}
impl PathBinding {
    fn new<P: NavigationData>(path: Binding<P>) -> Self {
        let (a, b) = (path.clone(), path.clone());
        PathBinding {
            values: Rc::new(move || a.get().values()),
            cut: Rc::new(move |n| b.update(|p| p.cut(n))),
            push: Rc::new(move |v| path.update(|p| p.push_value(v))),
        }
    }
}

/// Where a page came from.
#[derive(Clone)]
enum Origin {
    /// A link with a view of its own.
    View(Rc<dyn Fn() -> AnyView>),
    /// A value in the path.
    Value(PathValue),
    /// `.navigationDestination(isPresented: ..)`, by its identity.
    Bound(Id, Rc<dyn Fn() -> AnyView>, Rc<dyn Fn()>),
}
#[derive(Clone)]
struct Page {
    key: u64,
    origin: Origin,
}
type Destination = Rc<dyn Fn(&dyn Any) -> Option<AnyView>>;

pub(crate) struct Controller {
    owner: Scope,
    pages: RefCell<Vec<Page>>,
    next_key: Cell<u64>,
    /// How far the top page has come in, from 0 to 1.
    progress: Cell<Tween>,
    /// The last page is on its way out, and only still drawn.
    popping: Cell<bool>,
    path: RefCell<Option<PathBinding>>,
    /// What `.navigationDestination(for: ..)` makes of a value, by its type.
    destinations: RefCell<Vec<(TypeId, Destination)>>,
}
impl Controller {
    fn new(owner: Scope) -> Self {
        Controller {
            owner,
            pages: RefCell::default(),
            next_key: Cell::new(1),
            progress: Cell::new(Tween::at(1.0)),
            popping: Cell::new(false),
            path: RefCell::default(),
            destinations: RefCell::default(),
        }
    }
    fn page(&self, origin: Origin) -> Page {
        Page { key: self.next_key.replace(self.next_key.get() + 1), origin }
    }
    fn push(&self, origin: Origin) {
        self.finish_pop();
        let page = self.page(origin);
        self.pages.borrow_mut().push(page);
        self.come_in();
        self.owner.refresh();
    }
    fn come_in(&self) {
        let mut t = Tween::at(0.0);
        t.retarget(1.0, PUSH);
        self.progress.set(t);
    }
    /// Shows the page for a value: through the path, if there is one.
    fn push_value(&self, value: PathValue) {
        let path = self.path.borrow().clone();
        match path {
            Some(path) => {
                let name = value.name;
                if !(path.push)(value) {
                    eprintln!("rustui: a NavigationLink has a value of type {name}, which the path of its NavigationStack cannot hold");
                }
            }
            None => self.push(Origin::Value(value)),
        }
    }
    /// Pages that are there to stay.
    fn count(&self) -> usize {
        self.pages.borrow().len() - usize::from(self.popping.get())
    }
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }
    fn pop(&self) {
        self.pop_to(self.count().saturating_sub(1));
    }
    /// Goes back to `count` pages above the first, in one movement.
    pub fn pop_to(&self, count: usize) {
        if self.count() <= count {
            return;
        }
        // One that is on its way out already goes at once.
        let hurried = self.popping.replace(true);
        let gone: Vec<Page> = {
            let mut pages = self.pages.borrow_mut();
            if hurried {
                pages.pop();
                self.progress.set(Tween::at(1.0));
            }
            let gone = pages[count..].to_vec();
            let last = pages.len() - 1;
            pages.drain(count..last);
            gone
        };
        self.animate_to(0.0);
        if hurried || gone.len() > 1 {
            self.owner.refresh();
        }
        // The app is told at once, as it may want to go somewhere else.
        let values = self.pages.borrow()[..count].iter().filter(|p| matches!(p.origin, Origin::Value(_))).count();
        let path = self.path.borrow().clone();
        if let Some(path) = path.filter(|p| (p.values)().len() > values) {
            (path.cut)(values);
        }
        for page in gone {
            if let Origin::Bound(_, _, close) = page.origin {
                close();
            }
        }
    }
    fn animate_to(&self, target: f64) {
        let mut t = self.progress.get();
        t.retarget(target, PUSH);
        self.progress.set(t);
        request_repaint();
    }
    fn finish_pop(&self) {
        if self.popping.replace(false) {
            self.pages.borrow_mut().pop();
            self.progress.set(Tween::at(1.0));
            self.owner.refresh();
        }
    }
    /// Has the pages match the path after code changed it.
    fn follow(&self, path: Option<PathBinding>, first: bool) {
        *self.path.borrow_mut() = path;
        let Some(values) = self.path.borrow().as_ref().map(|p| (p.values)()) else { return };
        let count = self.count();
        let shown: Vec<(usize, PathValue)> = {
            let pages = self.pages.borrow();
            let value = |(i, p): (usize, &Page)| if let Origin::Value(v) = &p.origin { Some((i, v.clone())) } else { None };
            pages[..count].iter().enumerate().filter_map(value).collect()
        };
        let same = shown.iter().zip(&values).take_while(|(a, b)| a.1 == **b).count();
        if same == shown.len() && same == values.len() {
            return;
        }
        let keep = shown.get(same).map_or(count, |s| s.0);
        let new: Vec<Page> = values[same..].iter().cloned().map(|v| self.page(Origin::Value(v))).collect();
        if new.is_empty() {
            return self.pop_to(keep);
        }
        self.finish_pop();
        let mut pages = self.pages.borrow_mut();
        // The page that is covered stays below the new one until it has come in.
        pages.truncate(keep);
        pages.extend(new);
        if !first {
            self.come_in();
        }
    }
    fn view(&self, origin: &Origin) -> AnyView {
        match origin {
            Origin::View(build) | Origin::Bound(_, build, _) => build(),
            Origin::Value(v) => {
                let make = self.destinations.borrow().iter().rev().find(|d| d.0 == (*v.value).type_id()).map(|d| d.1.clone());
                make.and_then(|make| make(&*v.value)).unwrap_or_else(|| {
                    eprintln!("rustui: no .navigationDestination(for:) for {}", v.name);
                    AnyView::new(Image::system("exclamationmark.triangle").font(Font::LARGE_TITLE).foreground_style(Color::YELLOW))
                })
            }
        }
    }
}

/// Shows a page and the pages pushed on top of it by [`NavigationLink`]s or by
/// writing to a path.
#[derive(Clone)]
pub struct NavigationStack<C> {
    root: C,
    path: Option<PathBinding>,
}
#[allow(non_snake_case)]
pub fn NavigationStack<C: View>(root: C) -> NavigationStack<C> {
    NavigationStack { root, path: None }
}
impl<C> NavigationStack<C> {
    /// Connects the pages to a [`NavigationPath`] or a `Vec` of values, which
    /// `.navigationDestination(for: ..)` turns into views.
    pub fn path<P: NavigationData>(mut self, path: impl Into<Binding<P>>) -> Self {
        self.path = Some(PathBinding::new(path.into()));
        self
    }
}
component!([C: View] NavigationStack<C>, |this, cx| {
    let owner = cx.store.scope(cx.id);
    let first = cx.first_appearance();
    let controller: Rc<Controller> = (*cx.local(|| Rc::new(Controller::new(owner)))).clone();
    controller.follow(this.path, first);
    controller.destinations.borrow_mut().clear();
    let mut pages = Vec::new();
    cx.scope(("page", 0u64), |cx| pages.push(page(cx, &controller, this.root, false)));
    // Pages can say what to show for the values after them.
    let pushed = controller.pages.borrow().clone();
    for p in pushed {
        let content = controller.view(&p.origin);
        cx.scope(("page", p.key), |cx| pages.push(page(cx, &controller, content, true)));
    }
    let tab = cx.env.tab_top.clone();
    cx.push(StackEl { controller, tab }, pages);
});

/// Registers what to show for values of a type.
pub(crate) fn destination<T: Clone + 'static, V: View>(cx: &mut BuildCx, make: Rc<dyn Fn(T) -> V>) {
    let Some(controller) = cx.env.nav.as_ref().map(|n| n.controller.clone()) else { return };
    let make: Destination = Rc::new(move |v| v.downcast_ref::<T>().map(|v| AnyView::new(make(v.clone()))));
    cx.tell(None, move |_| {
        let mut all = controller.destinations.borrow_mut();
        all.retain(|d| d.0 != TypeId::of::<T>());
        all.push((TypeId::of::<T>(), make.clone()));
    });
}
/// Shows a page while a binding is true.
pub(crate) fn bound_destination(cx: &mut BuildCx, shown: Binding<bool>, content: Rc<dyn Fn() -> AnyView>) {
    let Some(controller) = cx.env.nav.as_ref().map(|n| n.controller.clone()) else { return };
    let id = cx.id;
    let at = {
        let mut pages = controller.pages.borrow_mut();
        let count = pages.len() - usize::from(controller.popping.get());
        let at = pages[..count].iter().position(|p| matches!(p.origin, Origin::Bound(i, ..) if i == id));
        if let Some(Page { origin: Origin::Bound(_, build, _), .. }) = at.map(|i| &mut pages[i]) {
            *build = content.clone();
        }
        at
    };
    match (shown.get(), at) {
        // After this update, as the pages are being built.
        (true, None) => cx.store.callbacks.push(Rc::new(move || {
            let shown = shown.clone();
            controller.push(Origin::Bound(
                id,
                content.clone(),
                Rc::new(move || {
                    if shown.get() {
                        shown.set(false)
                    }
                }),
            ));
        })),
        (false, Some(i)) => cx.store.callbacks.push(Rc::new(move || controller.pop_to(i))),
        _ => {}
    }
}

/// Builds a page and its bar. `back` is true for pages that were pushed.
fn page(cx: &mut BuildCx, controller: &Rc<Controller>, content: impl View, back: bool) -> Node {
    let info: Rc<NavInfo> = (*cx.local(|| Rc::new(NavInfo::default()))).clone();
    info.title.take();
    info.toolbar.take();
    info.search.take();
    info.inline.set(false);
    info.scroll.set(0.0);
    let context = NavContext { info: info.clone(), controller: controller.clone() };
    let popper = controller.clone();
    let inside = context.clone();
    // Every page has rows to edit or not, unless the app decides itself.
    let editing = cx.scope("editing", |cx| cx.state(EditMode::Inactive)).binding();
    let editing = cx.env.edit_mode.clone().filter(|_| cx.env.edit_given).unwrap_or(editing);
    let dismiss = if back { (*cx.local(|| Dismiss(Some(Rc::new(move || popper.pop()))))).clone() } else { cx.env.dismiss.clone() };
    let mut children = cx.with_env(
        |e| (e.nav, e.dismiss, e.edit_mode) = (Some(inside), dismiss, Some(editing.clone())),
        |cx| cx.collect("content", |cx| super::VStack(content).build(cx)),
    );
    let title = info.title.borrow().clone();
    let searching = cx.scope("searching", |cx| cx.state(false));
    let search = info.search.take();
    let hidden = search.is_some() && searching.get();
    let large = !info.inline.get() && !title.is_empty() && !hidden;
    info.large.set(if large { LARGE } else { 0.0 });
    let mut part = |cx: &mut BuildCx, key: &str, v: AnyView| children.append(&mut cx.collect(key, |cx| v.build(cx)));
    let heading = |v: Text| {
        let v = v.line_limit(1).foreground_style(Color::PRIMARY).allows_hit_testing(false);
        AnyView::new(v.accessibility_add_traits(AccessibilityTraits::IS_HEADER).dynamic_type_size(..=DynamicTypeSize::XxxLarge))
    };
    part(cx, "title", heading(Text(&title).font(Font::HEADLINE)));
    part(cx, "large", heading(Text(if large { title } else { String::new() }).font(Font::LARGE_TITLE.bold())));
    let button = back.then(|| {
        let controller = controller.clone();
        let chevron = Image::system("chevron.backward").font(Font::system(20).weight(FontWeight::MEDIUM)).foreground_style(Color::PRIMARY);
        let label = chevron.frame(Frame::new().width(ITEM).height(ITEM)).glass_effect(Glass::REGULAR.interactive(), Circle());
        Button(label, move || controller.pop()).button_style(ButtonStyle::custom(|c| c.label)).accessibility_identifier("BackButton")
    });
    part(cx, "back", AnyView::new(ZStack(button)));
    let items = info.toolbar.take();
    let scheme = cx.env.look();
    let items = cx.with_env(
        |e| {
            (e.nav, e.in_bar, e.stack, e.font, e.edit_mode) = (Some(context), true, Some(Axis::Horizontal), Font::BODY, Some(editing));
            e.limit_type_size();
        },
        |cx| cx.collect("toolbar", |cx| items.build(cx)),
    );
    let (mut leading, mut trailing, mut bottom, mut principal) = (vec![], vec![], vec![], vec![]);
    for item in items {
        let to = match item.bar_slot().unwrap_or_default().placement {
            ToolbarItemPlacement::TopBarLeading => &mut leading,
            ToolbarItemPlacement::BottomBar => &mut bottom,
            ToolbarItemPlacement::Principal => &mut principal,
            _ => &mut trailing,
        };
        to.push(item);
    }
    if let Some(search) = search {
        let field = super::toolbar::search_field(search, searching.binding()).dynamic_type_size(..=DynamicTypeSize::XxxLarge);
        let mut field = cx.collect("search", |cx| field.build(cx));
        if hidden { bottom = field } else { bottom.append(&mut field) }
    }
    let has_bottom = !bottom.is_empty();
    if let Some(node) = principal.into_iter().next() {
        children[1] = node;
    }
    for (key, items, height) in [("toolbar", trailing, ITEM), ("leading", leading, ITEM), ("bottom", bottom, BOTTOM)] {
        let touch = cx.scope(key, |cx| (*cx.local(|| Rc::new(Touch::default()))).clone());
        children.push(Node::new(cx.id.child(key), ToolbarEl { look: Look::new(Glass::REGULAR, scheme), touch, height }, items));
    }
    let backdrop = cx.env.backdrop.resolve(scheme);
    info.backdrop.set(backdrop);
    let el = PageEl {
        info,
        large,
        hidden,
        has_bottom,
        in_tabs: cx.env.in_tabs,
        lead: if cx.env.in_sheet { SHEET_LEAD } else { 0.0 },
        background: backdrop,
        sheet: cx.env.sheet.clone(),
        edge: edge_line(scheme),
        bleed: Cell::new(Insets::ZERO),
    };
    cx.id = cx.id.child("el");
    Node::new(cx.id, el, children)
}

/// The line under a bar when nothing may show through it.
pub(super) fn edge_line(look: Appearance) -> Option<[f32; 4]> {
    look.reduce_transparency.then(|| Color::SEPARATOR.resolve(look))
}
/// Blurs what scrolls under a bar or a header, or covers it above a line.
pub(super) fn scroll_edge(cx: &mut PaintCx, rect: Rect, color: [f32; 4], line: Option<[f32; 4]>) {
    let Some(line) = line else {
        return cx.scene.ops.push(DrawOp::ScrollEdge { rect, color, transform: cx.transform });
    };
    cx.fill_rect(rect, color);
    cx.fill_rect(Rect { y0: rect.y1 - super::stacks::HAIRLINE, ..rect }, line);
}

/// Children: content, inline title, large title, back button, then the items
/// at the trailing, leading and bottom edges.
struct PageEl {
    info: Rc<NavInfo>,
    large: bool,
    /// Whether a search has taken the place of the navigation bar.
    hidden: bool,
    has_bottom: bool,
    in_tabs: bool,
    /// Space above the bar's items.
    lead: f64,
    bleed: Cell<Insets>,
    background: [f32; 4],
    /// The sheet the page is in, which may be a pane of glass.
    sheet: Option<Rc<super::presentation::SheetState>>,
    /// The line under a bar that lets nothing through.
    edge: Option<[f32; 4]>,
}
impl Element for PageEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let o = cx.overflow(size, Edge::ALL);
        self.bleed.set(if cx.rtl { Insets { x0: o.x1, x1: o.x0, ..o } } else { o });
        let top = self.lead;
        let bar = if self.hidden { 0.0 } else { top + BAR + if self.large { LARGE } else { 0.0 } };
        let [content, inline, large, back, toolbar, leading, bottom] = &mut n.children[..] else { return };
        let margin = page_margin(size.width);
        // Below: at the edge of the screen, on the keyboard, or on a tab bar.
        let inset = if self.in_tabs { 0.0 } else { self.bleed.get().y1 - cx.keyboard };
        let typing = cx.keyboard > 0.0;
        let (side, low) = if typing || inset <= 20.0 { (if typing { 8.0 } else { margin }, size.height - 8.0) } else { (28.0, size.height + inset - 28.0) };
        let end = if self.has_bottom { (low - BOTTOM - 8.0).min(size.height) } else { size.height };
        let p = Proposal::new(size.width - 2.0 * side, BOTTOM);
        bottom.place(Point::new(side, low - BOTTOM), p, cx);
        let safe = Rect { y0: cx.origin.y + bar, y1: if self.has_bottom { cx.origin.y + end } else { cx.safe.y1 }, ..cx.safe };
        cx.with_safe(safe, |cx| {
            let area = Size::new(size.width, (end - bar).max(0.0));
            let p = Proposal::exact(area);
            let s = content.measure(p, cx);
            content.place(Alignment::CENTER.offset(area, s) + Vec2::new(0.0, bar), p, cx);
        });
        let p = Proposal::new(None, ITEM);
        let tools = toolbar.measure(p, cx);
        toolbar.place(Point::new(size.width - margin - tools.width, top), p, cx);
        let button = back.measure(p, cx);
        back.place(Point::new(margin, top), p, cx);
        let lead = margin + if button.width > 0.0 { button.width + 12.0 } else { 0.0 };
        let leads = leading.measure(p, cx);
        leading.place(Point::new(lead, top), p, cx);
        // Centred, unless the items leave no room for that.
        let side = (tools.width + margin).max(lead + leads.width) + 8.0;
        let q = Proposal::new((size.width - 2.0 * side).max(size.width * 0.3), None);
        let s = inline.measure(q, cx);
        inline.place(Point::new((size.width - s.width) / 2.0, top + (ITEM - s.height) / 2.0), q, cx);
        let q = Proposal::new(size.width - 2.0 * margin, None);
        let s = large.measure(q, cx);
        large.place(Point::new(margin, top + BAR + (LARGE - s.height) / 2.0), q, cx);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let [content, inline, large, back, toolbar, leading, bottom] = &n.children[..] else { return };
        let o = self.bleed.get();
        let [r, g, b, a] = self.background;
        let a = a * self.sheet.as_ref().map_or(1.0, |s| s.solidity()) as f32;
        cx.fill_rect(Rect::new(-o.x0, -o.y0, cx.size.width + o.x1, cx.size.height + o.y1), [r, g, b, a]);
        self.info.edge_done.set(false);
        content.paint(cx);
        let scroll = self.info.scroll.get();
        let room = if self.large { LARGE } else { 0.0 };
        // The small title takes over as the large one reaches the bar.
        let shown = if self.large { ((scroll - LARGE * 0.7) / (LARGE * 0.3)).clamp(0.0, 1.0) } else { 1.0 };
        let faded = |cx: &mut PaintCx, title: &Node, alpha: f64| match alpha {
            a if a >= 1.0 => title.paint(cx),
            a if a > 0.0 => {
                cx.push_opacity(a);
                title.paint(cx);
                cx.pop();
            }
            _ => {}
        };
        if self.large {
            cx.with_transform(Affine::translate((0.0, -scroll)), |cx| faded(cx, large, 1.0 - shown));
        }
        // Content under the bar blurs, once there is some.
        let covered = if self.hidden { 0.0 } else { ((scroll - room) / 8.0).clamp(0.0, 1.0) };
        if covered > 0.0 && !self.info.edge_done.get() {
            let rect = Rect::new(-o.x0, -o.y0, cx.size.width + o.x1, self.lead + BAR);
            cx.push_opacity(covered);
            scroll_edge(cx, rect, self.info.backdrop.get(), self.edge);
            cx.pop();
        }
        if !self.hidden {
            faded(cx, inline, shown);
            back.paint(cx);
            leading.paint(cx);
            toolbar.paint(cx);
        }
        bottom.paint(cx);
    }
    fn child_visible(&self, _: &Node, index: usize) -> bool {
        !self.hidden || index == 0 || index == 6
    }
    /// The bar goes before the content, with the title that is showing.
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        cx.screen(("page", n.id));
        let scroll = self.info.scroll.get();
        let is_large = self.large && scroll < LARGE * 0.85;
        if self.hidden {
            return n.access_some([0, 6], cx);
        }
        n.access_some([3, 5], cx);
        if is_large {
            n.access_some([4], cx);
            cx.with_transform(Affine::translate((0.0, -scroll)), |cx| n.access_some([2], cx));
        } else {
            n.access_some([1, 4], cx);
        }
        n.access_some([0, 6], cx);
    }
    fn is_opaque(&self) -> bool {
        true
    }
}

struct StackEl {
    controller: Rc<Controller>,
    /// Told that this is what a tap on the current tab goes back in.
    tab: Option<Rc<super::TabTop>>,
}
impl Element for StackEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        n.children.iter_mut().for_each(|c| c.place(Point::ZERO, Proposal::exact(size), cx));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let Some((top, below)) = n.children.split_last() else { return };
        if let Some(tab) = &self.tab {
            tab.pages.replace(Rc::downgrade(&self.controller));
        }
        let (p, moving) = if below.is_empty() { (1.0, false) } else { self.controller.progress.get().value() };
        cx.animating |= moving;
        if p < 1.0
            && let Some(previous) = below.last()
        {
            // Pages come from where text ends.
            let (w, side) = (cx.size.width, if n.rtl { -1.0 } else { 1.0 });
            cx.with_transform(Affine::translate((-0.3 * w * p * side, 0.0)), |cx| previous.paint(cx));
            let area = Rect::new(-0.0, -200.0, w, cx.size.height + 200.0);
            cx.fill_rect(area, [0.0, 0.0, 0.0, 0.1 * p as f32]);
            cx.with_transform(Affine::translate((w * (1.0 - p) * side, 0.0)), |cx| {
                let edge = if n.rtl { Rect { x0: w - 40.0, ..area } } else { Rect { x1: 40.0, ..area } };
                cx.shadow(edge, 0.0, 12.0, [0.0, 0.0, 0.0, 0.18 * p as f32]);
                top.paint(cx);
            });
        } else {
            top.paint(cx);
        }
        if self.controller.popping.get() && !moving && p == 0.0 {
            self.controller.finish_pop();
        }
    }
    fn child_visible(&self, n: &Node, index: usize) -> bool {
        index + 1 == n.children.len()
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        if n.children.len() < 2 {
            return None;
        }
        let width = n.frame.width();
        let side = if n.rtl { -1.0 } else { 1.0 };
        let (a, b) = (self.controller.clone(), self.controller.clone());
        Some(Gesture {
            drag: Some(Drag {
                axis: Some(Axis::Horizontal),
                min_distance: 8.0,
                leading_edge: Some(if n.rtl { 24.0 - width } else { 24.0 }),
                changed: Rc::new(move |v| {
                    a.progress.set(Tween::at(1.0 - (v.translation.x * side / width).clamp(0.0, 1.0)));
                    request_repaint();
                }),
                ended: Rc::new(move |v| {
                    // Judged by where the finger was heading, like iOS.
                    if (v.translation.x + v.velocity.x * 0.15) * side > width / 2.0 { b.pop() } else { b.animate_to(1.0) }
                }),
            }),
            ..Gesture::default()
        })
    }
    fn back(&self) -> Option<Rc<dyn Fn()>> {
        let c = self.controller.clone();
        (!c.is_empty()).then(|| Rc::new(move || c.pop()) as Rc<dyn Fn()>)
    }
    fn allows_transition(&self) -> bool {
        false
    }
}

/// Pushes a page onto the enclosing [`NavigationStack`] when tapped.
#[derive(Clone)]
pub struct NavigationLink<L> {
    label: L,
    to: Origin,
}
#[allow(non_snake_case)]
pub fn NavigationLink<V: View>(label: impl IntoLabel, destination: impl Fn() -> V + 'static) -> NavigationLink<impl View> {
    NavigationLink { label: label.into_label(), to: Origin::View(Rc::new(move || AnyView::new(destination()))) }
}
impl NavigationLink<()> {
    /// Leads to what `.navigationDestination(for: ..)` makes of `value`. In
    /// `ui!`: `NavigationLink("Title", value: ..)`.
    pub fn value(label: impl IntoLabel, value: impl PartialEq + 'static) -> NavigationLink<impl View> {
        NavigationLink { label: label.into_label(), to: Origin::Value(PathValue::new(value)) }
    }
}
primitive!([L: View] NavigationLink<L>, |this, cx| {
    let controller = cx.env.nav.as_ref().map(|n| n.controller.clone());
    let to = this.to;
    let push = move || {
        if let Some(c) = &controller {
            match &to {
                Origin::Value(v) => c.push_value(v.clone()),
                to => c.push(to.clone()),
            }
        }
    };
    if cx.env.in_list {
        Button(HStack((this.label, Spacer(), chevron())), push).button_style(ButtonStyle::Plain).build(cx);
    } else {
        Button(this.label, push).build(cx);
    }
});
/// Says that a row leads somewhere.
pub(crate) fn chevron() -> impl View {
    Image::system("chevron.forward").font(Font::FOOTNOTE.weight(FontWeight::SEMIBOLD)).foreground_style(Color::TERTIARY)
}
