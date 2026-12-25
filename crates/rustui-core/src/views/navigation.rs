//! Hierarchical navigation with iOS's floating bar items, push animation and
//! edge swipe.

use super::*;
use crate::animation::Animation;
use crate::element::*;
use crate::env::Dismiss;
use crate::geometry::*;
use crate::scene::DrawOp;
use crate::state::{invalidate, request_repaint};
use crate::style::*;
use crate::view::{AnyView, IntoLabel, View, primitive};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Height of the bar; its items are shorter and sit at the top of it.
const BAR: f64 = 54.0;
const ITEM: f64 = 44.0;
const MARGIN: f64 = 16.0;
const LARGE: f64 = 52.0;
const PUSH: Animation = Animation::spring(0.42, 1.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleDisplayMode {
    Large,
    Inline,
}
impl TitleDisplayMode {
    pub const LARGE: Self = Self::Large;
    pub const INLINE: Self = Self::Inline;
}

/// What a page tells its navigation bar.
#[derive(Default)]
pub(crate) struct NavInfo {
    /// Height of the large title, which scrolling collapses.
    pub large: Cell<f64>,
    pub title: RefCell<String>,
    pub inline: Cell<bool>,
    pub toolbar: RefCell<Option<AnyView>>,
    /// Offset of the page's scroll view.
    pub scroll: Cell<f64>,
    /// What the page scrolls over.
    pub backdrop: Cell<[f32; 4]>,
}

#[derive(Clone)]
pub(crate) struct NavContext {
    pub info: Rc<NavInfo>,
    controller: Rc<Controller>,
}

struct Page {
    key: u64,
    build: Rc<dyn Fn() -> AnyView>,
}

struct Controller {
    pages: RefCell<Vec<Page>>,
    next_key: Cell<u64>,
    /// How far the top page has come in, from 0 to 1.
    progress: Cell<Tween>,
    popping: Cell<bool>,
}
impl Controller {
    fn push(&self, build: Rc<dyn Fn() -> AnyView>) {
        self.finish_pop();
        let key = self.next_key.replace(self.next_key.get() + 1);
        self.pages.borrow_mut().push(Page { key, build });
        let mut t = Tween::at(0.0);
        t.retarget(1.0, PUSH);
        self.progress.set(t);
        invalidate();
    }
    fn pop(&self) {
        if !self.pages.borrow().is_empty() && !self.popping.replace(true) {
            self.animate_to(0.0);
        }
    }
    fn animate_to(&self, target: f64) {
        let mut t = self.progress.get();
        t.retarget(target, PUSH);
        self.progress.set(t);
        request_repaint();
    }
    fn finish_pop(&self) {
        if self.popping.replace(false) {
            self.pages.borrow_mut().pop();
            self.progress.set(Tween::at(1.0));
            invalidate();
        }
    }
}

/// Shows a page and the pages pushed on top of it by [`NavigationLink`]s.
pub struct NavigationStack<C> {
    root: C,
}
#[allow(non_snake_case)]
pub fn NavigationStack<C: View>(root: C) -> NavigationStack<C> {
    NavigationStack { root }
}
primitive!([C: View] NavigationStack<C>, |this, cx| {
    let controller = cx.local(|| Rc::new(Controller {
        pages: RefCell::default(),
        next_key: Cell::new(1),
        progress: Cell::new(Tween::at(1.0)),
        popping: Cell::new(false),
    }));
    let controller: Rc<Controller> = (*controller).clone();
    let pushed: Vec<(u64, Rc<dyn Fn() -> AnyView>)> = controller.pages.borrow().iter().map(|p| (p.key, p.build.clone())).collect();
    let mut pages = Vec::with_capacity(pushed.len() + 1);
    cx.scope(("page", 0u64), |cx| pages.push(page(cx, &controller, this.root, false)));
    for (key, build) in pushed {
        cx.scope(("page", key), |cx| pages.push(page(cx, &controller, build(), true)));
    }
    cx.push(StackEl { controller }, pages);
});

/// Builds a page and its bar. `back` is true for pages that were pushed.
fn page(cx: &mut BuildCx, controller: &Rc<Controller>, content: impl View, back: bool) -> Node {
    let info: Rc<NavInfo> = (*cx.local(|| Rc::new(NavInfo::default()))).clone();
    info.title.take();
    info.toolbar.take();
    info.inline.set(false);
    info.scroll.set(0.0);
    let context = NavContext { info: info.clone(), controller: controller.clone() };
    let popper = controller.clone();
    let inside = context.clone();
    let dismiss = if back { Dismiss(Some(Rc::new(move || popper.pop()))) } else { cx.env.dismiss.clone() };
    let mut children = cx.with_env(|e| (e.nav, e.dismiss) = (Some(inside), dismiss), |cx| cx.collect("content", |cx| super::VStack(content).build(cx)));
    let title = info.title.borrow().clone();
    let large = !info.inline.get() && !title.is_empty();
    info.large.set(if large { LARGE } else { 0.0 });
    let mut part = |cx: &mut BuildCx, key: &str, v: AnyView| children.append(&mut cx.collect(key, |cx| v.build(cx)));
    let heading = |v: Text| AnyView::new(v.line_limit(1).foreground_style(Color::PRIMARY).allows_hit_testing(false));
    part(cx, "title", heading(Text(&title).font(Font::HEADLINE)));
    part(cx, "large", heading(Text(if large { title.as_str() } else { "" }).font(Font::LARGE_TITLE.bold())));
    let button = back.then(|| {
        let controller = controller.clone();
        let chevron = Image::system("chevron.left").font(Font::system(20).weight(FontWeight::MEDIUM)).foreground_style(Color::PRIMARY);
        let label = chevron.frame(Frame::new().width(ITEM).height(ITEM)).glass_effect(Glass::REGULAR.interactive(), Circle());
        Button(label, move || controller.pop()).button_style(ButtonStyle::custom(|c| c.label))
    });
    part(cx, "back", AnyView::new(ZStack(button)));
    let items = info.toolbar.take();
    let scheme = cx.env.scheme;
    let touch = (*cx.local(|| Rc::new(Touch::default()))).clone();
    let items = cx.with_env(
        |e| (e.nav, e.in_bar, e.stack, e.font) = (Some(context), true, Some(Axis::Horizontal), Font::BODY),
        |cx| cx.collect("toolbar", |cx| items.build(cx)),
    );
    let id = cx.id.child("toolbar");
    children.push(Node::new(id, ToolbarEl { look: Look::new(Glass::REGULAR, scheme), touch }, items));
    let backdrop = cx.env.backdrop.resolve(scheme);
    info.backdrop.set(backdrop);
    let el = PageEl { info, large, lead: if cx.env.in_sheet { MARGIN } else { 0.0 }, background: backdrop, bleed: Cell::new(Insets::ZERO) };
    cx.id = cx.id.child("el");
    Node::new(cx.id, el, children)
}

/// The items at the trailing end of a bar. Those next to each other share a
/// piece of glass, except the ones that bring their own.
struct ToolbarEl {
    look: Look,
    touch: Rc<Touch>,
}
impl ToolbarEl {
    /// Frames of the items and of the glass behind them.
    fn frames(&self, n: &Node, cx: &mut LayoutCx) -> (Vec<Rect>, Size) {
        let p = Proposal::new(None, ITEM);
        let mut x = 0.0;
        let mut out = Vec::with_capacity(n.children.len());
        for (i, c) in n.children.iter().enumerate() {
            let s = c.measure(p, cx);
            let own = c.wears_glass();
            // Icons sit closer to the rim than words do.
            let side = if own {
                0.0
            } else if s.width <= 30.0 {
                11.0
            } else {
                16.0
            };
            x += if i > 0 { 8.0 } else { 0.0 };
            let width = if own { s.width } else { (s.width + 2.0 * side).max(ITEM) };
            out.push(Rect::from_origin_size((x + (width - s.width) / 2.0, (ITEM - s.height) / 2.0), s));
            x += width;
        }
        (out, Size::new(x, ITEM))
    }
    /// Runs of items that share glass, as rectangles.
    fn platters(&self, n: &Node, width: f64) -> Vec<Rect> {
        let mut out: Vec<Rect> = Vec::new();
        let mut joined = false;
        for (i, c) in n.children.iter().enumerate() {
            if c.wears_glass() {
                joined = false;
                continue;
            }
            let middle = |a: &Node, b: &Node| (a.frame.x1 + b.frame.x0) / 2.0;
            let start = if i == 0 { 0.0 } else { middle(&n.children[i - 1], c) };
            let end = n.children.get(i + 1).map_or(width, |next| middle(c, next));
            match out.last_mut().filter(|_| joined) {
                Some(r) => r.x1 = end,
                None => out.push(Rect::new(start, 0.0, end, ITEM)),
            }
            joined = true;
        }
        out
    }
}
impl Element for ToolbarEl {
    fn measure(&self, n: &Node, _: Proposal, cx: &mut LayoutCx) -> Size {
        self.frames(n, cx).1
    }
    fn place(&self, n: &mut Node, _: Size, _: Proposal, cx: &mut LayoutCx) {
        let (frames, _) = self.frames(n, cx);
        for (c, f) in n.children.iter_mut().zip(frames) {
            c.place(f.origin(), Proposal::new(None, ITEM), cx);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let lift = self.touch.step(cx);
        for r in self.platters(n, cx.size.width) {
            let at = self.touch.location();
            cx.glass(self.look, r, ITEM / 2.0, r.contains(at).then_some((lift, at)));
        }
        n.paint_children(cx);
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        (!n.children.is_empty()).then(|| self.touch.gesture())
    }
}

/// Children: content, inline title, large title, back button, toolbar.
struct PageEl {
    info: Rc<NavInfo>,
    large: bool,
    /// Space above the bar's items.
    lead: f64,
    bleed: Cell<Insets>,
    background: [f32; 4],
}
impl Element for PageEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        self.bleed.set(cx.overflow(size, Edge::ALL));
        let top = self.lead;
        let bar = top + BAR + if self.large { LARGE } else { 0.0 };
        let [content, inline, large, back, toolbar] = &mut n.children[..] else { return };
        let safe = Rect { y0: cx.origin.y + bar, ..cx.safe };
        cx.with_safe(safe, |cx| {
            let area = Size::new(size.width, (size.height - bar).max(0.0));
            let p = Proposal::exact(area);
            let s = content.measure(p, cx);
            content.place(Alignment::CENTER.offset(area, s) + Vec2::new(0.0, bar), p, cx);
        });
        let p = Proposal::new(None, ITEM);
        let tools = toolbar.measure(p, cx);
        toolbar.place(Point::new(size.width - MARGIN - tools.width, top), p, cx);
        let button = back.measure(p, cx);
        back.place(Point::new(MARGIN, top), p, cx);
        // Centred, unless the items leave no room for that.
        let side = tools.width.max(button.width) + MARGIN + 8.0;
        let q = Proposal::new((size.width - 2.0 * side).max(size.width * 0.3), None);
        let s = inline.measure(q, cx);
        inline.place(Point::new((size.width - s.width) / 2.0, top + (ITEM - s.height) / 2.0), q, cx);
        let q = Proposal::new(size.width - 2.0 * MARGIN, None);
        let s = large.measure(q, cx);
        large.place(Point::new(MARGIN, top + BAR + (LARGE - s.height) / 2.0), q, cx);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let [content, inline, large, back, toolbar] = &n.children[..] else { return };
        let o = self.bleed.get();
        cx.fill_rect(Rect::new(-o.x0, -o.y0, cx.size.width + o.x1, cx.size.height + o.y1), self.background);
        content.paint(cx);
        let scroll = self.info.scroll.get();
        let room = if self.large { LARGE } else { 0.0 };
        // The small title takes over as the large one reaches the bar.
        let shown = if self.large { ((scroll - LARGE * 0.7) / (LARGE * 0.3)).clamp(0.0, 1.0) } else { 1.0 };
        let faded = |cx: &mut PaintCx, title: &Node, alpha: f64| match alpha {
            a if a >= 1.0 => title.paint(cx),
            a if a > 0.0 => {
                cx.push_opacity(a);
                title.paint(cx);
                cx.pop();
            }
            _ => {}
        };
        if self.large {
            cx.with_transform(Affine::translate((0.0, -scroll)), |cx| faded(cx, large, 1.0 - shown));
        }
        // Content under the bar blurs, once there is some.
        let covered = ((scroll - room) / 8.0).clamp(0.0, 1.0);
        if covered > 0.0 {
            let rect = Rect::new(-o.x0, -o.y0, cx.size.width + o.x1, self.lead + BAR);
            cx.push_opacity(covered);
            cx.scene.ops.push(DrawOp::ScrollEdge { rect, color: self.info.backdrop.get(), transform: cx.transform });
            cx.pop();
        }
        faded(cx, inline, shown);
        back.paint(cx);
        toolbar.paint(cx);
    }
    fn is_opaque(&self) -> bool {
        true
    }
}

