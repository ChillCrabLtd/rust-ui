//! Lists and forms in the styles of iOS 27, their sections, and selection. What
//! rows can do is in `rows.rs`.

use super::lazy::{Arrangement, Role, build_lazy};
use super::presentation::SheetState;
use super::scroll::ScrollState;
use super::*;
use crate::accessibility::{AccessCx, AccessibilityTraits};
use crate::element::*;
use crate::env::Rows as Choices;
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::state::{Binding, State, with_animation};
use crate::style::*;
use crate::view::{AnyView, Dynamic, Never, View, component, primitive};
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::hash::Hash;
use std::rc::Rc;

const INSET: f64 = 20.0;
pub(super) const CORNER: f64 = 26.0;
const HEADER: f64 = 42.0 + 1.0 / 3.0;
/// What a footer needs besides its text.
const BELOW_FOOTER: f64 = 16.0;
/// The least space above and below a header.
const HEADER_RIM: f64 = 10.0;

/// How a list looks; set it with `.list_style(..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListStyle {
    /// The same as `InsetGrouped`.
    #[default]
    Automatic,
    /// Sections are rounded cards on a grey background.
    InsetGrouped,
    /// Sections span the width of the screen.
    Grouped,
    /// Rows are on the page itself, and headers stay at the top.
    Plain,
    /// For the first column of a split view; on phones like `InsetGrouped`.
    Sidebar,
}
impl ListStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const INSET_GROUPED: Self = Self::InsetGrouped;
    pub const GROUPED: Self = Self::Grouped;
    pub const PLAIN: Self = Self::Plain;
    pub const SIDEBAR: Self = Self::Sidebar;
}

/// Space between the sections of a list; set it with `.listSectionSpacing(..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ListSectionSpacing {
    #[default]
    Default,
    /// About a third of that. Plain lists stay as they are.
    Compact,
    /// This many points, besides headers and footers.
    Custom(f64),
}
impl ListSectionSpacing {
    pub const DEFAULT: Self = Self::Default;
    pub const COMPACT: Self = Self::Compact;
    /// `.custom(20)` in `ui!`, or only the number.
    pub fn custom(points: impl Into<f64>) -> Self {
        Self::Custom(length(points).unwrap_or(0.0))
    }
}
macro_rules! section_spacing {
    ($($ty:ty),*) => {$(impl From<$ty> for ListSectionSpacing {
        fn from(points: $ty) -> Self {
            Self::custom(points)
        }
    })*};
}
section_spacing!(f64, i32);

/// Whether the rows of lists can be deleted, moved and selected.
///
/// Every page of a `NavigationStack` has a mode of its own, which [`struct@EditButton`]
/// switches. Read it with `#[environment] mode: EditMode`, and keep it yourself
/// with `.edit_mode($mode)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditMode {
    #[default]
    Inactive,
    Active,
}
impl EditMode {
    pub const INACTIVE: Self = Self::Inactive;
    pub const ACTIVE: Self = Self::Active;
    /// Whether rows can be deleted, moved and chosen.
    pub fn is_editing(self) -> bool {
        self == Self::Active
    }
}

/// Switches the [`EditMode`] of the page it is on.
#[derive(Clone)]
pub struct EditButton {}
/// A button that starts and ends the edit mode of the lists around it.
#[allow(non_snake_case)]
pub fn EditButton() -> EditButton {
    EditButton {}
}
component!([] EditButton, |_this, cx| {
    let Some(mode) = cx.env.edit_mode.clone() else { return };
    let editing = mode.get().is_editing();
    let switch = move || with_animation(MOVE, || mode.set(if editing { EditMode::Inactive } else { EditMode::Active }));
    match (editing, cx.env.in_bar) {
        (true, true) => Button(Label("Done", "checkmark"), switch).button_style(ButtonStyle::GlassProminent).build(cx),
        (true, false) => Button("Done", switch).bold().build(cx),
        (false, _) => Button("Edit", switch).build(cx),
    }
});

// Selection

