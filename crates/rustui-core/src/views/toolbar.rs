//! What goes into the bars at the top and bottom of a page: items on shared
//! glass, the space between them, and the search field.

use super::modifiers::ElementExt;
use super::*;
use crate::accessibility::{AccessCx, AccessibilityTraits};
use crate::element::*;
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::state::{Binding, with_animation};
use crate::style::*;
use crate::view::{AnyView, View, component, primitive};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Where an item of `.toolbar { .. }` goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarItemPlacement {
    /// The trailing end of the navigation bar.
    #[default]
    Automatic,
    TopBarLeading,
    TopBarTrailing,
    /// The middle of the navigation bar, instead of the title.
    Principal,
    BottomBar,
    /// On top of the keyboard, while there is one.
    Keyboard,
    /// What most people come to the page for: at the trailing end.
    PrimaryAction,
    /// Leaves without a change, as in a sheet: at the leading end.
    CancellationAction,
    /// Confirms what a sheet asks: at the trailing end, and bold.
    ConfirmationAction,
}
impl ToolbarItemPlacement {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const TOP_BAR_LEADING: Self = Self::TopBarLeading;
    pub const TOP_BAR_TRAILING: Self = Self::TopBarTrailing;
    pub const PRINCIPAL: Self = Self::Principal;
    pub const BOTTOM_BAR: Self = Self::BottomBar;
    pub const KEYBOARD: Self = Self::Keyboard;
    pub const PRIMARY_ACTION: Self = Self::PrimaryAction;
    pub const CANCELLATION_ACTION: Self = Self::CancellationAction;
    pub const CONFIRMATION_ACTION: Self = Self::ConfirmationAction;
}

