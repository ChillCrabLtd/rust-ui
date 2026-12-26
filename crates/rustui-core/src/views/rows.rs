//! The rows of a list: cards that can be swiped, deleted, moved and selected. How
//! they look and move is measured in `docs/src/ios-27-metrics.md`.

use super::lazy::Role;
use super::list::{CORNER, HeaderEl, ListLook, solidity};
use super::scroll::{ScrollState, rubber_band};
use super::shapes::{smooth_rect, solid};
use super::*;
use crate::accessibility::{AccessCx, AccessibilityTraits, combine};
use crate::animation::Animation;
use crate::element::*;
use crate::env::Rows as Choices;
use crate::geometry::*;
use crate::resource::{Locale, spoken};
use crate::scene::Effect;
use crate::state::{Observed, request_repaint, with_animation};
use crate::style::*;
use crate::view::{AnyView, Edits, IndexSet, View, primitive};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

/// Space above and below the content of a row.
const BESIDE: f64 = 15.0;
const ROW_HEIGHT: f64 = 54.0;
/// Room for the button that deletes a row, and for the mark of a selected one.
const ACCESSORY: f64 = 40.0;
/// How much darker a card is than a glass sheet, or how much lighter in the dark.
const ON_GLASS: f32 = 15.0 / 255.0;
/// Space around the pills behind a swiped row, and beside their label.
const PILL_GAP: f64 = 10.0;
const PILL_RIM: f64 = 4.0;
pub(super) const MOVE: Animation = Animation::spring(0.3, 1.0);
const SWIPE: Animation = Animation::spring(0.35, 0.9);

/// What the modifiers of a row ask for.
#[derive(Clone)]
pub(crate) enum RowTrait {
    Background(AnyView),
    Separator(Visibility, Edge),
    Insets(Insets),
    Swipe(HorizontalEdge, bool, AnyView),
    DeleteDisabled(bool),
    MoveDisabled(bool),
}
/// The leading or the trailing side, for `.swipeActions(edge: ..)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HorizontalEdge {
    Leading,
    #[default]
    Trailing,
}
impl HorizontalEdge {
    pub const LEADING: Self = Self::Leading;
    pub const TRAILING: Self = Self::Trailing;
}
/// Collects what the views in a row ask for while it is built.
#[derive(Default)]
pub struct RowInfo {
    traits: RefCell<Vec<(Id, RowTrait)>>,
    /// Which of the views of a row asked, for when it is not built again.
    views: RefCell<IdMap<usize>>,
    /// The value that a link in it leads to, and that it stands for.
    pub(super) tag: RefCell<Option<Rc<dyn Any>>>,
}
impl RowInfo {
    pub(crate) fn clear(&self) {
        self.traits.borrow_mut().clear();
        self.tag.take();
    }
    /// What applies to the view with this number, innermost first.
    fn of(&self, index: usize, nodes: &[Node]) -> Vec<RowTrait> {
        fn holds(n: &Node, id: Id) -> bool {
            n.id == id || matches!(&n.children[..], [first, ..] if n.el.is_modifier() && holds(first, id))
        }
        let mut views = self.views.borrow_mut();
        let mine = |id: Id| {
            if let Some(i) = nodes.iter().position(|n| holds(n, id)) {
                views.insert(id, i);
            }
            nodes.len() == 1 || views.get(&id) == Some(&index)
        };
        let ids: Vec<bool> = self.traits.borrow().iter().map(|t| t.0).map(mine).collect();
        self.traits.borrow().iter().zip(ids).filter(|(_, mine)| *mine).map(|(t, _)| t.1.clone()).collect()
    }
}

/// Changes the row that a view is, or that it is in.
#[derive(Clone)]
pub(crate) struct WithTrait<V>(pub V, pub RowTrait);
primitive!([V: View] WithTrait<V>, sections V::SECTIONS, rows |this, to| {
    to.with_trait(this.1, |to| this.0.rows(to));
}, |this, cx| {
    let start = cx.out.len();
    cx.scope("content", |cx| this.0.build(cx));
    let Some(info) = cx.env.row.clone() else { return };
    let ids: Vec<Id> = cx.out[start..].iter().map(|n| n.id).collect();
    let row = this.1;
    cx.scope(("trait", std::mem::discriminant(&row)), |cx| {
        cx.tell_row(move |_| info.traits.borrow_mut().extend(ids.iter().map(|id| (*id, row.clone()))));
    });
});
/// Says what a view stands for in a selection.
#[derive(Clone)]
pub(crate) struct Tagged<V>(pub V, pub Rc<dyn Any>);
primitive!([V: View] Tagged<V>, sections V::SECTIONS, rows |this, to| {
    to.with_tag(Some(this.1), |to| this.0.rows(to));
}, |this, cx| {
    this.0.build(cx);
});

/// Which row of a list something is, and what can be done with it.
pub(crate) struct RowPlace {
    /// Its number in the list, unless it is part of a larger row.
    pub index: Option<usize>,
    /// Its number in the `ForEach` it comes from.
    pub within: usize,
    pub edits: Edits,
    /// The numbers of the rows of that `ForEach`.
    pub first: usize,
    pub count: usize,
    pub tag: Option<Rc<dyn Any>>,
    pub role: Role,
}

/// Puts the views of a row on their part of the group's card.
pub(crate) fn finish_row(look: &Rc<ListLook>, info: &RowInfo, outer: &[RowTrait], place: RowPlace, cx: &mut BuildCx) {
    match place.role {
        Role::Header if look.pins_headers() => {
            let pin = |n: Node| Node::new(n.id.child("pinned"), HeaderEl(HeaderState::default()), vec![n]);
            cx.out = std::mem::take(&mut cx.out).into_iter().map(pin).collect();
        }
        Role::Row => {
            let nodes = std::mem::take(&mut cx.out);
            let traits: Vec<Vec<RowTrait>> = (0..nodes.len()).map(|i| info.of(i, &nodes)).collect();
            for (i, (n, mut traits)) in nodes.into_iter().zip(traits).enumerate() {
                // Whole sections, as from a view that contains one, stay as they are.
                if n.el.section().is_some() {
                    cx.out.push(n);
                    continue;
                }
                traits.extend(outer.iter().rev().cloned());
                let row = cx.scope(("card", i), |cx| card(look, traits, &place, i == 0, n, cx));
                cx.out.push(row);
            }
        }
        _ => {}
    }
}

