//! Stacks, grids and spacers, using SwiftUI's layout rules.

use crate::element::*;
use crate::geometry::*;
use crate::style::{Axis, Color};
use crate::view::{View, primitive};

const DEFAULT_SPACING: f64 = 8.0;

/// Arranges its children horizontally.
pub struct HStack<C> {
    content: C,
    spacing: Option<f64>,
    alignment: VerticalAlignment,
}
/// Arranges its children vertically.
pub struct VStack<C> {
    content: C,
    spacing: Option<f64>,
    alignment: HorizontalAlignment,
}
/// Overlays its children, the last one in front.
pub struct ZStack<C> {
    content: C,
    alignment: Alignment,
}
#[allow(non_snake_case)]
pub fn HStack<C: View>(content: C) -> HStack<C> {
    HStack { content, spacing: None, alignment: VerticalAlignment::Center }
}
#[allow(non_snake_case)]
pub fn VStack<C: View>(content: C) -> VStack<C> {
    VStack { content, spacing: None, alignment: HorizontalAlignment::CENTER }
}
#[allow(non_snake_case)]
pub fn ZStack<C: View>(content: C) -> ZStack<C> {
    ZStack { content, alignment: Alignment::CENTER }
}
impl<C> HStack<C> {
    pub fn spacing(mut self, spacing: impl Into<f64>) -> Self {
        self.spacing = Some(spacing.into());
        self
    }
    pub fn alignment(mut self, alignment: VerticalAlignment) -> Self {
        self.alignment = alignment;
        self
    }
}
impl<C> VStack<C> {
    pub fn spacing(mut self, spacing: impl Into<f64>) -> Self {
        self.spacing = Some(spacing.into());
        self
    }
    pub fn alignment(mut self, alignment: HorizontalAlignment) -> Self {
        self.alignment = alignment;
        self
    }
}
impl<C> ZStack<C> {
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }
}
primitive!([C: View] HStack<C>, |this, cx| {
    let kids = cx.with_env(|e| e.stack = Some(Axis::Horizontal), |cx| cx.collect("h", |cx| this.content.build(cx)));
    cx.push(StackEl { axis: Axis::Horizontal, spacing: this.spacing, cross: Cross::Vertical(this.alignment) }, kids);
});
primitive!([C: View] VStack<C>, |this, cx| {
    let kids = cx.with_env(|e| e.stack = Some(Axis::Vertical), |cx| cx.collect("v", |cx| this.content.build(cx)));
    cx.push(StackEl { axis: Axis::Vertical, spacing: this.spacing, cross: Cross::Horizontal(this.alignment.0) }, kids);
});
primitive!([C: View] ZStack<C>, |this, cx| {
    let kids = cx.with_env(|e| e.stack = None, |cx| cx.collect("z", |cx| this.content.build(cx)));
    cx.push(ZStackEl { alignment: this.alignment }, kids);
});

/// The element of a leading-aligned [`VStack`], for nodes already built.
pub(crate) fn column() -> impl Element {
    StackEl { axis: Axis::Vertical, spacing: None, cross: Cross::Horizontal(HorizontalAlignment::LEADING.0) }
}

#[derive(Clone, Copy)]
enum Cross {
    Horizontal(f64),
    Vertical(VerticalAlignment),
}

struct StackEl {
    axis: Axis,
    spacing: Option<f64>,
    cross: Cross,
}

impl StackEl {
    fn split(&self, s: Size) -> (f64, f64) {
        match self.axis {
            Axis::Horizontal => (s.width, s.height),
            Axis::Vertical => (s.height, s.width),
        }
    }
    fn proposal(&self, main: Option<f64>, cross: Option<f64>) -> Proposal {
        match self.axis {
            Axis::Horizontal => Proposal { width: main, height: cross },
            Axis::Vertical => Proposal { width: cross, height: main },
        }
    }
    fn gap(&self, a: &Node, b: &Node) -> f64 {
        // Spacers bring their own minimum length instead of default spacing.
        self.spacing.unwrap_or(if a.el.is_spacer() || b.el.is_spacer() { 0.0 } else { DEFAULT_SPACING })
    }

