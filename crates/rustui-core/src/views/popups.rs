//! Panes of glass that open next to the view they belong to: menus, context
//! menus, popovers and confirmation dialogs.

use super::modifiers::ElementExt;
use super::presentation::{Presented, dialog};
use super::shapes::smooth_rect;
use super::*;
use crate::animation::Animation;
use crate::element::*;
use crate::env::{Dismiss, Rows};
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::scene::{DrawOp, GlassShape};
use crate::state::Binding;
use crate::style::*;
use crate::view::{AnyView, IntoLabel, View, component, primitive};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const CORNER: f64 = 34.0;
const MENU: f64 = 250.0;
/// Space kept between a pane and the edges of the screen.
const MARGIN: f64 = 16.0;
/// Height of the arrow that points at what a popover belongs to.
const ARROW: f64 = 13.0;
/// Space between a context menu and the view it belongs to.
const GAP: f64 = 19.5;
/// How much a view grows while its context menu is open.
const LIFTED: f64 = 1.15;
const OPEN: Animation = Animation::spring(0.38, 0.78);

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Grows out of its button and covers it.
    Menu,
    /// Next to a lifted view, over a dimmed screen.
    Context,
    /// Points at its view with an arrow.
    Popover,
}

/// What a pane knows about the view it opened from.
#[derive(Default)]
struct Source {
    state: Presented,
    /// Where the view is in the window.
    frame: Cell<Rect>,
    /// How the view was last drawn, for lifting it above the screen.
    drawing: RefCell<Vec<DrawOp>>,
}

