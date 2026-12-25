//! A tab bar floating over the screens it switches between.

use super::*;
use crate::element::*;
use crate::geometry::*;
use crate::state::Binding;
use crate::style::*;
use crate::view::{View, primitive};
use std::cell::RefCell;
use std::rc::Rc;

const BAR: f64 = 62.0;
/// Space between the bar and the edges of the screen.
const MARGIN: f64 = 21.0;
/// Space between the bar's edge and the pill that marks the selection.
const RIM: f64 = 4.0;

/// Titles and icons collected from `.tab_item(..)`.
#[derive(Clone, Default)]
pub(crate) struct TabItems(pub Rc<RefCell<Vec<(String, String)>>>);

/// Switches between its children, each of which needs a `.tab_item(..)`.
///
/// Every tab keeps its state while another one is showing.
pub struct TabView<C> {
    content: C,
    selection: Option<Binding<usize>>,
}
#[allow(non_snake_case)]
pub fn TabView<C: View>(content: C) -> TabView<C> {
    TabView { content, selection: None }
}
impl<C> TabView<C> {
    /// Connects the index of the visible tab to a value.
    pub fn selection(mut self, selection: impl Into<Binding<usize>>) -> Self {
        self.selection = Some(selection.into());
        self
    }
}
primitive!([C: View] TabView<C>, |this, cx| {
    let own = cx.state(0usize);
    let selection = this.selection.unwrap_or_else(|| own.binding());
    let items = TabItems::default();
    let sink = items.clone();
    let mut kids = cx.with_env(
        |e| (e.tab_items, e.nav) = (Some(sink), None),
        |cx| cx.collect("tabs", |cx| this.content.build(cx)),
    );
    let count = kids.len();
    let selected = selection.get().min(count.saturating_sub(1));
    let slide = (*cx.local(|| Rc::new(Slide::default()))).clone();
    slide.rest_at(selected as f64);
    let tint = cx.env.tint;
    let mut items_of = |key: &str, selected: bool| {
        cx.collect(key, |cx| {
            for (i, (title, icon)) in items.0.borrow().iter().enumerate() {
                let (color, weight) = if selected { (tint, FontWeight::SEMIBOLD) } else { (Color::PRIMARY, FontWeight::MEDIUM) };
                let label = VStack((
                    Image::system(super::image::filled(icon)).font(Font::system(23.7)),
                    Text(title).font(Font::system(10).weight(weight)).line_limit(1),
                ))
                .spacing(1.0)
                .foreground_style(color);
                cx.scope(i, |cx| label.build(cx));
            }
        })
    };
    // Each item exists in both colours, and the bar fades between them.
    let mut labels = items_of("items", false);
    labels.append(&mut items_of("selected items", true));
    let scheme = cx.env.scheme;
    let bar = BarEl {
        choice: Choice::binding(count, selection),
        slide,
        look: Look::new(Glass::REGULAR, scheme),
        pill: Color::light_dark(Color::BLACK.opacity(0.08), Color::BLACK.opacity(0.42)).resolve(scheme),
    };
    kids.push(Node::new(cx.id.child("bar"), bar, labels));
    cx.push(TabEl { count, selected }, kids);
});

struct TabEl {
    /// Screens come first among the children, then the bar.
    count: usize,
    selected: usize,
}
impl Element for TabEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let around = cx.overflow(size, Edge::ALL);
        // The keyboard covers the bar rather than raising it.
        let covered = if around.y1 > 0.0 { cx.keyboard } else { 0.0 };
        let inset = around.y1 - covered;
        // Thin system bars fit beside the glass; tall ones need their own room.
        let margin = if inset > 40.0 { inset + 4.0 } else { MARGIN };
        let top = (size.height + around.y1 - margin - BAR).max(0.0);
        let Some((bar, screens)) = n.children.split_last_mut() else { return };
        // Screens draw under the bar, but keep what matters above it.
        let screen = Size::new(size.width, top.min(size.height));
        let safe = Rect { y1: cx.origin.y + screen.height, ..cx.safe };
        let keyboard = std::mem::replace(&mut cx.keyboard, top - screen.height);
        cx.with_safe(safe, |cx| {
            for c in screens {
                let p = Proposal::exact(screen);
                let s = c.measure(p, cx);
                c.place(Alignment::CENTER.offset(screen, s), p, cx);
            }
        });
        cx.keyboard = keyboard;
        let p = Proposal::new(size.width - 2.0 * MARGIN, BAR);
        let w = bar.measure(p, cx).width;
        bar.place(Point::new((size.width - w) / 2.0, top), p, cx);
    }
    fn child_visible(&self, _: &Node, index: usize) -> bool {
        index == self.selected || index == self.count
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn allows_transition(&self) -> bool {
        false
    }
}

/// Children: every item in its ordinary colour, then every item as selected.
struct BarEl {
    choice: Choice,
    slide: Rc<Slide>,
    look: Look,
    pill: [f32; 4],
}
impl BarEl {
    /// The distance between items, and the width of the pill.
    fn cells(&self, room: f64) -> (f64, f64) {
        let gaps = self.choice.count.saturating_sub(1) as f64;
        let (step, pill) = (86.0, 94.0);
        if step * gaps + pill + 2.0 * RIM < room {
            return (step, pill);
        }
        let pill = (room - 2.0 * RIM + 13.33 * gaps) / (gaps + 1.0);
        (pill - 13.33, pill)
    }
}
impl Element for BarEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let room = p.width.unwrap_or(360.0);
        let (step, pill) = self.cells(room);
        Size::new(step * self.choice.count.saturating_sub(1) as f64 + pill + 2.0 * RIM, BAR)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let (step, pill) = self.cells(size.width + 0.01);
        for (i, c) in n.children.iter_mut().enumerate() {
            let p = Proposal::new(pill - 8.0, BAR);
            let s = c.measure(p, cx);
            let middle = RIM + step * (i % self.choice.count) as f64 + pill / 2.0;
            c.place(Point::new(middle - s.width / 2.0, 10.0), p, cx);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (step, width) = self.cells(cx.size.width + 0.01);
        let (at, lift) = self.slide.step(cx);
        cx.glass(self.look, cx.bounds(), BAR / 2.0, None);
        let pill = Rect::from_origin_size((RIM + step * at, RIM), (width, BAR - 2.0 * RIM));
        marker(cx, pill, lift, self.pill);
        let (plain, selected) = n.children.split_at(self.choice.count.min(n.children.len()));
        for (i, (plain, selected)) in plain.iter().zip(selected).enumerate() {
            let near = (1.0 - (at - i as f64).abs()).clamp(0.0, 1.0);
            for (item, shown) in [(plain, 1.0 - near), (selected, near)] {
                if shown > 0.99 {
                    item.paint(cx);
                } else if shown > 0.01 {
                    cx.push_opacity(shown);
                    item.paint(cx);
                    cx.pop();
                }
            }
        }
        lens(cx, pill, lift, Vec2::new(7.0, 8.0));
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        let (step, pill) = self.cells(n.frame.width() + 0.01);
        Some(self.choice.gesture(&self.slide, move |x| (x - RIM - pill / 2.0) / step))
    }
    fn is_opaque(&self) -> bool {
        true
    }
}