fn card(look: &Rc<ListLook>, traits: Vec<RowTrait>, place: &RowPlace, first: bool, n: Node, cx: &mut BuildCx) -> Node {
    // A row stays the same when the view in it turns into another one.
    let id = if first { cx.id } else { n.id }.child("row");
    let state = (*cx.local(|| Rc::new(RowState::default()))).clone();
    let (mut background, mut insets) = (None, None);
    let mut hides: Option<(bool, bool)> = None;
    let mut actions = [Vec::new(), Vec::new()];
    let mut full = [true, true];
    let (mut keeps, mut stays) = (false, false);
    for t in traits {
        match t {
            RowTrait::Background(v) => background = background.or(Some(v)),
            RowTrait::Insets(i) => insets = insets.or(Some(i)),
            RowTrait::Separator(v, edges) => {
                let hidden = v == Visibility::Hidden;
                hides = hides.or(Some((hidden && edges.contains(Edge::TOP), hidden && edges.contains(Edge::BOTTOM))));
            }
            RowTrait::Swipe(edge, all, v) => {
                let side = usize::from(edge == HorizontalEdge::Trailing);
                if actions[side].is_empty() {
                    full[side] = all;
                }
                actions[side].push(v);
            }
            RowTrait::DeleteDisabled(d) => keeps |= d,
            RowTrait::MoveDisabled(d) => stays |= d,
        }
    }
    let delete = place.edits.delete.clone().filter(|_| !keeps);
    let reorder = place.edits.reorder.clone().filter(|_| !stays && place.count > 1).zip(place.index);
    let selection = look.selection.clone().zip(place.tag.clone());
    let editing = (delete.is_some() || reorder.is_some() || selection.is_some()) && cx.env.edit_mode().is_editing();
    if state.editing.replace(editing) != editing {
        state.close();
    }
    let within = place.within;
    let deleting = delete.clone().map(|delete| {
        let action = move || delete(std::iter::once(within).collect());
        AnyView::new(Button(Label("Delete", "trash"), action).destructive())
    });
    // In edit mode the red button asks for confirmation behind the row.
    match deleting {
        Some(d) if editing => actions = [vec![], vec![d]],
        Some(d) if actions[1].is_empty() => actions[1].push(d),
        _ if editing => actions = [vec![], vec![]],
        _ => {}
    }

    // Marks grow with the text, up to a point.
    let grow = (cx.env.scaled(Font::BODY).size / Font::BODY.size).clamp(1.0, 1.5);
    let mut children = vec![n];
    let mut parts = Parts { full, ..Parts::default() };
    if let Some(v) = background {
        let mut nodes = cx.with_env(|e| (e.row, e.in_list, e.stack) = (None, false, None), |cx| cx.collect("background", |cx| ZStack(v).build(cx)));
        parts.background = nodes.len();
        children.append(&mut nodes);
    }
    let env = |s: Rc<RowState>| {
        move |e: &mut crate::env::Env| {
            (e.row, e.list, e.in_list, e.stack) = (None, None, false, None);
            (e.rows, e.tint, e.foreground, e.foreground_given, e.font) = (Choices::Swipe(s), Color::GRAY, None, false, Font::FOOTNOTE);
        }
    };
    for (side, views) in actions.into_iter().enumerate() {
        let mut nodes = cx.with_env(env(state.clone()), |cx| cx.collect(("actions", side), |cx| views.build(cx)));
        parts.actions[side] = nodes.len();
        children.append(&mut nodes);
    }
    let mut accessory = |cx: &mut BuildCx, key: &str, v: AnyView| {
        children
            .append(&mut cx.with_env(|e| (e.row, e.in_list, e.button_style) = (None, false, ButtonStyle::Automatic), |cx| cx.collect(key, |cx| v.build(cx))));
    };
    if editing && delete.is_some() {
        let (open, list) = (state.clone(), look.state.clone());
        let minus = Capsule().fill(Color::WHITE).frame(Frame::new().width(11.0 * grow).height(1.7 * grow));
        let button = Circle().fill(Color::RED).overlay(minus).frame(Frame::new().width(22.0 * grow).height(22.0 * grow)).padding(9.0);
        accessory(cx, "minus", AnyView::new(button.on_tap_gesture(move || list.open(&open, 1))));
        parts.minus = true;
    }
    let selected = selection.as_ref().is_some_and(|(s, tag)| (editing || !s.many) && (s.holds)(&**tag));
    if editing && selection.as_ref().is_some_and(|s| s.0.many) {
        let mark = if selected {
            let check = Image::system("checkmark").font(Font::system(11.0 * grow).weight(FontWeight::BOLD)).foreground_style(Color::WHITE);
            AnyView::new(Circle().fill(cx.env.tint).overlay(check))
        } else {
            AnyView::new(Circle().stroke(Color::TERTIARY, 1.5).padding(0.75))
        };
        accessory(cx, "mark", AnyView::new(mark.frame(Frame::new().width(22.0 * grow).height(22.0 * grow))));
        parts.mark = true;
    }
    let mover = reorder.map(|(reorder, index)| {
        Rc::new(Mover { list: look.state.clone(), row: state.clone(), id, index, within, first: place.first, count: place.count, reorder })
    });
    if let Some(m) = mover.clone().filter(|_| editing) {
        accessory(cx, "handle", AnyView::new(Handle(m)));
        parts.handle = true;
    }
    let select: Option<Rc<dyn Fn()>> = selection.filter(|s| editing || !s.0.many).map(|(s, tag)| {
        let place = look.place.clone().filter(|_| !s.many);
        Rc::new(move || {
            (s.choose)(&*tag);
            place.iter().for_each(|p| p.chose());
        }) as Rc<dyn Fn()>
    });
    let el = RowEl {
        look: look.clone(),
        state,
        insets,
        indent: cx.env.indent,
        hides: hides.unwrap_or_default(),
        parts,
        editing,
        selected,
        select,
        mover,
        index: place.index,
        ends: Cell::new((true, true)),
        grow,
        locale: cx.env.locale.clone(),
    };
    Node::new(id, el, children)
}