/// Records where a view is and how it looks.
struct SourceEl {
    source: Rc<Source>,
    kind: Kind,
}
impl Element for SourceEl {
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        self.source.frame.set(cx.transform.transform_rect_bbox(cx.bounds()));
        let start = cx.scene.ops.len();
        n.paint_children(cx);
        // An open menu takes the place of its button.
        if self.kind != Kind::Popover && self.source.state.is_open() {
            *self.source.drawing.borrow_mut() = cx.scene.ops.split_off(start);
        }
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

fn build_popup(cx: &mut BuildCx, source: &Rc<Source>, open: Binding<bool>, kind: Kind, content: impl View) {
    if !source.state.sync(open.get(), OPEN) {
        return;
    }
    let closing = open.clone();
    let close: Rc<dyn Fn()> = Rc::new(move || closing.set(false));
    let mut env = cx.env.detached(Dismiss(Some(close.clone())));
    if kind != Kind::Popover {
        env.rows = Rows::Menu(close.clone());
    }
    let look = Look::new(Glass::REGULAR, cx.env.scheme);
    let look = if kind == Kind::Menu { look } else { Look { clarity: 0.0, ..look } };
    let outer = std::mem::replace(&mut cx.env, Rc::new(env));
    let content = VStack(content).spacing(0.0);
    let kids = cx.collect("popup", |cx| match kind {
        Kind::Popover => content.build(cx),
        _ => content.padding((Edge::VERTICAL, 10.0)).frame(Frame::new().width(MENU)).build(cx),
    });
    cx.env = outer;
    let el = PopupEl { source: source.clone(), close, kind, look, pane: Cell::new(Rect::ZERO), points_down: Cell::new(true) };
    cx.store.overlays.push(Node::new(cx.id.child("pane"), el, kids));
}

struct PopupEl {
    source: Rc<Source>,
    close: Rc<dyn Fn()>,
    kind: Kind,
    look: Look,
    pane: Cell<Rect>,
    /// Whether a popover is above its view.
    points_down: Cell<bool>,
}
impl PopupEl {
    /// The view's frame, as large as it is drawn.
    fn lifted(&self) -> Rect {
        let f = self.source.frame.get();
        if self.kind == Kind::Context { Rect::from_center_size(f.center(), f.size() * LIFTED) } else { f }
    }
}
impl Element for PopupEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let Some(c) = n.children.first_mut() else { return };
        let from = self.lifted();
        let (top, bottom) = (cx.safe.y0.max(MARGIN), cx.safe.y1.min(size.height - MARGIN));
        let p = Proposal::new(size.width - 2.0 * MARGIN, None);
        let s = c.measure(p, cx);
        let x = (from.center().x - s.width / 2.0).min(size.width - MARGIN - s.width).max(MARGIN);
        let away = if self.kind == Kind::Context { GAP } else { ARROW };
        let (above, below) = (from.y0 - away - s.height, from.y1 + away);
        let fits_above = above >= top;
        let y = match self.kind {
            Kind::Menu if from.y0 + s.height <= bottom => from.y0,
            Kind::Menu => from.y1 - s.height,
            // Prefers the side that hides less.
            _ if fits_above => above,
            _ => below,
        };
        self.points_down.set(fits_above);
        let y = y.min(bottom - s.height).max(top);
        self.pane.set(Rect::from_origin_size((x, y), s));
        c.place(Point::new(x, y), p, cx);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let p = self.source.state.step(cx);
        let shown = p.clamp(0.0, 1.0);
        let (from, pane) = (self.source.frame.get(), self.pane.get());
        if self.kind == Kind::Context {
            cx.fill_rect(cx.bounds(), [0.0, 0.0, 0.0, 0.2 * shown as f32]);
            let grow = 1.0 + (LIFTED - 1.0) * p;
            let c = from.center().to_vec2();
            let lift = Affine::translate(c) * Affine::scale(grow) * Affine::translate(-c);
            let shade = lift.transform_rect_bbox(from);
            cx.shadow(shade + Vec2::new(0.0, 6.0), 16.0, 40.0, [0.0, 0.0, 0.0, 0.22 * shown as f32]);
            let drawing = self.source.drawing.borrow();
            cx.scene.ops.extend(drawing.iter().map(|op| op.transformed(lift)));
        }
        // Glass flows out of the view it belongs to, and back into it.
        let tip = Point::new(from.center().x.clamp(pane.x0 + CORNER, (pane.x1 - CORNER).max(pane.x0 + CORNER)), 0.0);
        let start = match self.kind {
            Kind::Menu => from,
            _ if self.points_down.get() => Rect::from_center_size((tip.x, pane.y1), (24.0, 24.0)),
            _ => Rect::from_center_size((tip.x, pane.y0), (24.0, 24.0)),
        };
        let mix = |a: f64, b: f64| a + (b - a) * p;
        let r = Rect::new(mix(start.x0, pane.x0), mix(start.y0, pane.y0), mix(start.x1, pane.x1), mix(start.y1, pane.y1)).abs();
        let half = r.width().min(r.height()) / 2.0;
        // Small popovers have tighter corners.
        let corner = if self.kind == Kind::Popover { CORNER.min(pane.height() * 0.37) } else { CORNER };
        let radius = mix(start.height() / 2.0, corner).clamp(0.0, half);
        let fade = if self.kind == Kind::Menu { 1.0 } else { (shown * 3.0).min(1.0) };
        cx.push_opacity(fade);
        cx.shadow(r + Vec2::new(0.0, 6.0), radius, 44.0, [0.0, 0.0, 0.0, 0.1 * shown as f32]);
        let shape = |rect: Rect, radius: f64, transform: Affine| GlassShape {
            rect,
            radius,
            transform: cx.transform * transform,
            tint: [0.0; 4],
            glow: 0.0,
            glow_at: Point::ZERO,
        };
        let mut shapes = vec![shape(r, radius, Affine::IDENTITY)];
        if self.kind == Kind::Popover {
            // A square standing on its corner, half of it inside the pane.
            let y = if self.points_down.get() { r.y1 } else { r.y0 };
            let side = ARROW * std::f64::consts::SQRT_2 * shown;
            let turned = Affine::translate((tip.x, y)) * Affine::rotate(std::f64::consts::FRAC_PI_4);
            shapes.push(shape(Rect::from_center_size(Point::ZERO, (side, side)), 1.5, turned));
        }
        cx.push_glass(self.look, shapes, 5.0);
        // The content appears once there is room for it.
        let visible = ((shown - 0.35) / 0.5).clamp(0.0, 1.0);
        cx.push_clip(smooth_rect(r, [radius; 4]));
        cx.push_opacity(visible);
        let scale = (r.width() / pane.width().max(1.0)).clamp(0.3, 1.1);
        let (a, b) = (r.center().to_vec2(), pane.center().to_vec2());
        cx.with_transform(Affine::translate(a) * Affine::scale(scale) * Affine::translate(-b), |cx| n.paint_children(cx));
        cx.pop();
        cx.pop();
        cx.pop();
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        let (close, pane) = (self.close.clone(), self.pane.get());
        let tap = move |p: Point| {
            if !pane.contains(p) {
                close();
            }
        };
        Some(Gesture { tap: Some(Rc::new(tap)), tap_count: 1, ..Gesture::default() })
    }
    fn back(&self) -> Option<Rc<dyn Fn()>> {
        Some(self.close.clone())
    }
    fn allows_transition(&self) -> bool {
        false
    }
}

