//! Two or three columns side by side, or one after the other where there is
//! less room. Numbers are in `docs/src/ios-27-metrics.md`.

use super::navigation::{Origin, page_corner, paint_push};
use super::*;
use crate::accessibility::AccessCx;
use crate::animation::Animation;
use crate::element::*;
use crate::env::UserInterfaceSizeClass;
use crate::geometry::*;
use crate::scene::DrawOp;
use crate::state::{Binding, Scope, request_repaint, with_animation};
use crate::style::*;
use crate::view::{AnyView, View, component, primitive};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Width of the first column of two and of three, and of the middle one.
const SIDEBAR: f64 = 320.0;
const NARROW: f64 = 280.0;
const CONTENT: f64 = 340.0;
/// The last column gets at least this much, or the first one covers it.
const DETAIL: f64 = 450.0;
const MOVE: Animation = Animation::spring(0.4, 1.0);
const PUSH: Animation = Animation::spring(0.3, 1.0);

/// Which columns of a [`struct@NavigationSplitView`] are in sight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavigationSplitViewVisibility {
    /// As many as fit well: fewer in a window that is higher than wide.
    #[default]
    Automatic,
    All,
    /// The last two.
    DoubleColumn,
    DetailOnly,
}
impl NavigationSplitViewVisibility {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const ALL: Self = Self::All;
    pub const DOUBLE_COLUMN: Self = Self::DoubleColumn;
    pub const DETAIL_ONLY: Self = Self::DetailOnly;
}
/// A column of a [`struct@NavigationSplitView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum NavigationSplitViewColumn {
    #[default]
    Sidebar,
    Content,
    Detail,
}
use NavigationSplitViewColumn as Column;
use NavigationSplitViewVisibility as Visible;
impl NavigationSplitViewColumn {
    pub const SIDEBAR: Self = Self::Sidebar;
    pub const CONTENT: Self = Self::Content;
    pub const DETAIL: Self = Self::Detail;
}
/// How columns share the room, for `.navigationSplitViewStyle(..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavigationSplitViewStyle {
    /// The last column makes room, unless it would become too narrow.
    #[default]
    Automatic,
    /// The last column makes room for the others.
    Balanced,
    /// The last column stays as it is, and the others cover it.
    ProminentDetail,
}
impl NavigationSplitViewStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const BALANCED: Self = Self::Balanced;
    pub const PROMINENT_DETAIL: Self = Self::ProminentDetail;
}

/// The column that a view is in.
pub struct SplitPlace {
    split: Rc<SplitState>,
    pub(super) column: Column,
}
/// Says whether a list has a selection, and drops it.
type Selected = (Rc<dyn Fn() -> bool>, Rc<dyn Fn()>);