/// What a row consists of after its content, in this order.
#[derive(Clone, Copy, Default)]
struct Parts {
    background: usize,
    /// Leading, then trailing.
    actions: [usize; 2],
    minus: bool,
    mark: bool,
    handle: bool,
    /// Whether swiping all the way runs the first action.
    full: [bool; 2],
}
impl Parts {
    fn actions(&self, side: usize) -> std::ops::Range<usize> {
        let start = 1 + self.background + if side == 1 { self.actions[0] } else { 0 };
        start..start + self.actions[side]
    }
    /// Where the accessories start.
    fn rest(&self) -> usize {
        self.actions(1).end
    }
}

/// What a finger does to a row.
#[derive(Default)]
pub(crate) struct RowState {
    /// How far the row has been swiped, and where that began.
    offset: Cell<Tween>,
    grabbed: Cell<Option<f64>>,
    /// Goes to 1 once letting go would run the first action.
    commit: Cell<Tween>,
    /// How far it is swiped when its actions are open: leading, trailing.
    open: Cell<[f64; 2]>,
    width: Cell<f64>,
    /// Goes back at this time, should the row still exist.
    close_at: Cell<Option<f64>>,
    editing: Cell<bool>,
    /// Out of its place while rows are moved.
    shift: Cell<Tween>,
    lift: Cell<Tween>,
    order: Cell<u64>,
}
impl RowState {
    /// How much of a tile of its own it is, from 0 to 1.
    fn apart(&self) -> f64 {
        (self.offset.get().value().0.abs() / 16.0).min(1.0)
    }
    fn slide_to(&self, x: f64) {
        let mut t = self.offset.get();
        if t.to != x || self.grabbed.get().is_some() {
            t.retarget(x, SWIPE);
            self.offset.set(t);
        }
        self.grabbed.set(None);
        self.set_commit(false);
        request_repaint();
    }
    fn set_commit(&self, on: bool) {
        let to = if on { 1.0 } else { 0.0 };
        let mut c = self.commit.get();
        if c.to != to {
            c.retarget(to, Animation::spring(0.3, 0.8));
            self.commit.set(c);
        }
    }
    fn close(&self) {
        self.close_at.set(None);
        self.slide_to(0.0);
    }
    /// An action has run. A row that was deleted fades away as it is.
    pub fn finish(&self, destructive: bool) {
        if destructive {
            self.close_at.set(Some(now() + 0.4));
            request_repaint();
        } else {
            self.close();
        }
    }
    fn drag(&self, by: f64, allowed: [bool; 2], full: [bool; 2]) {
        let start = self.grabbed.get().unwrap_or_else(|| {
            let x = self.offset.get().value().0;
            self.grabbed.set(Some(x));
            x
        });
        let (x, width) = (start + by, self.width.get());
        let side = usize::from(x < 0.0);
        let open = self.open.get()[side];
        let limited = match x.abs() {
            d if !allowed[side] => rubber_band(d, width * 0.3),
            d if d > open && !full[side] => open + rubber_band(d - open, width * 0.3),
            d => d,
        };
        self.offset.set(Tween::at(limited * x.signum()));
        self.set_commit(allowed[side] && full[side] && limited > (width * 0.55).max(open + 40.0));
        request_repaint();
    }
}