/// A button that opens a list of actions.
#[derive(Clone)]
pub struct Menu<L, C> {
    label: L,
    content: C,
}
/// Buttons in `content` become rows with their icons lined up.
#[allow(non_snake_case)]
pub fn Menu<C: View>(label: impl IntoLabel, content: C) -> Menu<impl View, C> {
    Menu { label: label.into_label(), content }
}
component!([L: View, C: View] Menu<L, C>, |this, cx| {
    let open = cx.scope("open", |cx| cx.state(false));
    let source: Rc<Source> = (*cx.local(|| Rc::new(Source::default()))).clone();
    build_popup(cx, &source, open.binding(), Kind::Menu, this.content);
    Button(this.label, move || open.set(true)).element(SourceEl { source, kind: Kind::Menu }).build(cx);
});

#[derive(Clone)]
pub(crate) struct Anchored<V, C> {
    content: V,
    popup: C,
    /// `None` opens on a long press.
    open: Option<Binding<bool>>,
}
component!([V: View, C: View] Anchored<V, C>, |this, cx| {
    let own = cx.scope("open", |cx| cx.state(false));
    let source: Rc<Source> = (*cx.local(|| Rc::new(Source::default()))).clone();
    let (open, kind) = match this.open {
        Some(b) => (b, Kind::Popover),
        None => (own.binding(), Kind::Context),
    };
    build_popup(cx, &source, open, kind, this.popup);
    let marked = this.content.element(SourceEl { source, kind });
    if kind == Kind::Context {
        let press = Gesture { long_press: Some((0.5, Rc::new(move || own.set(true)))), ..Gesture::default() };
        marked.element(super::modifiers::GestureEl(press)).build(cx);
    } else {
        marked.build(cx);
    }
});

pub(crate) fn context_menu(content: impl View, items: impl View) -> impl View {
    Anchored { content, popup: items, open: None }
}
pub(crate) fn popover(content: impl View, open: Binding<bool>, popup: impl View) -> impl View {
    Anchored { content, popup, open: Some(open) }
}
pub(crate) fn confirmation_dialog(
    content: impl View,
    title: LocalizedStringResource,
    open: Binding<bool>,
    actions: impl View,
    message: impl View,
) -> impl View {
    let popup = dialog(title, message, actions, true).frame(Frame::new().width(240));
    let closing = open.clone();
    let popup = RowsIn { content: popup, rows: Rows::Dialog(Rc::new(move || closing.set(false))) };
    Anchored { content, popup, open: Some(open) }
}

/// Decides how the buttons inside look.
#[derive(Clone)]
pub(crate) struct RowsIn<V> {
    pub content: V,
    pub rows: Rows,
}
primitive!([V: View] RowsIn<V>, |this, cx| {
    cx.with_env(|e| e.rows = this.rows, |cx| this.content.build(cx));
});

/// A button as a row of a menu or a dialog.
pub(crate) fn row(label: AnyView, rows: &Rows, pressed: bool, color: Color) -> AnyView {
    match rows {
        Rows::Dialog(_) => {
            let fill = Color::light_dark(Color::BLACK.opacity(0.135), Color::FILL);
            let fill = if pressed { fill.opacity(1.8) } else { fill };
            let label = label.font(Font::BODY.weight(FontWeight::MEDIUM)).foreground_style(color).line_limit(1);
            AnyView::new(label.frame(Frame::new().max_width(f64::INFINITY).height(48)).background(Capsule().fill(fill)))
        }
        _ => {
            let fill = if pressed { Color::FILL } else { Color::CLEAR };
            let label = label.font(Font::BODY).foreground_style(color).line_limit(1);
            let label = label.frame(Frame::new().max_width(f64::INFINITY).height(42).alignment(Alignment::LEADING)).padding((Edge::HORIZONTAL, 18.0));
            AnyView::new(label.background(Capsule().fill(fill)).padding((Edge::HORIZONTAL, 10.0)))
        }
    }
}
