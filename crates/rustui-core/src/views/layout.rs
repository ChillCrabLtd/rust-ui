//! Layouts beyond stacks: grids with rows, the first view that fits, bars at the
//! edge of the content, and layouts that an app writes itself.

use super::modifiers::ElementExt;
use super::stacks::{HStackLayout, VStackLayout, ZStackLayout};
use super::*;
use crate::element::*;
use crate::geometry::*;
use crate::style::Axis;
use crate::view::{View, primitive};
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The views that a [`Layout`] arranges, by their number.
pub struct LayoutSubviews<'a, 'b> {
    nodes: &'a [Node],
    cx: &'a mut LayoutCx<'b>,
    places: Vec<Option<(Point, Proposal)>>,
}
impl LayoutSubviews<'_, '_> {
    /// How many views there are.
    pub fn count(&self) -> usize {
        self.nodes.len()
    }
    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
    /// The size a view takes when it is offered `proposal`.
    pub fn size_that_fits(&mut self, index: usize, proposal: Proposal) -> Size {
        self.nodes[index].measure(proposal, self.cx)
    }
    /// What `.layout_priority(..)` says, 0 by default.
    pub fn priority(&self, index: usize) -> f64 {
        self.nodes[index].priority()
    }
    /// What `.layout_value(key, ..)` says.
    pub fn value<K: LayoutValueKey>(&self, index: usize, _: K) -> K::Value {
        given::<K::Value>(&self.nodes[index], TypeId::of::<Valued<K>>()).unwrap_or_else(K::default_value)
    }
    /// Puts `anchor` of a view at a point, in the coordinates of the bounds.
    pub fn place(&mut self, index: usize, at: Point, anchor: UnitPoint, proposal: Proposal) {
        let size = self.nodes[index].measure(proposal, self.cx);
        self.places[index] = Some((at - anchor.point(size).to_vec2(), proposal));
    }
}
/// What a view or one of the modifiers around it says for a key.
fn given<T: Clone + 'static>(n: &Node, key: TypeId) -> Option<T> {
    match n.el.preference(key) {
        Some(v) => v.downcast_ref::<T>().cloned(),
        None => n.children.first().filter(|_| n.el.is_modifier()).and_then(|c| given(c, key)),
    }
}

/// A way of arranging views, like SwiftUI's `Layout`.
///
/// ```ignore
/// #[layout]
/// struct Diagonal { step: f64 }
/// impl Layout for Diagonal {
///     fn size_that_fits(&self, proposal: Proposal, views: &mut LayoutSubviews) -> Size { .. }
///     fn place_subviews(&self, bounds: Rect, proposal: Proposal, views: &mut LayoutSubviews) {
///         for i in 0..views.count() {
///             let step = i as f64 * self.step;
///             views.place(i, bounds.origin() + (step, step), UnitPoint::TOP_LEADING, Proposal::UNSPECIFIED);
///         }
///     }
/// }
/// ui! { Diagonal(step: 30) { Text("A"); Text("B") } }
/// ```
///
/// Without `#[layout]`, `.content(..)` gives a layout its views.
pub trait Layout: Clone + 'static {
    /// How large all of it is when the parent offers `proposal`.
    fn size_that_fits(&self, proposal: Proposal, views: &mut LayoutSubviews) -> Size;
    /// Calls [`LayoutSubviews::place`] for every view. Those that are left out
    /// go to the middle.
    fn place_subviews(&self, bounds: Rect, proposal: Proposal, views: &mut LayoutSubviews);

    /// Arranges `content`.
    fn content<C: View>(self, content: C) -> LayoutView<C> {
        LayoutView { layout: AnyLayout(self), content }
    }
    #[doc(hidden)]
    fn into_element(self) -> Rc<dyn Any> {
        let element: Rc<dyn Element> = Rc::new(LayoutEl(self));
        Rc::new(element)
    }
}
struct LayoutEl<L>(L);
impl<L: Layout> Element for LayoutEl<L> {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        self.0.size_that_fits(p, &mut LayoutSubviews { nodes: &n.children, cx, places: vec![None; n.children.len()] })
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let mut views = LayoutSubviews { nodes: &n.children, cx, places: vec![None; n.children.len()] };
        self.0.place_subviews(Rect::from_origin_size(Point::ZERO, size), p, &mut views);
        let places = views.places;
        for (c, place) in n.children.iter_mut().zip(places) {
            let (at, q) = place.unwrap_or_else(|| {
                let s = c.measure(p, cx);
                (Alignment::CENTER.offset(size, s), p)
            });
            c.place(at, q, cx);
        }
    }
    fn rim(&self, n: &Node, top: bool) -> Rim {
        super::stacks::beside(n.children.iter(), top)
    }
    fn takes_any_number(&self) -> bool {
        true
    }
}