/// What a list knows about its rows while they are on screen.
#[derive(Default)]
pub(crate) struct ListState {
    /// Rows that were swiped, with their numbers, until they are back.
    swiped: RefCell<Vec<(usize, Weak<RowState>)>>,
    /// The row whose actions are showing.
    opened: RefCell<Option<Rc<RowState>>>,
    /// The open row itself, or an action of it, was touched.
    pub(super) touched: Cell<bool>,
    pub(super) places: RefCell<BTreeMap<usize, Spot>>,
    pub(super) scroll: RefCell<Option<Rc<ScrollState>>>,
    moving: RefCell<Option<Moving>>,
    /// The row that is painted in front.
    pub(super) lifted: Cell<Option<Id>>,
    /// Counts how often the order changed, after which rows are where they belong.
    order: Cell<u64>,
    /// Which groups of rows are open.
    disclosures: RefCell<IdMap<Rc<Observed<bool>>>>,
}
/// Where a row is.
#[derive(Clone, Copy)]
pub(super) struct Spot {
    pub y: f64,
    pub height: f64,
    /// Whether it is the first and the last of its group.
    pub ends: (bool, bool),
    pub hides_line_above: bool,
}
struct Moving {
    mover: Rc<Mover>,
    start: f64,
    height: f64,
    /// How far the finger moved, and the scroll offset when it started.
    pull: f64,
    scrolled: f64,
    /// The number it would get.
    to: usize,
    painted: f64,
}
impl ListState {
    pub fn disclosure(&self, group: Id) -> Rc<Observed<bool>> {
        self.disclosures.borrow_mut().entry(group).or_insert_with(|| Rc::new(Observed::new(false))).clone()
    }
    pub fn forget_places(&self) {
        self.places.borrow_mut().clear();
    }
    pub fn shift_places(&self, by: f64) {
        self.places.borrow_mut().values_mut().for_each(|p| p.y += by);
    }
    /// Whether the row after this one hides the line between them.
    fn line_is_hidden(&self, index: Option<usize>) -> bool {
        index.is_some_and(|i| self.places.borrow().get(&(i + 1)).is_some_and(|p| p.hides_line_above))
    }
    /// How far the row with this number has been swiped away, from 0 to 1.
    fn apart(&self, index: usize) -> f64 {
        self.swiped.borrow().iter().find(|r| r.0 == index).and_then(|r| r.1.upgrade()).map_or(0.0, |r| r.apart())
    }
    /// Remembers a row that is swiped, as the line above it belongs to another.
    fn swipes(&self, index: Option<usize>, row: &Rc<RowState>) {
        let mut all = self.swiped.borrow_mut();
        let own = Rc::downgrade(row);
        all.retain(|(_, r)| !r.ptr_eq(&own) && r.upgrade().is_some_and(|r| r.offset.get().value() != (0.0, false)));
        all.extend(index.map(|i| (i, own)));
    }
    fn has_open(&self) -> bool {
        // One whose action has run is as good as closed.
        self.opened.borrow().as_ref().is_some_and(|r| r.offset.get().to != 0.0 && r.close_at.get().is_none())
    }
    pub(super) fn close_open(&self) {
        if let Some(row) = self.opened.take() {
            row.close();
        }
    }
    fn open(&self, row: &Rc<RowState>, side: usize) {
        self.close_open();
        row.slide_to(row.open.get()[side] * if side == 1 { -1.0 } else { 1.0 });
        self.opened.replace(Some(row.clone()));
    }
    fn offset(&self) -> f64 {
        self.scroll.borrow().as_ref().map_or(0.0, |s| s.offset.get())
    }
    /// Scrolls when a row is held near the edge, and finds its new place.
    pub(super) fn follow_finger(&self, scroll: &ScrollState, cx: &mut PaintCx) {
        let mut moving = self.moving.borrow_mut();
        let Some(m) = &mut *moving else { return };
        let y = m.start + m.pull + scroll.offset.get() - m.scrolled;
        let (top, bottom) = (scroll.offset.get(), scroll.offset.get() + scroll.viewport.get());
        let near = 40.0;
        let past = if y < top + near { y - top - near } else { (y + m.height - bottom + near).max(0.0) };
        let dt = (now() - m.painted).clamp(0.0, 0.05);
        m.painted = now();
        if past != 0.0 {
            scroll.nudge((past * 8.0).clamp(-700.0, 700.0) * dt);
            cx.animating = true;
        }
        let middle = y + m.height / 2.0;
        let (first, last) = (m.mover.first, m.mover.first + m.mover.count);
        let places = self.places.borrow();
        let mut rows = places.range(first..last).filter(|(i, _)| **i != m.mover.index).peekable();
        // Rows that are not built are far above or below.
        let before = rows.peek().map_or(m.mover.index, |(i, _)| if **i > m.mover.index { **i - 1 } else { **i });
        m.to = (before + rows.filter(|(_, p)| p.y + p.height / 2.0 < middle).count()).clamp(first, last - 1);
    }
}

/// Moves a row to another place in its `ForEach`.
struct Mover {
    list: Rc<ListState>,
    row: Rc<RowState>,
    id: Id,
    index: usize,
    within: usize,
    first: usize,
    count: usize,
    reorder: Rc<dyn Fn(IndexSet, usize)>,
}
impl Mover {
    fn drag(self: &Rc<Self>, by: f64) {
        let mut moving = self.list.moving.borrow_mut();
        let m = moving.get_or_insert_with(|| {
            let (start, height) = self.list.places.borrow().get(&self.index).map_or((0.0, 0.0), |p| (p.y, p.height));
            self.list.lifted.set(Some(self.id));
            Moving { mover: self.clone(), start, height, pull: 0.0, scrolled: self.list.offset(), to: self.index, painted: now() }
        });
        m.pull = by;
        request_repaint();
    }
    /// What VoiceOver offers instead of dragging.
    fn actions(&self, locale: &Locale) -> Vec<(String, Rc<dyn Fn()>)> {
        let at = self.index - self.first;
        let ways = [("Move up", at.checked_sub(1)), ("Move down", (at + 1 < self.count).then_some(at + 2))];
        let action = |(name, to): (&str, Option<usize>)| {
            let (reorder, within, to) = (self.reorder.clone(), self.within, to?);
            let run = move || with_animation(Animation::DEFAULT, || reorder(std::iter::once(within).collect(), to));
            Some((spoken(name, locale, &[]), Rc::new(run) as Rc<dyn Fn()>))
        };
        ways.into_iter().filter_map(action).collect()
    }
    fn let_go(&self) {
        let Some(m) = self.list.moving.take() else { return };
        let shown = m.start + m.pull + self.list.offset() - m.scrolled;
        let there = self.list.places.borrow().get(&m.to).map_or((m.start, m.height), |p| (p.y, p.height));
        let rest = if m.to > self.index { there.0 + there.1 - m.height } else { there.0 };
        let mut shift = Tween::at(shown - rest);
        shift.retarget(0.0, MOVE);
        self.row.shift.set(shift);
        if m.to != self.index {
            self.list.order.set(self.list.order.get() + 1);
            self.row.order.set(self.list.order.get());
            let to = m.to - self.first;
            // Before the row that is there now, or after it on the way down.
            (self.reorder)(std::iter::once(self.within).collect(), if m.to > self.index { to + 1 } else { to });
        }
        request_repaint();
    }
    fn gesture(self: &Rc<Self>) -> Drag {
        let (a, b) = (self.clone(), self.clone());
        Drag {
            axis: None,
            min_distance: 1.0,
            leading_edge: None,
            accepts: None,
            in_window: false,
            changed: Rc::new(move |v| a.drag(v.translation.y)),
            ended: Rc::new(move |_| b.let_go()),
        }
    }
}
/// Three lines that a row can be moved by.
#[derive(Clone)]
struct Handle(Rc<Mover>);
primitive!([] Handle, |this, cx| {
    let color = Color::TERTIARY.resolve(cx.env.look());
    cx.push(HandleEl(this.0, color), vec![]);
});
struct HandleEl(Rc<Mover>, [f32; 4]);
impl Element for HandleEl {
    fn measure(&self, _: &Node, _: Proposal, _: &mut LayoutCx) -> Size {
        Size::new(62.0, 44.0)
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        for i in -1..=1 {
            let line = Rect::from_center_size((30.0, 22.0 + 5.0 * f64::from(i)), (22.0, 1.4));
            cx.fill(line.to_rounded_rect(0.7).to_path(0.05), solid(self.1));
        }
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        Some(Gesture { drag: Some(self.0.gesture()), ..Gesture::default() })
    }
    fn is_opaque(&self) -> bool {
        true
    }
}

