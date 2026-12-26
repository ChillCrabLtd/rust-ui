//! Containers that only build the rows near the visible area.
//!
//! Their content is taken apart into rows without building it. Rows are
//! measured when they are built; the rest are assumed to be as long as the
//! first ones were on average. When rows above the visible ones turn out
//! different, the scroll view moves along, so nothing on screen jumps.

use super::list::ListLook;
use super::rows::{RowPlace, RowTrait, finish_row};
use super::scroll::ScrollState;
use super::stacks::DEFAULT_SPACING;
use crate::accessibility::AccessCx;
use crate::component::Late;
use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::state::{Mark, Observed, Scope};
use crate::style::Axis;
use crate::view::{Edits, View, component};
use std::any::{Any, TypeId};
use std::cell::{Cell, LazyCell, RefCell};
use std::collections::BTreeMap;
use std::hash::Hash;
use std::rc::Rc;

/// What a row is to the [`List`](super::List) it is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Role {
    #[default]
    Row,
    Header,
    Footer,
}

/// Something that can build any one of its rows.
pub(crate) trait Source {
    fn id(&self, within: Id, index: usize) -> Id;
    fn build(&self, index: usize, cx: &mut BuildCx);
    /// What `ForEach` calls the row.
    fn key(&self, _index: usize) -> Option<super::Target> {
        None
    }
    fn edits(&self) -> Option<&Edits> {
        None
    }
}
struct One<V>(V);
impl<V: View> Source for One<V> {
    fn id(&self, within: Id, _: usize) -> Id {
        within
    }
    fn build(&self, _: usize, cx: &mut BuildCx) {
        self.0.clone().build(cx);
    }
}

#[derive(Clone)]
struct Segment {
    /// The index of its first row, and how many it has.
    first: usize,
    count: usize,
    id: Id,
    env: Rc<Env>,
    source: Rc<dyn Source>,
    /// Modifiers that apply to every row, outermost first.
    wraps: Vec<(TypeId, Rc<dyn Element>)>,
    /// Modifiers for the rows of a list.
    traits: Vec<RowTrait>,
    /// The value that `.tag(..)` gave these rows.
    tag: Option<Rc<dyn Any>>,
    group: u32,
    role: Role,
}
impl Segment {
    fn target(&self, index: usize) -> Option<super::Target> {
        self.source.key(index)
    }
}

/// The content of a lazy container, taken apart by [`View::rows`].
pub struct Rows {
    segments: Vec<Segment>,
    count: usize,
    id: Id,
    env: Rc<Env>,
    wraps: Vec<(TypeId, Rc<dyn Element>)>,
    /// Whether sections are taken apart too.
    pub(crate) in_list: bool,
    /// The same outside of a list, for headers that stay in sight.
    pub(crate) in_sections: bool,
    /// Whether every row is its own segment, for content that is all built.
    pub(crate) expands: bool,
    traits: Vec<RowTrait>,
    tag: Option<Rc<dyn Any>>,
    group: u32,
    role: Role,
}
impl Rows {
    pub(crate) fn new(cx: &BuildCx, in_list: bool) -> Self {
        let (id, env) = (cx.id.child("rows"), cx.env.clone());
        Rows {
            segments: vec![],
            count: 0,
            id,
            env,
            wraps: vec![],
            in_list,
            in_sections: in_list,
            expands: false,
            traits: vec![],
            tag: None,
            group: 0,
            role: Role::Row,
        }
    }
    pub(crate) fn locale(&self) -> crate::resource::Locale {
        self.env.locale.clone()
    }
    pub(crate) fn many(&mut self, source: impl Source + 'static, count: usize) {
        let (first, id, env, wraps) = (self.count, self.id, self.env.clone(), self.wraps.clone());
        if count > 0 {
            let (traits, tag) = (self.traits.clone(), self.tag.clone());
            self.segments.push(Segment { first, count, id, env, source: Rc::new(source), wraps, traits, tag, group: self.group, role: self.role });
            self.count += count;
        }
    }
    pub(crate) fn one<V: View>(&mut self, view: V) {
        self.many(One(view), 1);
    }
    pub(crate) fn scope(&mut self, key: impl Hash, f: impl FnOnce(&mut Self)) {
        let inner = self.id.child(key);
        let id = std::mem::replace(&mut self.id, inner);
        f(self);
        self.id = id;
    }
    pub(crate) fn with_env(&mut self, change: impl FnOnce(&mut Env), f: impl FnOnce(&mut Self)) {
        let outer = self.env.clone();
        change(Rc::make_mut(&mut self.env));
        f(self);
        self.env = outer;
    }
    pub(crate) fn wrapped(&mut self, element: (TypeId, Rc<dyn Element>), f: impl FnOnce(&mut Self)) {
        self.wraps.push(element);
        f(self);
        self.wraps.pop();
    }
    pub(crate) fn with_trait(&mut self, row: RowTrait, f: impl FnOnce(&mut Self)) {
        self.traits.push(row);
        f(self);
        self.traits.pop();
    }
    pub(crate) fn with_tag(&mut self, tag: Option<Rc<dyn Any>>, f: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.tag, tag);
        f(self);
        self.tag = outer;
    }
    /// Gives the last row a tag, unless it has one.
    pub(crate) fn tag_rest(&mut self, tag: Rc<dyn Any>) {
        if let Some(s) = self.segments.last_mut().filter(|s| s.tag.is_none()) {
            s.tag = Some(tag);
        }
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.count == 0
    }
    /// Whether the group at this place is open, if this is a list, which
    /// remembers that.
    pub(crate) fn disclosure(&self) -> Option<Rc<Observed<bool>>> {
        let look = self.env.list.clone().filter(|_| self.in_list)?;
        Some(look.state.disclosure(self.id))
    }
    /// Rows as views of their own, with their tags, for content that has one
    /// segment per row.
    pub(crate) fn into_options(self) -> Vec<(Option<Rc<dyn Any>>, RowView)> {
        self.segments.into_iter().map(|s| (s.tag.clone(), RowView(s))).collect()
    }
    /// Builds all rows of a section that is itself a row of a list.
    pub(crate) fn build_all(self, look: &Rc<ListLook>, cx: &mut BuildCx) {
        let rows = Rc::new(self);
        for index in 0..rows.count {
            let (segment, i) = rows.segment(index);
            let row = Row { segment: segment.clone(), index: i, list: Some(look.clone()), place: None };
            let id = rows.id(index);
            cx.scope(OwnId(id), |cx| cx.component(row, |_, _| false, build_row));
        }
    }
    /// Whether footers look like rows, as in plain lists.
    pub(crate) fn has_plain_footers(&self) -> bool {
        self.env.list.as_ref().is_some_and(|l| l.pins_headers())
    }
    /// Rows from here on belong together, and apart from those before.
    pub(crate) fn start_group(&mut self) {
        self.group += 1;
    }
    pub(crate) fn with_role(&mut self, role: Role, f: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.role, role);
        f(self);
        self.role = outer;
    }

    fn segment(&self, index: usize) -> (&Segment, usize) {
        let s = &self.segments[self.segments.partition_point(|s| s.first <= index) - 1];
        (s, index - s.first)
    }
    fn id(&self, index: usize) -> Id {
        let (s, i) = self.segment(index);
        s.source.id(s.id, i)
    }
    fn ids(&self) -> IdSet {
        (0..self.count).map(|i| self.id(i)).collect()
    }
}