/// What `List(selection: ..)` accepts: a set of the values that rows stand for,
/// or an optional one. A row stands for what `.tag(..)` says, or else for the id
/// that `ForEach` gives it.
pub trait IntoSelection {
    /// How the list keeps it.
    fn into_selection(self) -> ListSelection;
}
/// Which rows of a list are chosen.
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct ListSelection {
    pub(super) holds: Rc<dyn Fn(&dyn Any) -> bool>,
    pub(super) choose: Rc<dyn Fn(&dyn Any)>,
    pub(super) many: bool,
    /// Whether rows can stand for a value like this.
    takes: fn(&dyn Any) -> bool,
    /// Whether anything is selected, and how to change that.
    pub(super) is_empty: Rc<dyn Fn() -> bool>,
    pub(super) clear: Rc<dyn Fn()>,
    /// Compares with another one.
    same: Rc<dyn Fn(&dyn Any) -> bool>,
    source: Rc<dyn Any>,
}
impl PartialEq for ListSelection {
    fn eq(&self, other: &Self) -> bool {
        (self.same)(&*other.source)
    }
}
impl ListSelection {
    fn new<S: Clone + Default + 'static>(
        binding: Binding<S>,
        many: bool,
        takes: fn(&dyn Any) -> bool,
        is_empty: impl Fn(&S) -> bool + 'static,
        holds: impl Fn(&S, &dyn Any) -> bool + 'static,
        choose: impl Fn(&mut S, &dyn Any) + 'static,
    ) -> Self {
        let (read, write, mine) = (binding.clone(), binding.clone(), binding.clone());
        let (seen, clear) = (binding.clone(), binding.clone());
        ListSelection {
            holds: Rc::new(move |v| holds(&read.get(), v)),
            choose: Rc::new(move |v| write.update(|s| choose(s, v))),
            many,
            takes,
            is_empty: Rc::new(move || is_empty(&seen.get())),
            clear: Rc::new(move || clear.set(S::default())),
            same: Rc::new(move |other| other.downcast_ref::<Binding<S>>().is_some_and(|o| mine.same_source(o))),
            source: Rc::new(binding),
        }
    }
}
impl<T: Clone + Eq + Hash + 'static> IntoSelection for Binding<HashSet<T>> {
    /// How the list keeps it.
    fn into_selection(self) -> ListSelection {
        let holds = |s: &HashSet<T>, v: &dyn Any| v.downcast_ref::<T>().is_some_and(|v| s.contains(v));
        let choose = |s: &mut HashSet<T>, v: &dyn Any| {
            if let Some(v) = v.downcast_ref::<T>()
                && !s.remove(v)
            {
                s.insert(v.clone());
            }
        };
        ListSelection::new(self, true, |v| v.is::<T>(), HashSet::is_empty, holds, choose)
    }
}
impl<T: Clone + PartialEq + 'static> IntoSelection for Binding<Option<T>> {
    /// How the list keeps it.
    fn into_selection(self) -> ListSelection {
        let holds = |s: &Option<T>, v: &dyn Any| s.is_some() && s.as_ref() == v.downcast_ref::<T>();
        let choose = |s: &mut Option<T>, v: &dyn Any| {
            if let Some(v) = v.downcast_ref::<T>() {
                *s = Some(v.clone());
            }
        };
        ListSelection::new(self, false, |v| v.is::<T>(), Option::is_none, holds, choose)
    }
}
impl<S: Clone + 'static> IntoSelection for State<S>
where
    Binding<S>: IntoSelection,
{
    /// How the list keeps it.
    fn into_selection(self) -> ListSelection {
        self.binding().into_selection()
    }
}

// The list

/// Rows in groups, scrolling when needed.
/// Headers grow with their text.
fn header_height(text: f64) -> f64 {
    HEADER.max(text + 2.0 * HEADER_RIM)
}
/// Rows in the look of the platform, made as they come into view. In `ui!`: `List(notes)
/// { |note| Text(note.title) }`, or any rows and sections in braces.
#[derive(Clone)]
pub struct List<C> {
    content: C,
    selection: Option<ListSelection>,
}
/// See [`struct@List`].
#[allow(non_snake_case)]
pub fn List<C: View>(content: C) -> List<C> {
    List { content, selection: None }
}
/// A [`struct@List`] of settings; the two look the same.
#[allow(non_snake_case)]
pub fn Form<C: View>(content: C) -> List<C> {
    List { content, selection: None }
}
impl<C> List<C> {
    /// Lets rows be selected: one by tapping it, or several in edit mode.
    pub fn selection(mut self, selection: impl IntoSelection) -> Self {
        self.selection = Some(selection.into_selection());
        self
    }
}
primitive!([C: View] List<C>, |this, cx| {
    // In the columns of a split view it looks like the column.
    let place = cx.env.split.clone();
    let style = match (cx.env.list_style, &place) {
        (ListStyle::Automatic, Some(p)) if p.is_pane() => ListStyle::Sidebar,
        (ListStyle::Automatic, Some(p)) if p.column == NavigationSplitViewColumn::Content => ListStyle::Plain,
        (style, _) => style,
    };
    let is_pane = style == ListStyle::Sidebar && place.as_ref().is_some_and(|p| p.is_pane());
    let color = match style {
        _ if is_pane => Color::CLEAR,
        ListStyle::Plain if cx.env.in_sheet => cx.env.backdrop,
        ListStyle::Plain => Color::SYSTEM_BACKGROUND,
        _ => Color::SYSTEM_GROUPED_BACKGROUND,
    };
    if let (Some(place), Some(s)) = (place, this.selection.clone().filter(|s| !s.many)) {
        place.selects(Rc::new(move || !(s.is_empty)()), s.clear);
    }
    let list = ScrollView(ListContent(this.content, this.selection));
    if cx.env.scroll_background_hidden {
        // The page behind it is what bars let through.
        return cx.with_env(|e| e.list_style = style, |cx| list.build(cx));
    }
    let list = list.background(Backdrop { color, sheet: cx.env.sheet.clone() });
    cx.with_env(|e| (e.backdrop, e.list_style) = (color, style), |cx| list.build(cx));
});