/// A row on its part of the group's card.
struct RowEl {
    look: Rc<ListLook>,
    state: Rc<RowState>,
    insets: Option<Insets>,
    /// Added at the start of what is inside a group.
    indent: f64,
    /// Whether the lines above and below are hidden.
    hides: (bool, bool),
    parts: Parts,
    editing: bool,
    selected: bool,
    select: Option<Rc<dyn Fn()>>,
    mover: Option<Rc<Mover>>,
    index: Option<usize>,
    /// Whether it is the first and the last of its group.
    ends: Cell<(bool, bool)>,
    /// How much larger its marks are because of the text size.
    grow: f64,
    locale: Locale,
}
impl RowEl {
    /// Room for a mark in front of the content.
    fn accessory(&self) -> f64 {
        ACCESSORY + 30.0 * (self.grow - 1.0)
    }
    /// Space around the content for a row of this width.
    fn insets(&self, width: Option<f64>) -> Insets {
        let (before, after) = self.look.padding(width.unwrap_or(0.0));
        let mut i = self.insets.unwrap_or(Insets::new(before, BESIDE, after, BESIDE));
        i.x0 += self.indent;
        let before = self.accessory() * f64::from(u8::from(self.parts.minus) + u8::from(self.parts.mark));
        Insets::new(i.x0 + before, i.y0, i.x1 + if self.parts.handle { ACCESSORY } else { 0.0 }, i.y1)
    }
    fn proposal(&self, p: Proposal) -> Proposal {
        Proposal::new(p.width.map(|w| (w - self.insets(Some(w)).x_value()).max(0.0)), None)
    }
    /// The first action of a side.
    fn tap_of(n: &Node) -> Option<Rc<dyn Fn(Point)>> {
        n.el.gesture(n).and_then(|g| g.tap).or_else(|| n.children.iter().find_map(Self::tap_of))
    }
    /// The corners it has: those of the place it is in while rows are moved.
    fn ends_now(&self) -> (bool, bool) {
        let list = &self.look.state;
        let (Some(m), Some(index)) = (&*list.moving.borrow(), self.index) else { return self.ends.get() };
        let (from, to) = (m.mover.index, m.to);
        let place = match index {
            i if i > from && i <= to => i - 1,
            i if i < from && i >= to => i + 1,
            i => i,
        };
        if place == index { self.ends.get() } else { list.places.borrow().get(&place).map_or(self.ends.get(), |p| p.ends) }
    }
    /// How far the row is out of place because rows are being moved.
    fn displacement(&self, cx: &mut PaintCx) -> (f64, f64) {
        let (row, list) = (&self.state, &self.look.state);
        let mut lift = row.lift.get();
        let mut shift = row.shift.get();
        if row.order.replace(list.order.get()) != list.order.get() {
            shift = Tween::at(0.0);
        }
        let mut held = false;
        if let (Some(m), Some(index)) = (&*list.moving.borrow(), self.index) {
            let (from, to, h) = (m.mover.index, m.to, m.height);
            let mine = Rc::ptr_eq(&m.mover.row, row);
            let target = match index {
                _ if mine => m.pull + list.offset() - m.scrolled,
                i if i > from && i <= to => -h,
                i if i < from && i >= to => h,
                _ => 0.0,
            };
            held = mine;
            if mine {
                shift = Tween::at(target);
            } else if shift.to != target {
                shift.retarget(target, MOVE);
            }
        } else if shift.to != 0.0 {
            shift.retarget(0.0, MOVE);
        }
        let up = if held { 1.0 } else { 0.0 };
        if lift.to != up {
            lift.retarget(up, MOVE);
        }
        row.shift.set(shift);
        row.lift.set(lift);
        let ((y, a), (l, b)) = (shift.value(), lift.value());
        cx.animating |= a || b;
        if !held && !a && !b && self.mover.as_ref().is_some_and(|m| list.lifted.get() == Some(m.id)) {
            list.lifted.set(None);
        }
        (y, l)
    }
    /// The pills that swiping has uncovered so far.
    fn paint_actions(&self, n: &Node, x: f64, cx: &mut PaintCx) {
        let side = usize::from(x < 0.0);
        let range = self.parts.actions(side);
        let (width, pulled, open) = (cx.size.width, x.abs(), self.state.open.get()[side]);
        if range.is_empty() || pulled < 0.5 {
            return;
        }
        let (commit, moving) = self.state.commit.get().value();
        cx.animating |= moving;
        let shown = (pulled / open.max(1.0)).min(1.0);
        let over = (pulled - open).max(0.0);
        let to_left = (side == 1) != n.rtl;
        let direction = if to_left { -1.0 } else { 1.0 };
        let edge = if to_left { width } else { 0.0 };
        for (i, c) in n.children[range].iter().enumerate() {
            let center = c.frame.center().to_vec2();
            let mut by = Vec2::new((edge - center.x) * (1.0 - shown), 0.0);
            let mut alpha = shown;
            if i == 0 {
                let reach = over + (pulled - 2.0 * PILL_GAP - c.frame.width() - over).max(0.0) * commit;
                set_stretch(c, direction * reach);
            } else {
                by.x += direction * over;
                alpha *= 1.0 - commit.clamp(0.0, 1.0);
            }
            cx.push_opacity(alpha);
            let small = Affine::translate(center + by) * Affine::scale(0.5 + 0.5 * shown) * Affine::translate(-center);
            cx.with_transform(small, |cx| c.paint(cx));
            cx.pop();
        }
    }
}
fn set_stretch(n: &Node, by: f64) {
    match n.el.stretch() {
        Some(s) => s.set(by),
        None => n.children.iter().for_each(|c| set_stretch(c, by)),
    }
}
/// How far from the leading edge the text of a row starts, for the line below to
/// start there too.
fn text_start(n: &Node) -> Option<f64> {
    if n.el.is_text() || n.el.starts_line() {
        return Some(0.0);
    }
    let children = n.children.iter().enumerate().filter(|(i, _)| n.el.child_visible(n, *i));
    // What is in front of or behind a view does not count.
    let children = children.take(if n.el.is_modifier() { 1 } else { usize::MAX });
    children.filter_map(|(_, c)| text_start(c).map(|x| x + leading(n, c))).reduce(f64::min)
}
/// The space in front of a child.
fn leading(n: &Node, child: &Node) -> f64 {
    if n.rtl { n.frame.width() - child.frame.x1 } else { child.frame.x0 }
}
impl Element for RowEl {
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut content = cx.collect(|cx| n.access_some([0], cx));
        if let Some(select) = &self.select {
            let mut e = combine(cx.element(n), content);
            e.activate = Some(select.clone());
            if self.selected {
                e.traits.insert(AccessibilityTraits::IS_SELECTED);
            }
            content = vec![e];
        } else if let [only] = &mut content[..]
            && only.is_element()
            && !only.is_adjustable()
            && only.field.is_none()
        {
            // A row with one thing in it is that thing, and as easy to hit.
            only.frame = cx.element(n).frame;
        }
        // What swiping uncovers, in the order it does so.
        let mut actions = Vec::new();
        for side in [0, 1] {
            let mut found = cx.collect(|cx| n.access_some(self.parts.actions(side), cx));
            if side == 1 {
                found.reverse();
            }
            actions.extend(found.into_iter().filter_map(|a| Some((a.label, a.activate?))));
        }
        let moves = self.mover.as_ref().map(|m| m.actions(&self.locale)).unwrap_or_default();
        if !self.editing {
            actions.extend(moves.iter().cloned());
        }
        let mut name = None;
        for mut part in content {
            part.each(&mut |e| {
                name.get_or_insert(e.label.clone());
                e.actions.extend(actions.iter().cloned());
            });
            cx.push(part);
        }
        if let Some(handle) = n.children.last().filter(|_| self.parts.handle) {
            let mut e = cx.element_at(handle.id, handle.frame);
            e.label = spoken("Reorder {0}", &self.locale, &[&name.unwrap_or_default()]);
            e.actions = moves;
            cx.push(e);
        }
    }
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let i = self.insets(p.width);
        let s = n.children[0].measure(self.proposal(p), cx);
        Size::new(p.width.unwrap_or(s.width + i.x_value()), (s.height + i.y_value()).max(ROW_HEIGHT))
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let (i, q) = (self.insets(p.width), self.proposal(p));
        let s = n.children[0].measure(q, cx);
        let slack = (size.height - i.y_value() - s.height) / 2.0;
        n.children[0].place(Point::new(i.x0, i.y0 + slack), q, cx);
        for c in &mut n.children[1..1 + self.parts.background] {
            c.place(Point::ZERO, Proposal::exact(size), cx);
        }
        let height = (size.height - 2.0 * PILL_RIM).max(0.0);
        let mut open = [0.0; 2];
        for (side, open) in open.iter_mut().enumerate() {
            let range = self.parts.actions(side);
            if range.is_empty() {
                continue;
            }
            // All are as wide as the widest.
            let width = n.children[range.clone()].iter().map(|c| c.measure(Proposal::new(None, height), cx).width).fold(46.0, f64::max);
            for (i, c) in n.children[range.clone()].iter_mut().enumerate() {
                let near = PILL_GAP + i as f64 * (width + PILL_GAP);
                let x = if side == 1 { size.width - near - width } else { near };
                c.place(Point::new(x, PILL_RIM), Proposal::new(width, height), cx);
            }
            *open = PILL_GAP + range.len() as f64 * (width + PILL_GAP);
        }
        self.state.open.set(open);
        self.state.width.set(size.width);
        let mut at = self.look.padding(size.width).0 + 12.0 * self.grow;
        for (k, c) in n.children[self.parts.rest()..].iter_mut().enumerate() {
            let s = c.measure(Proposal::UNSPECIFIED, cx);
            let is_handle = self.parts.handle && k + 1 == usize::from(self.parts.minus) + usize::from(self.parts.mark) + 1;
            let x = if is_handle { size.width - s.width } else { at - s.width / 2.0 };
            c.place(Point::new(x, (size.height - s.height) / 2.0), Proposal::UNSPECIFIED, cx);
            at += self.accessory();
        }
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(if self.selected { self.look.selected } else { self.look.card }.map(f64::from));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (look, state) = (&self.look, &self.state);
        if state.close_at.get().is_some_and(|t| now() > t) {
            state.close();
        } else if let Some(t) = state.close_at.get() {
            cx.wake_at(t);
        }
        let (shift, lift) = self.displacement(cx);
        let (x, sliding) = state.offset.get().value();
        cx.animating |= sliding;
        let (first, last) = self.ends_now();
        let mix = |a: [f32; 4], b: [f32; 4], t: f64| std::array::from_fn::<f32, 4, _>(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0) as f32);
        let mut color = [cx.data[0] as f32, cx.data[1] as f32, cx.data[2] as f32, cx.data[3] as f32];
        // A swiped row is a tile of its own.
        let apart = state.apart();
        if apart > 0.0 {
            // Its number changes when others are deleted.
            look.state.swipes(self.index, state);
        }
        let raised = lift.clamp(0.0, 1.0);
        let glass = if self.selected { 0.0 } else { 1.0 - solidity(&look.sheet) };
        let blends = glass > 0.0 && look.glass_card[3] > 0.0 && apart == 0.0 && raised == 0.0 && cx.sees_behind();
        if blends {
            color[3] *= 1.0 - glass as f32;
        } else {
            color = mix(color, look.glass_card, glass);
        }
        color = mix(color, look.swiped, apart);
        let corner = if look.inset() { CORNER * (1.0 - raised) } else { 0.0 };
        // On a pane every selected row is a pill of its own.
        let (first, last) = if look.pane { (true, true) } else { (first, last) };
        let (t, b) = (if first { corner } else { 0.0 }, if last { corner } else { 0.0 });
        // A row in the air is a little larger, and what is below shines through.
        let middle = cx.bounds().center().to_vec2();
        let air = Affine::translate((0.0, shift)) * Affine::translate(middle) * Affine::scale(1.0 + 0.028 * raised) * Affine::translate(-middle);
        cx.with_transform(air, |cx| {
            let bounds = cx.bounds();
            if raised > 0.0 {
                cx.shadow(bounds + Vec2::new(0.0, 2.0), corner, 14.0, [0.0, 0.0, 0.0, 0.22 * raised as f32]);
                // On the page itself a row has no colour of its own.
                color = if color[3] == 0.0 { look.page } else { color };
                color[3] *= 1.0 - 0.07 * raised as f32;
            }
            if apart > 0.0 {
                self.paint_actions(n, x, cx);
                cx.push_clip(smooth_rect(bounds, [t, t, b, b]));
            }
            let x = if n.rtl { -x } else { x };
            let round = apart * (bounds.height() / 2.0).min(ROW_HEIGHT / 2.0);
            let (left, right) = if x > 0.0 { (round, 0.0) } else { (0.0, round) };
            // Without cards, rows reach the sides of the screen.
            let whole = if apart > 0.0 { bounds } else { self.reach(bounds, n.rtl) };
            let shape = smooth_rect(whole, [t.max(left), t.max(right), b.max(right), b.max(left)]);
            cx.with_transform(Affine::translate((x, 0.0)), |cx| {
                let behind = &n.children[1..1 + self.parts.background];
                if behind.is_empty() || self.selected || apart > 0.0 {
                    if blends {
                        let light = look.glass_card[0] > 0.5;
                        let mode = if light { BlendMode::PlusLighter } else { BlendMode::Difference };
                        let by = ON_GLASS * glass as f32;
                        let change = if light { [1.0, 1.0, 1.0, by] } else { [by, by, by, 1.0] };
                        cx.group(Effect::Blend(mode.resolve()), |cx| cx.fill(shape.clone(), solid(change)));
                    }
                    cx.fill(shape, solid(color));
                } else {
                    cx.push_clip(shape);
                    behind.iter().for_each(|c| c.paint(cx));
                    cx.pop();
                }
                n.children[0].paint(cx);
                n.children[self.parts.rest()..].iter().for_each(|c| c.paint(cx));
            });
            if apart > 0.0 {
                cx.pop();
            }
            self.paint_lines(n, (first, last), apart.max(raised), cx);
        });
    }
    fn set_row_ends(&self, ends: (bool, bool)) -> bool {
        self.ends.set(ends);
        self.hides.0
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn forwards_hits(&self) -> bool {
        !self.editing
    }
    fn keeps_taps(&self) -> bool {
        self.select.is_some()
    }
    fn child_takes_hits(&self, _: &Node, index: usize) -> bool {
        let list = &self.look.state;
        let mine = list.opened.borrow().as_ref().is_some_and(|o| Rc::ptr_eq(o, &self.state));
        match index {
            0 => !self.editing && !list.has_open(),
            i if i >= self.parts.rest() => !list.has_open(),
            i => mine && self.parts.actions(usize::from(self.state.offset.get().to < 0.0)).contains(&i),
        }
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let (list, row, parts) = (self.look.state.clone(), self.state.clone(), self.parts);
        let mine = list.opened.borrow().as_ref().is_some_and(|o| Rc::ptr_eq(o, &row));
        let mut gesture = Gesture { tap_count: 1, ..Gesture::default() };
        if list.has_open() {
            let l = list.clone();
            gesture.tap = Some(Rc::new(move |_| l.close_open()));
        } else if let Some(select) = self.select.clone() {
            gesture.tap = Some(Rc::new(move |_| select()));
        }
        if mine {
            let l = list.clone();
            gesture.touch_down = Some(Rc::new(move || l.touched.set(true)));
        }
        let allowed = [!parts.actions(0).is_empty(), !parts.actions(1).is_empty()];
        if (allowed[0] || allowed[1]) && !self.editing {
            let way = if n.rtl { -1.0 } else { 1.0 };
            let (a, b, all) = (row.clone(), row.clone(), list.clone());
            let first = [0, 1].map(|side| n.children[parts.actions(side)].first().and_then(Self::tap_of));
            let index = self.index;
            let changed = move |v: DragValue| {
                if !mine {
                    all.close_open();
                }
                all.swipes(index, &a);
                a.drag(v.translation.x * way, allowed, parts.full);
            };
            let ended = move |v: DragValue| {
                let x = b.offset.get().value().0;
                let side = usize::from(x < 0.0);
                let (sign, open) = (if side == 1 { -1.0 } else { 1.0 }, b.open.get()[side]);
                if b.commit.get().to == 1.0
                    && let Some(run) = &first[side]
                {
                    let mut t = b.offset.get();
                    t.retarget(sign * b.width.get(), SWIPE);
                    b.offset.set(t);
                    b.grabbed.set(None);
                    return run(Point::ZERO);
                }
                if allowed[side] && (x + v.velocity.x * way * 0.15) * sign > open / 2.0 { list.open(&b, side) } else { b.close() }
            };
            gesture.drag = Some(Drag {
                axis: Some(Axis::Horizontal),
                min_distance: 10.0,
                leading_edge: None,
                accepts: None,
                in_window: false,
                changed: Rc::new(changed),
                ended: Rc::new(ended),
            });
        }
        // Rows can be moved without edit mode too, by holding them.
        if let Some(m) = self.mover.as_ref().filter(|_| !self.editing) {
            gesture.hold = Some((0.5, m.gesture()));
        }
        Some(gesture)
    }
}
impl RowEl {
    /// The area that a row without a card fills.
    fn reach(&self, bounds: Rect, rtl: bool) -> Rect {
        if self.look.inset() || self.look.pane {
            return bounds;
        }
        let (before, after) = self.look.state.scroll.borrow().as_ref().map_or((0.0, 0.0), |s| s.beside.get());
        let (left, right) = if rtl { (after, before) } else { (before, after) };
        Rect { x0: bounds.x0 - left, x1: bounds.x1 + right, ..bounds }
    }
    fn paint_lines(&self, n: &Node, (first, last): (bool, bool), hidden: f64, cx: &mut PaintCx) {
        let look = &self.look;
        let (w, h) = (cx.size.width, cx.size.height);
        let whole = self.reach(cx.bounds(), n.rtl);
        let mut color = look.separator;
        color[3] *= 1.0 - hidden.clamp(0.0, 1.0) as f32;
        if look.style == ListStyle::Grouped {
            if first {
                cx.fill_rect(Rect { y1: 1.0, ..whole }, color);
            }
            if last {
                return cx.fill_rect(Rect { y0: h - 1.0, ..whole }, color);
            }
        }
        if look.pane || self.hides.1 || (last && !look.pins_headers()) || look.state.line_is_hidden(self.index) {
            return;
        }
        color[3] *= 1.0 - self.index.map_or(0.0, |i| look.state.apart(i + 1)) as f32;
        let after = look.padding(w).1;
        let end = self.insets.map_or(after, |i| i.x1.max(after));
        let start = leading(n, &n.children[0]) + text_start(&n.children[0]).unwrap_or(0.0);
        let (x0, x1) = if n.rtl { (end, w - start) } else { (start, w - end) };
        cx.fill_rect(Rect::new(x0, h - 1.0, x1, h), color);
    }
}