/// How a node takes part in a bar.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Slot {
    pub placement: ToolbarItemPlacement,
    /// Only separates its neighbours.
    pub is_space: bool,
    /// Takes the room that is left.
    pub grows: bool,
}
struct SlotEl(Slot);
impl Element for SlotEl {
    fn bar_slot(&self) -> Option<Slot> {
        Some(self.0)
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// Puts its content somewhere in a page's bars.
#[derive(Clone)]
pub struct ToolbarItem<C> {
    content: C,
    placement: ToolbarItemPlacement,
}
/// In `ui!`: `ToolbarItem(placement: .bottomBar) { Button("Share") { .. } }`.
#[allow(non_snake_case)]
pub fn ToolbarItem<C: View>(content: C) -> ToolbarItem<C> {
    ToolbarItem { content, placement: ToolbarItemPlacement::Automatic }
}
impl<C> ToolbarItem<C> {
    /// Which bar it goes to, and where.
    pub fn placement(mut self, placement: ToolbarItemPlacement) -> Self {
        self.placement = placement;
        self
    }
}
primitive!([C: View] ToolbarItem<C>, |this, cx| {
    let slot = Slot { placement: this.placement, ..Slot::default() };
    let confirms = this.placement == ToolbarItemPlacement::ConfirmationAction;
    let build = |cx: &mut BuildCx, prominent: bool| {
        let change = |e: &mut crate::env::Env| {
            if confirms && e.weight.is_none() {
                e.weight = Some(FontWeight::SEMIBOLD);
            }
            if prominent {
                e.button_style = ButtonStyle::GlassProminent;
            }
        };
        cx.with_env(change, |cx| cx.collect("items", |cx| this.content.clone().build(cx)))
    };
    let mut nodes = build(cx, false);
    // An icon that confirms is on glass in the accent colour. Words are not.
    if confirms && matches!(cx.env.button_style, ButtonStyle::Automatic) && !nodes.iter().any(shows_text) {
        nodes = build(cx, true);
    }
    for (i, node) in nodes.into_iter().enumerate() {
        // A plain spacer does the same as one for toolbars.
        let is_space = node.el.is_spacer();
        let slot = Slot { is_space, grows: is_space, ..slot };
        cx.scope(i, |cx| cx.push(SlotEl(slot), vec![node]));
    }
});

/// Whether there are words that can be seen.
fn shows_text(n: &Node) -> bool {
    !n.el.is_unseen() && (n.el.is_text() || n.children.iter().any(shows_text))
}

/// How much space a [`struct@ToolbarSpacer`] takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpacerSizing {
    Fixed,
    Flexible,
}
impl SpacerSizing {
    pub const FIXED: Self = Self::Fixed;
    pub const FLEXIBLE: Self = Self::Flexible;
}
/// Splits the glass of the items around it.
#[derive(Clone)]
pub struct ToolbarSpacer {
    slot: Slot,
}
/// In `ui!`: `ToolbarSpacer(.flexible, placement: .bottomBar)`.
#[allow(non_snake_case)]
pub fn ToolbarSpacer(sizing: SpacerSizing) -> ToolbarSpacer {
    ToolbarSpacer { slot: Slot { is_space: true, grows: sizing == SpacerSizing::Flexible, ..Slot::default() } }
}
impl ToolbarSpacer {
    /// Which bar it goes to, and where.
    pub fn placement(mut self, placement: ToolbarItemPlacement) -> Self {
        self.slot.placement = placement;
        self
    }
}
primitive!([] ToolbarSpacer, |this, cx| {
    cx.push(SlotEl(this.slot), vec![]);
});

/// Space between pieces of glass in a bar.
const GAP: f64 = 12.0;

/// The children from left to right, with their places in the list.
fn on_screen(n: &Node) -> Vec<(usize, &Node)> {
    let items = n.children.iter().enumerate();
    if n.rtl { items.rev().collect() } else { items.collect() }
}

/// A row of items. Those next to each other share a piece of glass, except
/// the ones that bring their own. Where bars are beside the page, icons leave the
/// row for a column there.
pub(crate) struct ToolbarEl {
    pub look: Look,
    pub touch: Rc<Touch>,
    pub height: f64,
    /// Where the column begins, from the start of the row, if there is one.
    pub column: Cell<Option<Point>>,
    /// The part of the column that belongs to each item, from the start of the row.
    /// `None` for those that stay in the row.
    aside: RefCell<Vec<Option<Rect>>>,
    /// How far the row has scrolled away, but not the column.
    pub gone: Cell<f64>,
}
/// The width of bars beside the page, and the distance of their items.
pub(crate) const COLUMN: f64 = 48.0;
const COLUMN_STEP: f64 = 52.0;
impl ToolbarEl {
    pub fn new(look: Look, touch: Rc<Touch>, height: f64) -> Self {
        ToolbarEl { look, touch, height, column: Cell::default(), aside: RefCell::default(), gone: Cell::default() }
    }
    /// The places in the column of the items that fit there, and how high it is.
    fn column_cells(n: &Node, cx: &mut LayoutCx) -> (Vec<Option<Rect>>, f64) {
        let (mut out, mut end, mut joined) = (Vec::with_capacity(n.children.len()), 0.0, false);
        for c in &n.children {
            let slot = c.bar_slot().unwrap_or_default();
            let own = c.wears_glass();
            // Words stay on the page.
            let fits = !slot.is_space && !slot.grows && !shows_text(c) && c.measure(Proposal::UNSPECIFIED, cx).width <= COLUMN;
            if !fits {
                joined &= !slot.is_space;
                out.push(None);
                continue;
            }
            // Those that belong together share a piece of glass.
            let start = match end {
                0.0 => 0.0,
                _ if joined && !own => end + COLUMN_STEP - COLUMN,
                _ => end + GAP,
            };
            out.push(Some(Rect::from_origin_size((0.0, start), (COLUMN, COLUMN))));
            (end, joined) = (start + COLUMN, !own);
        }
        (out, end)
    }
    /// How high a column of the icons in this toolbar is, or 0 if there are none.
    pub fn column_height(n: &Node, cx: &mut LayoutCx) -> f64 {
        Self::column_cells(n, cx).1
    }
    /// Whether nothing stays in the row once icons are in the column.
    pub fn leaves_row_empty(n: &Node, cx: &mut LayoutCx) -> bool {
        let cells = Self::column_cells(n, cx).0;
        n.children.iter().zip(cells).all(|(c, cell)| cell.is_some() || c.bar_slot().is_some_and(|s| s.is_space))
    }
    /// The places in the column as they are on screen.
    fn aside(&self, n: &Node) -> Vec<Option<Rect>> {
        let w = n.frame.width();
        let turn = |r: Rect| if n.rtl { Rect::new(w - r.x1, r.y0, w - r.x0, r.y1) } else { r };
        let aside = self.aside.borrow();
        (0..n.children.len()).map(|i| aside.get(i).copied().flatten().map(turn)).collect()
    }
    /// Frames of the items, and the size of the row. Room that is left over
    /// goes to the items that grow.
    fn frames(&self, n: &Node, room: Option<f64>, cx: &mut LayoutCx) -> (Vec<Rect>, Size) {
        let aside = match self.column.get() {
            Some(at) => Self::column_cells(n, cx).0.into_iter().map(|c| c.map(|r| r + at.to_vec2())).collect(),
            None => vec![None; n.children.len()],
        };
        self.aside.replace(aside.clone());
        let slot = |c: &Node| c.bar_slot().unwrap_or_default();
        let p = Proposal::new(None, self.height);
        let mut cells = Vec::with_capacity(n.children.len());
        for (c, aside) in n.children.iter().zip(&aside) {
            if aside.is_some() {
                continue;
            }
            let slot = slot(c);
            // Its size comes from what is left.
            let s = if slot.is_space || slot.grows { Size::ZERO } else { c.measure(p, cx) };
            let own = c.wears_glass();
            // Icons sit closer to the rim than words do.
            let side = if s.width <= 30.0 { 11.0 } else { 16.0 };
            let width = match () {
                _ if slot.is_space || slot.grows => 0.0,
                _ if own => s.width,
                _ => (s.width + 2.0 * side).max(self.height),
            };
            cells.push((s, width, slot, own));
        }
        let gap = |i: usize| match i {
            0 => 0.0,
            // A space is as wide as one gap, not two.
            _ if cells[i].2.is_space => 0.0,
            _ if cells[i - 1].2.is_space || cells[i].3 || cells[i - 1].3 => GAP,
            _ => 8.0,
        };
        let used: f64 = cells.iter().enumerate().map(|(i, c)| c.1 + gap(i)).sum();
        let growing = cells.iter().filter(|c| c.2.grows).count();
        let extra = room.map_or(0.0, |r| (r - used).max(0.0)) / growing.max(1) as f64;
        let mut x = 0.0;
        let mut row = Vec::with_capacity(cells.len());
        for (i, (s, width, slot, _)) in cells.iter().enumerate() {
            x += gap(i);
            let width = if slot.grows { extra } else { *width };
            let s = if slot.grows && !slot.is_space { Size::new(width, self.height) } else { *s };
            row.push(Rect::from_origin_size((x + (width - s.width) / 2.0, (self.height - s.height) / 2.0), s));
            x += width;
        }
        let mut row = row.into_iter();
        let place = |(c, aside): (&Node, &Option<Rect>)| match aside {
            Some(cell) => Rect::from_center_size(cell.center(), c.measure(Proposal::UNSPECIFIED, cx)),
            None => row.next().unwrap_or_default(),
        };
        (n.children.iter().zip(&aside).map(place).collect(), Size::new(x, self.height))
    }
    /// The part of the glass that belongs to each item. Those that bring their
    /// own, and spaces, have none.
    fn cells(&self, n: &Node) -> Vec<Rect> {
        let aside = self.aside(n);
        let glass = self.row_platters(n, n.frame.width());
        let mut out = vec![Rect::ZERO; n.children.len()];
        let items: Vec<_> = on_screen(n).into_iter().filter(|(i, _)| aside[*i].is_none()).collect();
        for (at, (i, c)) in items.iter().enumerate() {
            let Some(r) = glass.iter().find(|r| r.contains(c.frame.center())).filter(|_| !Self::stands_alone(c)) else { continue };
            // Neighbours share what is between them.
            let start = at.checked_sub(1).map_or(r.x0, |b| ((items[b].1.frame.x1 + c.frame.x0) / 2.0).max(r.x0));
            let end = items.get(at + 1).map_or(r.x1, |a| ((c.frame.x1 + a.1.frame.x0) / 2.0).min(r.x1));
            out[*i] = Rect::new(start, 0.0, end, self.height) - Vec2::new(0.0, self.gone.get());
        }
        for (cell, (aside, c)) in out.iter_mut().zip(aside.into_iter().zip(&n.children)) {
            if let Some(r) = aside.filter(|_| !Self::stands_alone(c)) {
                *cell = r;
            }
        }
        out
    }
    fn stands_alone(c: &Node) -> bool {
        c.wears_glass() || c.bar_slot().is_some_and(|s| s.is_space || s.grows)
    }
    /// All pieces of glass.
    fn all_platters(&self, n: &Node, width: f64) -> Vec<Rect> {
        let mut out: Vec<Rect> = self.row_platters(n, width).into_iter().map(|r| r - Vec2::new(0.0, self.gone.get())).collect();
        let mut last: Option<Rect> = None;
        for (cell, c) in self.aside(n).into_iter().zip(&n.children) {
            let Some(cell) = cell.filter(|_| !Self::stands_alone(c)) else { continue };
            match last {
                Some(l) if cell.y0 - l.y1 < GAP - 1.0 => {
                    if let Some(r) = out.last_mut() {
                        *r = r.union(cell);
                    }
                }
                _ => out.push(cell),
            }
            last = Some(cell);
        }
        out
    }
    /// Runs of items in the row that share glass, as rectangles.
    fn row_platters(&self, n: &Node, width: f64) -> Vec<Rect> {
        let mut out: Vec<Rect> = Vec::new();
        let stands_alone = Self::stands_alone;
        let mut joined = false;
        let aside = self.aside(n);
        let items: Vec<_> = on_screen(n).into_iter().filter(|(i, _)| aside[*i].is_none()).collect();
        let at = |i: usize| items.get(i).map(|c| c.1);
        for (i, (_, c)) in items.iter().enumerate() {
            if stands_alone(c) {
                joined = false;
                continue;
            }
            // Glass reaches halfway to a neighbour on the same piece, and
            // otherwise as far as the item's own margin.
            let side = |f: Rect| (if f.width() <= 30.0 { 11.0_f64 } else { 16.0 }).max((self.height - f.width()) / 2.0);
            let shares = |other: Option<&Node>| other.filter(|o| !stands_alone(o)).map(|o| o.frame);
            let before = if i > 0 { shares(at(i - 1)) } else { None };
            let start = before.map_or(c.frame.x0 - side(c.frame), |o| (o.x1 + c.frame.x0) / 2.0);
            let end = shares(at(i + 1)).map_or(c.frame.x1 + side(c.frame), |o| (c.frame.x1 + o.x0) / 2.0);
            match out.last_mut().filter(|_| joined) {
                Some(r) => r.x1 = end,
                None => out.push(Rect::new(start.max(0.0), 0.0, end.min(width), self.height)),
            }
            joined = true;
        }
        out
    }
}
impl Element for ToolbarEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        self.frames(n, p.width, cx).1
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let (frames, _) = self.frames(n, Some(size.width), cx);
        for (c, f) in n.children.iter_mut().zip(frames) {
            let grows = c.bar_slot().is_some_and(|s| s.grows);
            let p = if grows { Proposal::exact(f.size()) } else { Proposal::new(None, self.height) };
            c.place(f.origin(), p, cx);
        }
    }
    fn child_visible(&self, n: &Node, index: usize) -> bool {
        self.gone.get() < self.height || self.aside(n).get(index).is_some_and(Option::is_some)
    }
    /// The page goes on between the pieces of glass.
    fn reaches(&self, n: &Node, at: Point) -> bool {
        let shown = |(i, c): (usize, &Node)| self.child_visible(n, i) && c.frame.contains(at);
        self.all_platters(n, n.frame.width()).iter().any(|r| r.contains(at)) || n.children.iter().enumerate().any(shown)
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let lift = self.touch.step(cx);
        for r in self.all_platters(n, cx.size.width) {
            let at = self.touch.location();
            cx.glass(self.look, r, r.width().min(r.height()) / 2.0, r.contains(at).then_some((lift, at)));
        }
        if self.gone.get() == 0.0 {
            return n.paint_children(cx);
        }
        for (c, aside) in n.children.iter().zip(self.aside(n)) {
            let up = if aside.is_some() { 0.0 } else { self.gone.get() };
            cx.with_transform(Affine::translate((0.0, -up)), |cx| c.paint(cx));
        }
    }
    fn platters(&self, n: &Node) -> Option<(Look, Vec<Rect>)> {
        Some((self.look, self.all_platters(n, n.frame.width())))
    }
    /// Items are as easy to hit as their glass is large.
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let cells = self.cells(n);
        let items: Vec<_> = n.children.iter().map(|c| c.row_gesture().and_then(|g| g.tap)).collect();
        let tap = move |p: Point| {
            let hit = cells.iter().position(|c| c.contains(p)).and_then(|i| items[i].as_ref());
            if let Some(tap) = hit {
                tap(p);
            }
        };
        (!n.children.is_empty()).then(|| Gesture { tap: Some(Rc::new(tap)), tap_count: 1, ..self.touch.gesture() })
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        for (i, cell) in self.cells(n).into_iter().enumerate() {
            let mut parts = cx.collect(|cx| n.access_some([i], cx));
            if let [only] = &mut parts[..]
                && !cell.is_zero_area()
            {
                only.frame = cx.element_at(only.id, cell).frame;
            }
            parts.into_iter().for_each(|p| cx.push(p));
        }
    }
}