/// The colour behind a list, which lets a sheet that is a pane of glass through.
#[derive(Clone)]
struct Backdrop {
    color: Color,
    sheet: Option<Rc<SheetState>>,
}
primitive!([] Backdrop, |this, cx| {
    let color = this.color.resolve(cx.env.look());
    cx.push(BackdropEl { color, sheet: this.sheet }, vec![]);
});
struct BackdropEl {
    color: [f32; 4],
    sheet: Option<Rc<SheetState>>,
}
impl Element for BackdropEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let o = cx.overflow(size, Edge::ALL);
        n.frame = Rect::new(n.frame.x0 - o.x0, n.frame.y0 - o.y0, n.frame.x1 + o.x1, n.frame.y1 + o.y1);
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.color.map(f64::from));
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let mut color = [0.0; 4];
        color.iter_mut().zip(&cx.data).for_each(|(c, v)| *c = *v as f32);
        color[3] *= solidity(&self.sheet) as f32;
        cx.fill_rect(cx.bounds(), color);
    }
    fn is_opaque(&self) -> bool {
        true
    }
}
pub(super) fn solidity(sheet: &Option<Rc<SheetState>>) -> f64 {
    sheet.as_ref().map_or(1.0, |s| s.solidity())
}

#[derive(Clone)]
struct ListContent<C>(C, Option<ListSelection>);
component!([C: View] ListContent<C>, |this, cx| {
    // A large title is margin enough above the first group.
    let large = cx.env.nav.as_ref().is_some_and(|n| !n.info.inline.get() && !n.info.title.borrow().is_empty());
    let state = (*cx.local(|| Rc::new(ListState::default()))).clone();
    let near = large || (cx.env.nav.is_some() && cx.env.side_bars.is_some());
    let look = ListLook::new(cx, if near { 0.0 } else { 35.0 }, this.1, state.clone());
    // The rows depend on it, so it stays the same one unless something changed.
    let last = cx.local(|| RefCell::new(None::<Rc<ListLook>>));
    let same = last.borrow().clone().filter(|l| **l == look);
    let look = same.unwrap_or_else(|| Rc::new(look));
    last.replace(Some(look.clone()));
    let start = cx.out.len();
    cx.with_env(|e| e.list = Some(look.clone()), |cx| build_lazy(cx, Axis::Vertical, Arrangement::List(look.clone()), this.0));
    for n in cx.out.drain(start..).collect::<Vec<_>>() {
        let id = n.id.child("touches");
        cx.out.push(Node::new(id, TouchesEl(state.clone()), vec![n]));
    }
});
/// Closes a swiped row when anything else is touched.
struct TouchesEl(Rc<ListState>);
impl Element for TouchesEl {
    fn is_modifier(&self) -> bool {
        true
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        let state = self.0.clone();
        // Rows are told first, as they are inside.
        let touch = move || {
            if !state.touched.take() {
                state.close_open();
            }
        };
        Some(Gesture { touch_down: Some(Rc::new(touch)), ..Gesture::default() })
    }
}

