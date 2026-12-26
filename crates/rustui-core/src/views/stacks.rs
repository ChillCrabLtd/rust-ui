//! Stacks, grids and spacers, using SwiftUI's layout rules.

use crate::element::*;
use crate::geometry::*;
use crate::style::{Axis, Color};
use crate::view::{View, primitive};

pub(crate) const DEFAULT_SPACING: f64 = 8.0;

/// Arranges its children horizontally.
#[derive(Clone)]
pub struct HStack<C> {
    content: C,
    spacing: Option<f64>,
    alignment: VerticalAlignment,
}
/// Arranges its children vertically.
#[derive(Clone)]
pub struct VStack<C> {
    content: C,
    spacing: Option<f64>,
    alignment: HorizontalAlignment,
}
/// Overlays its children, the last one in front.
#[derive(Clone)]
pub struct ZStack<C> {
    content: C,
    alignment: Alignment,
}
/// In `ui!`: `HStack(alignment: .top, spacing: 8) { .. }`.
#[allow(non_snake_case)]
pub fn HStack<C: View>(content: C) -> HStack<C> {
    HStack { content, spacing: None, alignment: VerticalAlignment::Center }
}
/// In `ui!`: `VStack(alignment: .leading, spacing: 8) { .. }`.
#[allow(non_snake_case)]
pub fn VStack<C: View>(content: C) -> VStack<C> {
    VStack { content, spacing: None, alignment: HorizontalAlignment::CENTER }
}
/// In `ui!`: `ZStack(alignment: .bottom) { .. }`.
#[allow(non_snake_case)]
pub fn ZStack<C: View>(content: C) -> ZStack<C> {
    ZStack { content, alignment: Alignment::CENTER }
}
impl<C> HStack<C> {
    /// Space between the views. Without it, it depends on what they are.
    pub fn spacing(mut self, spacing: impl Into<f64>) -> Self {
        self.spacing = Some(spacing.into()).filter(|s| s.is_finite());
        self
    }
    /// Where views go that are smaller than others.
    pub fn alignment(mut self, alignment: VerticalAlignment) -> Self {
        self.alignment = alignment;
        self
    }
}
impl<C> VStack<C> {
    /// Space between the views. Without it, it depends on what they are.
    pub fn spacing(mut self, spacing: impl Into<f64>) -> Self {
        self.spacing = Some(spacing.into()).filter(|s| s.is_finite());
        self
    }
    /// Where views go that are smaller than others.
    pub fn alignment(mut self, alignment: HorizontalAlignment) -> Self {
        self.alignment = alignment;
        self
    }
}
impl<C> ZStack<C> {
    /// Where views go that are smaller than others.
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
    cx.push(StackEl { axis: Axis::Vertical, spacing: this.spacing, cross: Cross::Horizontal(this.alignment) }, kids);
});
primitive!([C: View] ZStack<C>, |this, cx| {
    let kids = cx.with_env(|e| e.stack = None, |cx| cx.collect("z", |cx| this.content.build(cx)));
    cx.push(ZStackEl { alignment: this.alignment }, kids);
});

/// The element of a leading-aligned [`VStack`], for nodes already built.
pub(crate) fn column() -> impl Element {
    column_of(HorizontalAlignment::LEADING, None)
}
pub(crate) fn column_of(alignment: HorizontalAlignment, spacing: Option<f64>) -> impl Element {
    StackEl { axis: Axis::Vertical, spacing, cross: Cross::Horizontal(alignment) }
}