struct SplitState {
    owner: Scope,
    three: Cell<bool>,
    /// Columns are shown one at a time.
    compact: Cell<bool>,
    visible: RefCell<Option<Binding<Visible>>>,
    preferred: RefCell<Option<Binding<Column>>>,
    /// The window is wider than high, and wide enough for all columns.
    wide: Cell<bool>,
    /// The first column covers the others.
    covers: Cell<bool>,
    /// What links show instead of the content and the detail.
    shown: RefCell<[Option<Origin>; 2]>,
    /// The selections of the lists in the first two columns.
    selected: RefCell<[Option<Selected>; 2]>,
    /// Which of them there were in the last run.
    held: Cell<[bool; 2]>,
    /// Widths that the columns asked for.
    widths: Cell<[Option<f64>; 3]>,
    /// The column in front when there is only one, and the one it came from or
    /// goes back to.
    front: Cell<Option<Column>>,
    behind: Cell<Column>,
    /// How far the front one has come in.
    progress: Cell<Tween>,
    leaving: Cell<bool>,
}
impl SplitState {
    fn new(owner: Scope) -> Self {
        SplitState {
            owner,
            three: Cell::default(),
            compact: Cell::default(),
            visible: RefCell::default(),
            preferred: RefCell::default(),
            wide: Cell::new(true),
            covers: Cell::default(),
            shown: RefCell::default(),
            selected: RefCell::default(),
            held: Cell::default(),
            widths: Cell::default(),
            front: Cell::default(),
            behind: Cell::default(),
            progress: Cell::new(Tween::at(1.0)),
            leaving: Cell::default(),
        }
    }
    /// Which columns to show side by side.
    fn visible(&self) -> Visible {
        let asked = self.visible.borrow().as_ref().map(Binding::get).unwrap_or_default();
        match (asked, self.three.get()) {
            (Visible::Automatic, _) if !self.wide.get() => Visible::DetailOnly,
            (Visible::Automatic, true) => Visible::DoubleColumn,
            (Visible::Automatic | Visible::DoubleColumn, false) => Visible::All,
            (v, _) => v,
        }
    }
    fn show(&self, visible: Visible) {
        let binding = self.visible.borrow().clone();
        with_animation(MOVE, || binding.into_iter().for_each(|b| b.set(visible)));
    }
    /// Shows the next column that is hidden, or hides the first one.
    fn toggle(&self) {
        self.show(match (self.visible(), self.three.get()) {
            (Visible::DetailOnly, true) => Visible::DoubleColumn,
            (Visible::DetailOnly, false) | (Visible::DoubleColumn, _) => Visible::All,
            (_, true) => Visible::DoubleColumn,
            (_, false) => Visible::DetailOnly,
        });
    }
    /// The first column in sight has the button.
    fn has_toggle(&self, column: Column) -> bool {
        let first = match self.visible() {
            Visible::DetailOnly => Column::Detail,
            Visible::DoubleColumn => Column::Content,
            _ => Column::Sidebar,
        };
        !self.compact.get() && column == first
    }
    fn after(&self, column: Column) -> Column {
        if column == Column::Sidebar && self.three.get() { Column::Content } else { Column::Detail }
    }
    fn before(&self, column: Column) -> Column {
        if column == Column::Detail && self.three.get() { Column::Content } else { Column::Sidebar }
    }
    /// The column to start with when there is only room for one: the one after
    /// the last selection.
    fn first_front(&self) -> Column {
        let selected = self.selected.borrow();
        let has = |i: usize| selected[i].as_ref().is_some_and(|s| (s.0)()) || self.shown.borrow()[i].is_some();
        match (has(0), has(1)) {
            (_, true) => Column::Detail,
            (true, _) => self.after(Column::Sidebar),
            _ => Column::Sidebar,
        }
    }
    fn front(&self) -> Column {
        self.front.get().unwrap_or_default()
    }
    /// Goes on to a column where there is room for one, in one movement.
    fn go_to(&self, column: Column) {
        let front = self.front();
        if !self.compact.get() || (front == column && !self.leaving.get()) {
            return;
        }
        self.finish();
        let deeper = column > self.front();
        let mut t = Tween::at(if deeper { 0.0 } else { 1.0 });
        t.retarget(if deeper { 1.0 } else { 0.0 }, PUSH);
        self.progress.set(t);
        self.leaving.set(!deeper);
        if deeper {
            self.behind.set(self.front());
            self.front.set(Some(column));
        } else {
            self.behind.set(column);
        }
        let preferred = self.preferred.borrow().clone();
        preferred.into_iter().filter(|p| p.get() != column).for_each(|p| p.set(column));
        self.owner.refresh();
        request_repaint();
    }
    /// Which lists have a selection.
    fn holds(&self) -> [bool; 2] {
        let selected = self.selected.borrow().clone();
        selected.map(|s| s.is_some_and(|s| (s.0)()))
    }
    /// Where code leads by selecting something, or by dropping the selection.
    /// Taps have done that by themselves.
    fn follow(&self) -> Option<Column> {
        let (now, front) = (self.holds(), self.front());
        let before = self.held.replace(now);
        [Column::Sidebar, Column::Content].into_iter().find_map(|c| {
            let (is, was) = (now[c as usize], before[c as usize]);
            match () {
                () if is && !was && front == c => Some(self.after(c)),
                () if was && !is && front > c && !self.leaving.get() => Some(c),
                () => None,
            }
        })
    }
    /// Goes back by one column, whose list has nothing selected then.
    fn go_back(&self) {
        let to = self.before(self.front());
        self.shown.borrow_mut()[to as usize] = None;
        let clear = self.selected.borrow()[to as usize].as_ref().map(|s| s.1.clone());
        clear.into_iter().for_each(|f| f());
        self.go_to(to);
    }
    fn finish(&self) {
        if self.leaving.replace(false) {
            self.front.set(Some(self.behind.get()));
            self.progress.set(Tween::at(1.0));
            self.owner.refresh();
        }
    }
}
impl SplitPlace {
    /// The button that shows and hides the first column, for the bar of this one.
    pub(super) fn toggle(&self) -> Option<Rc<dyn Fn()>> {
        let split = self.split.clone();
        split.has_toggle(self.column).then(|| Rc::new(move || split.toggle()) as Rc<dyn Fn()>)
    }
    /// Leads to the column before when only one is in sight.
    pub(super) fn back(&self) -> Option<Rc<dyn Fn()>> {
        let split = self.split.clone();
        (split.compact.get() && self.column != Column::Sidebar).then(|| Rc::new(move || split.go_back()) as Rc<dyn Fn()>)
    }
    /// Whether it is a pane beside the others that lets them through.
    pub(super) fn is_pane(&self) -> bool {
        self.column == Column::Sidebar && !self.split.compact.get()
    }
    pub(super) fn is_middle(&self) -> bool {
        self.column == Column::Content && !self.split.compact.get()
    }
    /// Shows something that a link leads to in the next column.
    pub(super) fn show(&self, origin: Origin) {
        self.split.shown.borrow_mut()[self.column as usize] = Some(origin);
        self.split.owner.refresh();
        self.split.go_to(self.split.after(self.column));
    }
    /// Replaces what a link has shown in the next column by its new code.
    pub(super) fn renew(&self, link: Id, new: &Rc<dyn Fn() -> AnyView>) {
        if let Some(Origin::View(id, build)) = &mut self.split.shown.borrow_mut()[self.column as usize % 2]
            && *id == link
        {
            *build = new.clone();
            self.split.owner.refresh();
        }
    }
    /// Remembers the selection of a list in this column.
    pub(super) fn selects(&self, holds: Rc<dyn Fn() -> bool>, clear: Rc<dyn Fn()>) {
        if self.column != Column::Detail {
            self.split.selected.borrow_mut()[self.column as usize] = Some((holds, clear));
        }
    }
    /// A row was chosen, which the next column is about.
    pub(super) fn chose(&self) {
        if self.column != Column::Detail {
            self.split.shown.borrow_mut()[self.column as usize] = None;
            self.split.owner.refresh();
            self.split.go_to(self.split.after(self.column));
        }
    }
    pub(super) fn ask_for_width(&self, width: f64) {
        let mut widths = self.split.widths.get();
        if widths[self.column as usize].replace(width) != Some(width) {
            self.split.widths.set(widths);
            self.split.owner.refresh();
        }
    }
}