/// How the rows of a list look and where they go.
pub(crate) struct ListLook {
    pub(super) style: ListStyle,
    /// Space above the first group, unless it has a header.
    top: f64,
    /// Bars are beside it, and whether that is in a sheet.
    beside: Option<bool>,
    pub(super) card: [f32; 4],
    /// The same on a sheet of glass.
    pub(super) glass_card: [f32; 4],
    pub(super) separator: [f32; 4],
    /// The line under a pinned header that lets nothing through.
    edge: Option<[f32; 4]>,
    pub(super) swiped: [f32; 4],
    pub(super) selected: [f32; 4],
    /// Its rows are on the pane of a sidebar, without cards.
    pub(super) pane: bool,
    /// The column of a split view it is in.
    pub(super) place: Option<Rc<SplitPlace>>,
    pub(super) page: [f32; 4],
    pub(super) selection: Option<ListSelection>,
    pub(super) sheet: Option<Rc<SheetState>>,
    nav: Option<Rc<NavInfo>>,
    row_spacing: f64,
    section_spacing: ListSectionSpacing,
    pub state: Rc<ListState>,
}
impl PartialEq for ListLook {
    fn eq(&self, o: &Self) -> bool {
        fn same<T>(a: &Option<Rc<T>>, b: &Option<Rc<T>>) -> bool {
            a.as_ref().map(Rc::as_ptr) == b.as_ref().map(Rc::as_ptr)
        }
        (self.style, self.top, self.card, self.page, self.separator, self.edge) == (o.style, o.top, o.card, o.page, o.separator, o.edge)
            && (self.pane, self.beside, self.row_spacing, self.section_spacing) == (o.pane, o.beside, o.row_spacing, o.section_spacing)
            && same(&self.place, &o.place)
            && self.selection == o.selection
            && same(&self.sheet, &o.sheet)
            && same(&self.nav, &o.nav)
            && Rc::ptr_eq(&self.state, &o.state)
    }
}
impl ListLook {
    fn new(cx: &BuildCx, top: f64, selection: Option<ListSelection>, state: Rc<ListState>) -> Self {
        let (scheme, style) = (cx.env.look(), cx.env.list_style);
        let plain = style == ListStyle::Plain;
        let place = cx.env.split.clone();
        let pane = style == ListStyle::Sidebar && place.as_ref().is_some_and(|p| p.is_pane());
        // Without a background the rows of a plain list still have one.
        let bare = plain && cx.env.scroll_background_hidden;
        let gray = |light, dark| Color::light_dark(Color::hex(light), Color::hex(dark)).resolve(scheme);
        // The bars are at the end of the last column only.
        let at_the_end = place.as_ref().is_none_or(|p| p.column == NavigationSplitViewColumn::Detail);
        ListLook {
            style,
            top,
            beside: cx.env.side_bars.filter(|_| at_the_end).map(|_| cx.env.in_sheet),
            card: if bare {
                Color::SYSTEM_BACKGROUND
            } else if plain || pane {
                Color::CLEAR
            } else {
                Color::SECONDARY_SYSTEM_GROUPED_BACKGROUND
            }
            .resolve(scheme),
            glass_card: if plain || pane { Color::CLEAR } else { Color::light_dark(Color::BLACK.opacity(0.075), Color::WHITE.opacity(0.075)) }.resolve(scheme),
            separator: Color::SEPARATOR.resolve(scheme),
            edge: super::navigation::edge_line(scheme),
            swiped: gray(0xE5E5EA, 0x2C2C2E),
            selected: if pane { Color::light_dark(Color::BLACK.opacity(0.085), Color::WHITE.opacity(0.13)).resolve(scheme) } else { gray(0xD1D1D6, 0x3A3A3C) },
            pane,
            place,
            page: cx.env.backdrop.resolve(scheme),
            selection,
            sheet: cx.env.sheet.clone(),
            nav: cx.env.nav.as_ref().map(|n| n.info.clone()),
            row_spacing: cx.env.list_row_spacing,
            section_spacing: cx.env.list_section_spacing,
            state,
        }
    }
    /// Whether a value like this can be selected by tapping its row.
    pub(super) fn selects(&self, value: &dyn Any) -> bool {
        self.selection.as_ref().is_some_and(|s| (s.takes)(value))
    }
    pub fn pins_headers(&self) -> bool {
        self.style == ListStyle::Plain
    }
    /// Whether groups are cards with rounded corners.
    pub(super) fn inset(&self) -> bool {
        !matches!(self.style, ListStyle::Plain | ListStyle::Grouped)
    }
    /// Space at the start and at the end of what is on the page. Next to bars that
    /// are beside it there is none.
    fn page_sides(&self, width: f64) -> (f64, f64) {
        match self.beside {
            Some(in_sheet) => (if in_sheet { 16.0 } else { 20.0 }, 0.0),
            None => (super::navigation::page_margin(width), super::navigation::page_margin(width)),
        }
    }
    fn margins(&self, width: f64) -> (f64, f64) {
        if self.inset() { self.page_sides(width) } else { (0.0, 0.0) }
    }
    /// Space between the start and the end of a row and its text.
    pub(super) fn padding(&self, width: f64) -> (f64, f64) {
        match () {
            _ if self.inset() => (INSET, INSET),
            _ if self.place.as_ref().is_some_and(|p| p.is_middle()) => (24.0, 24.0),
            _ => self.page_sides(width),
        }
    }
    /// Space below the last row.
    pub fn bottom(&self) -> f64 {
        if self.pins_headers() { 0.0 } else { 20.0 }
    }
    /// Space above a group that comes after another one, or first.
    pub fn gap(&self, after_another: bool, after_footer: bool, has_header: bool, spacing: ListSectionSpacing) -> f64 {
        if let ListSectionSpacing::Custom(points) = spacing
            && after_another
        {
            return points;
        }
        // Next to a header or a footer there is half of it, and between the two none.
        let shared = |all, half| [all, half, 0.0][usize::from(after_footer) + usize::from(has_header)];
        match (after_another, has_header) {
            (_, false) if self.pins_headers() => 0.0,
            (_, true) if self.pins_headers() => {
                // With bars beside it the first one is right below the title.
                if after_another || (self.top > 0.0 && self.beside.is_none()) { 22.0 } else { 0.0 }
            }
            (false, true) => 0.0,
            (false, false) => self.top,
            (true, _) if spacing == ListSectionSpacing::Compact => shared(12.0, 6.0),
            (true, _) => shared(35.0, 17.33),
        }
    }
    /// What one of two sections says about the space between them.
    pub fn section_spacing(&self, before: ListSectionSpacing, after: ListSectionSpacing) -> ListSectionSpacing {
        if after == self.section_spacing { before } else { after }
    }
    /// Space above a row that follows another one of its group.
    pub fn row_spacing(&self) -> f64 {
        self.row_spacing
    }
    /// Which corners and lines a row has as the first or the last of its group.
    fn row_ends(&self, ends: (bool, bool)) -> (bool, bool) {
        match self.style {
            _ if self.row_spacing == 0.0 => ends,
            ListStyle::Plain => ends,
            ListStyle::Grouped => (true, ends.1),
            // Each is a card of its own.
            _ => (true, true),
        }
    }
    /// Places one node of a row that starts at `y`, and returns its height.
    /// `index` is the number of the row in the list.
    #[allow(clippy::too_many_arguments)]
    pub fn place(&self, n: &mut Node, role: Role, ends: (bool, bool), index: Option<usize>, y: f64, width: f64, cx: &mut LayoutCx) -> f64 {
        if n.el.section().is_some() {
            let p = Proposal::new(width, None);
            n.place(Point::new(0.0, y), p, cx);
            return n.frame.height();
        }
        let ((margin, after), (padding, padding_after)) = (self.margins(width), self.padding(width));
        let left = margin + padding;
        let inner = Proposal::new((width - margin - after).max(0.0), None);
        let text = Proposal::new((width - left - after - padding_after).max(0.0), None);
        match role {
            Role::Row => {
                let ends = self.row_ends(ends);
                let hides_line_above = n.el.set_row_ends(ends);
                n.place(Point::new(margin, y), inner, cx);
                let height = n.frame.height();
                if let Some(index) = index {
                    self.state.places.borrow_mut().insert(index, Spot { y, height, ends, hides_line_above });
                }
                height
            }
            Role::Header => {
                let height = n.measure(text, cx).height;
                let room = header_height(height);
                n.place(Point::new(left, y + (room - height) / 2.0), text, cx);
                if let Some(h) = n.el.header() {
                    h.at.set((y, room));
                }
                room
            }
            Role::Footer => {
                n.place(Point::new(left, y + 9.0), text, cx);
                n.frame.height() + BELOW_FOOTER
            }
        }
    }