macro_rules! stack_layout {
    ($(#[$doc:meta])* $name:ident, $alignment:ty, $center:expr, |$this:ident| $element:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy)]
        pub struct $name {
            spacing: Option<f64>,
            alignment: $alignment,
        }
        /// The layout with its usual spacing and alignment.
        #[allow(non_snake_case)]
        pub fn $name() -> $name {
            $name { spacing: None, alignment: $center }
        }
        impl $name {
            /// Space between the views. Without it, it depends on what they are.
            pub fn spacing(mut self, spacing: impl Into<f64>) -> Self {
                self.spacing = Some(spacing.into()).filter(|s| s.is_finite());
                self
            }
            /// Where views go that are smaller than others.
            pub fn alignment(mut self, alignment: $alignment) -> Self {
                self.alignment = alignment;
                self
            }
            pub(crate) fn element(self) -> std::rc::Rc<dyn Element> {
                let $this = self;
                std::rc::Rc::new($element)
            }
        }
    };
}
stack_layout!(
    /// An [`struct@HStack`] without content, for [`AnyLayout`](struct@super::AnyLayout).
    HStackLayout,
    VerticalAlignment,
    VerticalAlignment::Center,
    |this| StackEl { axis: Axis::Horizontal, spacing: this.spacing, cross: Cross::Vertical(this.alignment) }
);
stack_layout!(
    /// A [`struct@VStack`] without content, for [`AnyLayout`](struct@super::AnyLayout).
    VStackLayout,
    HorizontalAlignment,
    HorizontalAlignment::CENTER,
    |this| StackEl { axis: Axis::Vertical, spacing: this.spacing, cross: Cross::Horizontal(this.alignment) }
);
stack_layout!(
    /// A [`struct@ZStack`] without content, for [`AnyLayout`](struct@super::AnyLayout).
    ZStackLayout,
    Alignment,
    Alignment::CENTER,
    |this| ZStackEl { alignment: this.alignment }
);

#[derive(Clone, Copy)]
enum Cross {
    Horizontal(HorizontalAlignment),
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
        self.spacing.unwrap_or_else(|| match self.axis {
            // Spacers bring their own minimum length instead of default spacing.
            _ if a.el.is_spacer() || b.el.is_spacer() => 0.0,
            Axis::Horizontal => DEFAULT_SPACING,
            Axis::Vertical => a.rim(false).space_to(b.rim(true)),
        })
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

    /// How far each child is from the start of the stack across the axis, when
    /// they line up at more than a fraction of their size.
    fn guides(&self, n: &Node, proposals: &[Proposal], sizes: &[Size], cx: &mut LayoutCx) -> Option<Vec<f64>> {
        let (horizontal, vertical, fraction) = match self.cross {
            Cross::Horizontal(a) => (Some(a), None, a.0),
            Cross::Vertical(a) => {
                let fraction = match a {
                    VerticalAlignment::Top => 0.0,
                    VerticalAlignment::Center => 0.5,
                    _ => 1.0,
                };
                (None, Some(a), fraction)
            }
        };
        let baseline = matches!(vertical, Some(VerticalAlignment::FirstTextBaseline | VerticalAlignment::LastTextBaseline));
        let deep = horizontal.filter(|a| a.1.is_some());
        let own: Vec<Option<f64>> = (n.children.iter().zip(sizes).zip(proposals))
            .map(|((c, s), p)| deep.map_or_else(|| c.guide(horizontal, vertical, *s), |a| c.deep_guide(a, *s, *p, cx)))
            .collect();
        if !baseline && own.iter().all(Option::is_none) {
            return None;
        }
        let mut lines = Vec::with_capacity(sizes.len());
        for ((c, s), own) in n.children.iter().zip(sizes).zip(own) {
            lines.push(own.unwrap_or_else(|| match vertical {
                Some(VerticalAlignment::FirstTextBaseline) => c.first_baseline(*s, cx),
                Some(VerticalAlignment::LastTextBaseline) => c.last_baseline(*s, cx),
                _ => self.split(*s).1 * fraction,
            }));
        }
        let deepest = lines.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Some(lines.into_iter().map(|b| deepest - b).collect())
    }
}

impl Element for StackEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let proposals = self.distribute(n, p, cx);
        let sizes: Vec<Size> = n.children.iter().zip(&proposals).map(|(c, q)| c.measure(*q, cx)).collect();
        let gaps: f64 = n.children.windows(2).map(|w| self.gap(&w[0], &w[1])).sum();
        let main = sizes.iter().map(|s| self.split(*s).0).sum::<f64>() + gaps;
        let cross = match self.guides(n, &proposals, &sizes, cx) {
            Some(starts) => starts.iter().zip(&sizes).map(|(t, s)| t + self.split(*s).1).fold(0.0, f64::max),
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
        let starts = self.guides(n, &proposals, &sizes, cx);
        let gaps: Vec<f64> = n.children.windows(2).map(|w| self.gap(&w[0], &w[1])).chain([0.0]).collect();
        let mut at = 0.0;
        for (i, c) in n.children.iter_mut().enumerate() {
            let slack = self.split(size).1 - self.split(sizes[i]).1;
            let across = match (&starts, self.cross) {
                (Some(starts), _) => starts[i],
                (None, Cross::Horizontal(a)) => slack * a.0,
                (None, Cross::Vertical(VerticalAlignment::Top)) => 0.0,
                (None, Cross::Vertical(VerticalAlignment::Center)) => slack / 2.0,
                (None, Cross::Vertical(_)) => slack,
            };
            let origin = if self.axis == Axis::Horizontal { Point::new(at, across) } else { Point::new(across, at) };
            c.place(origin, proposals[i], cx);
            at += self.split(sizes[i]).0 + gaps[i];
        }
    }

    /// In the middle of those of its views, as in SwiftUI.
    fn deep_guide(&self, n: &Node, a: HorizontalAlignment, size: Size, p: Proposal, cx: &mut LayoutCx) -> Option<f64> {
        let proposals = self.distribute(n, p, cx);
        let sizes: Vec<Size> = n.children.iter().zip(&proposals).map(|(c, q)| c.measure(*q, cx)).collect();
        let starts = if self.axis == Axis::Vertical { self.guides(n, &proposals, &sizes, cx) } else { None };
        let (mut at, mut sum, mut count) = (0.0, 0.0, 0.0);
        for (i, c) in n.children.iter().enumerate() {
            let start = match (&starts, self.cross) {
                (Some(s), _) => s[i],
                (None, Cross::Horizontal(own)) => (size.width - sizes[i].width) * own.0,
                (None, Cross::Vertical(_)) => at,
            };
            if let Some(guide) = c.deep_guide(a, sizes[i], proposals[i], cx) {
                (sum, count) = (sum + start + guide, count + 1.0);
            }
            at += sizes[i].width + n.children.get(i + 1).map_or(0.0, |next| self.gap(c, next));
        }
        (count > 0.0).then_some(sum / count)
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
    fn rim(&self, n: &Node, top: bool) -> Rim {
        let views = || n.children.iter().filter(|c| !c.el.is_spacer());
        match (self.axis, top) {
            (Axis::Horizontal, _) => beside(views(), top),
            (_, true) => beside(views().take(1), top),
            (_, false) => beside(views().rev().take(1), top),
        }
    }
    fn takes_any_number(&self) -> bool {
        true
    }
}
/// The rim of views that are beside or in front of each other.
pub(crate) fn beside<'a>(views: impl Iterator<Item = &'a Node>, top: bool) -> Rim {
    views.map(|c| c.rim(top)).reduce(Rim::or).unwrap_or(Rim::PLAIN)
}

