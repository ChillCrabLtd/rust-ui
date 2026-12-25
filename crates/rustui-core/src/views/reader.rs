//! Views whose content depends on the space they get.

use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::view::{Dynamic, Never, View};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The space available to the content of a [`GeometryReader`].
#[derive(Clone, Copy, Debug)]
pub struct GeometryProxy {
    pub size: Size,
    /// How far system UI and bars intrude past the reader's edges.
    pub safe_area_insets: Insets,
}

type Builder = Box<dyn FnOnce(GeometryProxy, &mut BuildCx)>;

/// Builds its content from its own size, and takes all the space it is offered.
pub struct GeometryReader {
    build: Builder,
}
#[allow(non_snake_case)]
pub fn GeometryReader<V: View>(content: impl FnOnce(GeometryProxy) -> V + 'static) -> GeometryReader {
    GeometryReader { build: Box::new(move |g, cx| content(g).build(cx)) }
}
impl Dynamic for GeometryReader {}
impl View for GeometryReader {
    fn body(self) -> impl View {
        Never
    }
    fn build(self, cx: &mut BuildCx) {
        let env = cx.env.clone();
        cx.push(ReaderEl { build: RefCell::new(Some(self.build)), env }, vec![]);
    }
}
struct ReaderEl {
    /// Taken when the element is placed, which happens once per rebuild.
    build: RefCell<Option<Builder>>,
    env: Rc<Env>,
}
impl Element for ReaderEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        if let Some(build) = self.build.take() {
            let proxy = GeometryProxy { size, safe_area_insets: cx.overflow(size, Edge::ALL) };
            n.children = cx.build(n.id.child("reader"), &self.env, |cx| build(proxy, cx));
        }
        for c in &mut n.children {
            c.place(Point::ZERO, Proposal::exact(size), cx);
        }
    }
}

/// A vertical list of equally tall rows that only builds the visible ones.
///
/// Use it inside a [`ScrollView`](super::ScrollView) for very long content.
pub struct LazyVStack {
    count: usize,
    row_height: f64,
    row: RowBuilder,
}
type RowBuilder = Rc<dyn Fn(usize, &mut BuildCx)>;
#[allow(non_snake_case)]
pub fn LazyVStack<V: View>(count: usize, row_height: impl Into<f64>, row: impl Fn(usize) -> V + 'static) -> LazyVStack {
    LazyVStack { count, row_height: row_height.into(), row: Rc::new(move |i, cx| row(i).build(cx)) }
}
impl Dynamic for LazyVStack {}
impl View for LazyVStack {
    fn body(self) -> impl View {
        Never
    }
    fn build(self, cx: &mut BuildCx) {
        let env = cx.env.clone();
        let window = cx.local(LazyWindow::default);
        cx.push(LazyEl { view: self, env, window }, vec![]);
    }
}
#[derive(Default)]
struct LazyWindow {
    /// First row to build and how many, updated from what was last painted.
    first: Cell<usize>,
    len: Cell<usize>,
}
struct LazyEl {
    view: LazyVStack,
    env: Rc<Env>,
    window: Rc<LazyWindow>,
}
/// Rows are built in blocks, so most scrolling needs no rebuild.
const BLOCK: usize = 16;
impl Element for LazyEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        Size::new(p.or_default().width, self.view.count as f64 * self.view.row_height)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let first = self.window.first.get().min(self.view.count);
        let len = self.window.len.get().max((cx.full.height() / self.view.row_height).ceil() as usize + BLOCK);
        let last = (first + len).min(self.view.count);
        let row = self.view.row.clone();
        n.children.clear();
        for i in first..last {
            let id = n.id.child(i);
            for mut c in cx.build(id, &self.env, |cx| row(i, cx)) {
                let p = Proposal::new(size.width, self.view.row_height);
                let s = c.measure(p, cx);
                let y = i as f64 * self.view.row_height + (self.view.row_height - s.height) / 2.0;
                c.place(Point::new((size.width - s.width) / 2.0, y), p, cx);
                n.children.push(c);
            }
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let visible = cx.transform.inverse().transform_rect_bbox(cx.clip);
        let row = |y: f64| ((y / self.view.row_height).max(0.0) as usize).min(self.view.count);
        let first = row(visible.y0) / BLOCK * BLOCK;
        let first = first.saturating_sub(BLOCK);
        let len = (row(visible.y1) + 1 + BLOCK).next_multiple_of(BLOCK) - first;
        let changed = self.window.first.replace(first) != first;
        if (self.window.len.replace(len) < len) | changed {
            crate::state::invalidate();
        }
        n.paint_children(cx);
    }
    fn allows_transition(&self) -> bool {
        false
    }
}