    /// Paints the rows, with the header of the current section and a row that
    /// is being moved in front.
    pub fn paint_rows(&self, n: &Node, scroll: Option<&Rc<ScrollState>>, cx: &mut PaintCx) {
        let state = &self.state;
        if let Some(scroll) = scroll {
            state.scroll.replace(Some(scroll.clone()));
            if scroll.is_held() {
                state.close_open();
            }
            state.follow_finger(scroll, cx);
        }
        let area = cx.transform.inverse().transform_rect_bbox(cx.clip);
        let lifted = state.lifted.get();
        let pinned = if self.pins_headers() { self.pin(n, scroll, area.y0) } else { None };
        for (i, c) in n.children.iter().enumerate() {
            if Some(c.id) != lifted && pinned.is_none_or(|p| p.0 != i) {
                c.paint(cx);
            }
        }
        if let Some((i, bottom)) = pinned {
            // Rows blur under it as they do under the navigation bar.
            let rect = Rect::new(area.x0, area.y0, area.x1, bottom);
            super::navigation::scroll_edge(cx, rect, self.page, self.edge);
            if let Some(nav) = &self.nav {
                nav.edge_done.set(true);
            }
            let header = &n.children[i];
            let shift = header.el.header().map_or(0.0, |h| h.shift.get());
            cx.with_transform(Affine::translate((0.0, shift)), |cx| header.paint(cx));
        }
        if let Some(c) = n.children.iter().find(|c| Some(c.id) == lifted) {
            c.paint(cx);
        }
    }
    /// Moves the header of the section at the top into sight. Returns which
    /// child that is and where it ends.
    fn pin(&self, n: &Node, scroll: Option<&Rc<ScrollState>>, top: f64) -> Option<(usize, f64)> {
        let top = top + scroll.map_or(0.0, |s| s.inset() - s.collapsed());
        let headers = || n.children.iter().enumerate().filter_map(|(i, c)| c.el.header().map(|h| (i, h)));
        headers().for_each(|(_, h)| h.shift.set(0.0));
        let (i, header) = headers().filter(|(_, h)| h.at.get().0 < top - 0.01).max_by(|a, b| a.1.at.get().0.total_cmp(&b.1.at.get().0))?;
        let (y, height) = header.at.get();
        // The next one pushes it out.
        let next = headers().map(|(_, h)| h.at.get().0).filter(|y| *y >= top - 0.01).fold(f64::INFINITY, f64::min);
        let y_now = top.min(next - height);
        header.shift.set(y_now - y);
        Some((i, y_now + height))
    }
}