/// The pill of an action behind a row.
#[derive(Clone)]
pub(crate) struct SwipePill {
    pub label: AnyView,
    pub color: Color,
    pub pressed: bool,
}
primitive!([] SwipePill, |this, cx| {
    let label = this.label.font(Font::FOOTNOTE).foreground_style(Color::WHITE).line_limit(1);
    let kids = cx.collect("pill", |cx| ZStack(label).build(cx));
    let mut color = this.color.resolve(cx.env.look());
    color[3] *= if this.pressed { 0.7 } else { 1.0 };
    cx.push(PillEl { color, stretch: Cell::new(0.0) }, kids);
});
struct PillEl {
    color: [f32; 4],
    stretch: Cell<f64>,
}
/// A swipe action in a row that is at least this tall has its title below.
const STACKED: f64 = 60.0;
/// The part of an action that is coloured, when its title is below it.
fn button_above(size: Size) -> Rect {
    if size.height < 80.0 {
        return Rect::new(0.0, 0.0, size.width, size.height - 22.3);
    }
    Rect::from_center_size((size.width / 2.0, size.height / 2.0 - 10.67), (50.0, 50.0))
}
fn has_icon(n: &Node) -> bool {
    n.el.is_swipe_label() || n.children.first().is_some_and(has_icon)
}
impl Element for PillEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let own = n.children[0].measure(Proposal::new(None, p.height), cx);
        let height = p.height.unwrap_or(own.height);
        let width = match height {
            h if h < STACKED || !has_icon(n) => own.width + 30.0,
            h if h < 80.0 => own.width.max(60.0),
            _ => own.width.max(50.0),
        };
        Size::new(p.width.unwrap_or(width), height)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let p = Proposal::new(None, size.height);
        let s = n.children[0].measure(p, cx);
        n.children[0].place(Alignment::CENTER.offset(size, s), p, cx);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (by, size) = (self.stretch.get(), cx.size);
        let bounds = if size.height >= STACKED && has_icon(n) { button_above(size) } else { cx.bounds() };
        let shape = Rect { x0: bounds.x0 + by.min(0.0), x1: bounds.x1 + by.max(0.0), ..bounds };
        cx.fill(smooth_rect(shape, [shape.height().min(50.0) / 2.0; 4]), solid(self.color));
        // The label ends up next to the row.
        let far = 0.5 + 0.5 * (by.abs() / bounds.width().max(1.0)).min(1.0);
        cx.with_transform(Affine::translate((by * far, 0.0)), |cx| n.paint_children(cx));
    }
    fn stretch(&self) -> Option<&Cell<f64>> {
        Some(&self.stretch)
    }
    fn is_opaque(&self) -> bool {
        true
    }
}

