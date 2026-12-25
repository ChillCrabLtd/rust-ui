//! What goes into the bars at the top and bottom of a page: items on shared
//! glass, the space between them, and the search field.

use super::modifiers::ElementExt;
use super::*;
use crate::element::*;
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::state::{Binding, with_animation};
use crate::style::*;
use crate::view::{View, primitive};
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
}
impl ToolbarItemPlacement {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const TOP_BAR_LEADING: Self = Self::TopBarLeading;
    pub const TOP_BAR_TRAILING: Self = Self::TopBarTrailing;
    pub const PRINCIPAL: Self = Self::Principal;
    pub const BOTTOM_BAR: Self = Self::BottomBar;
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
#[allow(non_snake_case)]
pub fn ToolbarItem<C: View>(content: C) -> ToolbarItem<C> {
    ToolbarItem { content, placement: ToolbarItemPlacement::Automatic }
}
impl<C> ToolbarItem<C> {
    pub fn placement(mut self, placement: ToolbarItemPlacement) -> Self {
        self.placement = placement;
        self
    }
}
primitive!([C: View] ToolbarItem<C>, |this, cx| {
    let slot = Slot { placement: this.placement, ..Slot::default() };
    for (i, node) in cx.collect("items", |cx| this.content.build(cx)).into_iter().enumerate() {
        cx.scope(i, |cx| cx.push(SlotEl(slot), vec![node]));
    }
});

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
#[allow(non_snake_case)]
pub fn ToolbarSpacer(sizing: SpacerSizing) -> ToolbarSpacer {
    ToolbarSpacer { slot: Slot { is_space: true, grows: sizing == SpacerSizing::Flexible, ..Slot::default() } }
}
impl ToolbarSpacer {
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

/// A row of items. Those next to each other share a piece of glass, except
/// the ones that bring their own.
pub(crate) struct ToolbarEl {
    pub look: Look,
    pub touch: Rc<Touch>,
    pub height: f64,
}
impl ToolbarEl {
    /// Frames of the items, and the size of the row. Room that is left over
    /// goes to the items that grow.
    fn frames(&self, n: &Node, room: Option<f64>, cx: &mut LayoutCx) -> (Vec<Rect>, Size) {
        let slot = |c: &Node| c.bar_slot().unwrap_or_default();
        let p = Proposal::new(None, self.height);
        let mut cells = Vec::with_capacity(n.children.len());
        for c in &n.children {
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
        let mut out = Vec::with_capacity(cells.len());
        for (i, (s, width, slot, _)) in cells.iter().enumerate() {
            x += gap(i);
            let width = if slot.grows { extra } else { *width };
            let s = if slot.grows && !slot.is_space { Size::new(width, self.height) } else { *s };
            out.push(Rect::from_origin_size((x + (width - s.width) / 2.0, (self.height - s.height) / 2.0), s));
            x += width;
        }
        (out, Size::new(x, self.height))
    }
    /// Runs of items that share glass, as rectangles.
    fn platters(&self, n: &Node, width: f64) -> Vec<Rect> {
        let mut out: Vec<Rect> = Vec::new();
        let stands_alone = |c: &Node| c.wears_glass() || c.bar_slot().is_some_and(|s| s.is_space || s.grows);
        let mut joined = false;
        for (i, c) in n.children.iter().enumerate() {
            if stands_alone(c) {
                joined = false;
                continue;
            }
            // Glass reaches halfway to a neighbour on the same piece, and
            // otherwise as far as the item's own margin.
            let side = |f: Rect| (if f.width() <= 30.0 { 11.0_f64 } else { 16.0 }).max((self.height - f.width()) / 2.0);
            let shares = |other: Option<&Node>| other.filter(|o| !stands_alone(o)).map(|o| o.frame);
            let before = if i > 0 { shares(n.children.get(i - 1)) } else { None };
            let start = before.map_or(c.frame.x0 - side(c.frame), |o| (o.x1 + c.frame.x0) / 2.0);
            let end = shares(n.children.get(i + 1)).map_or(c.frame.x1 + side(c.frame), |o| (c.frame.x1 + o.x0) / 2.0);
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
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let lift = self.touch.step(cx);
        for r in self.platters(n, cx.size.width) {
            let at = self.touch.location();
            cx.glass(self.look, r, self.height / 2.0, r.contains(at).then_some((lift, at)));
        }
        n.paint_children(cx);
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        (!n.children.is_empty()).then(|| self.touch.gesture())
    }
}

/// What `.searchable(..)` asked for.
#[derive(Clone)]
pub(crate) struct Search {
    pub text: Binding<String>,
    pub prompt: LocalizedStringResource,
}

/// Height of a bar at the bottom of a page.
pub(crate) const BOTTOM: f64 = 48.0;

/// The search field of a page, with a button that ends the search beside it
/// while there is one. `searching` is true from the first tap to that button.
pub(crate) fn search_field(search: Search, searching: Binding<bool>) -> impl View {
    const MOVE: crate::animation::Animation = crate::animation::Animation::spring(0.35, 1.0);
    let (start, stop, text) = (searching.clone(), searching.clone(), search.text.clone());
    let field = TextField(search.prompt, search.text).height(BOTTOM).on_focus(move || {
        if !start.get() {
            with_animation(MOVE, || start.set(true));
        }
    });
    let icon = Image::system("magnifyingglass").font(Font::system(20)).foreground_style(Color::PRIMARY);
    let inside = HStack((icon, field.submit_label(SubmitLabel::Search))).spacing(9.0).padding((Edge::HORIZONTAL, 12.0));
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
    HStack((bar, close)).spacing(GAP).element(SlotEl(slot))
}
