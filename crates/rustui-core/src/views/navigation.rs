//! Hierarchical navigation with iOS's floating bar items, push animation and
//! edge swipe.

use super::shapes::Paint;
use super::*;
use crate::accessibility::{AccessCx, AccessibilityTraits};
use crate::animation::Animation;
use crate::element::*;
use crate::env::{Dismiss, UserInterfaceSizeClass};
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
const SHEET_LEAD: f64 = 20.0;
/// Space around the bar's items on an iPad.
const PAD_RIM: f64 = 10.0;
const LARGE: f64 = 52.0;
/// What a subtitle adds to that.
const SUBTITLE: f64 = 21.33;
/// The same where bars are beside the page: the space above the bar, and its
/// height with a large title in it, which starts this far down.
const SIDE_LEAD: f64 = 24.0;
const SIDE_BAR: f64 = 58.0;
/// In a sheet, which has space around it.
const SIDE_SHEET_RIM: f64 = 16.0;
/// The iPhone Duo is folded when its window is narrower.
const UNFOLDED: f64 = 600.0;
/// Items of those bars are higher.
const SIDE_ITEM: f64 = 48.0;
/// From one piece of glass in the column to the next.
const SIDE_GAP: f64 = 12.0;
/// Between bars beside the page and the edges of the screen.
const SIDE_RIM: f64 = 24.0;
/// Height of the scopes of a search.
const SCOPES: f64 = 36.0;
const PUSH: Animation = Animation::spring(0.3, 1.0);
/// How a page grows out of a view, and shrinks back into it.
const ZOOM_IN: Animation = Animation::spring(0.35, 1.0);
const ZOOM_OUT: Animation = Animation::spring(0.32, 0.92);
/// How the glass of the bars changes from that of one page to that of another.
const MORPH: Animation = Animation::spring(0.38, 0.82);
/// Corners of the screen, which pages have while they move.
const SCREEN_CORNER: f64 = 62.0;

/// How a page shows its title.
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
    pub subtitle: RefCell<String>,
    /// What the small title opens.
    pub title_menu: RefCell<Option<AnyView>>,
    /// What is behind the bar instead of a blur, when, and in which colours the bar is.
    pub background: RefCell<Option<Fill>>,
    pub background_visibility: Cell<Visibility>,
    pub scheme: Cell<Option<ColorScheme>>,
    pub inline: Cell<bool>,
    pub toolbar: RefCell<Option<AnyView>>,
    pub search: RefCell<Option<Search>>,
    pub scopes: RefCell<Option<Scopes>>,
    pub suggestions: RefCell<Option<AnyView>>,
    /// Whether the page wants no bar at the top, or no button in it to go back.
    pub hides_bar: Cell<bool>,
    /// Somebody is searching.
    pub asked_search: Cell<bool>,
    pub hides_back: Cell<bool>,
    /// A stack that fills the page has the bars instead.
    covered: Cell<bool>,
    /// Offset of the page's scroll view.
    pub scroll: Cell<f64>,
    /// What the page scrolls over.
    pub backdrop: Cell<[f32; 4]>,
    /// The content blurs what is under the bar itself, together with a header
    /// that rests below it.
    pub edge_done: Cell<bool>,
    /// The bars of this page and another one are drawn as one.
    bars_apart: Cell<bool>,
    /// A search has taken the place of the bar.
    searching: Cell<bool>,
    /// The view that the page grows out of.
    zoom: Cell<Option<MatchKey>>,
    /// What content under the top and the bottom bar looks like.
    pub edge_styles: Cell<(ScrollEdgeEffectStyle, ScrollEdgeEffectStyle)>,
    /// How much content is still to come below.
    pub below: Cell<f64>,
}

/// What happens to content that scrolls under a bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollEdgeEffectStyle {
    /// Hard under a navigation bar, and nothing above the bottom.
    #[default]
    Automatic,
    /// Fades into the page's background.
    Soft,
    /// Ends at a line.
    Hard,
}
impl ScrollEdgeEffectStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const SOFT: Self = Self::Soft;
    pub const HARD: Self = Self::Hard;
}