    /// The proposal for each child. The least flexible children choose first,
    /// so what they leave is shared by the ones that can use it.
    fn distribute(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Vec<Proposal> {
        let (main, cross) = match self.axis {
            Axis::Horizontal => (p.width, p.height),
            Axis::Vertical => (p.height, p.width),
        };
        let Some(main) = main else { return vec![self.proposal(None, cross); n.children.len()] };
        let gaps: f64 = n.children.windows(2).map(|w| self.gap(&w[0], &w[1])).sum();
        let mut remaining = main - gaps;

        struct Item {
            index: usize,
            priority: f64,
            min: f64,
            flexibility: f64,
        }
        let mut items: Vec<Item> = Vec::with_capacity(n.children.len());
        for (index, c) in n.children.iter().enumerate() {
            let min = self.split(c.measure(self.proposal(Some(0.0), cross), cx)).0;
            let max = self.split(c.measure(self.proposal(Some(f64::INFINITY), cross), cx)).0;
            items.push(Item { index, priority: c.priority(), min, flexibility: max - min });
        }
        items.sort_by(|a, b| b.priority.total_cmp(&a.priority).then(a.flexibility.total_cmp(&b.flexibility)));

        let mut result = vec![p; n.children.len()];
        let mut reserved: f64 = items.iter().map(|i| i.min).sum();
        let mut i = 0;
        while i < items.len() {
            let end = i + items[i..].iter().take_while(|x| x.priority == items[i].priority).count();
            // Lower priorities keep only their minimum until this group is done.
            reserved -= items[i..end].iter().map(|x| x.min).sum::<f64>();
            for (k, item) in items[i..end].iter().enumerate() {
                let share = ((remaining - reserved) / (end - i - k) as f64).max(0.0);
                let q = self.proposal(Some(share), cross);
                remaining -= self.split(n.children[item.index].measure(q, cx)).0;
                result[item.index] = q;
            }
            i = end;
        }
        result
    }

    fn baseline_offsets(&self, n: &Node, sizes: &[Size], cx: &mut LayoutCx) -> Option<Vec<f64>> {
        if !matches!(self.cross, Cross::Vertical(VerticalAlignment::FirstTextBaseline)) {
            return None;
        }
        let lines: Vec<f64> = n.children.iter().zip(sizes).map(|(c, s)| c.first_baseline(*s, cx)).collect();
        let deepest = lines.iter().copied().fold(0.0, f64::max);
        Some(lines.into_iter().map(|b| deepest - b).collect())
    }
}

impl Element for StackEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let proposals = self.distribute(n, p, cx);
        let sizes: Vec<Size> = n.children.iter().zip(&proposals).map(|(c, q)| c.measure(*q, cx)).collect();
        let gaps: f64 = n.children.windows(2).map(|w| self.gap(&w[0], &w[1])).sum();
        let main = sizes.iter().map(|s| self.split(*s).0).sum::<f64>() + gaps;
        let cross = match self.baseline_offsets(n, &sizes, cx) {
            Some(tops) => tops.iter().zip(&sizes).map(|(t, s)| t + s.height).fold(0.0, f64::max),
            None => sizes.iter().map(|s| self.split(*s).1).fold(0.0, f64::max),
        };
        match self.axis {
            Axis::Horizontal => Size::new(main, cross),
            Axis::Vertical => Size::new(cross, main),
        }
    }

    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let proposals = self.distribute(n, p, cx);
        let sizes: Vec<Size> = n.children.iter().zip(&proposals).map(|(c, q)| c.measure(*q, cx)).collect();
        let tops = self.baseline_offsets(n, &sizes, cx);
        let gaps: Vec<f64> = n.children.windows(2).map(|w| self.gap(&w[0], &w[1])).chain([0.0]).collect();
        let mut at = 0.0;
        for (i, c) in n.children.iter_mut().enumerate() {
            let origin = match self.cross {
                Cross::Horizontal(f) => Point::new((size.width - sizes[i].width) * f, at),
                Cross::Vertical(a) => Point::new(
                    at,
                    match a {
                        VerticalAlignment::Top => 0.0,
                        VerticalAlignment::Center => (size.height - sizes[i].height) / 2.0,
                        VerticalAlignment::Bottom => size.height - sizes[i].height,
                        VerticalAlignment::FirstTextBaseline => tops.as_ref().map_or(0.0, |t| t[i]),
                    },
                ),
            };
            c.place(origin, proposals[i], cx);
            at += self.split(sizes[i]).0 + gaps[i];
        }
    }

    fn first_baseline(&self, n: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        let proposals = self.distribute(n, Proposal::exact(size), cx);
        let Some((c, q)) = n.children.iter().zip(&proposals).next() else { return size.height };
        let s = c.measure(*q, cx);
        let top = match self.axis {
            Axis::Horizontal => (size.height - s.height) / 2.0,
            Axis::Vertical => 0.0,
        };
        top + c.first_baseline(s, cx)
    }
}

struct ZStackEl {
    alignment: Alignment,
}
impl Element for ZStackEl {
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        for c in &mut n.children {
            let s = c.measure(p, cx);
            c.place(self.alignment.offset(size, s), p, cx);
        }
    }
}

/// Flexible space that expands along the axis of its stack.
pub struct Spacer {
    min_length: f64,
}
#[allow(non_snake_case)]
pub fn Spacer() -> Spacer {
    Spacer { min_length: DEFAULT_SPACING }
}
impl Spacer {
    pub fn min_length(mut self, length: impl Into<f64>) -> Self {
        self.min_length = length.into();
        self
    }
}
primitive!([] Spacer, |this, cx| {
    let axis = cx.env.stack;
    cx.push(SpacerEl { axis, min: this.min_length }, vec![]);
});
struct SpacerEl {
    axis: Option<Axis>,
    min: f64,
}
impl Element for SpacerEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let along = |v: Option<f64>| v.unwrap_or(self.min).max(self.min);
        match self.axis {
            Some(Axis::Horizontal) => Size::new(along(p.width), 0.0),
            Some(Axis::Vertical) => Size::new(0.0, along(p.height)),
            None => Size::new(along(p.width), along(p.height)),
        }
    }
    fn is_spacer(&self) -> bool {
        true
    }
    /// Spacers only get what nothing else in the stack wants.
    fn priority(&self) -> Option<f64> {
        Some(f64::NEG_INFINITY)
    }
}