/// A layout of any type. Changing it for another one keeps the views, and moves
/// them in an animation: `AnyLayout(HStackLayout()).content(..)`.
#[derive(Clone)]
pub struct AnyLayout {
    element: Rc<dyn Element>,
}
/// Hides the type of a layout. In `ui!` a variable with one takes views in braces:
/// `layout { .. }`.
#[allow(non_snake_case)]
pub fn AnyLayout(layout: impl Layout) -> AnyLayout {
    let element = layout.into_element().downcast_ref::<Rc<dyn Element>>().cloned();
    AnyLayout { element: element.expect("`into_element` is not meant to be written by apps") }
}
impl AnyLayout {
    /// Arranges `content`.
    pub fn content<C: View>(self, content: C) -> LayoutView<C> {
        LayoutView { layout: self, content }
    }
}
/// Views in a [`Layout`].
#[derive(Clone)]
pub struct LayoutView<C> {
    layout: AnyLayout,
    content: C,
}
primitive!([C: View] LayoutView<C>, |this, cx| {
    let kids = cx.with_env(|e| e.stack = None, |cx| cx.collect("layout", |cx| this.content.build(cx)));
    let id = cx.id;
    cx.out.push(Node::shared(id, this.layout.element, kids));
});
macro_rules! stack_layouts {
    ($($ty:ty),*) => {$(impl Layout for $ty {
        fn size_that_fits(&self, _: Proposal, _: &mut LayoutSubviews) -> Size {
            Size::ZERO
        }
        fn place_subviews(&self, _: Rect, _: Proposal, _: &mut LayoutSubviews) {}
        fn into_element(self) -> Rc<dyn Any> {
            Rc::new(self.element())
        }
    })*};
}
stack_layouts!(HStackLayout, VStackLayout, ZStackLayout);

/// A value that views give the [`Layout`] around them.
pub trait LayoutValueKey: 'static {
    /// The type of the value.
    type Value: Clone + 'static;
    /// For views that give none.
    fn default_value() -> Self::Value;
}
struct Valued<K>(std::marker::PhantomData<K>);
/// Answers for one key.
pub(crate) struct GivenEl(TypeId, Rc<dyn Any>);
impl Element for GivenEl {
    fn preference(&self, key: TypeId) -> Option<Rc<dyn Any>> {
        (key == self.0).then(|| self.1.clone())
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
pub(crate) fn layout_value<K: LayoutValueKey>(value: K::Value) -> GivenEl {
    GivenEl(TypeId::of::<Valued<K>>(), Rc::new(value))
}

/// Shows the first of its views that fits in the space there is.
#[derive(Clone)]
pub struct ViewThatFits<C> {
    content: C,
    axes: (bool, bool),
}
/// The first of the views in `content` that has enough room.
#[allow(non_snake_case)]
pub fn ViewThatFits<C: View>(content: C) -> ViewThatFits<C> {
    ViewThatFits { content, axes: (true, true) }
}
impl<C> ViewThatFits<C> {
    /// Looks at one direction only. In `ui!`: `ViewThatFits(in: .horizontal) { .. }`.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axes = (axis == Axis::Horizontal, axis == Axis::Vertical);
        self
    }
}
primitive!([C: View] ViewThatFits<C>, |this, cx| {
    let kids = cx.collect("fits", |cx| this.content.build(cx));
    cx.push(FitsEl { axes: this.axes, chosen: Cell::new(0) }, kids);
});
struct FitsEl {
    axes: (bool, bool),
    chosen: Cell<usize>,
}
impl FitsEl {
    fn choose(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> usize {
        let fits = |own: f64, offer: Option<f64>, matters: bool| !matters || offer.is_none_or(|o| own <= o + 0.01);
        let ideal = Proposal { width: p.width.filter(|_| !self.axes.0), height: p.height.filter(|_| !self.axes.1) };
        let last = n.children.len().saturating_sub(1);
        n.children[..last]
            .iter()
            .position(|c| {
                let s = c.measure(ideal, cx);
                fits(s.width, p.width, self.axes.0) && fits(s.height, p.height, self.axes.1)
            })
            .unwrap_or(last)
    }
}
impl Element for FitsEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let i = self.choose(n, p, cx);
        n.children.get(i).map_or(Size::ZERO, |c| c.measure(p, cx))
    }
    fn place(&self, n: &mut Node, _: Size, p: Proposal, cx: &mut LayoutCx) {
        let i = self.choose(n, p, cx);
        self.chosen.set(i);
        if let Some(c) = n.children.get_mut(i) {
            c.place(Point::ZERO, p, cx);
        }
    }
    fn rim(&self, n: &Node, top: bool) -> Rim {
        n.children.get(self.chosen.get()).map_or(Rim::PLAIN, |c| c.rim(top))
    }
    fn child_visible(&self, _: &Node, index: usize) -> bool {
        index == self.chosen.get()
    }
}