/// How a page appears, for `.navigationTransition(..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NavigationTransition(Option<MatchKey>);
impl NavigationTransition {
    pub const AUTOMATIC: Self = NavigationTransition(None);
    /// Grows out of the view with `.matchedTransitionSource(id: .., in: ..)`, and
    /// goes back into it. The page can be dragged down to close it.
    pub fn zoom(source_id: impl std::hash::Hash, within: Namespace) -> Self {
        NavigationTransition(Some(MatchKey(within.0, hash_of(&source_id))))
    }
}
pub(crate) fn set_transition(info: &NavInfo, transition: NavigationTransition) {
    info.zoom.set(transition.0);
}
impl NavInfo {
    /// Whether dragging down closes the page.
    pub fn closes_downwards(&self) -> bool {
        self.zoom.get().is_some()
    }
}
/// Marks the view that a page grows out of.
pub(crate) struct TransitionSourceEl(pub MatchKey);
impl Element for TransitionSourceEl {
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        if cx.zooming != Some(self.0) {
            return n.paint_children(cx);
        }
        let below = std::mem::take(&mut cx.scene.ops);
        n.paint_children(cx);
        let ops = std::mem::replace(&mut cx.scene.ops, below);
        let place = cx.transform.transform_rect_bbox(cx.bounds());
        cx.zoomed = Some(Zoomed { ops, place, corner: self.silhouette(n, n.frame.size()).unwrap_or(0.0) });
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

#[derive(Clone)]
pub(crate) struct NavContext {
    pub info: Rc<NavInfo>,
    /// How many pages are below this one.
    pub depth: usize,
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

/// The pages on a [`struct@NavigationStack`] as values, which can be of any types.
/// When they all have the same type, a `Vec` of it does as well.
#[derive(Clone, Default, PartialEq)]
pub struct NavigationPath {
    values: Vec<PathValue>,
}
impl NavigationPath {
    /// Only the first page.
    pub fn new() -> Self {
        Self::default()
    }
    /// Opens the page for a value on top of the others.
    pub fn append(&mut self, value: impl PartialEq + 'static) {
        self.values.push(PathValue::new(value));
    }
    /// Goes back by one page, if there is one.
    pub fn remove_last(&mut self) {
        self.values.pop();
    }
    /// Goes back to the first page.
    pub fn clear(&mut self) {
        self.values.clear();
    }
    /// How many pages are open on top of the first one.
    pub fn count(&self) -> usize {
        self.values.len()
    }
    /// Whether only the first page is there.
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
pub(super) enum Origin {
    /// A link with a view of its own, and the identity of that link.
    View(Id, Rc<dyn Fn() -> AnyView>),
    /// A value in the path.
    Value(PathValue),
    /// `.navigationDestination(isPresented: ..)`, by its identity.
    Bound(Id, Rc<dyn Fn() -> AnyView>, Rc<dyn Fn()>),
}
impl Origin {
    /// What a link leads to, unless that is a value.
    pub(super) fn view(&self) -> Option<AnyView> {
        match self {
            Origin::View(_, build) | Origin::Bound(_, build, _) => Some(build()),
            Origin::Value(_) => None,
        }
    }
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
    /// The same for a page that grows out of a view, and for the bars.
    zoom: Cell<Tween>,
    bars: Cell<Tween>,
    /// How far such a page is dragged, and where the finger landed.
    pull: Cell<(Tween, Tween)>,
    grabbed: Cell<Point>,
    /// The last page is on its way out, and only still drawn.
    popping: Cell<bool>,
    path: RefCell<Option<PathBinding>>,
    /// What `.navigationDestination(for: ..)` makes of a value, by its type.
    destinations: RefCell<Vec<(TypeId, Destination)>>,
    in_column: Cell<bool>,
}
impl Controller {
    fn new(owner: Scope) -> Self {
        Controller {
            owner,
            pages: RefCell::default(),
            next_key: Cell::new(1),
            progress: Cell::new(Tween::at(1.0)),
            zoom: Cell::new(Tween::at(1.0)),
            bars: Cell::new(Tween::at(1.0)),
            pull: Cell::default(),
            grabbed: Cell::default(),
            popping: Cell::new(false),
            path: RefCell::default(),
            destinations: RefCell::default(),
            in_column: Cell::default(),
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
    /// Has the page that a link has opened show something else.
    fn renew(&self, link: Id, new: &Rc<dyn Fn() -> AnyView>) -> bool {
        let mut changed = false;
        for page in &mut *self.pages.borrow_mut() {
            if let Origin::View(id, build) = &mut page.origin
                && *id == link
            {
                *build = new.clone();
                changed = true;
            }
        }
        changed
    }
    fn come_in(&self) {
        self.rest(0.0);
        self.animate_to(1.0);
    }
    /// Puts the top page somewhere at once.
    fn rest(&self, at: f64) {
        [&self.progress, &self.zoom, &self.bars].into_iter().for_each(|t| t.set(Tween::at(at)));
        self.pull.take();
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
    /// Whether only the first page is there.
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
                self.rest(1.0);
            }
            let gone = pages[count..].to_vec();
            let last = pages.len() - 1;
            pages.drain(count..last);
            gone
        };
        self.animate_to(0.0);
        // The page below may want other bars.
        self.owner.refresh();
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
        let head = |tween: &Cell<Tween>, animation: Animation| {
            let mut t = tween.get();
            t.retarget(target, animation);
            tween.set(t);
        };
        head(&self.progress, PUSH);
        head(&self.zoom, if target > 0.0 { ZOOM_IN } else { ZOOM_OUT });
        head(&self.bars, MORPH);
        request_repaint();
    }
    fn finish_pop(&self) {
        if self.popping.replace(false) {
            self.pages.borrow_mut().pop();
            self.rest(1.0);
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
            Origin::View(_, build) | Origin::Bound(_, build, _) => build(),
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

/// Shows a page and the pages pushed on top of it by [`struct@NavigationLink`]s or by
/// writing to a path.
#[derive(Clone)]
pub struct NavigationStack<C> {
    root: C,
    path: Option<PathBinding>,
    in_column: bool,
}
/// In `ui!`: `NavigationStack { .. }`, or `NavigationStack(path: $path) { .. }` to open
/// pages from code.
#[allow(non_snake_case)]
pub fn NavigationStack<C: View>(root: C) -> NavigationStack<C> {
    NavigationStack { root, path: None, in_column: false }
}
impl<C> NavigationStack<C> {
    /// Connects the pages to a [`NavigationPath`] or a `Vec` of values, which
    /// `.navigationDestination(for: ..)` turns into views.
    pub fn path<P: NavigationData>(mut self, path: impl Into<Binding<P>>) -> Self {
        self.path = Some(PathBinding::new(path.into()));
        self
    }
    /// The stack that every column of a split view has. Links in it lead to the
    /// next column, except in the last one.
    pub(super) fn in_column(mut self) -> Self {
        self.in_column = true;
        self
    }
}
component!([C: View] NavigationStack<C>, |this, cx| {
    let owner = cx.store.scope(cx.id);
    let first = cx.first_appearance();
    let controller: Rc<Controller> = (*cx.local(|| Rc::new(Controller::new(owner)))).clone();
    controller.follow(this.path, first);
    controller.in_column.set(this.in_column);
    if let Some(around) = cx.env.nav.as_ref().filter(|_| cx.env.split.is_some()).map(|n| n.info.clone()) {
        cx.tell(Some(0), move |_| around.covered.set(true));
    }
    controller.destinations.borrow_mut().clear();
    let mut pages = Vec::new();
    let mut infos = Vec::new();
    cx.scope(("page", 0u64), |cx| pages.push(page(cx, &controller, this.root, 0, &mut infos)));
    // Pages can say what to show for the values after them.
    let count = controller.pages.borrow().len();
    for i in 0..count {
        // The one before may have changed it.
        let p = controller.pages.borrow()[i].clone();
        let content = controller.view(&p.origin);
        cx.scope(("page", p.key), |cx| pages.push(page(cx, &controller, content, i + 1, &mut infos)));
    }
    cx.tell_depth(controller.count());
    let tab = cx.env.tab_top.clone();
    cx.push(StackEl { controller, tab, infos, still: cx.env.settings.reduce_motion, bleed: Cell::new(Insets::ZERO) }, pages);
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

/// Builds a page and its bar. `depth` is 0 for the page that was not pushed.
fn page(cx: &mut BuildCx, controller: &Rc<Controller>, content: impl View, depth: usize, infos: &mut Vec<Rc<NavInfo>>) -> Node {
    let back = depth > 0;
    let info: Rc<NavInfo> = (*cx.local(|| Rc::new(NavInfo::default()))).clone();
    info.title.take();
    info.subtitle.take();
    info.title_menu.take();
    info.background.take();
    info.background_visibility.set(Visibility::Automatic);
    info.scheme.set(None);
    info.toolbar.take();
    info.search.take();
    info.asked_search.set(false);
    info.scopes.take();
    info.suggestions.take();
    info.hides_bar.set(false);
    info.hides_back.set(false);
    info.covered.set(false);
    // The title of a sidebar is small unless the page says otherwise.
    info.inline.set(depth == 0 && cx.env.split.as_ref().is_some_and(|p| p.is_pane()));
    info.scroll.set(0.0);
    info.zoom.set(None);
    infos.push(info.clone());
    let context = NavContext { info: info.clone(), depth, controller: controller.clone() };
    let popper = controller.clone();
    let inside = context.clone();
    // Every page has rows to edit or not, unless the app decides itself.
    let editing = cx.scope("editing", |cx| cx.state(EditMode::Inactive)).binding();
    let editing = cx.env.edit_mode.clone().filter(|_| cx.env.edit_given).unwrap_or(editing);
    // Pages on others have nothing to do with the column that they are in.
    let place = cx.env.split.clone().filter(|_| depth == 0);
    let toggle = cx.env.split.as_ref().and_then(|p| p.toggle());
    let dismiss = if back { (*cx.local(|| Dismiss(Some(Rc::new(move || popper.pop()))))).clone() } else { cx.env.dismiss.clone() };
    let mut children = cx.with_env(
        |e| (e.nav, e.dismiss, e.edit_mode, e.split) = (Some(inside), dismiss, Some(editing.clone()), place.clone()),
        |cx| cx.collect("content", |cx| super::VStack(content).build(cx)),
    );
    let title = info.title.borrow().clone();
    let search = info.search.take();
    let own = cx.scope("searching", |cx| cx.state(false));
    let searching = search.as_ref().and_then(|s| s.presented.clone()).unwrap_or_else(|| own.binding());
    let is_searching = search.is_some() && searching.get();
    info.asked_search.set(is_searching);
    let hidden = is_searching || info.hides_bar.get() || info.covered.get();
    let large = !info.inline.get() && !title.is_empty() && !hidden;
    let beside = cx.env.side_bars;
    let item = if beside.is_some() { SIDE_ITEM } else { ITEM };
    let outer = cx.env.clone();
    if let Some(own) = info.scheme.get() {
        let mut env = (*outer).clone();
        env.scheme = own;
        cx.env = Rc::new(env);
    }
    let mut part = |cx: &mut BuildCx, key: &str, v: AnyView| children.append(&mut cx.collect(key, |cx| v.build(cx)));
    let untitled = title.is_empty();
    let dressed = |v: AnyView| AnyView::new(v.accessibility_hidden(untitled).dynamic_type_size(..=DynamicTypeSize::XxxLarge));
    let text = |v: Text| {
        let v = v.line_limit(1).foreground_style(Color::PRIMARY);
        AnyView::new(v.accessibility_add_traits(AccessibilityTraits::IS_HEADER))
    };
    let subtitle = info.subtitle.borrow().clone();
    let below = |font: Font| (!subtitle.is_empty()).then(|| Text(&subtitle).font(font).foreground_style(Color::SECONDARY).line_limit(1));
    // Two lines are smaller, to fit into the bar.
    let font = if subtitle.is_empty() { Font::HEADLINE } else { Font::SUBHEADLINE.weight(FontWeight::SEMIBOLD) };
    let small = text(Text(&title).font(font));
    let small = match info.title_menu.take() {
        Some(items) => {
            let arrow =
                Image::system("chevron.down").font(Font::system(9).weight(FontWeight::BOLD)).image_scale(ImageScale::Medium).foreground_style(Color::SECONDARY);
            let arrow = arrow.frame(Frame::new().width(17.33).height(17.33)).background(Circle().fill(Color::SECONDARY_SYSTEM_FILL)).accessibility_hidden(true);
            let label = HStack((small, arrow)).spacing(7.3);
            // Its rows are not items of the bar.
            AnyView::new(Menu(label, items).menu_order(MenuOrder::Fixed).button_style(ButtonStyle::Plain))
        }
        None => AnyView::new(small.allows_hit_testing(false)),
    };
    let side = if beside.is_some() { HorizontalAlignment::LEADING } else { HorizontalAlignment::CENTER };
    // As measured, two lines are a little below the middle.
    let lower = if subtitle.is_empty() { 0.0 } else { 1.2 };
    let small = VStack((small, below(Font::CAPTION.weight(FontWeight::MEDIUM)))).alignment(side).offset(0.0, lower);
    part(cx, "title", dressed(AnyView::new(small)));
    let shown = if large { title } else { String::new() };
    let below = below(Font::CAPTION).filter(|_| large);
    let (font, spacing) = match (beside.is_some(), below.is_some()) {
        (true, false) => (Font::TITLE, 0.0),
        (true, true) => (Font::TITLE2, -1.0),
        (false, _) => (Font::LARGE_TITLE, -5.8),
    };
    let more = if below.is_some() && beside.is_none() { SUBTITLE } else { 0.0 };
    let big = VStack((text(Text(shown).font(font.bold())), below)).alignment(HorizontalAlignment::LEADING).spacing(spacing);
    part(cx, "large", dressed(AnyView::new(big.allows_hit_testing(false))));
    let pop: Option<Rc<dyn Fn()>> = if back {
        let controller = controller.clone();
        Some(Rc::new(move || controller.pop()))
    } else {
        place.as_ref().and_then(|p| p.back())
    };
    let button = pop
        .filter(|_| !info.hides_back.get())
        .map(|pop| round_button("chevron.backward", FontWeight::MEDIUM, item, pop).accessibility_identifier("BackButton"));
    // At the far end of the sidebar itself, or else where that comes from.
    let toggle = toggle.map(|t| round_button("sidebar.leading", FontWeight::REGULAR, item, t).accessibility_identifier("ToggleSidebar"));
    let is_sidebar = cx.env.split.as_ref().is_some_and(|p| p.column == NavigationSplitViewColumn::Sidebar);
    let (hide, show) = if is_sidebar { (toggle, None) } else { (None, toggle) };
    part(cx, "back", AnyView::new(HStack((show, button)).spacing(12.0)));
    let items = info.toolbar.take();
    let scheme = cx.env.look();
    let items = cx.with_env(
        |e| {
            (e.nav, e.in_bar, e.stack, e.font, e.edit_mode) =
                (Some(context), true, Some(Axis::Horizontal), Font::BODY.weight(FontWeight::MEDIUM), Some(editing));
            (e.foreground, e.foreground_given) = (None, false);
            e.limit_type_size();
        },
        |cx| cx.collect("toolbar", |cx| items.build(cx)),
    );
    let (mut leading, mut trailing, mut bottom, mut principal, mut keyboard) = (vec![], vec![], vec![], vec![], vec![]);
    for item in items {
        let to = match item.bar_slot().unwrap_or_default().placement {
            ToolbarItemPlacement::TopBarLeading | ToolbarItemPlacement::CancellationAction => &mut leading,
            ToolbarItemPlacement::BottomBar => &mut bottom,
            ToolbarItemPlacement::Principal => &mut principal,
            ToolbarItemPlacement::Keyboard => &mut keyboard,
            _ => &mut trailing,
        };
        to.push(item);
    }
    trailing.append(&mut cx.collect("hide sidebar", |cx| hide.build(cx)));
    if let Some(search) = search.clone().filter(|_| beside.is_some() && !is_searching) {
        // A button beside the page opens the field.
        let button = super::toolbar::search_button(search.prompt, searching);
        let button = cx.with_env(
            |e| (e.in_bar, e.stack, e.font, e.foreground_given) = (true, Some(Axis::Horizontal), Font::BODY.weight(FontWeight::MEDIUM), false),
            |cx| cx.collect("search button", |cx| button.build(cx)),
        );
        if !bottom.is_empty() {
            bottom.append(&mut cx.collect("before search", |cx| super::ToolbarSpacer(SpacerSizing::Fixed).build(cx)));
        }
        bottom.extend(button);
    } else if let Some(search) = search.clone() {
        let field = super::toolbar::search_field(search, searching).dynamic_type_size(..=DynamicTypeSize::XxxLarge);
        let mut field = cx.collect("search", |cx| field.build(cx));
        if is_searching { bottom = field } else { bottom.append(&mut field) }
    }
    info.searching.set(hidden);
    // A large title beside buttons stays, and scrolls away by itself.
    let fixed = beside.is_some() && place.as_ref().is_some_and(|p| p.toggle().is_some());
    let (bar, tall) = match (beside, fixed || !large) {
        (None, _) => (BAR, LARGE + more),
        (_, true) => (SIDE_BAR, 0.0),
        _ => (0.0, SIDE_BAR),
    };
    info.large.set(if large { tall } else { 0.0 });
    let (has_bottom, has_keyboard) = (!bottom.is_empty(), !keyboard.is_empty());
    if let Some(node) = principal.into_iter().next() {
        children[1] = node;
    }
    let mut bars: Vec<Rc<ToolbarEl>> = Vec::with_capacity(4);
    for (key, items, height) in [("toolbar", trailing, item), ("leading", leading, item), ("bottom", bottom, BOTTOM), ("keyboard", keyboard, BOTTOM)] {
        let touch = cx.scope(key, |cx| (*cx.local(|| Rc::new(Touch::default()))).clone());
        let el: Rc<ToolbarEl> = Rc::new(ToolbarEl::new(Look::new(Glass::REGULAR, scheme), touch, height));
        bars.push(el.clone());
        children.push(Node::shared(cx.id.child(key), el, items));
    }
    let own_back = info.background.borrow().as_ref().map(|f| Paint::new(f, scheme));
    cx.env = outer;
    let (mut scopes, mut suggested) = (false, Vec::new());
    if let Some(search) = search.filter(|_| is_searching) {
        let query = search.text.get();
        let chosen = cx.scope("chosen", |cx| cx.state(None::<String>));
        let wanted = info.scopes.take().filter(|s| !query.is_empty() || s.activation == SearchScopeActivation::OnSearchPresentation);
        // Gone once one was chosen, until something else is typed.
        let asked = info.suggestions.take().filter(|_| chosen.get().as_ref() != Some(&query));
        let text = search.text;
        let choose = move |s: &str| {
            text.set(s);
            chosen.set(Some(s.to_string()));
        };
        suggested = asked.and_then(|v| super::toolbar::suggestions(v, Rc::new(choose), cx)).unwrap_or_default();
        if let Some(s) = wanted {
            let bar = s.picker.picker_style(PickerStyle::Scopes).padding(2.0).glass_effect(Glass::REGULAR, Capsule());
            children.append(&mut cx.collect("scopes", |cx| ZStack(bar).build(cx)));
            scopes = true;
        }
    }
    // They are in front of the page, which stays as it is.
    let covered = !suggested.is_empty();
    suggested.insert(0, children.remove(0));
    children.insert(0, Node::new(cx.id.child("covered"), CoveredEl(covered), suggested));
    let scheme = cx.env.look();
    let backdrop = cx.env.backdrop.resolve(scheme);
    info.backdrop.set(backdrop);
    let el = PageEl {
        info,
        large,
        hidden,
        scopes,
        has_bottom,
        has_keyboard,
        typing: Cell::default(),
        in_tabs: cx.env.in_tabs,
        beside,
        fixed,
        bar,
        tall,
        bars,
        hidden_bottom: Cell::default(),
        lead: if beside.is_some() {
            if cx.env.in_sheet { SIDE_SHEET_RIM } else { SIDE_LEAD }
        } else if !cx.env.in_sheet {
            0.0
        } else if cx.env.pad {
            PAD_RIM
        } else {
            SHEET_LEAD
        },
        own_back,
        in_sheet: cx.env.in_sheet,
        pad: cx.env.pad,
        no_title: cx.env.tab_bar_above,
        background: backdrop,
        sheet: cx.env.sheet.clone(),
        edge: edge_line(scheme),
        bleed: Cell::new(Insets::ZERO),
    };
    cx.id = cx.id.child("el");
    Node::new(cx.id, el, children)
}

/// A button on glass of its own, for a bar.
fn round_button(icon: &'static str, weight: FontWeight, side: f64, action: Rc<dyn Fn()>) -> impl View {
    let icon = Image::system(icon).font(Font::system(20).weight(weight)).foreground_style(Color::PRIMARY);
    let label = icon.frame(Frame::new().width(side).height(side)).glass_effect(Glass::REGULAR.interactive(), Circle());
    Button(label, move || action()).button_style(ButtonStyle::custom(|c| c.label))
}

/// Space beside the bar on the keyboard.
const KEYBOARD_SIDE: f64 = 20.0;

/// The line under a bar when nothing may show through it.
pub(super) fn edge_line(look: Appearance) -> Option<[f32; 4]> {
    look.reduce_transparency.then(|| Color::SEPARATOR.resolve(look))
}
/// Blurs what scrolls under a bar or a header, or covers it above a line.
pub(super) fn scroll_edge(cx: &mut PaintCx, rect: Rect, color: [f32; 4], line: Option<[f32; 4]>) {
    screen_edge(cx, rect, (ScrollEdgeEffectStyle::Hard, false), color, line);
}
/// How far a soft edge reaches past the bar.
const SOFT_EDGE: f64 = 24.0;
/// The same with either style, and with the bar at the bottom of the screen if
/// `bottom`.
fn screen_edge(cx: &mut PaintCx, rect: Rect, (style, bottom): (ScrollEdgeEffectStyle, bool), color: [f32; 4], line: Option<[f32; 4]>) {
    if let Some(line) = line {
        cx.fill_rect(rect, color);
        let hair = super::stacks::HAIRLINE;
        let edge = if bottom { Rect { y1: rect.y0 + hair, ..rect } } else { Rect { y0: rect.y1 - hair, ..rect } };
        return cx.fill_rect(edge, line);
    }
    let soft = style == ScrollEdgeEffectStyle::Soft;
    // A soft edge begins before the bar.
    let more = if soft { SOFT_EDGE } else { 0.0 };
    let rect = if bottom { Rect { y0: rect.y0 - more, ..rect } } else { Rect { y1: rect.y1 + more, ..rect } };
    cx.scene.ops.push(DrawOp::ScrollEdge { rect, color, soft, bottom, transform: cx.transform });
}

/// Children: content, inline title, large title, back button, then the items
/// at the trailing, leading and bottom edges and on the keyboard, and perhaps the
/// scopes of a search.
struct PageEl {
    info: Rc<NavInfo>,
    large: bool,
    /// Whether there is no navigation bar, as during a search.
    hidden: bool,
    scopes: bool,
    has_bottom: bool,
    /// There are items for the top of the keyboard, and it is there.
    has_keyboard: bool,
    typing: Cell<bool>,
    in_tabs: bool,
    /// Where the bars begin that are beside the page, if they are.
    beside: Option<f64>,
    /// The large title is in the bar and stays there.
    fixed: bool,
    /// Height of the bar, and of the large title below it.
    bar: f64,
    tall: f64,
    /// The items at the trailing and at the leading end, at the bottom and on the
    /// keyboard.
    bars: Vec<Rc<ToolbarEl>>,
    /// All items for the bottom are beside the page.
    hidden_bottom: Cell<bool>,
    /// Space above the bar's items.
    lead: f64,
    /// What the app wants behind the bar.
    own_back: Option<Paint>,
    in_sheet: bool,
    /// On an iPad, whose bars are closer to the edges.
    pad: bool,
    /// A tab bar is where the small title would be.
    no_title: bool,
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
        let bar = if self.scopes {
            SCOPES
        } else if self.hidden {
            // Beside the bars what is searched stays where it is under a title.
            if self.beside.is_some() && self.info.asked_search.get() { 58.67 } else { 0.0 }
        } else {
            top + self.bar + if self.large { self.tall } else { 0.0 }
        };
        let [content, inline, large, back, toolbar, leading, bottom, keyboard, scopes @ ..] = &mut n.children[..] else { return };
        let margin = match self.beside {
            Some(_) if self.in_sheet => SIDE_SHEET_RIM,
            Some(_) => 20.0,
            None => page_margin(size.width),
        };
        let rim = if self.pad { PAD_RIM } else { margin };
        let item = if self.beside.is_some() { SIDE_ITEM } else { ITEM };
        // Icons go beside the page, where there is room at the edge of the screen.
        let o = self.bleed.get();
        let column = match self.beside {
            Some(_) if o.x1 >= 60.0 => Some(size.width + 12.0),
            Some(_) if o.x0 >= 60.0 => Some(-12.0 - COLUMN),
            _ => None,
        };
        // Text goes up to it.
        let rim_after = if column.is_some() { 0.0 } else { rim };
        self.bars.iter().for_each(|b| b.column.set(column.map(|_| Point::ZERO)));
        let beside = column.is_some();
        let has_bottom = self.has_bottom && !(beside && ToolbarEl::leaves_row_empty(bottom, cx));
        self.hidden_bottom.set(!has_bottom);
        // Below: at the edge of the screen, on the keyboard, or on a tab bar.
        let inset = if self.in_tabs { 0.0 } else { self.bleed.get().y1 - cx.keyboard };
        let typing = cx.keyboard > 0.0;
        let on_keyboard = typing && self.has_keyboard;
        self.typing.set(on_keyboard);
        let (side, low) = if typing || inset <= 20.0 { (if typing { 8.0 } else { margin }, size.height - 8.0) } else { (28.0, size.height + inset - 28.0) };
        let end = if has_bottom { (low - BOTTOM - 8.0).min(size.height) } else { size.height };
        // Beside the page a search field goes on under the column.
        let (side, wide) = if beside { (margin, size.width + 12.0 + COLUMN - margin) } else { (side, size.width - 2.0 * side) };
        if let Some(x) = column {
            let height = ToolbarEl::column_height(bottom, cx);
            self.bars[2].column.set(Some(Point::new(x - side, size.height + inset - SIDE_RIM - height - (low - BOTTOM))));
            bottom.forget_layout();
        }
        bottom.place(Point::new(side, low - BOTTOM), Proposal::new(wide, BOTTOM), cx);
        // Its bar takes the place of the one at the bottom.
        let end = if on_keyboard { size.height - BOTTOM } else { end };
        // Without a keyboard it waits below the screen, to come up with the next.
        let y = if on_keyboard { end } else { size.height + self.bleed.get().y1 };
        keyboard.place(Point::new(KEYBOARD_SIDE, y), Proposal::new(size.width - 2.0 * KEYBOARD_SIDE, BOTTOM), cx);
        let safe = Rect { y0: cx.origin.y + bar, y1: if has_bottom || on_keyboard { cx.origin.y + end } else { cx.safe.y1 }, ..cx.safe };
        cx.with_safe(safe, |cx| {
            let area = Size::new(size.width, (end - bar).max(0.0));
            let p = Proposal::exact(area);
            let s = content.measure(p, cx);
            content.place(Alignment::CENTER.offset(area, s) + Vec2::new(0.0, bar), p, cx);
        });
        for c in scopes {
            c.place(Point::new(margin, 0.0), Proposal::exact(Size::new(size.width - 2.0 * margin, SCOPES)), cx);
        }
        let p = Proposal::new(None, item);
        // The column starts below the clock, and in a sheet not above its bar.
        let mut next = self.beside.map_or(0.0, |y| (y - cx.origin.y).max(top));
        let button = back.measure(p, cx);
        // It is in the column of the folded iPhone Duo. Unfolded it was not measured,
        // and stays beside the title.
        let button = match column.filter(|_| button.width > 0.0 && size.width < UNFOLDED) {
            Some(x) => {
                back.place(Point::new(x, next), p, cx);
                next += COLUMN + SIDE_GAP;
                Size::ZERO
            }
            None => {
                back.place(Point::new(rim, top), p, cx);
                button
            }
        };
        let lead = rim + if button.width > 0.0 { button.width + 12.0 } else { 0.0 };
        // Their places in the column depend on where the row is, and its width does not.
        let mut place = |n: &mut Node, bar: usize, x: &dyn Fn(f64) -> f64, cx: &mut LayoutCx| {
            n.forget_layout();
            let s = n.measure(p, cx);
            let x = x(s.width);
            if let Some(at) = column {
                self.bars[bar].column.set(Some(Point::new(at - x, next - top)));
                n.forget_layout();
                let height = ToolbarEl::column_height(n, cx);
                next += if height > 0.0 { height + SIDE_GAP } else { 0.0 };
            }
            n.place(Point::new(x, top), p, cx);
            s
        };
        // Beside a large title there is no room before it.
        let ends = beside && self.large;
        let leads = place(leading, 1, &|w| if ends { size.width - rim_after - w } else { lead }, cx);
        let taken = if ends && leads.width > 0.0 { leads.width + 8.0 } else { 0.0 };
        let tools = place(toolbar, 0, &|w| size.width - rim_after - taken - w, cx);
        let after = if tools.width + taken > 0.0 { tools.width + taken + rim_after + 8.0 } else { rim };
        let leads = if ends { Size::ZERO } else { leads };
        // Centred, unless the items leave no room for that.
        let before = if lead + leads.width > rim { lead + leads.width + 8.0 } else { margin };
        if beside {
            // Beside the bars titles are at the start.
            let x = if lead + leads.width > rim { lead + leads.width + 12.0 } else { margin };
            let q = Proposal::new((size.width - x - after).max(size.width * 0.3), None);
            for title in [inline, large] {
                let s = title.measure(q, cx);
                title.place(Point::new(x, top + (item - s.height) / 2.0), q, cx);
            }
            return;
        }
        let after = tools.width + rim + 8.0;
        let q = Proposal::new((size.width - 2.0 * before.max(after)).max(size.width * 0.3).max(if self.pad { size.width - before - after } else { 0.0 }), None);
        let s = inline.measure(q, cx);
        let x = (size.width - s.width) / 2.0;
        // On an iPad it moves over instead of getting shorter.
        let x = if self.pad && (x < before || x + s.width > size.width - after) { before } else { x };
        inline.place(Point::new(x, top + (item - s.height) / 2.0), q, cx);
        let q = Proposal::new(size.width - 2.0 * margin, None);
        let s = large.measure(q, cx);
        // As measured, two lines are a little above the middle.
        let up = if self.tall > LARGE { 1.5 } else { 0.0 };
        let at = Point::new(margin, top + self.bar + (self.tall - s.height) / 2.0 - up);
        large.place(at, q, cx);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let [content, inline, large, back, toolbar, leading, bottom, keyboard, scopes @ ..] = &n.children[..] else { return };
        let o = self.bleed.get();
        let [r, g, b, a] = self.background;
        let a = a * self.sheet.as_ref().map_or(1.0, |s| s.solidity()) as f32;
        cx.fill_rect(Rect::new(-o.x0, -o.y0, cx.size.width + o.x1, cx.size.height + o.y1), [r, g, b, a]);
        self.info.edge_done.set(false);
        content.paint(cx);
        let scroll = self.info.scroll.get();
        let room = if self.large { self.tall } else { 0.0 };
        // The small title takes over as the large one reaches the bar.
        let shown = match self.beside {
            // It has no other title.
            Some(_) if self.large => 0.0,
            _ if self.large => ((scroll - LARGE * 0.7) / (LARGE * 0.3)).clamp(0.0, 1.0),
            _ => 1.0,
        };
        let faded = |cx: &mut PaintCx, title: &Node, alpha: f64| match alpha {
            a if a >= 1.0 => title.paint(cx),
            a if a > 0.0 => {
                cx.push_opacity(a);
                title.paint(cx);
                cx.pop();
            }
            _ => {}
        };
        // Content under the bar blurs, once there is some.
        let covered = if self.hidden { 0.0 } else { ((scroll - room) / 8.0).clamp(0.0, 1.0) };
        let covered = match self.info.background_visibility.get() {
            Visibility::Hidden => 0.0,
            Visibility::Visible if !self.hidden => 1.0,
            _ => covered,
        };
        let own_back = self.own_back.as_ref().filter(|_| covered > 0.0);
        if let Some(back) = own_back {
            // A colour goes on behind a large title.
            let end = self.lead + self.bar + (room - scroll.max(0.0)).max(0.0);
            let rect = Rect::new(-o.x0, -o.y0, cx.size.width + o.x1, end);
            let mut numbers = Vec::new();
            back.animatable(&mut numbers);
            cx.push_opacity(covered);
            back.fill(cx, rect.to_path(0.1), rect, &numbers);
            cx.pop();
        }
        if self.beside.is_some() {
            // Words beside a large title scroll away with it.
            self.bars[..2].iter().for_each(|b| b.gone.set(if self.large && !self.fixed { scroll } else { 0.0 }));
        }
        if self.large {
            let gone = if self.fixed { 0.0 } else { scroll };
            cx.with_transform(Affine::translate((0.0, -gone)), |cx| faded(cx, large, 1.0 - shown));
        }
        if own_back.is_none() && covered > 0.0 && self.bar > 0.0 && !self.info.edge_done.get() {
            let rect = Rect::new(-o.x0, -o.y0, cx.size.width + o.x1, self.lead + self.bar);
            cx.push_opacity(covered);
            screen_edge(cx, rect, (self.info.edge_styles.get().0, false), self.info.backdrop.get(), self.edge);
            cx.pop();
        }
        // The same above what is at the bottom, if it is asked for.
        let style = self.info.edge_styles.get().1;
        let more = (self.info.below.get() / 8.0).clamp(0.0, 1.0);
        if style != ScrollEdgeEffectStyle::Automatic && more > 0.0 {
            let top = if self.has_bottom && !self.hidden_bottom.get() { bottom.frame.y0 } else { cx.size.height } - 10.0;
            cx.push_opacity(more);
            let rect = Rect::new(-o.x0, top, cx.size.width + o.x1, cx.size.height + o.y1);
            screen_edge(cx, rect, (style, true), self.info.backdrop.get(), self.edge);
            cx.pop();
        }
        if !self.hidden && !self.no_title {
            faded(cx, inline, shown);
        }
        if self.info.bars_apart.get() {
            return;
        }
        if !self.hidden {
            back.paint(cx);
            leading.paint(cx);
            toolbar.paint(cx);
        }
        scopes.iter().for_each(|c| c.paint(cx));
        if self.typing.get() { keyboard.paint(cx) } else { bottom.paint(cx) }
    }
    fn child_visible(&self, _: &Node, index: usize) -> bool {
        match index {
            1..6 => !self.hidden,
            6 => !self.typing.get(),
            7 => self.typing.get(),
            _ => true,
        }
    }
    /// What has scrolled under the bar cannot be touched there.
    fn child_takes_hits_at(&self, _: &Node, index: usize, at: Point) -> bool {
        index != 0 || self.hidden || at.y >= self.lead + self.bar
    }
    /// The bar goes before the content, with the title that is showing.
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        cx.screen(("page", n.id));
        let scroll = self.info.scroll.get();
        let is_large = self.large && (self.fixed || scroll < self.tall * 0.85);
        let scroll = if self.fixed { 0.0 } else { scroll };
        let below = if self.typing.get() { 7 } else { 6 };
        if self.hidden {
            // From top to bottom.
            return n.access_some((8..n.children.len()).chain([0, below]), cx);
        }
        n.access_some([3, 5], cx);
        if is_large {
            n.access_some([4], cx);
            cx.with_transform(Affine::translate((0.0, -scroll)), |cx| n.access_some([2], cx));
        } else {
            n.access_some([1, 4], cx);
        }
        n.access_some([0, below], cx);
    }
    fn is_opaque(&self) -> bool {
        true
    }
}

/// A page, and what is in front of it while the user is searching.
struct CoveredEl(bool);
impl Element for CoveredEl {
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        for c in &mut n.children {
            let s = c.measure(p, cx);
            c.place(Alignment::CENTER.offset(size, s), p, cx);
        }
    }
    fn child_visible(&self, _: &Node, index: usize) -> bool {
        (index > 0) == self.0
    }
}

/// The corners of a page that goes `bleed` past its frame to the edges of the
/// screen.
pub(super) fn page_corner(bleed: Insets) -> f64 {
    if bleed.y0 >= 44.0 { SCREEN_CORNER } else { 0.0 }
}
/// A page coming in over another one, of which `p` is there. `page` is its area
/// and its corners.
pub(super) fn paint_push(p: f64, previous: &Node, top: &Node, rtl: bool, (page, corner): (Rect, f64), cx: &mut PaintCx) {
    // Pages come from where text ends.
    let w = cx.size.width * if rtl { -1.0 } else { 1.0 };
    cx.with_transform(Affine::translate((-0.3 * w * p, 0.0)), |cx| previous.paint(cx));
    cx.fill_rect(page, [0.0, 0.0, 0.0, 0.1 * p as f32]);
    cx.with_transform(Affine::translate((w * (1.0 - p), 0.0)), |cx| {
        cx.shadow(page, corner, 24.0, [0.0, 0.0, 0.0, 0.12 * p.min(1.0) as f32]);
        cx.push_clip(super::shapes::smooth_rect(page, [corner; 4]));
        top.paint(cx);
        cx.pop();
    });
}

struct StackEl {
    controller: Rc<Controller>,
    /// Told that this is what a tap on the current tab goes back in.
    tab: Option<Rc<super::TabTop>>,
    infos: Vec<Rc<NavInfo>>,
    /// The user wants less motion.
    still: bool,
    bleed: Cell<Insets>,
}
impl StackEl {
    /// The view that the top page grows out of.
    fn zoom(&self) -> Option<MatchKey> {
        self.infos.last().filter(|_| self.infos.len() > 1).and_then(|i| i.zoom.get())
    }
    /// The whole page, also under the bars at the edges of the screen, and the
    /// radius of the screen's corners.
    fn page(&self, size: Size) -> (Rect, f64) {
        let o = self.bleed.get();
        (Rect::new(-o.x0, -o.y0, size.width + o.x1, size.height + o.y1), page_corner(o))
    }

    /// A page on its way out of a view, or back. A finger may hold it.
    fn paint_zoom(&self, key: MatchKey, p: f64, previous: &Node, top: &Node, cx: &mut PaintCx) {
        let (page, corner) = self.page(cx.size);
        if self.still {
            // Without movement it fades.
            previous.paint(cx);
            cx.push_opacity(p.clamp(0.0, 1.0));
            top.paint(cx);
            return cx.pop();
        }
        let c = page.center().to_vec2();
        let back = Affine::translate(c) * Affine::scale(1.0 - 0.08 * p) * Affine::translate(-c);
        let outer = (cx.zooming.replace(key), cx.zoomed.take());
        cx.with_transform(back, |cx| previous.paint(cx));
        let source = std::mem::replace(&mut cx.zoomed, outer.1);
        cx.zooming = outer.0;
        cx.fill_rect(page, [0.0, 0.0, 0.0, 0.15 * p.clamp(0.0, 1.0) as f32]);
        let to_here = (cx.transform * back).inverse();
        // Without the view it comes from the middle.
        let small = Rect::from_center_size(page.center(), page.size() * 0.4);
        let (from, round) = source.as_ref().map_or((small, 30.0), |s| (to_here.transform_rect_bbox(s.place), s.corner));
        let to = self.pulled(page);
        let mix = |a: f64, b: f64| a + (b - a) * p;
        let r = Rect::new(mix(from.x0, to.x0), mix(from.y0, to.y0), mix(from.x1, to.x1).max(mix(from.x0, to.x0) + 1.0), mix(from.y1, to.y1));
        let scale = r.width() / page.width();
        let radius = mix(round, corner.max(40.0 * (1.0 - to.width() / page.width()).min(1.0)) * scale).max(0.0);
        cx.shadow(r, radius, 40.0, [0.0, 0.0, 0.0, 0.3 * p.clamp(0.0, 1.0) as f32]);
        cx.push_clip(super::shapes::smooth_rect(r, [radius; 4]));
        let shown = (p / 0.4).clamp(0.0, 1.0);
        cx.push_opacity(shown);
        cx.with_transform(Affine::translate(r.origin().to_vec2()) * Affine::scale(scale) * Affine::translate(-page.origin().to_vec2()), |cx| top.paint(cx));
        cx.pop();
        if let Some(s) = source.filter(|_| shown < 1.0) {
            let place = cx.transform * Affine::translate(r.origin().to_vec2()) * Affine::scale(r.width() / s.place.width().max(1.0));
            let by = place * Affine::translate(-s.place.origin().to_vec2());
            cx.push_opacity(1.0 - shown);
            cx.scene.ops.extend(s.ops.iter().map(|op| op.transformed(by)));
            cx.pop();
        }
        cx.pop();
    }
    /// Where a finger has dragged the page to: smaller, and under the finger.
    fn pulled(&self, page: Rect) -> Rect {
        let (x, y) = self.controller.pull.get();
        let pull = Vec2::new(x.value().0, y.value().0);
        let scale = 1.0 - (0.64 * pull.hypot() / page.height().max(1.0)).min(0.5);
        let grabbed = self.controller.grabbed.get();
        Rect::from_origin_size(grabbed + pull - (grabbed - page.origin()) * scale, page.size() * scale)
    }

    /// Paints the bars of two pages while one takes over from the other: glass
    /// stays where it is and changes its shape, and what is on it blurs over.
    fn paint_bars(&self, t: f64, previous: &Node, top: &Node, cx: &mut PaintCx) {
        let infos = &self.infos[self.infos.len() - 2..];
        let part = |page: usize, index: usize| {
            let node = if page == 0 { previous } else { top };
            let hidden = infos[page].searching.get() && index != 6;
            node.children.get(index).filter(|_| !hidden).map(|n| (n, node.frame.origin().to_vec2()))
        };
        let steady = t.clamp(0.0, 1.0);
        // The old items are gone before the new ones are clear.
        let shown = [(1.0 - steady / 0.5).max(0.0), ((steady - 0.35) / 0.65).max(0.0)];
        let there = |b: &Option<(&Node, Vec2)>| b.is_some_and(|b| b.0.frame.width() > 0.0);
        let (old, new) = (part(0, 3), part(1, 3));
        match (there(&old), there(&new)) {
            (_, true) | (true, _) => {
                let ((n, at), alpha) = match (there(&old), new.filter(|_| there(&new)), old) {
                    (true, Some(b), _) => (b, 1.0),
                    (_, Some(b), _) => (b, steady),
                    (_, _, Some(b)) => (b, 1.0 - steady),
                    _ => return,
                };
                cx.push_opacity(alpha);
                cx.with_transform(Affine::translate(at), |cx| n.paint(cx));
                cx.pop();
            }
            _ => {}
        }
        for index in [4, 5, 6] {
            let sides = [part(0, index), part(1, index)];
            let glass = sides.map(|s| s.and_then(|(n, at)| Some((n.el.platters(n)?, at + n.frame.origin().to_vec2()))));
            let look = glass.iter().flatten().map(|g| g.0.0).next();
            let mut rects = glass.map(|g| g.map_or(vec![], |((_, all), at)| all.into_iter().map(|r| r + at).collect::<Vec<Rect>>()));
            if index == 4 {
                // Those at the end belong together.
                rects.iter_mut().for_each(|r| r.reverse());
            }
            for i in 0..rects[0].len().max(rects[1].len()) {
                let Some(look) = look else { break };
                let swell = if self.still { 0.0 } else { 4.0 } * (std::f64::consts::PI * steady).sin();
                let (r, alpha) = match (rects[0].get(i), rects[1].get(i)) {
                    (Some(a), Some(b)) => {
                        let mix = |a: f64, b: f64| a + (b - a) * t;
                        (Rect::new(mix(a.x0, b.x0), mix(a.y0, b.y0), mix(a.x1, b.x1), mix(a.y1, b.y1)).inflate(swell, swell), 1.0)
                    }
                    (Some(a), None) => (a.inflate(-8.0 * steady, -8.0 * steady), 1.0 - steady),
                    (None, Some(b)) => (b.inflate(-8.0 * (1.0 - steady), -8.0 * (1.0 - steady)), steady),
                    _ => continue,
                };
                cx.push_opacity(alpha);
                cx.glass(look, r, r.height().min(r.width()) / 2.0, None);
                cx.pop();
            }
            for (side, alpha) in sides.into_iter().zip(shown) {
                let Some((n, at)) = side.filter(|_| alpha > 0.0) else { continue };
                cx.with_transform(Affine::translate(at + n.frame.origin().to_vec2()), |cx| {
                    for c in &n.children {
                        cx.push_opacity(alpha);
                        // Glass needs to see what is behind it.
                        if c.wears_glass() || c.bar_slot().is_some_and(|s| s.grows) {
                            c.paint(cx)
                        } else {
                            cx.blurred(7.0 * (1.0 - alpha), |cx| c.paint(cx))
                        }
                        cx.pop();
                    }
                });
            }
        }
    }
}
impl Element for StackEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        self.bleed.set(cx.overflow(size, Edge::ALL));
        n.children.iter_mut().for_each(|c| c.place(Point::ZERO, Proposal::exact(size), cx));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let Some((top, below)) = n.children.split_last() else { return };
        if let Some(tab) = &self.tab {
            tab.pages.replace(Rc::downgrade(&self.controller));
        }
        let c = &self.controller;
        let Some(previous) = below.last() else { return top.paint(cx) };
        let zoom = self.zoom();
        let (p, sliding) = if zoom.is_some() { c.zoom.get().value() } else { c.progress.get().value() };
        let (bars, morphing) = c.bars.get().value();
        let (x, y) = c.pull.get();
        let pulled = zoom.is_some() && (x.value() != (0.0, false) || y.value() != (0.0, false));
        cx.animating |= sliding || morphing || x.value().1 || y.value().1;
        let apart = sliding || morphing || pulled || p != 1.0;
        let infos = &self.infos[self.infos.len() - 2..];
        infos.iter().for_each(|i| i.bars_apart.set(apart));
        match zoom {
            _ if !sliding && !pulled && p >= 1.0 => top.paint(cx),
            Some(key) => self.paint_zoom(key, p, previous, top, cx),
            None => paint_push(p, previous, top, n.rtl, self.page(cx.size), cx),
        }
        if apart {
            self.paint_bars(bars, previous, top, cx);
            infos.iter().for_each(|i| i.bars_apart.set(false));
        }
        if c.popping.get() && !sliding && !morphing && p == 0.0 {
            c.finish_pop();
        }
    }
    fn child_visible(&self, n: &Node, index: usize) -> bool {
        index + 1 == n.children.len()
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        if n.children.len() < 2 {
            return None;
        }
        let (a, b) = (self.controller.clone(), self.controller.clone());
        let drag = if self.zoom().is_some() {
            let height = n.frame.height();
            Drag {
                axis: None,
                min_distance: 10.0,
                leading_edge: None,
                accepts: Some(Rc::new(|by| by.y > by.x.abs() || by.x > by.y.abs())),
                in_window: false,
                changed: Rc::new(move |v| {
                    a.grabbed.set(v.start_location);
                    a.pull.set((Tween::at(v.translation.x), Tween::at(v.translation.y)));
                    request_repaint();
                }),
                ended: Rc::new(move |v| {
                    if (v.translation + v.velocity * 0.15).hypot() > height * 0.16 {
                        return b.pop();
                    }
                    let (mut x, mut y) = b.pull.get();
                    x.throw(0.0, v.velocity.x, ZOOM_IN);
                    y.throw(0.0, v.velocity.y, ZOOM_IN);
                    b.pull.set((x, y));
                    request_repaint();
                }),
            }
        } else {
            let width = n.frame.width();
            let side = if n.rtl { -1.0 } else { 1.0 };
            Drag {
                axis: Some(Axis::Horizontal),
                min_distance: 8.0,
                leading_edge: Some(if n.rtl { 24.0 - width } else { 24.0 }),
                accepts: None,
                in_window: false,
                changed: Rc::new(move |v| {
                    a.progress.set(Tween::at(1.0 - (v.translation.x * side / width).clamp(0.0, 1.0)));
                    request_repaint();
                }),
                ended: Rc::new(move |v| {
                    // Judged by where the finger was heading, like iOS.
                    if (v.translation.x + v.velocity.x * 0.15) * side > width / 2.0 { b.pop() } else { b.animate_to(1.0) }
                }),
            }
        };
        Some(Gesture { drag: Some(drag), ..Gesture::default() })
    }
    fn back(&self) -> Option<Rc<dyn Fn()>> {
        let c = self.controller.clone();
        (!c.is_empty()).then(|| Rc::new(move || c.pop()) as Rc<dyn Fn()>)
    }
    fn allows_transition(&self) -> bool {
        false
    }
}

/// Pushes a page onto the enclosing [`struct@NavigationStack`] when tapped.
#[derive(Clone)]
pub struct NavigationLink<L> {
    label: L,
    to: Origin,
}
impl<L> NavigationLink<L> {
    fn value_tag(&self) -> Option<Rc<dyn Any>> {
        if let Origin::Value(v) = &self.to { Some(v.value.clone()) } else { None }
    }
}
/// In `ui!`: `NavigationLink("About") { AboutPage() }`, or `NavigationLink("Hanoi",
/// value: Route::City)`.
#[allow(non_snake_case)]
pub fn NavigationLink<V: View>(label: impl IntoLabel, destination: impl Fn() -> V + 'static) -> NavigationLink<impl View> {
    NavigationLink { label: label.into_label(), to: Origin::View(Id::ROOT, Rc::new(move || AnyView::new(destination()))) }
}
impl NavigationLink<()> {
    /// Leads to what `.navigationDestination(for: ..)` makes of `value`. In
    /// `ui!`: `NavigationLink("Title", value: ..)`.
    pub fn value(label: impl IntoLabel, value: impl PartialEq + 'static) -> NavigationLink<impl View> {
        NavigationLink { label: label.into_label(), to: Origin::Value(PathValue::new(value)) }
    }
}
primitive!([L: View] NavigationLink<L>, |this, cx| {
    // In a list that selects such values it is a row like others.
    if let (Some(row), Some(tag)) = (cx.env.row.clone(), this.value_tag())
        && cx.env.list.as_ref().is_some_and(|l| l.selects(&*tag))
    {
        cx.tell_row(move |_| _ = row.tag.replace(Some(tag.clone())));
        let arrow = (cx.env.split.is_none() || cx.env.window.horizontal == UserInterfaceSizeClass::Compact).then(chevron);
        return HStack((this.label, Spacer(), arrow)).accessibility_add_traits(AccessibilityTraits::IS_BUTTON).build(cx);
    }
    let controller = cx.env.nav.as_ref().map(|n| n.controller.clone());
    let place = cx.env.split.clone();
    let mut to = this.to;
    if let Origin::View(id, build) = &mut to {
        *id = cx.id;
        // The page it leads to may have new code.
        if let Some(c) = controller.as_ref().filter(|_| cx.store.everything) {
            let changed = c.renew(cx.id, build);
            // While the stack is built, the page follows anyway.
            if changed && !cx.store.running.contains(&c.owner.id) {
                c.owner.refresh();
            }
            place.iter().for_each(|p| p.renew(cx.id, build));
        }
    }
    let push = move || {
        let Some(c) = &controller else { return };
        let beside = place.as_ref().filter(|p| c.in_column.get() && p.column != NavigationSplitViewColumn::Detail);
        match (&to, beside) {
            (Origin::Value(v), Some(place)) => {
                let (c, v) = (c.clone(), v.clone());
                place.show(Origin::View(Id::ROOT, Rc::new(move || c.view(&Origin::Value(v.clone())))));
            }
            (to, Some(place)) => place.show(to.clone()),
            (Origin::Value(v), _) => c.push_value(v.clone()),
            (to, _) => c.push(to.clone()),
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