/// What `.searchable(..)` asked for.
#[derive(Clone)]
pub(crate) struct Search {
    pub text: Binding<String>,
    pub prompt: LocalizedStringResource,
    /// Whether the user is searching, if the app wants to know or decide.
    pub presented: Option<Binding<bool>>,
}
/// The choices of `.searchScopes(..)`, and when they show.
#[derive(Clone)]
pub(crate) struct Scopes {
    pub picker: AnyView,
    pub activation: SearchScopeActivation,
}

/// When the scopes of a search show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchScopeActivation {
    /// Once something has been typed.
    #[default]
    Automatic,
    OnTextEntry,
    /// As soon as the search begins.
    OnSearchPresentation,
}
impl SearchScopeActivation {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const ON_TEXT_ENTRY: Self = Self::OnTextEntry;
    pub const ON_SEARCH_PRESENTATION: Self = Self::OnSearchPresentation;
}

/// How a suggestion gets into the search field it was made for.
pub(crate) struct Completing(pub Rc<dyn Fn(&str)>);
/// A suggestion that puts its text into the search field.
#[derive(Clone)]
pub(crate) struct Completion<V>(pub V, pub String);
primitive!([V: View] Completion<V>, |this, cx| {
    let completing = cx.env.custom::<Completing>();
    let text = this.1;
    let choose = move || completing.iter().for_each(|c| (c.0)(&text));
    Button(this.0, choose).build(cx);
});
/// The suggestions in place of the page, unless there are none.
pub(crate) fn suggestions(content: AnyView, choose: Rc<dyn Fn(&str)>, cx: &mut BuildCx) -> Option<Vec<Node>> {
    let mut rows = Rows::new(cx, true);
    content.clone().rows(&mut rows);
    if rows.is_empty() {
        return None;
    }
    let completing = (*cx.scope("completing", |cx| cx.local(|| Rc::new(Completing(choose))))).clone();
    let key = std::any::TypeId::of::<Completing>();
    let change = move |e: &mut crate::env::Env| {
        (e.nav, e.folding, e.backdrop) = (None, None, Color::SYSTEM_BACKGROUND);
        e.insert(completing, key);
    };
    Some(cx.with_env(change, |cx| cx.collect("suggestions", |cx| List(content).list_style(ListStyle::Plain).build(cx))))
}