// Grids

/// Rows whose cells line up in columns. All of it is built, unlike `LazyVGrid`.
#[derive(Clone)]
pub struct Grid<C> {
    content: C,
    alignment: Alignment,
    spacing: (f64, Option<f64>),
}
/// `content` are [`struct@GridRow`]s, and views that span all columns.
#[allow(non_snake_case)]
pub fn Grid<C: View>(content: C) -> Grid<C> {
    Grid { content, alignment: Alignment::CENTER, spacing: (super::stacks::DEFAULT_SPACING, None) }
}
impl<C> Grid<C> {
    /// Where cells go that are smaller than their place.
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }
    /// Space between columns.
    pub fn horizontal_spacing(mut self, spacing: impl Into<f64>) -> Self {
        self.spacing.0 = spacing.into();
        self
    }
    /// Space between rows.
    pub fn vertical_spacing(mut self, spacing: impl Into<f64>) -> Self {
        self.spacing.1 = Some(spacing.into());
        self
    }
}
/// The cells of one row of a [`struct@Grid`].
#[derive(Clone)]
pub struct GridRow<C> {
    content: C,
    alignment: Option<VerticalAlignment>,
}
/// A row of a [`struct@Grid`], with a view for each column.
#[allow(non_snake_case)]
pub fn GridRow<C: View>(content: C) -> GridRow<C> {
    GridRow { content, alignment: None }
}
impl<C> GridRow<C> {
    /// Where cells of this row go that are lower than others.
    pub fn alignment(mut self, alignment: VerticalAlignment) -> Self {
        self.alignment = Some(alignment);
        self
    }
}
primitive!([C: View] Grid<C>, |this, cx| {
    let kids = cx.with_env(|e| e.stack = Some(Axis::Vertical), |cx| cx.collect("grid", |cx| this.content.build(cx)));
    cx.push(GridLayoutEl { alignment: this.alignment, spacing: this.spacing }, kids);
});
primitive!([C: View] GridRow<C>, |this, cx| {
    let kids = cx.with_env(|e| e.stack = Some(Axis::Horizontal), |cx| cx.collect("cells", |cx| this.content.build(cx)));
    let down = this.alignment.map(|a| match a {
        VerticalAlignment::Top | VerticalAlignment::FirstTextBaseline => 0.0,
        VerticalAlignment::Center => 0.5,
        VerticalAlignment::Bottom | VerticalAlignment::LastTextBaseline => 1.0,
    });
    cx.push(GridRowEl { down, cells: RefCell::default() }, kids);
});
/// What `.grid_cell_columns(..)` and its companions say, by the keys below.
pub(crate) struct CellColumns;
pub(crate) struct CellAnchor;
pub(crate) struct ColumnAlignment;
pub(crate) fn cell_value<K: 'static>(value: impl Any) -> GivenEl {
    GivenEl(TypeId::of::<K>(), Rc::new(value))
}