/// Where the header of a section is, and how far it has been moved to stay in sight.
#[derive(Default)]
pub struct HeaderState {
    /// Its start and its height.
    at: Cell<(f64, f64)>,
    shift: Cell<f64>,
}
pub(super) struct HeaderEl(pub HeaderState);
impl Element for HeaderEl {
    fn header(&self) -> Option<&HeaderState> {
        Some(&self.0)
    }
    /// For touches. The list itself paints the header where it is now, as what
    /// is far from its own place is not painted at all.
    fn child_transform(&self, _: &Node, _: Size, _: &[f64]) -> Affine {
        Affine::translate((0.0, self.0.shift.get()))
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        n.paint_children(cx);
    }
}

// Sections

/// A group of rows with an optional header and footer.
#[derive(Clone)]
pub struct Section<C> {
    header: Option<AnyView>,
    footer: Option<AnyView>,
    content: C,
    expanded: Option<Binding<bool>>,
}
/// `header` is text or any view; pass `()` for none.
#[allow(non_snake_case)]
pub fn Section<C: View>(header: impl IntoHeader, content: C) -> Section<C> {
    Section { header: header.into_header(), footer: None, content, expanded: None }
}
/// What can be the header or the footer of a section: text, or a view.
pub trait IntoHeader {
    /// The view, or nothing.
    fn into_header(self) -> Option<AnyView>;
}
impl<V: View> IntoHeader for V {
    /// The view, or nothing.
    fn into_header(self) -> Option<AnyView> {
        (TypeId::of::<V>() != TypeId::of::<()>()).then(|| AnyView::new(self))
    }
}
macro_rules! text_headers {
    ($($ty:ty),*) => {$(impl IntoHeader for $ty {
        fn into_header(self) -> Option<AnyView> {
            Some(AnyView::new(Text(self)))
        }
    })*};
}
text_headers!(&str, String, LocalizedStringResource);
impl<C> Section<C> {
    /// What is below the rows.
    pub fn footer(mut self, footer: impl IntoHeader) -> Self {
        self.footer = footer.into_header();
        self
    }
    /// Hides the rows in a list while the value is false.
    pub fn is_expanded(mut self, expanded: impl Into<Binding<bool>>) -> Self {
        self.expanded = Some(expanded.into());
        self
    }
}
impl<C> Dynamic for Section<C> {}
impl<C: View> View for Section<C> {
    const SECTIONS: bool = true;
    fn body(self) -> impl View {
        Never
    }
    fn build(self, cx: &mut BuildCx) {
        if let Choices::Menu(_) = cx.env.rows {
            return self.build_in_menu(cx);
        }
        let Some(look) = cx.env.list.clone() else {
            // Outside a list it only groups.
            cx.scope("header", |cx| self.header.build(cx));
            cx.scope("rows", |cx| self.content.build(cx));
            return cx.scope("footer", |cx| self.footer.build(cx));
        };
        // It is part of a view that is one row, so all of it is built.
        let parts = |cx: &mut BuildCx, key: &str, view: Option<Heading>| cx.with_env(|e| e.in_list = false, |cx| cx.collect(key, |cx| view.build(cx)));
        let mut children = parts(cx, "header", self.header.map(|h| Heading(h, false)));
        let headers = children.len();
        let mut rows = Rows::new(cx, false);
        self.content.rows(&mut rows);
        children.extend(cx.collect("rows", |cx| rows.build_all(&look, cx)));
        let mut footer = parts(cx, "footer", self.footer.map(|f| Heading(f, true)));
        let el = SectionEl { headers, footers: footer.len(), look };
        children.append(&mut footer);
        cx.push(el, children);
    }
    fn rows(self, to: &mut Rows) {
        if !to.in_sections {
            return to.one(self);
        }
        to.start_group();
        if !to.in_list {
            let part = |to: &mut Rows, key: &str, role: Role, view: Option<AnyView>| {
                view.into_iter().for_each(|v| to.scope(key, |to| to.with_role(role, |to| to.one(v))));
            };
            part(to, "header", Role::Header, self.header);
            to.scope("rows", |to| self.content.rows(to));
            part(to, "footer", Role::Footer, self.footer);
            return to.start_group();
        }
        if let Some(h) = self.header {
            let header = |to: &mut Rows| to.with_env(|e| e.in_list = false, |to| to.one(Heading(h, false)));
            to.scope("header", |to| to.with_role(Role::Header, header));
        }
        if self.expanded.is_none_or(|e| e.get()) {
            to.with_env(|e| e.in_section = true, |to| to.scope("rows", |to| self.content.rows(to)));
        }
        if let Some(f) = self.footer {
            if to.has_plain_footers() {
                to.scope("footer", |to| to.one(f));
            } else {
                let footer = |to: &mut Rows| to.with_env(|e| e.in_list = false, |to| to.one(Heading(f, true)));
                to.scope("footer", |to| to.with_role(Role::Footer, footer));
            }
        }
        to.start_group();
    }
}
impl<C: View> Section<C> {
    fn build_in_menu(self, cx: &mut BuildCx) {
        let title = self.header.map(super::popups::menu_heading);
        cx.scope("header", |cx| title.build(cx));
        cx.scope("rows", |cx| self.content.build(cx));
        cx.scope("end", |cx| super::popups::MenuGap().build(cx));
    }
}