/// The icon and the title of a swipe action, next to each other or, in tall
/// rows, one above the other. It has them in both forms.
pub(crate) fn swipe_label(icon: impl View, title: impl View, cx: &mut BuildCx) {
    let title = AnyView::new(title);
    let below = title.clone().font(Font::FOOTNOTE).foreground_style(Color::SECONDARY);
    let views = (icon.clone(), title, icon.font(Font::system(19.2)), below);
    let kids = cx.collect("swipe label", |cx| views.build(cx));
    cx.push(SwipeLabelEl { stacked: Cell::new(false) }, kids);
}
struct SwipeLabelEl {
    stacked: Cell<bool>,
}
impl Element for SwipeLabelEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let mut size = |i: usize| n.children.get(i).map_or(Size::ZERO, |c| c.measure(Proposal::UNSPECIFIED, cx));
        match p.height.filter(|h| *h >= STACKED) {
            Some(height) => Size::new(size(3).width, height),
            None => Size::new(size(0).width + 5.0 + size(1).width, size(0).height.max(size(1).height)),
        }
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let stacked = p.height.is_some_and(|h| h >= STACKED);
        self.stacked.set(stacked);
        let button = button_above(size);
        let mut x = 0.0;
        for (i, c) in n.children.iter_mut().enumerate() {
            let s = c.measure(Proposal::UNSPECIFIED, cx);
            let at = match i {
                2 => button.center() - s.to_vec2() / 2.0,
                3 => Point::new((size.width - s.width) / 2.0, button.y1 + 12.3 - s.height / 2.0),
                _ => Point::new(x, (size.height - s.height) / 2.0),
            };
            c.place(at, Proposal::UNSPECIFIED, cx);
            x += s.width + 5.0;
        }
    }
    fn child_visible(&self, _: &Node, index: usize) -> bool {
        (index >= 2) == self.stacked.get()
    }
    fn is_swipe_label(&self) -> bool {
        true
    }
}