/// A hairline that separates content.
pub struct Divider {}
#[allow(non_snake_case)]
pub fn Divider() -> Divider {
    Divider {}
}
primitive!([] Divider, |_this, cx| {
    if let crate::env::Rows::Menu(_) = cx.env.rows {
        use super::{Shape, ViewExt};
        let line = super::Rectangle().fill(Color::SEPARATOR).frame(super::Frame::new().height(1)).padding((Edge::HORIZONTAL, 24.0));
        return line.frame(super::Frame::new().height(22)).build(cx);
    }
    let vertical = cx.env.stack == Some(Axis::Horizontal);
    let color = Color::SEPARATOR.resolve(cx.env.scheme);
    cx.push(DividerEl { vertical, color }, vec![]);
});
pub(crate) const HAIRLINE: f64 = 1.0 / 3.0;
struct DividerEl {
    vertical: bool,
    color: [f32; 4],
}
impl Element for DividerEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let s = p.or_default();
        if self.vertical { Size::new(HAIRLINE, s.height) } else { Size::new(s.width, HAIRLINE) }
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        cx.fill_rect(cx.bounds(), self.color);
    }
}

/// How a grid column gets its width.
#[derive(Clone, Copy, Debug)]
pub enum GridItem {
    Fixed(f64),
    Flexible,
    /// As many columns as fit, each at least this wide.
    Adaptive(f64),
}

/// A grid that fills its rows from left to right.
pub struct LazyVGrid<C> {
    columns: Vec<GridItem>,
    content: C,
    spacing: f64,
}
#[allow(non_snake_case)]
pub fn LazyVGrid<C: View>(columns: impl Into<Vec<GridItem>>, content: C) -> LazyVGrid<C> {
    LazyVGrid { columns: columns.into(), content, spacing: DEFAULT_SPACING }
}
impl<C> LazyVGrid<C> {
    pub fn spacing(mut self, spacing: impl Into<f64>) -> Self {
        self.spacing = spacing.into();
        self
    }
}
primitive!([C: View] LazyVGrid<C>, |this, cx| {
    let kids = cx.with_env(|e| e.stack = None, |cx| cx.collect("g", |cx| this.content.build(cx)));
    cx.push(GridEl { columns: this.columns, spacing: this.spacing }, kids);
});
struct GridEl {
    columns: Vec<GridItem>,
    spacing: f64,
}
impl GridEl {
    fn widths(&self, total: f64) -> Vec<f64> {
        let fixed: f64 = self.columns.iter().map(|c| if let GridItem::Fixed(w) = c { *w } else { 0.0 }).sum();
        let flexible = self.columns.iter().filter(|c| !matches!(c, GridItem::Fixed(_))).count();
        let gaps = self.spacing * self.columns.len().saturating_sub(1) as f64;
        let share = ((total - fixed - gaps) / flexible.max(1) as f64).max(0.0);
        let mut out = Vec::new();
        for c in &self.columns {
            match *c {
                GridItem::Fixed(w) => out.push(w),
                GridItem::Flexible => out.push(share),
                GridItem::Adaptive(min) => {
                    let count = ((share + self.spacing) / (min.max(1.0) + self.spacing)).floor().max(1.0);
                    let w = (share - self.spacing * (count - 1.0)) / count;
                    out.extend(std::iter::repeat_n(w, count as usize));
                }
            }
        }
        out
    }
    /// Child frames and the total height.
    fn frames(&self, n: &Node, width: f64, cx: &mut LayoutCx) -> (Vec<Rect>, f64) {
        let widths = self.widths(width);
        let mut frames = Vec::with_capacity(n.children.len());
        let mut y = 0.0;
        for row in n.children.chunks(widths.len().max(1)) {
            let sizes: Vec<Size> = row.iter().zip(&widths).map(|(c, w)| c.measure(Proposal::new(*w, None), cx)).collect();
            let height = sizes.iter().map(|s| s.height).fold(0.0, f64::max);
            let mut x = 0.0;
            for (s, w) in sizes.iter().zip(&widths) {
                let at = Point::new(x + (w - s.width) / 2.0, y + (height - s.height) / 2.0);
                frames.push(Rect::from_origin_size(at, Size::new(*w, s.height)));
                x += w + self.spacing;
            }
            y += height + self.spacing;
        }
        (frames, (y - self.spacing).max(0.0))
    }
}
impl Element for GridEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let width = p.or_default().width;
        let width = if width.is_finite() { width } else { 0.0 };
        Size::new(p.or_default().width, self.frames(n, width, cx).1)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let (frames, _) = self.frames(n, size.width, cx);
        for (c, f) in n.children.iter_mut().zip(frames) {
            c.place(f.origin(), Proposal::new(f.width(), None), cx);
        }
    }
}