struct ZStackEl {
    alignment: Alignment,
}
impl Element for ZStackEl {
    fn rim(&self, n: &Node, top: bool) -> Rim {
        beside(n.children.iter(), top)
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        for c in &mut n.children {
            let s = c.measure(p, cx);
            c.place(self.alignment.offset(size, s), p, cx);
        }
    }
    fn takes_any_number(&self) -> bool {
        true
    }
}

/// Flexible space that expands along the axis of its stack.
#[derive(Clone)]
pub struct Spacer {
    min_length: f64,
}
/// In `ui!`: `Spacer()`, or `Spacer(minLength: 20)`.
#[allow(non_snake_case)]
pub fn Spacer() -> Spacer {
    Spacer { min_length: DEFAULT_SPACING }
}
impl Spacer {
    /// The least space that it leaves.
    pub fn min_length(mut self, length: impl Into<f64>) -> Self {
        self.min_length = crate::geometry::length(length).unwrap_or(0.0);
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
#[derive(Clone)]
pub struct Divider {}
/// See [`struct@Divider`].
#[allow(non_snake_case)]
pub fn Divider() -> Divider {
    Divider {}
}
primitive!([] Divider, |_this, cx| {
    if let crate::env::Rows::Menu(_) = cx.env.rows {
        return super::popups::MenuGap().build(cx);
    }
    let vertical = cx.env.stack == Some(Axis::Horizontal);
    // Darker than the lines of lists.
    let color = Color::light_dark(Color::hex(0x3C3C43).opacity(0.29), Color::hex(0x545458).opacity(0.6)).resolve(cx.env.look());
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