/// Where the grid wants the cells of a row, for the row to put them.
struct GridRowEl {
    down: Option<f64>,
    cells: RefCell<Vec<(Point, Proposal)>>,
}
impl Element for GridRowEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        // Only asked outside a grid, where it is a plain row.
        let sizes: Vec<Size> = n.children.iter().map(|c| c.measure(p, cx)).collect();
        Size::new(p.width.unwrap_or(sizes.iter().map(|s| s.width).sum()), p.height.unwrap_or(sizes.iter().map(|s| s.height).fold(0.0, f64::max)))
    }
    fn place(&self, n: &mut Node, _: Size, _: Proposal, cx: &mut LayoutCx) {
        for (c, (at, p)) in n.children.iter_mut().zip(&*self.cells.borrow()) {
            c.place(*at, *p, cx);
        }
    }
    fn rim(&self, n: &Node, top: bool) -> Rim {
        super::stacks::beside(n.children.iter(), top)
    }
    fn grid_row(&self) -> Option<Option<f64>> {
        Some(self.down)
    }
    fn put_cells(&self, cells: Vec<(Point, Proposal)>) {
        self.cells.replace(cells);
    }
}
struct GridLayoutEl {
    alignment: Alignment,
    /// Between columns, and between rows if it is not up to what they are.
    spacing: (f64, Option<f64>),
}
/// Shares `total` among items that need at least and can use at most so much:
/// the least flexible ones choose first. `ask` tells what an item takes.
fn share(total: f64, limits: &[(f64, f64)], mut ask: impl FnMut(usize, f64) -> f64) -> Vec<f64> {
    let mut order: Vec<usize> = (0..limits.len()).collect();
    order.sort_by(|a, b| (limits[*a].1 - limits[*a].0).total_cmp(&(limits[*b].1 - limits[*b].0)));
    let mut out = vec![0.0; limits.len()];
    let mut left = total;
    for (k, i) in order.into_iter().enumerate() {
        out[i] = ask(i, (left / (limits.len() - k) as f64).max(0.0));
        left -= out[i];
    }
    out
}
impl GridLayoutEl {
    /// The space below each row.
    fn gaps(&self, n: &Node) -> Vec<f64> {
        n.children.windows(2).map(|w| self.spacing.1.unwrap_or_else(|| w[0].rim(false).space_to(w[1].rim(true)))).collect()
    }
    fn span(c: &Node) -> usize {
        given::<usize>(c, TypeId::of::<CellColumns>()).unwrap_or(1).max(1)
    }
    /// The cells of a row with the column each starts in.
    fn cells(row: &Node) -> Vec<(usize, usize, &Node)> {
        let mut column = 0;
        let cell = |c| {
            let span = Self::span(c);
            column += span;
            (column - span, span, c)
        };
        row.children.iter().map(cell).collect()
    }
    fn width_of(&self, columns: &[f64], start: usize, span: usize) -> f64 {
        columns[start..start + span].iter().sum::<f64>() + self.spacing.0 * (span - 1) as f64
    }
    /// The widths of the columns and the heights of the rows.
    fn solve(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> (Vec<f64>, Vec<f64>) {
        let rows: Vec<Option<Vec<_>>> = n.children.iter().map(|r| r.el.grid_row().map(|_| Self::cells(r))).collect();
        let count = rows.iter().flatten().flatten().map(|c| c.0 + c.1).max().unwrap_or(0);
        let singles = |i: usize| rows.iter().flatten().flatten().filter(move |c| c.0 == i && c.1 == 1);
        let mut columns = match p.width.filter(|w| w.is_finite()) {
            None => (0..count).map(|i| singles(i).map(|c| c.2.measure(Proposal::new(p.width, None), cx).width).fold(0.0, f64::max)).collect(),
            Some(width) => {
                let mut limits = Vec::with_capacity(count);
                for i in 0..count {
                    let mut widest = |w: f64| singles(i).map(|c| c.2.measure(Proposal::new(w, None), cx).width).fold(0.0, f64::max);
                    limits.push((widest(0.0), widest(f64::INFINITY)));
                }
                let total = width - self.spacing.0 * count.saturating_sub(1) as f64;
                share(total, &limits, |i, w| singles(i).map(|c| c.2.measure(Proposal::new(w, None), cx).width).fold(0.0, f64::max))
            }
        };
        // What spans several columns widens all of them alike.
        for (row, child) in rows.iter().zip(&n.children) {
            let whole = [(0, count.max(1), child)];
            for &(start, span, c) in row.as_deref().unwrap_or(&whole) {
                if columns.is_empty() {
                    columns.push(0.0);
                }
                if span > 1 || row.is_none() {
                    let missing = c.measure(Proposal::new(p.width, None), cx).width - self.width_of(&columns, start, span);
                    if missing > 0.0 && missing.is_finite() {
                        columns[start..start + span].iter_mut().for_each(|w| *w += missing / span as f64);
                    }
                }
            }
        }
        let mut tall = |i: usize, height: Option<f64>| match &rows[i] {
            Some(cells) => {
                let heights = cells.iter().map(|&(start, span, c)| c.measure(Proposal::new(self.width_of(&columns, start, span), height), cx).height);
                heights.fold(0.0, f64::max)
            }
            None => n.children[i].measure(Proposal::new(self.width_of(&columns, 0, columns.len()), height), cx).height,
        };
        let heights = match p.height.filter(|h| h.is_finite()) {
            None => (0..rows.len()).map(|i| tall(i, None)).collect(),
            Some(height) => {
                let limits: Vec<_> = (0..rows.len()).map(|i| (tall(i, Some(0.0)), tall(i, Some(f64::INFINITY)))).collect();
                share(height - self.gaps(n).iter().sum::<f64>(), &limits, |i, h| tall(i, Some(h)))
            }
        };
        (columns, heights)
    }
}
impl Element for GridLayoutEl {
    fn rim(&self, n: &Node, top: bool) -> Rim {
        let row = if top { n.children.first() } else { n.children.last() };
        super::stacks::beside(row.into_iter(), top)
    }
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let (columns, rows) = self.solve(n, p, cx);
        let across = columns.iter().sum::<f64>() + self.spacing.0 * columns.len().saturating_sub(1) as f64;
        Size::new(across, rows.iter().chain(&self.gaps(n)).sum())
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let (columns, rows) = self.solve(n, p, cx);
        let mut starts = Vec::with_capacity(columns.len());
        let mut x = 0.0;
        for w in &columns {
            starts.push(x);
            x += w + self.spacing.0;
        }
        // The first cell that has an alignment for its column decides.
        let across: Vec<f64> = (0..columns.len())
            .map(|i| {
                let cells = n.children.iter().filter(|r| r.el.grid_row().is_some()).flat_map(Self::cells);
                let mut aligned = cells.filter(|c| c.0 == i).filter_map(|c| given::<HorizontalAlignment>(c.2, TypeId::of::<ColumnAlignment>()));
                aligned.next().map_or(self.alignment.0, |a| a.0)
            })
            .collect();
        let mut y = 0.0;
        let gaps = self.gaps(n).into_iter().chain([0.0]);
        for ((row, height), gap) in n.children.iter_mut().zip(rows).zip(gaps) {
            let area = Proposal::exact(Size::new(size.width, height));
            match row.el.grid_row() {
                Some(down) => {
                    let mut places = Vec::with_capacity(row.children.len());
                    for (start, span, c) in Self::cells(row) {
                        let cell = Size::new(self.width_of(&columns, start, span), height);
                        let q = Proposal::exact(cell);
                        let s = c.measure(q, cx);
                        let fallback = Alignment(across[start], down.unwrap_or(self.alignment.1));
                        let anchor = given::<Alignment>(c, TypeId::of::<CellAnchor>()).unwrap_or(fallback);
                        places.push((Point::new(starts[start], 0.0) + anchor.offset(cell, s).to_vec2(), q));
                    }
                    row.el.put_cells(places);
                    // Its cells may go elsewhere although its own size is the same.
                    row.forget_layout();
                    row.place(Point::new(0.0, y), area, cx);
                }
                None => {
                    let s = row.measure(area, cx);
                    row.place(Point::new((size.width - s.width) * self.alignment.0, y), area, cx);
                }
            }
            y += height + gap;
        }
    }
}

