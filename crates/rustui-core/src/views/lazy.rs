//! Containers that only build the rows near the visible area.
//!
//! Their content is taken apart into rows without building it. Rows are
//! measured when they are built; the rest are assumed to be as long as the
//! first ones were on average. When rows above the visible ones turn out
//! different, the scroll view moves along, so nothing on screen jumps.

use super::list::ListStyle;
use super::scroll::ScrollState;
use super::stacks::DEFAULT_SPACING;
use crate::component::Late;
use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::state::{Mark, Scope};
use crate::style::Axis;
use crate::view::{View, component};
use std::any::TypeId;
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
    /// The index of its first row.
    first: usize,
    id: Id,
    env: Rc<Env>,
    source: Rc<dyn Source>,
    /// Modifiers that apply to every row, outermost first.
    wraps: Vec<(TypeId, Rc<dyn Element>)>,
    group: u32,
    role: Role,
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
    group: u32,
    role: Role,
}
impl Rows {
    fn new(cx: &BuildCx, in_list: bool) -> Self {
        let (id, env) = (cx.id.child("rows"), cx.env.clone());
        Rows { segments: vec![], count: 0, id, env, wraps: vec![], in_list, group: 0, role: Role::Row }
    }
    pub(crate) fn many(&mut self, source: impl Source + 'static, count: usize) {
        let (first, id, env, wraps) = (self.count, self.id, self.env.clone(), self.wraps.clone());
        if count > 0 {
            self.segments.push(Segment { first, id, env, source: Rc::new(source), wraps, group: self.group, role: self.role });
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

/// One row, as a component of its own.
#[derive(Clone)]
struct Row {
    segment: Segment,
    index: usize,
    list: Option<Rc<ListStyle>>,
}
fn build_row(row: Row, cx: &mut BuildCx) {
    row.segment.source.build(row.index, cx);
    for (kind, element) in row.segment.wraps.iter().rev() {
        let id = cx.id.child(kind);
        let inner = std::mem::take(&mut cx.out);
        cx.out.extend(inner.into_iter().enumerate().map(|(i, n)| Node::shared(id.child((n.id, i)), element.clone(), vec![n])));
    }
    if let Some(list) = row.list.filter(|_| row.segment.role == Role::Row) {
        for n in &mut cx.out {
            // Whole sections, as from a view that contains one, stay as they are.
            if n.el.section().is_none() {
                let card = Node::new(n.id.child("row"), list.row(), vec![]);
                let inner = std::mem::replace(n, card);
                n.children.push(inner);
            }
        }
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
fn column_widths(items: &[GridItem], spacing: f64, total: f64) -> Vec<f64> {
    let fixed: f64 = items.iter().map(|c| if let GridItem::Fixed(w) = c { *w } else { 0.0 }).sum();
    let flexible = items.iter().filter(|c| !matches!(c, GridItem::Fixed(_))).count();
    let gaps = spacing * items.len().saturating_sub(1) as f64;
    let share = ((total - fixed - gaps) / flexible.max(1) as f64).max(0.0);
    let mut out = Vec::new();
    for c in items {
        match *c {
            GridItem::Fixed(w) => out.push(w),
            GridItem::Flexible => out.push(share),
            GridItem::Adaptive(min) => {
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
    Stack { spacing: f64, alignment: f64 },
    Grid { items: Rc<Vec<GridItem>>, spacing: f64 },
    List(Rc<ListStyle>),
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
            Arrangement::Grid { items, spacing } => column_widths(items, *spacing, across),
            _ => vec![across],
        }
    }
    fn total(&self, lines: usize) -> f64 {
        let end = self.lazy.start(lines);
        match &self.arrangement {
            _ if lines == 0 => 0.0,
            Arrangement::Stack { spacing, .. } | Arrangement::Grid { spacing, .. } => (end - spacing).max(0.0),
            Arrangement::List(_) => end + 20.0,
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
    fn place_list_row(&self, style: &ListStyle, index: usize, nodes: &mut [Node], at: f64, across: f64, cx: &mut LayoutCx) -> f64 {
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
                y += style.gap(before.is_some() || i > 0, footer, has_header);
            }
            y += style.place(n, segment.role, (first && i == 0, last && i + 1 == count), y, across, cx);
        }
        y - at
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
                    let row = Row { segment: segment.clone(), index: i, list };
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
                Arrangement::Stack { spacing, alignment } => {
                    let q = self.proposal(across);
                    let mut length = 0.0;
                    for c in &mut n.children[ranges[0].clone()] {
                        let (long, wide) = self.split(c.measure(q, cx));
                        c.place(self.point(at + length, (across - wide) * alignment), q, cx);
                        length += long + spacing;
                    }
                    length
                }
                Arrangement::Grid { spacing, .. } => {
                    let mut length: f64 = 0.0;
                    for (range, width) in ranges.iter().zip(&cells) {
                        length = n.children[range.clone()].iter().map(|c| self.split(c.measure(self.proposal(*width), cx)).0).fold(length, f64::max);
                    }
                    let mut x = 0.0;
                    for (range, width) in ranges.iter().zip(&cells) {
                        for c in &mut n.children[range.clone()] {
                            let q = self.proposal(*width);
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
            lazy.estimate.set(Some((lengths.iter().sum::<f64>() / lengths.len() as f64).max(1.0)));
        }
        for (i, length) in lengths.iter().enumerate() {
            lazy.learn(first + i, line_id(first + i), *length);
        }
        if !offered {
            let widest = n.children.iter().map(|c| self.split(c.frame.size()).1).fold(0.0, f64::max);
            lazy.across.set(lazy.across.get().max(widest));
        }

        // Rows that are out of sight, or gone from the content.
        cx.leave(self.owner.id, n.id, old, &rows, || fresh.then(|| self.rows.ids()));
        *lazy.rows.borrow_mut() = rows;

        // The first estimate can change where the first line starts.
        let shift = lazy.start(first) - begin;
        if shift != 0.0 {
            n.children.iter_mut().for_each(|c| c.frame = c.frame + self.point(shift, 0.0).to_vec2());
        }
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
        self.lazy.visible.set(Some((from, to)));
        let ((begin, end), (before, after)) = (self.lazy.built.get(), self.lazy.more.get());
        let missing = |reserve: f64| (before && begin > from - reserve) || (after && end < to + reserve);
        cx.incomplete |= missing(0.0);
        if missing((to - from) * RESERVE) {
            self.ask_for_layout();
        }
        n.paint_children(cx);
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
impl LazyEl {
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
        }
        #[allow(non_snake_case)]
        pub fn $name<C: View>(content: C) -> $name<C> {
            $name { content, spacing: DEFAULT_SPACING, alignment: $center }
        }
        impl<C> $name<C> {
            pub fn spacing(mut self, spacing: impl Into<f64>) -> Self {
                self.spacing = spacing.into();
                self
            }
            pub fn alignment(mut self, alignment: $alignment) -> Self {
                self.alignment = alignment;
                self
            }
        }
        component!([C: View] $name<C>, |this, cx| {
            let $a = this.alignment;
            build_lazy(cx, $axis, Arrangement::Stack { spacing: this.spacing, alignment: $fraction }, this.content);
        });
    };
}
lazy_stack!(
    /// A [`VStack`](super::VStack) that builds its rows as they come into view.
    ///
    /// Use it inside a [`ScrollView`](super::ScrollView), with a `ForEach` for
    /// the rows. They can have any height.
    LazyVStack,
    Axis::Vertical,
    HorizontalAlignment,
    HorizontalAlignment::CENTER,
    |a| a.0
);
lazy_stack!(
    /// An [`HStack`](super::HStack) that builds its columns as they come into
    /// view, for use in a horizontal [`ScrollView`](super::ScrollView).
    LazyHStack,
    Axis::Horizontal,
    VerticalAlignment,
    VerticalAlignment::Center,
    |a| match a {
        VerticalAlignment::Top | VerticalAlignment::FirstTextBaseline => 0.0,
        VerticalAlignment::Center => 0.5,
        VerticalAlignment::Bottom => 1.0,
    }
);

macro_rules! lazy_grid {
    ($(#[$doc:meta])* $name:ident($items:ident), $axis:expr) => {
        $(#[$doc])*
        #[derive(Clone)]
        pub struct $name<C> {
            $items: Rc<Vec<GridItem>>,
            content: C,
            spacing: f64,
        }
        #[allow(non_snake_case)]
        pub fn $name<C: View>($items: impl Into<Vec<GridItem>>, content: C) -> $name<C> {
            $name { $items: Rc::new($items.into()), content, spacing: DEFAULT_SPACING }
        }
        impl<C> $name<C> {
            pub fn spacing(mut self, spacing: impl Into<f64>) -> Self {
                self.spacing = spacing.into();
                self
            }
        }
        component!([C: View] $name<C>, |this, cx| {
            build_lazy(cx, $axis, Arrangement::Grid { items: this.$items, spacing: this.spacing }, this.content);
        });
    };
}
lazy_grid!(
    /// A grid that fills its rows from left to right, and builds them as they
    /// come into view.
    LazyVGrid(columns),
    Axis::Vertical
);
lazy_grid!(
    /// A grid that fills its columns from top to bottom, and builds them as
    /// they come into view.
    LazyHGrid(rows),
    Axis::Horizontal
);