/// The title above a section, or the text below one.
#[derive(Clone)]
struct Heading(AnyView, bool);
primitive!([] Heading, |this, cx| {
    let font = if this.1 { Font::FOOTNOTE } else { Font::HEADLINE };
    let start = cx.out.len();
    cx.with_env(|e| (e.font, e.foreground, e.foreground_given) = (font, Some(Color::SECONDARY.into()), false), |cx| {
        // Buttons in it are not as heavy as the title.
        if this.1 { this.0.build(cx) } else { HeaderButtons(this.0).element(HeadingEl).build(cx) }
    });
    // Several views share one line of the list.
    if cx.out.len() > start + 1 {
        let kids = cx.out.split_off(start);
        cx.scope("heading", |cx| cx.push(super::stacks::column(), kids));
    }
});
/// Lets VoiceOver jump from one title to the next.
struct HeadingEl;
impl Element for HeadingEl {
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        for mut e in cx.collect(|cx| n.access_children(cx)) {
            if e.activate.is_none() {
                e.traits.insert(AccessibilityTraits::IS_HEADER);
            }
            cx.push(e);
        }
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
#[derive(Clone)]
struct HeaderButtons(AnyView);
primitive!([] HeaderButtons, |this, cx| {
    let tint = cx.env.tint;
    let style = ButtonStyle::custom(move |c| c.label.font(Font::BODY).colored(tint).opacity(if c.is_pressed { 0.3 } else { 1.0 }));
    cx.with_env(|e| e.button_style = style, |cx| this.0.build(cx));
});

/// A section that is one row of a list, because it is inside another view.
struct SectionEl {
    headers: usize,
    footers: usize,
    look: Rc<ListLook>,
}
impl SectionEl {
    fn role(&self, n: &Node, index: usize) -> Role {
        match index {
            i if i < self.headers => Role::Header,
            i if i + self.footers >= n.children.len() => Role::Footer,
            _ => Role::Row,
        }
    }
}
impl Element for SectionEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let width = p.width.unwrap_or(320.0);
        let ((a, b), (c, d)) = (self.look.margins(width), self.look.padding(width));
        let row = Proposal::new((width - a - b).max(0.0), None);
        let text = Proposal::new((width - a - b - c - d).max(0.0), None);
        let heights = n.children.iter().enumerate().map(|(i, c)| match self.role(n, i) {
            Role::Header => header_height(c.measure(text, cx).height),
            Role::Footer => c.measure(text, cx).height + BELOW_FOOTER,
            Role::Row => c.measure(row, cx).height,
        });
        let rows = n.children.len() - self.headers - self.footers;
        Size::new(width, heights.sum::<f64>() + rows.saturating_sub(1) as f64 * self.look.row_spacing)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let roles: Vec<Role> = (0..n.children.len()).map(|i| self.role(n, i)).collect();
        let mut y = 0.0;
        for (i, c) in n.children.iter_mut().enumerate() {
            let is_row = |i: Option<usize>| i.is_some_and(|i| roles.get(i) == Some(&Role::Row));
            if is_row(Some(i)) && is_row(i.checked_sub(1)) {
                y += self.look.row_spacing;
            }
            y += self.look.place(c, roles[i], (!is_row(i.checked_sub(1)), !is_row(Some(i + 1))), None, y, size.width, cx);
        }
    }
    fn section(&self) -> Option<(bool, bool)> {
        Some((self.headers > 0, self.footers > 0))
    }
}