// Sizes that depend on what is around

/// How a view is sized by the window or the scroll view it is in.
pub(crate) struct RelativeFrame {
    pub axes: (bool, bool),
    pub alignment: Alignment,
    /// Of how many parts with how much space between them it takes how many.
    pub count: usize,
    pub span: usize,
    pub spacing: f64,
}
impl RelativeFrame {
    fn proposal(&self, p: Proposal, cx: &mut LayoutCx) -> Proposal {
        cx.container_matters = true;
        let part = |whole: f64| {
            let one = (whole - self.spacing * (self.count - 1) as f64) / self.count as f64;
            one * self.span as f64 + self.spacing * (self.span - 1) as f64
        };
        Proposal {
            width: if self.axes.0 { Some(part(cx.container.width)) } else { p.width },
            height: if self.axes.1 { Some(part(cx.container.height)) } else { p.height },
        }
    }
}
impl Element for RelativeFrame {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let q = self.proposal(p, cx);
        let s = n.children[0].measure(q, cx);
        Size::new(q.width.filter(|_| self.axes.0).unwrap_or(s.width), q.height.filter(|_| self.axes.1).unwrap_or(s.height))
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let q = self.proposal(p, cx);
        let s = n.children[0].measure(q, cx);
        n.children[0].place(self.alignment.offset(size, s), q, cx);
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// Content with a bar at one side that it scrolls under.
#[derive(Clone)]
pub(crate) struct SafeAreaInset<V, B> {
    pub content: V,
    pub bar: B,
    pub edge: Edge,
    /// Where a bar that is shorter than the side goes, as a share of it.
    pub alignment: f64,
    pub spacing: f64,
}
primitive!([V: View, B: View] SafeAreaInset<V, B>, |this, cx| {
    let mut kids = cx.collect("inset content", |cx| VStack(this.content).build(cx));
    kids.append(&mut cx.collect("inset bar", |cx| VStack(this.bar).build(cx)));
    cx.push(InsetAreaEl { edge: this.edge, alignment: this.alignment, spacing: this.spacing }, kids);
});
struct InsetAreaEl {
    edge: Edge,
    alignment: f64,
    spacing: f64,
}
impl InsetAreaEl {
    fn is_beside(&self) -> bool {
        Edge::HORIZONTAL.contains(self.edge)
    }
    /// How large the bar is, and what it leaves less of.
    fn bar(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> (Proposal, Size, Insets) {
        let q = if self.is_beside() { Proposal { width: None, ..p } } else { Proposal { height: None, ..p } };
        let s = n.children[1].measure(q, cx);
        (q, s, self.edge.insets(if self.is_beside() { s.width } else { s.height } + self.spacing))
    }
}
impl Element for InsetAreaEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let (_, _, taken) = self.bar(n, p, cx);
        n.children[0].measure(p.inset(taken), cx) + taken.size()
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        // Beside the content the bar is no longer than that.
        let (q, s, taken) = self.bar(n, Proposal { width: p.width.map(|_| size.width), height: p.height.map(|_| size.height) }, cx);
        let rest = (size.to_vec2() - s.to_vec2()) * self.alignment;
        let at = match self.edge {
            Edge::TOP => Point::new(rest.x, 0.0),
            Edge::BOTTOM => Point::new(rest.x, size.height - s.height),
            Edge::LEADING => Point::new(0.0, rest.y),
            _ => Point::new(size.width - s.width, rest.y),
        };
        n.children[1].place(at, q, cx);
        // The safe area ends at the bar, and what scrolls goes on under it.
        place_inside(&mut n.children[0], size, p, taken, cx);
    }
    fn first_baseline(&self, n: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        let (_, _, taken) = self.bar(n, Proposal::exact(size), cx);
        let s = n.children[0].measure(Proposal::exact(size).inset(taken), cx);
        taken.y0 + n.children[0].first_baseline(s, cx)
    }
}
/// Puts a view where some of the space at the edges is taken.
fn place_inside(content: &mut Node, size: Size, p: Proposal, taken: Insets, cx: &mut LayoutCx) {
    cx.reserve(size, taken, |cx| {
        let q = p.inset(taken);
        let (area, s) = ((size.to_vec2() - taken.size().to_vec2()).to_size(), content.measure(q, cx));
        content.place(Point::new(taken.x0, taken.y0) + Alignment::CENTER.offset(area, s).to_vec2(), q, cx);
    });
}