/// A bar of a screen, for `.toolbar(.hidden, for: ..)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarPlacement {
    NavigationBar,
    TabBar,
}
impl ToolbarPlacement {
    pub const NAVIGATION_BAR: Self = Self::NavigationBar;
    pub const TAB_BAR: Self = Self::TabBar;
}

/// Height of a bar at the bottom of a page.
pub(crate) const BOTTOM: f64 = 48.0;

/// The search field of a page, with a button that ends the search beside it
/// while there is one. `searching` is true from the first tap to that button.
pub(crate) fn search_field(search: Search, searching: Binding<bool>) -> impl View {
    SearchField(search, searching)
}
/// The same where bars are beside the page, as long as nobody searches.
pub(crate) fn search_button(prompt: LocalizedStringResource, searching: Binding<bool>) -> impl View {
    let start = move || with_animation(crate::animation::Animation::spring(0.35, 1.0), || searching.set(true));
    Button(Label(prompt, "magnifyingglass"), start)
}
#[derive(Clone)]
struct SearchField(Search, Binding<bool>);
component!([] SearchField, |this, cx| {
    const MOVE: crate::animation::Animation = crate::animation::Animation::spring(0.35, 1.0);
    let SearchField(search, searching) = this;
    let (start, stop, text) = (searching.clone(), searching.clone(), search.text.clone());
    // Typing begins when the app starts the search, too.
    let typing = cx.state(false);
    let is_empty = text.get().is_empty();
    let clear = (!is_empty).then(|| {
        let text = text.clone();
        let icon = Image::system("xmark.circle.fill").font(Font::system(17)).foreground_style(Color::PRIMARY);
        let button = Button(icon, move || text.set(String::new())).button_style(ButtonStyle::custom(|c| c.label));
        button.accessibility_label("Clear text")
    });
    let field = TextField(search.prompt, search.text).height(BOTTOM).on_focus(move || {
        if !start.get() {
            with_animation(MOVE, || start.set(true));
        }
    });
    let icon = Image::system("magnifyingglass").font(Font::system(17).weight(FontWeight::MEDIUM)).foreground_style(Color::PRIMARY).accessibility_hidden(true);
    let field = field.submit_label(SubmitLabel::Search).return_key_needs_text().accessibility_add_traits(AccessibilityTraits::IS_SEARCH_FIELD);
    let field = field.focused(typing);
    let inside = HStack((icon, field, clear)).spacing(8.5).padding((Edge::HORIZONTAL, 12.0));
    let bar = inside.frame(Frame::new().max_width(f64::INFINITY).height(BOTTOM)).glass_effect(Glass::REGULAR, Capsule());
    let close = searching.get().then(|| {
        let icon = Image::system("xmark").font(Font::system(20)).foreground_style(Color::PRIMARY);
        let label = icon.frame(Frame::new().width(BOTTOM).height(BOTTOM)).glass_effect(Glass::REGULAR.interactive(), Circle());
        let end = move || {
            set_focus(None);
            text.set(String::new());
            with_animation(MOVE, || stop.set(false));
        };
        Button(label, end).button_style(ButtonStyle::custom(|c| c.label))
    });
    let slot = Slot { placement: ToolbarItemPlacement::BottomBar, is_space: false, grows: true };
    let begin = move |_, now: bool| {
        if now && !typing.get() {
            typing.set(true);
        }
    };
    let appears = searching.clone();
    let field = HStack((bar, close)).spacing(GAP).on_change(searching.get(), begin);
    // Where a button opened it, it is new.
    let field = field.on_appear(move || {
        if appears.get() && !typing.get() {
            typing.set(true);
        }
    });
    field.element(SlotEl(slot)).build(cx);
});