struct StackEl {
    controller: Rc<Controller>,
}
impl Element for StackEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        n.children.iter_mut().for_each(|c| c.place(Point::ZERO, Proposal::exact(size), cx));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let Some((top, below)) = n.children.split_last() else { return };
        let (p, moving) = if below.is_empty() { (1.0, false) } else { self.controller.progress.get().value() };
        cx.animating |= moving;
        if p < 1.0
            && let Some(previous) = below.last()
        {
            let w = cx.size.width;
            cx.with_transform(Affine::translate((-0.3 * w * p, 0.0)), |cx| previous.paint(cx));
            let area = Rect::new(-0.0, -200.0, w, cx.size.height + 200.0);
            cx.fill_rect(area, [0.0, 0.0, 0.0, 0.1 * p as f32]);
            cx.with_transform(Affine::translate((w * (1.0 - p), 0.0)), |cx| {
                cx.shadow(Rect { x1: 40.0, ..area }, 0.0, 12.0, [0.0, 0.0, 0.0, 0.18 * p as f32]);
                top.paint(cx);
            });
        } else {
            top.paint(cx);
        }
        if self.controller.popping.get() && !moving && p == 0.0 {
            self.controller.finish_pop();
        }
    }
    fn child_visible(&self, n: &Node, index: usize) -> bool {
        index + 1 == n.children.len()
    }
    fn gesture(&self, n: &Node) -> Option<Gesture> {
        if n.children.len() < 2 {
            return None;
        }
        let width = n.frame.width();
        let (a, b) = (self.controller.clone(), self.controller.clone());
        Some(Gesture {
            drag: Some(Drag {
                axis: Some(Axis::Horizontal),
                min_distance: 8.0,
                leading_edge: Some(24.0),
                changed: Rc::new(move |v| {
                    a.progress.set(Tween::at(1.0 - (v.translation.x / width).clamp(0.0, 1.0)));
                    request_repaint();
                }),
                ended: Rc::new(move |v| {
                    // Judged by where the finger was heading, like iOS.
                    if v.translation.x + v.velocity.x * 0.15 > width / 2.0 { b.pop() } else { b.animate_to(1.0) }
                }),
            }),
            ..Gesture::default()
        })
    }
    fn back(&self) -> Option<Rc<dyn Fn()>> {
        let c = self.controller.clone();
        let pushed = !c.pages.borrow().is_empty();
        pushed.then(|| Rc::new(move || c.pop()) as Rc<dyn Fn()>)
    }
    fn allows_transition(&self) -> bool {
        false
    }
}

/// Pushes a page onto the enclosing [`NavigationStack`] when tapped.
pub struct NavigationLink<L> {
    label: L,
    destination: Rc<dyn Fn() -> AnyView>,
}
#[allow(non_snake_case)]
pub fn NavigationLink<V: View>(label: impl IntoLabel, destination: impl Fn() -> V + 'static) -> NavigationLink<impl View> {
    NavigationLink { label: label.into_label(), destination: Rc::new(move || AnyView::new(destination())) }
}
primitive!([L: View] NavigationLink<L>, |this, cx| {
    let controller = cx.env.nav.as_ref().map(|n| n.controller.clone());
    let destination = this.destination;
    let push = move || {
        if let Some(c) = &controller {
            c.push(destination.clone());
        }
    };
    if cx.env.in_list {
        let chevron = Image::system("chevron.right").font(Font::system(13).weight(FontWeight::SEMIBOLD)).foreground_style(Color::TERTIARY);
        Button(HStack((this.label, Spacer(), chevron)), push).button_style(ButtonStyle::Plain).build(cx);
    } else {
        Button(this.label, push).build(cx);
    }
});