/// Views in two or three columns, where what is chosen in one is shown in the
/// next. On iPhones and in narrow windows they come one after the other, as in a
/// [`struct@NavigationStack`]. They keep their state when the window changes.
///
/// ```ignore
/// NavigationSplitView {
///     List(selection: $folder) { .. }
/// } detail: {
///     FolderView(self.folder.get())
/// }
/// ```
///
/// Three columns have a `content:` before the `detail:`.
#[derive(Clone)]
pub struct NavigationSplitView<S> {
    sidebar: S,
    content: Option<AnyView>,
    detail: Option<AnyView>,
    visible: Option<Binding<Visible>>,
    preferred: Option<Binding<Column>>,
}
/// See [`struct@NavigationSplitView`].
#[allow(non_snake_case)]
pub fn NavigationSplitView<S: View>(sidebar: S) -> NavigationSplitView<S> {
    NavigationSplitView { sidebar, content: None, detail: None, visible: None, preferred: None }
}
impl<S> NavigationSplitView<S> {
    /// The column in the middle, for three columns.
    pub fn content(mut self, content: impl View) -> Self {
        self.content = Some(AnyView::new(content));
        self
    }
    /// The last column.
    pub fn detail(mut self, detail: impl View) -> Self {
        self.detail = Some(AnyView::new(detail));
        self
    }
    /// Connects which columns are in sight to a value.
    pub fn column_visibility(mut self, visibility: impl Into<Binding<Visible>>) -> Self {
        self.visible = Some(visibility.into());
        self
    }
    /// Connects the column in front to a value, where there is room for one.
    pub fn preferred_compact_column(mut self, column: impl Into<Binding<Column>>) -> Self {
        self.preferred = Some(column.into());
        self
    }
}
component!([S: View] NavigationSplitView<S>, |this, cx| {
    let owner = cx.store.scope(cx.id);
    let state: Rc<SplitState> = (*cx.local(|| Rc::new(SplitState::new(owner)))).clone();
    let own = cx.state(Visible::Automatic);
    let compact = cx.env.room.horizontal == UserInterfaceSizeClass::Compact;
    state.three.set(this.content.is_some());
    *state.visible.borrow_mut() = Some(this.visible.unwrap_or_else(|| own.binding()));
    let was_compact = state.compact.replace(compact);
    let wanted = this.preferred.as_ref().map(Binding::get);
    *state.preferred.borrow_mut() = this.preferred;
    // Reading it has this run again when it changes.
    let visible = state.visible();
    let mut kids = Vec::new();
    let places: Rc<[Rc<SplitPlace>; 3]> =
        cx.local(|| [Column::Sidebar, Column::Content, Column::Detail].map(|column| Rc::new(SplitPlace { split: state.clone(), column })));
    let shown = state.shown.borrow().clone();
    let window = cx.env.window;
    let mut column = |cx: &mut BuildCx, column: Column, view: Option<AnyView>| {
        // A link in the column before may show something else here.
        let from = if column == Column::Detail && state.three.get() { 1 } else { 0 };
        let shown = shown[from].clone().filter(|_| column != Column::Sidebar);
        let is_pane = column == Column::Sidebar && !compact;
        let narrow = !compact && column != Column::Detail;
        let change = |e: &mut crate::env::Env| {
            (e.nav, e.split) = (None, Some(places[column as usize].clone()));
            e.room.horizontal = if narrow { UserInterfaceSizeClass::Compact } else { window.horizontal };
            e.backdrop = if is_pane { Color::CLEAR } else { Color::SYSTEM_BACKGROUND };
        };
        kids.append(&mut cx.with_env(change, |cx| {
            cx.collect(("column", column as usize), |cx| match shown {
                Some(o) => cx.scope("shown", |cx| NavigationStack(o.view()).in_column().build(cx)),
                None => NavigationStack(view).in_column().build(cx),
            })
        }));
    };
    column(cx, Column::Sidebar, Some(AnyView::new(this.sidebar)));
    column(cx, Column::Content, this.content);
    column(cx, Column::Detail, this.detail);
    // Lists have said by now what is selected in them.
    let led_to = state.follow();
    if compact && (!was_compact || state.front.get().is_none()) {
        state.leaving.set(false);
        state.progress.set(Tween::at(1.0));
        let front = wanted.filter(|w| *w != Column::Sidebar).unwrap_or_else(|| state.first_front());
        state.front.set(Some(front));
        state.behind.set(state.before(front));
    } else if compact && !state.leaving.get() && wanted.is_some_and(|w| w != state.front()) {
        let (state, wanted) = (state.clone(), wanted.unwrap_or_default());
        cx.store.callbacks.push(Rc::new(move || state.go_to(wanted)));
    } else if let Some(column) = led_to.filter(|_| compact) {
        let state = state.clone();
        cx.store.callbacks.push(Rc::new(move || state.go_to(column)));
    }
    let look = cx.env.look();
    let el = SplitEl {
        state,
        visible,
        compact,
        style: cx.env.split_style,
        frost: super::shapes::sidebar_frost(look),
        line: Color::SEPARATOR.resolve(look),
        bleed: Cell::new(Insets::ZERO),
        places: Cell::default(),
    };
    cx.push(el, kids);
});