/// One of the options of a picker, wherever it is shown.
#[derive(Clone)]
pub(crate) struct RowView(Segment);
crate::view::primitive!([] RowView, |this, cx| {
    // Looks like where it is, not like where it was written.
    this.0.source.build(0, cx);
});
#[derive(Hash)]
struct OwnId(Id);

/// One row, as a component of its own.
#[derive(Clone)]
struct Row {
    segment: Segment,
    index: usize,
    list: Option<Rc<ListLook>>,
    /// Its number in the whole list, unless it is part of a larger row.
    place: Option<usize>,
}
fn build_row(row: Row, cx: &mut BuildCx) {
    let info = cx.local(super::RowInfo::default);
    info.clear();
    let is_row = row.list.is_some() && row.segment.role == Role::Row;
    if is_row {
        cx.with_env(|e| e.row = Some(info.clone()), |cx| row.segment.source.build(row.index, cx));
    } else {
        row.segment.source.build(row.index, cx);
    }
    for (kind, element) in row.segment.wraps.iter().rev() {
        let id = cx.id.child(kind);
        let inner = std::mem::take(&mut cx.out);
        cx.out.extend(inner.into_iter().enumerate().map(|(i, n)| Node::shared(id.child((n.id, i)), element.clone(), vec![n])));
    }
    if let Some(list) = row.list {
        let tag = row.segment.tag.clone().or_else(|| info.tag.borrow().clone()).or_else(|| row.segment.target(row.index).map(|t| t.1));
        let segment = &row.segment;
        let place = RowPlace {
            index: row.place,
            within: row.index,
            edits: segment.source.edits().cloned().unwrap_or_default(),
            first: segment.first,
            count: segment.count,
            tag,
            role: segment.role,
        };
        finish_row(&list, &info, &segment.traits, place, cx);
    }
}

/// What a line turned out to be, when that differs from what was assumed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Known {
    id: Id,
    /// Beyond the estimate.
    extra: f64,
}