/// Space around the content of a row, as SwiftUI orders it.
#[allow(non_snake_case)]
pub fn EdgeInsets(top: impl Into<f64>, leading: impl Into<f64>, bottom: impl Into<f64>, trailing: impl Into<f64>) -> Insets {
    Insets::new(leading.into(), top.into(), trailing.into(), bottom.into())
}

/// What `.badge(..)` shows: a number, of which 0 is not shown, or text.
pub trait IntoBadge {
    /// The text of the badge. 0 has none.
    fn into_badge(self) -> Option<LocalizedStringResource>;
}
macro_rules! badges {
    ($($ty:ty),*) => {$(impl IntoBadge for $ty {
        fn into_badge(self) -> Option<LocalizedStringResource> {
            (self != 0).then(|| self.into())
        }
    })*};
}
badges!(i32, u32, usize, i64, u64);
impl IntoBadge for &str {
    /// The text of the badge. 0 has none.
    fn into_badge(self) -> Option<LocalizedStringResource> {
        Some(self.into())
    }
}
impl IntoBadge for String {
    /// The text of the badge. 0 has none.
    fn into_badge(self) -> Option<LocalizedStringResource> {
        Some(self.into())
    }
}
impl IntoBadge for LocalizedStringResource {
    /// The text of the badge. 0 has none.
    fn into_badge(self) -> Option<LocalizedStringResource> {
        Some(self)
    }
}
impl<T: IntoBadge> IntoBadge for Option<T> {
    /// The text of the badge. 0 has none.
    fn into_badge(self) -> Option<LocalizedStringResource> {
        self.and_then(T::into_badge)
    }
}
#[derive(Clone)]
pub(crate) struct Badged<V>(pub V, pub Option<LocalizedStringResource>);
primitive!([V: View] Badged<V>, |this, cx| {
    if cx.env.row.is_some() {
        let Some(badge) = this.1 else { return this.0.build(cx) };
        let text = Text(badge.clone()).foreground_style(Color::SECONDARY).accessibility_hidden(true);
        return HStack((super::accessibility::valued(this.0, badge), Spacer(), text)).build(cx);
    }
    this.0.build(cx);
    let text = this.1.map(|t| t.plain(&cx.env.locale));
    cx.scope("badge", |cx| cx.tell_tab_badge(text));
});