/// Space at the edges that belongs to the safe area: what scrolls goes on in it.
pub(crate) struct SafeAreaPadding(pub Insets);
impl Element for SafeAreaPadding {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        n.children[0].measure(p.inset(self.0), cx) + self.0.size()
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        place_inside(&mut n.children[0], size, p, self.0, cx);
    }
    fn first_baseline(&self, n: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        let s = n.children[0].measure(Proposal::exact(size).inset(self.0), cx);
        self.0.y0 + n.children[0].first_baseline(s, cx)
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// The size of a view, from which an alignment guide is computed.
#[derive(Clone, Copy, Debug)]
pub struct ViewDimensions {
    /// The width of the view.
    pub width: f64,
    /// The height of the view.
    pub height: f64,
}
/// Says where a view's guide for an alignment is.
pub(crate) struct GuideEl {
    pub horizontal: Option<HorizontalAlignment>,
    pub vertical: Option<VerticalAlignment>,
    pub value: Box<dyn Fn(ViewDimensions) -> f64>,
}
impl Element for GuideEl {
    fn guide(&self, horizontal: Option<HorizontalAlignment>, vertical: Option<VerticalAlignment>, size: Size) -> Option<f64> {
        let same = (horizontal.is_some() && horizontal == self.horizontal) || (vertical.is_some() && vertical == self.vertical);
        same.then(|| (self.value)(ViewDimensions { width: size.width, height: size.height }))
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
pub(crate) fn guided(content: impl View, el: GuideEl) -> impl View {
    content.element(el)
}