/// Where the first two columns are, and the shade on what is behind the first.
#[derive(Clone, Copy, Default)]
struct Places {
    sidebar: (f64, f64),
    content: (f64, f64),
    detail: f64,
    shade: f64,
}

/// Children: the sidebar, the content, which is empty for two columns, and the
/// detail.
struct SplitEl {
    state: Rc<SplitState>,
    visible: Visible,
    compact: bool,
    style: NavigationSplitViewStyle,
    /// The pane that the sidebar is on.
    frost: crate::scene::Frost,
    line: [f32; 4],
    bleed: Cell<Insets>,
    places: Cell<Places>,
}
impl SplitEl {
    fn three(&self) -> bool {
        self.state.three.get()
    }
    /// Which columns are in sight.
    fn shows(&self, column: usize) -> bool {
        if self.compact {
            return column == self.state.front() as usize;
        }
        match column {
            0 => self.visible == Visible::All,
            1 => self.three() && self.visible != Visible::DetailOnly,
            _ => true,
        }
    }
    fn columns(&self, size: Size) -> Places {
        let widths = self.state.widths.get();
        let side = widths[0].unwrap_or(if self.three() { NARROW } else { SIDEBAR }).min(size.width - 60.0);
        let middle = if self.three() { widths[1].unwrap_or(CONTENT) } else { 0.0 };
        let (sidebar, content) = (self.shows(0), self.shows(1));
        let left = size.width - side - if self.three() { middle + 1.0 } else { 0.0 };
        let covers = match self.style {
            NavigationSplitViewStyle::Automatic => left < DETAIL,
            NavigationSplitViewStyle::Balanced => left < 320.0,
            NavigationSplitViewStyle::ProminentDetail => true,
        };
        self.state.covers.set(covers);
        let beside = if sidebar && !covers { side } else { 0.0 };
        // Room for the shadow, too.
        let away = -side - 80.0;
        Places {
            sidebar: (if sidebar { 0.0 } else { away }, side),
            content: (if content { beside } else { -middle - 1.0 }, middle),
            detail: beside + if content { middle + 1.0 } else { 0.0 },
            shade: if sidebar && covers { 1.0 } else { 0.0 },
        }
    }
    fn place_column(&self, c: &mut Node, at: (f64, f64), size: Size, bleeds: (f64, f64), cx: &mut LayoutCx) {
        let (x, width) = at;
        let origin = cx.origin;
        let (safe, full) = (cx.safe, cx.full);
        let (x0, x1) = (origin.x + x, origin.x + x + width);
        let mine = Rect { x0, x1, ..safe };
        cx.full = Rect { x0: x0 - bleeds.0, x1: x1 + bleeds.1, ..full };
        cx.with_safe(mine, |cx| c.place(Point::new(x, 0.0), Proposal::exact(Size::new(width, size.height)), cx));
        cx.full = full;
    }
}
impl Element for SplitEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let o = cx.overflow(size, Edge::ALL);
        self.bleed.set(if cx.rtl { Insets { x0: o.x1, x1: o.x0, ..o } } else { o });
        let window = cx.full.size();
        // Not on an open iPhone Duo, which is 951 points wide.
        let wide = window.width > window.height && window.width >= 1000.0;
        if self.state.wide.replace(wide) != wide {
            self.state.owner.refresh();
        }
        if self.compact {
            n.children.iter_mut().for_each(|c| c.place(Point::ZERO, Proposal::exact(size), cx));
            return;
        }
        let p = self.columns(size);
        self.places.set(p);
        let [sidebar, content, detail] = &mut n.children[..] else { return };
        self.place_column(sidebar, p.sidebar, size, (o.x0, 0.0), cx);
        // What is beside the sidebar goes on below it.
        let under = if self.shows(0) { p.sidebar.1 } else { 0.0 } + o.x0;
        self.place_column(content, p.content, size, (under, 0.0), cx);
        let under = if self.shows(1) { 0.0 } else { under };
        self.place_column(detail, (p.detail, size.width - p.detail), size, (under, o.x1), cx);
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        let p = self.places.get();
        out.extend([p.sidebar.0, p.content.0, p.detail, p.shade]);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let [sidebar, content, detail] = &n.children[..] else { return };
        if self.compact {
            return self.paint_compact(n, cx);
        }
        let (side, middle, right, shade) = (cx.data[0], cx.data[1], cx.data[2], cx.data[3]);
        let (o, p, size) = (self.bleed.get(), self.places.get(), cx.size);
        let area = Rect::new(-o.x0, -o.y0, size.width + o.x1, size.height + o.y1);
        let turn = |r: Rect| if n.rtl { Rect::new(size.width - r.x1, r.y0, size.width - r.x0, r.y1) } else { r };
        detail.paint(cx);
        if self.three() && middle > -p.content.1 {
            content.paint(cx);
            cx.fill_rect(turn(Rect { x0: right - 1.0, x1: right, ..area }), self.line);
        }
        if shade > 0.0 {
            cx.fill_rect(area, [0.0, 0.0, 0.0, 0.2 * shade.min(1.0) as f32]);
        }
        let pane = turn(Rect { x1: side + p.sidebar.1, x0: side - o.x0, ..area });
        if side + p.sidebar.1 > 0.0 {
            if shade > 0.0 {
                cx.shadow(pane, 0.0, 30.0, [0.0, 0.0, 0.0, 0.12 * shade.min(1.0) as f32]);
            }
            cx.scene.ops.push(DrawOp::Material { path: pane.to_path(0.1), material: self.frost, transform: cx.transform });
            sidebar.paint(cx);
        }
    }
    fn child_visible(&self, _: &Node, index: usize) -> bool {
        self.shows(index)
    }
    /// What the sidebar covers can only be touched to put it away.
    fn child_takes_hits(&self, _: &Node, index: usize) -> bool {
        self.compact || index == 0 || self.places.get().shade == 0.0
    }
    fn first_child_in_front(&self) -> bool {
        true
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        cx.screen(("split", n.id, if self.compact { self.state.front() as usize } else { 0 }));
        let covered = !self.compact && self.places.get().shade > 0.0;
        let columns = (0..n.children.len()).filter(|i| self.shows(*i) && (!covered || *i == 0));
        n.access_some(columns.collect::<Vec<_>>(), cx);
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let (state, width) = (self.state.clone(), n.frame.width());
        let side = if n.rtl { -1.0 } else { 1.0 };
        let edge = Some(if n.rtl { 24.0 - width } else { 24.0 });
        if !self.compact {
            let places = self.places.get();
            let covered = places.shade > 0.0;
            let tap = state.clone();
            let shown = self.shows(0) || self.shows(1);
            // Dragging the first column away hides it, and the edge brings it back.
            let ended = move |v: DragValue| {
                let by = (v.translation.x + v.velocity.x * 0.15) * side;
                match () {
                    _ if by > 80.0 && state.visible() != Visible::All => state.toggle(),
                    _ if by < -80.0 && state.visible() == Visible::All => state.toggle(),
                    _ => {}
                }
            };
            let start = places.sidebar.0 + places.sidebar.1;
            let from_edge = !shown;
            return Some(Gesture {
                tap: covered.then(|| {
                    Rc::new(move |p: Point| {
                        if (if side < 0.0 { width - p.x } else { p.x }) > start {
                            tap.toggle()
                        }
                    }) as Rc<dyn Fn(Point)>
                }),
                tap_count: 1,
                drag: Some(Drag {
                    axis: Some(Axis::Horizontal),
                    min_distance: 10.0,
                    leading_edge: edge.filter(|_| from_edge),
                    accepts: None,
                    in_window: false,
                    changed: Rc::new(|_| {}),
                    ended: Rc::new(ended),
                }),
                ..Gesture::default()
            });
        }
        if state.front() == Column::Sidebar || state.leaving.get() {
            return None;
        }
        let (a, b) = (state.clone(), state);
        let changed = move |v: DragValue| {
            a.behind.set(a.before(a.front()));
            a.progress.set(Tween::at(1.0 - (v.translation.x * side / width).clamp(0.0, 1.0)));
            request_repaint();
        };
        let ended = move |v: DragValue| {
            let at = b.progress.get().value().0;
            if (v.translation.x + v.velocity.x * 0.15) * side > width / 2.0 {
                b.go_back();
                let mut t = Tween::at(at);
                t.retarget(0.0, PUSH);
                b.progress.set(t);
            } else {
                let mut t = Tween::at(at);
                t.retarget(1.0, PUSH);
                b.progress.set(t);
            }
            request_repaint();
        };
        Some(Gesture {
            drag: Some(Drag {
                axis: Some(Axis::Horizontal),
                min_distance: 8.0,
                leading_edge: edge,
                accepts: None,
                in_window: false,
                changed: Rc::new(changed),
                ended: Rc::new(ended),
            }),
            ..Gesture::default()
        })
    }
    fn back(&self) -> Option<Rc<dyn Fn()>> {
        let state = self.state.clone();
        (self.compact && state.front() != Column::Sidebar).then(|| Rc::new(move || state.go_back()) as Rc<dyn Fn()>)
    }
    fn allows_transition(&self) -> bool {
        false
    }
}
impl SplitEl {
    fn paint_compact(&self, n: &Node, cx: &mut PaintCx) {
        let state = &self.state;
        let (p, moving) = state.progress.get().value();
        cx.animating |= moving;
        let front = &n.children[state.front() as usize];
        if !moving && p >= 1.0 {
            return front.paint(cx);
        }
        let o = self.bleed.get();
        let page = Rect::new(-o.x0, -o.y0, cx.size.width + o.x1, cx.size.height + o.y1);
        paint_push(p, &n.children[state.behind.get() as usize], front, n.rtl, (page, page_corner(o)), cx);
        if state.leaving.get() && !moving && p == 0.0 {
            state.finish();
        }
    }
}

/// Asks for the width of the column a view is in.
#[derive(Clone)]
pub(crate) struct ColumnWidth<V>(pub V, pub f64);
primitive!([V: View] ColumnWidth<V>, |this, cx| {
    if let Some(place) = &cx.env.split {
        place.ask_for_width(this.1);
    }
    this.0.build(cx);
});