/// What persists while the container is shown.
#[derive(Default)]
struct Lazy {
    /// The visible part when it was last painted, along the axis.
    visible: Cell<Option<(f64, f64)>>,
    /// The part that is built, and whether there is more before and after it.
    built: Cell<(f64, f64)>,
    more: Cell<(bool, bool)>,
    /// The first line that is built, and the one after the last.
    lines: Cell<(usize, usize)>,
    /// The rows that are built, and all of them as of the last layout.
    rows: RefCell<Vec<Id>>,
    content: RefCell<Option<Rc<Rows>>>,
    estimate: Cell<Option<f64>>,
    /// Lines whose length is not the estimate.
    known: RefCell<BTreeMap<usize, Known>>,
    /// The size across, on which all lengths depend.
    across: Cell<f64>,
    /// Rows without any view, and rows that are whole sections with a header
    /// and a footer or not.
    odd: RefCell<IdMap<Odd>>,
    pins: RefCell<Vec<Pin>>,
    wants_layout: Cell<bool>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Odd {
    Empty,
    Section(bool, bool),
}
impl Lazy {
    fn estimate(&self) -> f64 {
        self.estimate.get().unwrap_or(44.0)
    }
    /// Where a line starts.
    fn start(&self, line: usize) -> f64 {
        line as f64 * self.estimate() + self.known.borrow().range(..line).map(|(_, k)| k.extra).sum::<f64>()
    }
    /// The last line that starts at `at` or before.
    fn line_at(&self, at: f64, count: usize) -> usize {
        let estimate = self.estimate();
        let (mut line, mut start) = (0, 0.0);
        for (i, k) in &*self.known.borrow() {
            // Every line from `line` up to this one has the estimated length.
            if start + (i - line) as f64 * estimate > at {
                break;
            }
            let next = start + (i - line + 1) as f64 * estimate + k.extra;
            if next > at {
                return *i;
            }
            (line, start) = (i + 1, next);
        }
        (line + ((at - start) / estimate).max(0.0) as usize).min(count.saturating_sub(1))
    }
    fn learn(&self, line: usize, id: Id, length: f64) {
        let extra = length - self.estimate();
        if extra.abs() < 0.001 {
            self.known.borrow_mut().remove(&line);
        } else {
            self.known.borrow_mut().insert(line, Known { id, extra });
        }
    }
    /// Moves what is known to where the lines went.
    fn follow(&self, count: usize, id_of: impl Fn(usize) -> Id) {
        let mut known = self.known.borrow_mut();
        if known.iter().all(|(i, k)| *i < count && id_of(*i) == k.id) {
            return;
        }
        let by_id: IdMap<Known> = known.values().map(|k| (k.id, *k)).collect();
        *known = (0..count).filter_map(|i| Some((i, *by_id.get(&id_of(i))?))).collect();
    }
}

/// How a grid column gets its width, or the row of a horizontal grid its height.
#[derive(Clone, Copy, Debug)]
pub enum GridItem {
    Fixed(f64),
    Flexible,
    /// As many columns as fit, each at least this wide.
    Adaptive(f64),
}
impl GridItem {
    /// As wide as the others of this kind.
    pub const FLEXIBLE: Self = Self::Flexible;
    /// Exactly this wide: `GridItem(.fixed(80))` in `ui!`.
    pub fn fixed(width: impl Into<f64>) -> Self {
        Self::Fixed(width.into())
    }
    /// As many columns as fit: `GridItem(.adaptive(minimum: 100))` in `ui!`.
    pub fn adaptive(minimum: impl Into<f64>) -> Self {
        Self::Adaptive(minimum.into())
    }
}
/// A column of a grid. In `ui!`: `LazyVGrid(columns: [GridItem(.flexible()), GridItem(.fixed(80))])`.
#[allow(non_snake_case)]
pub fn GridItem(size: GridItem) -> GridItem {
    size
}
fn column_widths(items: &[GridItem], spacing: f64, total: f64) -> Vec<f64> {
    let known = |w: f64| length(w).unwrap_or(0.0);
    let fixed: f64 = items.iter().map(|c| if let GridItem::Fixed(w) = c { known(*w) } else { 0.0 }).sum();
    let flexible = items.iter().filter(|c| !matches!(c, GridItem::Fixed(_))).count();
    let gaps = spacing * items.len().saturating_sub(1) as f64;
    let share = ((total - fixed - gaps) / flexible.max(1) as f64).max(0.0);
    let mut out = Vec::new();
    for c in items {
        match *c {
            GridItem::Fixed(w) => out.push(known(w)),
            GridItem::Flexible => out.push(share),
            GridItem::Adaptive(min) => {
                let min = known(min);
                let count = ((share + spacing) / (min.max(1.0) + spacing)).floor().max(1.0);
                let w = (share - spacing * (count - 1.0)) / count;
                out.extend(std::iter::repeat_n(w, count as usize));
            }
        }
    }
    out
}

#[derive(Clone)]
pub(crate) enum Arrangement {
    Stack { spacing: f64, alignment: f64, pinned: PinnedScrollableViews },
    Grid { items: Rc<Vec<GridItem>>, spacing: f64, alignment: f64 },
    List(Rc<ListLook>),
}

/// Which parts of sections stay in sight while their rows scroll:
/// `LazyVStack(pinnedViews: [.sectionHeaders])` in `ui!`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PinnedScrollableViews(u8);
impl PinnedScrollableViews {
    pub const SECTION_HEADERS: Self = Self(1);
    pub const SECTION_FOOTERS: Self = Self(2);
    fn has(self, role: Role) -> bool {
        self.0 & if role == Role::Header { 1 } else { 2 } != 0 && role != Role::Row
    }
}
impl IntoIterator for PinnedScrollableViews {
    type Item = Self;
    type IntoIter = std::iter::Once<Self>;
    fn into_iter(self) -> Self::IntoIter {
        std::iter::once(self)
    }
}
/// A header or a footer that stays in sight.
struct Pin {
    child: usize,
    role: Role,
    at: f64,
    length: f64,
    /// How far down a header may move, or how far up a footer.
    limit: f64,
}

/// Rows along `axis`, built as they come into view.
struct LazyEl {
    rows: Rc<Rows>,
    lazy: Rc<Lazy>,
    axis: Axis,
    arrangement: Arrangement,
    scroll: Option<Rc<ScrollState>>,
    owner: Scope,
    /// Rows have not been built from this content yet.
    fresh: Cell<bool>,
}
impl LazyEl {
    fn size(&self, along: f64, across: f64) -> Size {
        if self.axis == Axis::Vertical { Size::new(across, along) } else { Size::new(along, across) }
    }
    fn point(&self, along: f64, across: f64) -> Point {
        self.size(along, across).to_vec2().to_point()
    }
    fn split(&self, s: Size) -> (f64, f64) {
        if self.axis == Axis::Vertical { (s.height, s.width) } else { (s.width, s.height) }
    }
    fn proposal(&self, across: f64) -> Proposal {
        if self.axis == Axis::Vertical { Proposal::new(across, None) } else { Proposal::new(None, across) }
    }
    /// The size of each cell of a line, across the axis.
    fn cells(&self, across: f64) -> Vec<f64> {
        match &self.arrangement {
            Arrangement::Grid { items, spacing, .. } => column_widths(items, *spacing, across),
            _ => vec![across],
        }
    }
    fn total(&self, lines: usize) -> f64 {
        let end = self.lazy.start(lines);
        match &self.arrangement {
            _ if lines == 0 => 0.0,
            Arrangement::Stack { spacing, .. } | Arrangement::Grid { spacing, .. } => (end - spacing).max(0.0),
            Arrangement::List(look) => end + look.bottom(),
        }
    }
    /// The nearest row before or after `index` that shows something.
    fn neighbour(&self, index: usize, after: bool) -> Option<(usize, Option<Odd>)> {
        let odd = self.lazy.odd.borrow();
        let mut i = index;
        loop {
            i = if after { i + 1 } else { i.checked_sub(1)? };
            if i >= self.rows.count {
                return None;
            }
            match odd.get(&self.rows.id(i)) {
                Some(Odd::Empty) => {}
                o => return Some((i, o.copied())),
            }
        }
    }
    /// Places the nodes of a row of a list, and returns its length.
    fn place_list_row(&self, style: &ListLook, index: usize, nodes: &mut [Node], at: f64, across: f64, cx: &mut LayoutCx) -> f64 {
        let (segment, _) = self.rows.segment(index);
        let joins = |other: Option<(usize, Option<Odd>)>| {
            other.is_some_and(|(i, odd)| {
                let (s, _) = self.rows.segment(i);
                odd.is_none() && s.group == segment.group && s.role == Role::Row
            })
        };
        let before = self.neighbour(index, false);
        let (first, last) = (!joins(before), !joins(self.neighbour(index, true)));
        let count = nodes.len();
        let mut y = at;
        for (i, n) in nodes.iter_mut().enumerate() {
            let section = n.el.section();
            let has_header = section.map_or(segment.role == Role::Header, |s| s.0);
            let starts = match section {
                Some(_) => true,
                None => i == 0 && segment.role != Role::Footer && first && (segment.role == Role::Header || !self.follows_header(before, segment.group)),
            };
            if starts {
                let footer = before.is_some_and(|(b, odd)| match odd {
                    Some(Odd::Section(_, footer)) => footer,
                    _ => self.rows.segment(b).0.role == Role::Footer,
                });
                let own = segment.env.list_section_spacing;
                let above = before.map_or(own, |(b, _)| self.rows.segment(b).0.env.list_section_spacing);
                y += style.gap(before.is_some() || i > 0, footer, has_header, style.section_spacing(above, own));
            } else if section.is_none() && segment.role == Role::Row && (i > 0 || !first) {
                y += style.row_spacing();
            }
            y += style.place(n, segment.role, (first && i == 0, last && i + 1 == count), Some(index), y, across, cx);
        }
        y - at
    }
    /// The header of the section that a row is in, if it comes before the row.
    fn header_above(&self, index: usize) -> Option<usize> {
        let (segment, _) = self.rows.segment(index);
        if segment.role == Role::Header {
            return None;
        }
        let at = self.rows.segments.partition_point(|s| s.first <= index) - 1;
        let same = self.rows.segments[..at].iter().rev().take_while(|s| s.group == segment.group);
        same.into_iter().find(|s| s.role == Role::Header).map(|s| s.first)
    }
    /// The footer of the section that a row is in, if it comes after the row.
    fn footer_below(&self, index: usize) -> Option<usize> {
        let (segment, _) = self.rows.segment(index);
        let after = self.rows.segments.partition_point(|s| s.first <= index);
        let same = self.rows.segments[after..].iter().take_while(|s| s.group == segment.group);
        same.into_iter().find(|s| s.role == Role::Footer).map(|s| s.first).filter(|_| segment.role != Role::Footer)
    }
    /// Which of the children stay in sight, and between where they can be.
    fn find_pins(&self, n: &Node, rows: &[Id]) -> Vec<Pin> {
        let Arrangement::Stack { spacing, pinned, .. } = &self.arrangement else { return Vec::new() };
        if *pinned == PinnedScrollableViews::default() {
            return Vec::new();
        }
        let places: IdMap<usize> = rows.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let mut out = Vec::new();
        for (at, s) in self.rows.segments.iter().enumerate().filter(|(_, s)| pinned.has(s.role)) {
            let id = self.rows.id(s.first);
            let Some(child) = n.children.iter().position(|c| c.owners.last().copied().unwrap_or(c.id) == id).filter(|_| places.contains_key(&id)) else {
                continue;
            };
            let (from, length) = (self.lazy.start(s.first), self.split(n.children[child].frame.size()).0);
            let near = |mut others: Box<dyn Iterator<Item = &Segment> + '_>| others.find(|o| o.role != Role::Row).map(|o| (o.first, o.count));
            let all = &self.rows.segments;
            let limit = if s.role == Role::Header {
                // Until its own footer or the next section.
                let end = near(Box::new(all[at + 1..].iter())).map_or(self.rows.count, |o| o.0);
                self.lazy.start(end) - spacing
            } else {
                near(Box::new(all[..at].iter().rev())).map_or(0.0, |o| self.lazy.start(o.0 + o.1))
            };
            out.push(Pin { child, role: s.role, at: from, length, limit });
        }
        out
    }
    /// Builds a row that is out of sight, but pinned.
    fn build_pinned(&self, index: usize, n: &mut Node, old: &mut IdMap<Vec<Node>>, reuse: bool, across: f64, cx: &mut LayoutCx) {
        let Arrangement::Stack { alignment, .. } = &self.arrangement else { return };
        let (segment, i) = self.rows.segment(index);
        let id = self.rows.id(index);
        let nodes = old.remove(&id).unwrap_or_default();
        let start = n.children.len();
        if reuse {
            n.children.extend(nodes);
        } else {
            let row = Row { segment: segment.clone(), index: i, list: None, place: Some(index) };
            let late = Late { id, parent: self.owner.id, env: segment.env.clone(), old: nodes, from: n.id };
            let mut new = cx.build(late, row, build_row);
            new.iter_mut().for_each(|n| n.scrolled_in = true);
            n.children.append(&mut new);
        }
        let (q, mut at) = (self.proposal(across), self.lazy.start(index));
        for c in &mut n.children[start..] {
            let (long, wide) = self.split(c.measure(q, cx));
            c.place(self.point(at, (across - wide) * alignment), q, cx);
            at += long;
        }
    }
    fn follows_header(&self, before: Option<(usize, Option<Odd>)>, group: u32) -> bool {
        before.is_some_and(|(b, _)| {
            let (s, _) = self.rows.segment(b);
            s.group == group && s.role == Role::Header
        })
    }
}

/// How far beyond the visible part rows are built, as a fraction of it, and
/// how much of that may be used up before more are.
const MARGIN: f64 = 0.5;
const RESERVE: f64 = 0.2;
/// How many lines are built at once at most, should they have no height.
const MOST: usize = 1000;

impl Element for LazyEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let (_, across) = self.split(Size::new(p.width.unwrap_or(f64::NAN), p.height.unwrap_or(f64::NAN)));
        // Without an offer it is as large across as the rows seen so far.
        let across = if across.is_nan() { self.lazy.across.get() } else { across };
        let cells = self.cells(if across.is_finite() { across } else { self.lazy.across.get() }).len().max(1);
        self.size(self.total(self.rows.count.div_ceil(cells)), across)
    }

    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let lazy = &*self.lazy;
        lazy.wants_layout.set(false);
        let across = self.split(size).1;
        let cells = self.cells(across);
        let columns = cells.len().max(1);
        let lines = self.rows.count.div_ceil(columns);
        let line_id = |line: usize| self.rows.id(line * columns);
        if let Arrangement::List(look) = &self.arrangement {
            look.state.forget_places();
        }
        let fresh = self.fresh.replace(false);
        let previous = lazy.content.replace(Some(self.rows.clone()));
        // Looking at every row takes a while when there are many.
        let existed = LazyCell::new(|| previous.filter(|_| fresh).map(|p| p.ids()));
        if fresh {
            lazy.follow(lines, line_id);
        }

        let (mut from, mut to) = lazy.visible.get().unwrap_or((0.0, self.split(cx.full.size()).0));
        // What is at the top of the visible part has to stay there.
        let top = lazy.line_at(from, lines);
        let top_was = lazy.start(top);
        let offered = if self.axis == Axis::Vertical { p.width } else { p.height }.is_some();
        if offered && lazy.across.replace(across) != across {
            lazy.known.borrow_mut().clear();
            let moved = lazy.start(top) - top_was;
            (from, to) = (from + moved, to + moved);
        }
        // Keeps what is built for as long as it is enough.
        let (margin, reserve) = ((to - from) * MARGIN, (to - from) * RESERVE);
        let (mut first, last) = lazy.lines.get();
        let above = lazy.start(first);
        if first >= lines || above > (from - reserve).max(0.0) || above < from - 3.0 * margin || lazy.start(last) < from {
            first = lazy.line_at((from - margin).max(0.0), lines);
        }
        let enough = |line: usize, at: f64| at >= to + margin || (line >= last && at >= to + reserve);

        let mut old: IdMap<Vec<Node>> = IdMap::default();
        for c in n.children.drain(..) {
            old.entry(c.owners.last().copied().unwrap_or(c.id)).or_default().push(c);
        }
        let had: IdSet = lazy.rows.borrow().iter().copied().collect();
        let (mut rows, mut seen, mut lengths) = (Vec::new(), IdSet::default(), Vec::new());
        let begin = lazy.start(first);
        let (mut line, mut at) = (first, begin);
        while line < lines && !enough(line, at) && line - first < MOST {
            let mut ranges = Vec::with_capacity(columns);
            for index in line * columns..((line + 1) * columns).min(self.rows.count) {
                let mut id = self.rows.id(index);
                if !seen.insert(id) {
                    // Repeated keys go by their order.
                    id = id.child(index);
                }
                rows.push(id);
                let start = n.children.len();
                let nodes = old.remove(&id).unwrap_or_default();
                if had.contains(&id) && !fresh {
                    n.children.extend(nodes);
                } else {
                    let (segment, i) = self.rows.segment(index);
                    let list = if let Arrangement::List(style) = &self.arrangement { Some(style.clone()) } else { None };
                    let row = Row { segment: segment.clone(), index: i, list, place: Some(index) };
                    let late = Late { id, parent: self.owner.id, env: segment.env.clone(), old: nodes, from: n.id };
                    let mut new = cx.build(late, row, build_row);
                    // Coming into view by scrolling is not an insertion.
                    let existing = !had.contains(&id) && existed.as_ref().is_none_or(|e| e.contains(&id));
                    new.iter_mut().for_each(|n| n.scrolled_in = existing);
                    n.children.append(&mut new);
                }
                ranges.push(start..n.children.len());
            }
            let length = match &self.arrangement {
                Arrangement::Stack { spacing, alignment, .. } => {
                    let q = self.proposal(across);
                    let mut length = 0.0;
                    for c in &mut n.children[ranges[0].clone()] {
                        let (long, wide) = self.split(c.measure(q, cx));
                        c.place(self.point(at + length, (across - wide) * alignment), q, cx);
                        length += long + spacing;
                    }
                    length
                }
                Arrangement::Grid { spacing, alignment, .. } => {
                    let mut length: f64 = 0.0;
                    for (range, width) in ranges.iter().zip(&cells) {
                        length = n.children[range.clone()].iter().map(|c| self.split(c.measure(self.proposal(*width), cx)).0).fold(length, f64::max);
                    }
                    let taken = cells.iter().sum::<f64>() + spacing * cells.len().saturating_sub(1) as f64;
                    let mut x = (across - taken).max(0.0) * alignment;
                    for (range, width) in ranges.iter().zip(&cells) {
                        for c in &mut n.children[range.clone()] {
                            // Those that can be as long as the longest of the line are.
                            let q = if self.axis == Axis::Vertical { Proposal::new(*width, length) } else { Proposal::new(length, *width) };
                            let (long, wide) = self.split(c.measure(q, cx));
                            c.place(self.point(at + (length - long) / 2.0, x + (width - wide) / 2.0), q, cx);
                        }
                        x += width + spacing;
                    }
                    length + spacing
                }
                Arrangement::List(style) => {
                    let nodes = &mut n.children[ranges[0].clone()];
                    let odd = match nodes {
                        [] => Some(Odd::Empty),
                        [only] => only.el.section().map(|(header, footer)| Odd::Section(header, footer)),
                        _ => None,
                    };
                    match odd {
                        Some(o) => _ = lazy.odd.borrow_mut().insert(line_id(line), o),
                        None => _ = lazy.odd.borrow_mut().remove(&line_id(line)),
                    }
                    self.place_list_row(style, line, nodes, at, across, cx)
                }
            };
            lengths.push(length);
            at += length;
            line += 1;
        }
        if lazy.estimate.get().is_none() && !lengths.is_empty() {
            // The first one of a list has space above it that others do not have.
            let usual = if first == 0 && lengths.len() > 1 { &lengths[1..] } else { &lengths[..] };
            lazy.estimate.set(Some((usual.iter().sum::<f64>() / usual.len() as f64).max(1.0)));
        }
        for (i, length) in lengths.iter().enumerate() {
            lazy.learn(first + i, line_id(first + i), *length);
        }
        if !offered {
            let widest = n.children.iter().map(|c| self.split(c.frame.size()).1).fold(0.0, f64::max);
            lazy.across.set(lazy.across.get().max(widest));
        }

        // The header of the rows at the top stays in sight.
        if let Arrangement::List(look) = &self.arrangement
            && look.pins_headers()
            && first < lines
            && let Some(index) = self.header_above(first)
        {
            let (segment, i) = self.rows.segment(index);
            let id = self.rows.id(index);
            rows.push(id);
            let start = n.children.len();
            let nodes = old.remove(&id).unwrap_or_default();
            if had.contains(&id) && !fresh {
                n.children.extend(nodes);
            } else {
                let row = Row { segment: segment.clone(), index: i, list: Some(look.clone()), place: Some(index) };
                let late = Late { id, parent: self.owner.id, env: segment.env.clone(), old: nodes, from: n.id };
                let mut new = cx.build(late, row, build_row);
                new.iter_mut().for_each(|n| n.scrolled_in = true);
                n.children.append(&mut new);
            }
            // Where it is by itself does not matter, only that it is above.
            for c in &mut n.children[start..] {
                look.place(c, Role::Header, (true, true), None, lazy.start(index), across, cx);
            }
        }

        if let Arrangement::Stack { pinned, .. } = &self.arrangement
            && first < line
        {
            let header = self.header_above(first).filter(|i| pinned.has(Role::Header) && *i < first);
            let footer = self.footer_below(line - 1).filter(|i| pinned.has(Role::Footer) && *i >= line);
            for index in [header, footer].into_iter().flatten() {
                let id = self.rows.id(index);
                rows.push(id);
                self.build_pinned(index, n, &mut old, had.contains(&id) && !fresh, across, cx);
            }
        }

        // Rows that are out of sight, or gone from the content.
        cx.leave(self.owner.id, n.id, old, &rows, || fresh.then(|| self.rows.ids()));
        *lazy.rows.borrow_mut() = rows;

        // The first estimate can change where the first line starts.
        let shift = lazy.start(first) - begin;
        if shift != 0.0 {
            n.children.iter_mut().for_each(|c| c.frame = c.frame + self.point(shift, 0.0).to_vec2());
            if let Arrangement::List(look) = &self.arrangement {
                look.state.shift_places(shift);
            }
        }
        lazy.pins.replace(self.find_pins(n, &lazy.rows.borrow()));
        lazy.built.set((begin + shift, at + shift));
        lazy.more.set((first > 0, line < lines));
        lazy.lines.set((first, line));
        let moved = lazy.start(top) - top_was;
        if moved != 0.0
            && lazy.visible.get().is_some_and(|v| v.0 > 0.0)
            && let Some(scroll) = &self.scroll
        {
            scroll.shift(moved);
            lazy.visible.set(lazy.visible.get().map(|(a, b)| (a + moved, b + moved)));
        }
        if self.measure(n, p, cx) != size {
            self.ask_for_layout();
        }
    }

    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let area = cx.transform.inverse().transform_rect_bbox(cx.clip);
        let ((from, _), (to, _)) = (self.split(area.origin().to_vec2().to_size()), self.split(Size::new(area.x1, area.y1)));
        let turned = n.rtl && self.axis == Axis::Horizontal;
        let (from, to) = if turned { (cx.size.width - to, cx.size.width - from) } else { (from, to) };
        self.lazy.visible.set(Some((from, to)));
        let ((begin, end), (before, after)) = (self.lazy.built.get(), self.lazy.more.get());
        let missing = |reserve: f64| (before && begin > from - reserve) || (after && end < to + reserve);
        cx.incomplete |= missing(0.0);
        if missing((to - from) * RESERVE) {
            self.ask_for_layout();
        }
        match &self.arrangement {
            Arrangement::List(look) => look.paint_rows(n, self.scroll.as_ref(), cx),
            Arrangement::Stack { .. } if !self.lazy.pins.borrow().is_empty() => {
                let pins = self.lazy.pins.borrow();
                for (_, c) in n.children.iter().enumerate().filter(|(i, _)| pins.iter().all(|p| p.child != *i)) {
                    c.paint(cx);
                }
                for p in &*pins {
                    cx.with_transform(self.pin_shift(p, (from, to)), |cx| n.children[p.child].paint(cx));
                }
            }
            _ => n.paint_children(cx),
        }
    }
    fn child_takes_hits(&self, _: &Node, index: usize) -> bool {
        // Those are where they are painted.
        self.lazy.pins.borrow().iter().all(|p| p.child != index)
    }
    fn moved_children(&self, _: &Node) -> Vec<(usize, Affine)> {
        let Some(visible) = self.lazy.visible.get() else { return Vec::new() };
        self.lazy.pins.borrow().iter().map(|p| (p.child, self.pin_shift(p, visible))).collect()
    }
    /// In the order of the content, though pinned parts were built last.
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let moved = self.moved_children(n);
        if moved.is_empty() {
            return n.access_children(cx);
        }
        let mut order: Vec<usize> = (0..n.children.len()).collect();
        order.sort_by(|a, b| {
            self.split(n.children[*a].frame.origin().to_vec2().to_size()).0.total_cmp(&self.split(n.children[*b].frame.origin().to_vec2().to_size()).0)
        });
        for i in order {
            let by = moved.iter().find(|m| m.0 == i).map_or(Affine::IDENTITY, |m| m.1);
            cx.with_transform(by, |cx| n.access_some([i], cx));
        }
    }
    fn locate(&self, n: &Node, id: u64) -> Option<Rect> {
        // Views in rows that are built may have an id of their own.
        let columns = self.cells(self.lazy.across.get()).len().max(1);
        let index = (0..self.rows.count).find(|i| {
            let (s, at) = self.rows.segment(*i);
            s.target(at).is_some_and(|t| t.0 == id)
        });
        let Some(index) = index else {
            return n.children.iter().find_map(|c| locate_in(c, id));
        };
        let (start, end) = (self.lazy.start(index / columns), self.lazy.start(index / columns + 1));
        let spacing = match &self.arrangement {
            Arrangement::Stack { spacing, .. } | Arrangement::Grid { spacing, .. } => *spacing,
            Arrangement::List(_) => 0.0,
        };
        Some(Rect::from_points(self.point(start, 0.0), self.point((end - spacing).max(start), self.lazy.across.get())))
    }
    fn target_near(&self, _: &Node, at: f64) -> Option<(f64, Option<super::Target>)> {
        if self.rows.count == 0 {
            return Some((0.0, None));
        }
        let columns = self.cells(self.lazy.across.get()).len().max(1);
        let lines = self.rows.count.div_ceil(columns);
        let line = self.lazy.line_at(at, lines);
        let (start, next) = (self.lazy.start(line), self.lazy.start(line + 1));
        let (line, start) = if line + 1 < lines && next - at < at - start { (line + 1, next) } else { (line, start) };
        let (segment, i) = self.rows.segment(line * columns);
        Some((start, segment.target(i)))
    }
    fn takes_any_number(&self) -> bool {
        true
    }
    fn keeps_children(&self) -> bool {
        true
    }
    fn wants_layout(&self) -> bool {
        self.lazy.wants_layout.get()
    }
}
fn locate_in(n: &Node, id: u64) -> Option<Rect> {
    if n.el.identity().is_some_and(|i| i.0 == id) {
        return Some(n.frame);
    }
    let inner = n.frame.origin().to_vec2() + n.el.child_transform(n, n.frame.size(), &[]).translation();
    n.children.iter().find_map(|c| locate_in(c, id)).map(|r| r + inner)
}
impl LazyEl {
    /// Moves a header or a footer into the visible part, without what is under
    /// bars, as far as its section goes.
    fn pin_shift(&self, p: &Pin, (from, to): (f64, f64)) -> Affine {
        let (above, below) = self.scroll.as_ref().map_or((0.0, 0.0), |s| (s.inset() - s.collapsed(), s.inset_below()));
        let now = if p.role == Role::Header { p.at.max((from + above).min(p.limit - p.length)) } else { p.at.min((to - below - p.length).max(p.limit)) };
        Affine::translate(self.point(now - p.at, 0.0).to_vec2())
    }
    fn ask_for_layout(&self) {
        self.lazy.wants_layout.set(true);
        self.owner.mark(Mark::Layout);
    }
}

/// Builds the rows of `content` as they come into view. Has to be called for a
/// component of its own.
pub(crate) fn build_lazy(cx: &mut BuildCx, axis: Axis, arrangement: Arrangement, content: impl View) {
    let lazy = cx.local(Lazy::default);
    let in_list = matches!(arrangement, Arrangement::List(_));
    let mut rows = Rows::new(cx, in_list);
    rows.in_sections |= matches!(arrangement, Arrangement::Stack { pinned, .. } if pinned != PinnedScrollableViews::default());
    rows.with_env(|e| (e.stack, e.in_list) = (if in_list { None } else { Some(axis) }, in_list), |rows| content.rows(rows));
    // Rows are built during layout.
    lazy.rows.borrow().iter().for_each(|id| cx.keep(*id));
    let scroll = cx.env.scroll.clone().filter(|(a, _)| *a == axis).map(|(_, s)| s);
    let owner = cx.store.scope(cx.owner);
    cx.push(LazyEl { rows: Rc::new(rows), lazy, axis, arrangement, scroll, owner, fresh: Cell::new(true) }, vec![]);
}

macro_rules! lazy_stack {
    ($(#[$doc:meta])* $name:ident, $axis:expr, $alignment:ty, $center:expr, |$a:ident| $fraction:expr) => {
        $(#[$doc])*
        #[derive(Clone)]
        pub struct $name<C> {
            content: C,
            spacing: f64,
            alignment: $alignment,
            pinned: PinnedScrollableViews,
        }
        /// In `ui!` its views go in braces, after `alignment:`, `spacing:` and
        /// `pinnedViews:`.
        #[allow(non_snake_case)]
        pub fn $name<C: View>(content: C) -> $name<C> {
            $name { content, spacing: DEFAULT_SPACING, alignment: $center, pinned: PinnedScrollableViews::default() }
        }
        impl<C> $name<C> {
            /// Space between the views.
            pub fn spacing(mut self, spacing: impl Into<f64>) -> Self {
                self.spacing = length(spacing).unwrap_or(0.0);
                self
            }
            /// Where views go that are smaller than others.
            pub fn alignment(mut self, alignment: $alignment) -> Self {
                self.alignment = alignment;
                self
            }
            /// Keeps the headers or footers of sections in sight.
            pub fn pinned_views(mut self, views: impl IntoIterator<Item = PinnedScrollableViews>) -> Self {
                self.pinned = PinnedScrollableViews(views.into_iter().fold(0, |all, v| all | v.0));
                self
            }
        }
        component!([C: View] $name<C>, |this, cx| {
            let $a = this.alignment;
            build_lazy(cx, $axis, Arrangement::Stack { spacing: this.spacing, alignment: $fraction, pinned: this.pinned }, this.content);
        });
    };
}
lazy_stack!(
    /// A [`VStack`](struct@super::VStack) that builds its rows as they come into view.
    ///
    /// Use it inside a [`ScrollView`](struct@super::ScrollView), with a `ForEach` for
    /// the rows. They can have any height.
    LazyVStack,
    Axis::Vertical,
    HorizontalAlignment,
    HorizontalAlignment::CENTER,
    |a| a.0
);
lazy_stack!(
    /// An [`HStack`](struct@super::HStack) that builds its columns as they come into
    /// view, for use in a horizontal [`ScrollView`](struct@super::ScrollView).
    LazyHStack,
    Axis::Horizontal,
    VerticalAlignment,
    VerticalAlignment::Center,
    |a| across_share(a)
);
fn across_share(alignment: VerticalAlignment) -> f64 {
    match alignment {
        VerticalAlignment::Top | VerticalAlignment::FirstTextBaseline => 0.0,
        VerticalAlignment::Center => 0.5,
        VerticalAlignment::Bottom | VerticalAlignment::LastTextBaseline => 1.0,
    }
}

macro_rules! lazy_grid {
    ($(#[$doc:meta])* $name:ident($items:ident), $axis:expr, $alignment:ty, |$a:ident| $fraction:expr) => {
        $(#[$doc])*
        #[derive(Clone)]
        pub struct $name<C> {
            $items: Rc<Vec<GridItem>>,
            content: C,
            spacing: f64,
            alignment: $alignment,
        }
        /// In `ui!` its views go in braces, after the sizes of the cells across.
        #[allow(non_snake_case)]
        pub fn $name<C: View>($items: impl Into<Vec<GridItem>>, content: C) -> $name<C> {
            $name { $items: Rc::new($items.into()), content, spacing: DEFAULT_SPACING, alignment: <$alignment>::CENTER }
        }
        impl<C> $name<C> {
            /// Where the grid goes if it does not need all the space.
            pub fn alignment(mut self, alignment: $alignment) -> Self {
                self.alignment = alignment;
                self
            }
            /// Space between the views.
            pub fn spacing(mut self, spacing: impl Into<f64>) -> Self {
                self.spacing = length(spacing).unwrap_or(0.0);
                self
            }
        }
        component!([C: View] $name<C>, |this, cx| {
            let $a = this.alignment;
            build_lazy(cx, $axis, Arrangement::Grid { items: this.$items, spacing: this.spacing, alignment: $fraction }, this.content);
        });
    };
}
lazy_grid!(
    /// A grid that fills its rows from left to right, and builds them as they
    /// come into view.
    LazyVGrid(columns),
    Axis::Vertical,
    HorizontalAlignment,
    |a| a.0
);
lazy_grid!(
    /// A grid that fills its columns from top to bottom, and builds them as
    /// they come into view.
    LazyHGrid(rows),
    Axis::Horizontal,
    VerticalAlignment,
    |a| across_share(a)
);
