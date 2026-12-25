//! Panes of glass that open next to the view they belong to: menus, context
//! menus, popovers and confirmation dialogs.

use super::modifiers::{ElementExt, directed};
use super::presentation::{Presented, dialog};
use super::shapes::smooth_rect;
use super::*;
use crate::accessibility::{AccessCx, AccessibilityTraits, ContainerKind};
use crate::animation::Animation;
use crate::element::*;
use crate::env::{Dismiss, Env, Rows};
use crate::geometry::*;
use crate::resource::{Locale, LocalizedStringResource, spoken};
use crate::scene::{DrawOp, GlassShape};
use crate::state::Binding;
use crate::style::*;
use crate::view::{AnyView, IntoLabel, View, component, primitive};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

const CORNER: f64 = 34.0;
const MENU: f64 = 250.0;
/// Space kept between a pane and the edges of the screen.
const MARGIN: f64 = 16.0;
/// Height of the arrow that points at what a popover belongs to.
const ARROW: f64 = 13.0;
/// Space between a context menu and the view it belongs to.
const GAP: f64 = 19.5;
/// Space between a view and a pane without an arrow.
const PANE_GAP: f64 = 9.0;
/// How much a view grows while its context menu is open.
const LIFTED: f64 = 1.15;
const OPEN: Animation = Animation::spring(0.38, 0.78);
/// Without growing out of anything, for those who want less motion.
const FADE: Animation = Animation::ease_out(0.3);

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Grows out of its button and covers it.
    Menu,
    /// Next to a lifted view, over a dimmed screen.
    Context,
    /// Points at its view with an arrow.
    Popover,
    /// Below its view, without an arrow.
    Pane,
    /// In front of the menu it belongs to, with its title where its row was.
    Submenu,
}

/// What a pane knows about the view it opened from.
#[derive(Default)]
struct Source {
    state: Presented,
    /// Where the view is in the window.
    frame: Cell<Rect>,
    /// How the view was last drawn, for lifting it above the screen.
    drawing: RefCell<Vec<DrawOp>>,
    menu: Rc<MenuPane>,
}

/// What the rows of a menu know about it.
#[derive(Default)]
pub struct MenuPane {
    close: RefCell<Option<Rc<dyn Fn()>>>,
    /// Some rows can have a checkmark, which leaves room for it on all.
    has_marks: Cell<bool>,
    /// The submenu in front of it.
    child: RefCell<Weak<Source>>,
    frame: Cell<Rect>,
}
impl MenuPane {
    pub(crate) fn close(&self) {
        let close = self.close.borrow().clone();
        close.into_iter().for_each(|f| f());
    }
    /// How far a submenu has taken over.
    fn covered(&self) -> f64 {
        self.child.borrow().upgrade().map_or(0.0, |c| c.state.progress().clamp(0.0, 1.0))
    }
}

/// Records where a view is and how it looks.
struct SourceEl {
    source: Rc<Source>,
    kind: Kind,
}
impl Element for SourceEl {
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        if self.kind == Kind::Submenu {
            // Its row moves back with the menu while it is open.
            if !self.source.state.is_open() {
                self.source.frame.set(cx.transform.transform_rect_bbox(cx.bounds()));
            }
            return n.paint_children(cx);
        }
        self.source.frame.set(cx.transform.transform_rect_bbox(cx.bounds()));
        let start = cx.scene.ops.len();
        n.paint_children(cx);
        // An open menu takes the place of its button.
        if matches!(self.kind, Kind::Menu | Kind::Context) && self.source.state.is_open() {
            *self.source.drawing.borrow_mut() = cx.scene.ops.split_off(start);
        }
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

fn build_popup(cx: &mut BuildCx, source: &Rc<Source>, open: Binding<bool>, kind: Kind, content: impl View) {
    let still = cx.env.settings.reduce_motion;
    if !source.state.sync(open.get(), if still { FADE } else { OPEN }) {
        return;
    }
    let closing = open.clone();
    let close: Rc<dyn Fn()> = Rc::new(move || closing.set(false));
    let mut env = cx.env.detached(Dismiss(Some(close.clone())));
    let parent = match &cx.env.rows {
        Rows::Menu(parent) if kind == Kind::Submenu => Some(parent.clone()),
        _ => None,
    };
    if !matches!(kind, Kind::Popover | Kind::Pane) {
        let (own, outer) = (close.clone(), parent.clone());
        // Choosing something closes the menus behind it as well.
        source.menu.close.replace(Some(Rc::new(move || {
            own();
            outer.iter().for_each(|p| p.close());
        })));
        env.rows = Rows::Menu(source.menu.clone());
    }
    if let Some(parent) = &parent {
        parent.child.replace(Rc::downgrade(source));
    }
    let look = Look::new(Glass::REGULAR, cx.env.look());
    let look = if matches!(kind, Kind::Menu | Kind::Submenu) { look } else { Look { clarity: 0.0, ..look } };
    let outer = std::mem::replace(&mut cx.env, Rc::new(env));
    // Larger text needs more room, as far as there is some.
    let large = cx.env.settings.dynamic_type_size.is_accessibility_size();
    let kids = cx.collect("popup", |cx| match kind {
        Kind::Popover | Kind::Pane => VStack(content).spacing(0.0).build(cx),
        _ if large => ScrollView(MenuColumn(content).padding((Edge::VERTICAL, 10.0))).frame(Frame::new().max_width(MENU + 100.0)).build(cx),
        _ => MenuColumn(content).padding((Edge::VERTICAL, 10.0)).frame(Frame::new().width(MENU)).build(cx),
    });
    cx.env = outer;
    let (pane, points_down, locale) = (Cell::new(Rect::ZERO), Cell::new(true), cx.env.locale.clone());
    let el = PopupEl { source: source.clone(), close, parent, kind, look, pane, points_down, locale };
    let pane = Node::new(cx.id.child("pane"), el, directed(cx, kids));
    cx.store.overlays.push(pane);
}

struct PopupEl {
    source: Rc<Source>,
    close: Rc<dyn Fn()>,
    parent: Option<Rc<MenuPane>>,
    kind: Kind,
    look: Look,
    pane: Cell<Rect>,
    /// Whether a popover is above its view.
    points_down: Cell<bool>,
    locale: Locale,
}
impl PopupEl {
    /// The view's frame, as large as it is drawn.
    fn lifted(&self) -> Rect {
        let f = self.source.frame.get();
        if self.kind == Kind::Context { Rect::from_center_size(f.center(), f.size() * LIFTED) } else { f }
    }
}
impl Element for PopupEl {
    fn mirrors(&self) -> bool {
        false
    }
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let Some(c) = n.children.first_mut() else { return };
        let from = self.lifted();
        let (top, bottom) = (cx.safe.y0.max(MARGIN), cx.safe.y1.min(size.height - MARGIN));
        let p = Proposal::new(size.width - 2.0 * MARGIN, None);
        let s = c.measure(p, cx);
        // What is taller than the screen scrolls.
        let p = if s.height > bottom - top { Proposal::new(p.width, bottom - top) } else { p };
        let s = c.measure(p, cx);
        // Next to an edge of the screen it lines up with its view.
        let (left, right) = (from.x0.clamp(MARGIN, 3.0 * MARGIN), from.x1.clamp(size.width - 3.0 * MARGIN, size.width - MARGIN));
        let x = (from.center().x - s.width / 2.0).min(right - s.width).max(left);
        let away = match self.kind {
            Kind::Context => GAP,
            Kind::Pane => PANE_GAP,
            _ => ARROW,
        };
        let (above, below) = (from.y0 - away - s.height, from.y1 + away);
        let fits_above = if self.kind == Kind::Pane { below + s.height > bottom && above >= top } else { above >= top };
        let y = match self.kind {
            // The rows of a menu start 10 points below its edge.
            Kind::Submenu => from.center().y - ROW / 2.0 - 10.0,
            Kind::Menu if from.y0 + s.height <= bottom => from.y0,
            Kind::Menu => from.y1 - s.height,
            // Prefers the side that hides less.
            _ if fits_above => above,
            _ => below,
        };
        self.points_down.set(fits_above);
        let y = y.min(bottom - s.height).max(top);
        let x = self.parent.as_ref().map_or(x, |p| p.frame.get().x0);
        self.pane.set(Rect::from_origin_size((x, y), s));
        self.source.menu.frame.set(self.pane.get());
        c.place(Point::new(x, y), p, cx);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let p = self.source.state.step(cx);
        let shown = p.clamp(0.0, 1.0);
        let p = if self.look.still { 1.0 } else { p };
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
            Kind::Menu | Kind::Submenu => from,
            _ if self.points_down.get() => Rect::from_center_size((tip.x, pane.y1), (24.0, 24.0)),
            _ => Rect::from_center_size((tip.x, pane.y0), (24.0, 24.0)),
        };
        let mix = |a: f64, b: f64| a + (b - a) * p;
        let r = Rect::new(mix(start.x0, pane.x0), mix(start.y0, pane.y0), mix(start.x1, pane.x1), mix(start.y1, pane.y1)).abs();
        let half = r.width().min(r.height()) / 2.0;
        // Small popovers have tighter corners.
        let corner = if self.kind == Kind::Popover { CORNER.min(pane.height() * 0.37) } else { CORNER };
        let radius = mix(start.height() / 2.0, corner).clamp(0.0, half);
        let fade = if self.look.still {
            shown
        } else if self.kind == Kind::Menu {
            1.0
        } else {
            (shown * 3.0).min(1.0)
        };
        // A menu steps back behind its submenu.
        let covered = self.source.menu.covered();
        let top = Vec2::new(r.center().x, r.y0);
        let outer = cx.transform;
        cx.transform *= Affine::translate(top) * Affine::scale(1.0 - 0.03 * covered) * Affine::translate(-top);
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
        let visible = if self.look.still { 1.0 } else { ((shown - 0.35) / 0.5).clamp(0.0, 1.0) };
        let visible = visible * (1.0 - 0.5 * covered);
        cx.push_clip(smooth_rect(r, [radius; 4]));
        cx.push_opacity(visible);
        let scale = (r.width() / pane.width().max(1.0)).clamp(0.3, 1.1);
        let (a, b) = (r.center().to_vec2(), pane.center().to_vec2());
        cx.with_transform(Affine::translate(a) * Affine::scale(scale) * Affine::translate(-b), |cx| n.paint_children(cx));
        cx.pop();
        cx.pop();
        cx.pop();
        cx.transform = outer;
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        if !self.source.state.is_shown() {
            return;
        }
        cx.screen(("popup", n.id));
        cx.container(n, ContainerKind::Modal, |cx| {
            n.access_children(cx);
            // All of the screen but the pane, of which it is the larger half.
            let (pane, window) = (self.pane.get(), Rect::from_origin_size(Point::ZERO, cx.size));
            let above = pane.y0 > window.y1 - pane.y1;
            let area = if above { Rect { y1: pane.y0, ..window } } else { Rect { y0: pane.y1, ..window } };
            super::accessibility::dismiss_region(n, area, &self.locale, self.close.clone(), cx);
        });
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn presence(&self) -> f64 {
        // Controls stay as they are behind a menu.
        if self.kind == Kind::Popover { self.source.state.progress() } else { 0.0 }
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        let (close, pane, parent) = (self.close.clone(), self.pane.get(), self.parent.clone());
        let tap = move |p: Point| {
            if !pane.contains(p) {
                close();
                // Beside the menu behind it, that one closes too.
                parent.iter().filter(|m| !m.frame.get().contains(p)).for_each(|m| m.close());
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
    if let Rows::Menu(_) = &cx.env.rows {
        let arrow = |name: &'static str| Image::system(name).font(Font::FOOTNOTE.weight(FontWeight::SEMIBOLD));
        let title = HStack((this.label.clone().bold_title(), Spacer(), arrow("chevron.down")));
        let content = (Button(title, move || open.set(false)).stays_open(), Divider(), this.content);
        build_popup(cx, &source, open.binding(), Kind::Submenu, content);
        let row = HStack((this.label, Spacer(), arrow("chevron.forward")));
        return Button(row, move || open.set(true)).stays_open().element(SourceEl { source, kind: Kind::Submenu }).build(cx);
    }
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
        let name = spoken("Show context menu", &cx.env.locale, &[]);
        marked.element(super::modifiers::GestureEl(press)).accessibility_action_named(name, move || own.set(true)).build(cx);
    } else {
        marked.build(cx);
    }
});

/// Shows `content` on glass next to a control, which stays as it is.
pub(crate) fn pane(control: impl View, open: Binding<bool>, content: impl View) -> impl View {
    Paned { control, open, content }
}
#[derive(Clone)]
struct Paned<V, C> {
    control: V,
    open: Binding<bool>,
    content: C,
}
component!([V: View, C: View] Paned<V, C>, |this, cx| {
    let source: Rc<Source> = (*cx.local(|| Rc::new(Source::default()))).clone();
    build_popup(cx, &source, this.open, Kind::Pane, this.content);
    this.control.element(SourceEl { source, kind: Kind::Pane }).build(cx);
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

trait BoldTitle: View {
    fn bold_title(self) -> impl View {
        self.font_weight(FontWeight::SEMIBOLD)
    }
}
impl<V: View> BoldTitle for V {}

/// Height of a row in a menu.
const ROW: f64 = 42.0;
/// Room for checkmarks in front of rows.
const MARKS: f64 = 16.0;

/// The rows of a menu, with lines between groups but not at the ends.
#[derive(Clone)]
struct MenuColumn<C>(C);
primitive!([C: View] MenuColumn<C>, |this, cx| {
    let kids = cx.with_env(|e| e.stack = Some(Axis::Vertical), |cx| cx.collect("rows", |cx| this.0.build(cx)));
    cx.push(ColumnEl, kids);
});
struct ColumnEl;
impl ColumnEl {
    /// Whether each child is shown.
    fn shown(n: &Node) -> Vec<bool> {
        let gap = |c: &Node| c.el.is_menu_gap();
        let last = n.children.iter().rposition(|c| !gap(c)).unwrap_or(0);
        let mut open = false;
        let show = |(i, c): (usize, &Node)| {
            let shows = !gap(c) || (open && i < last);
            open = !gap(c);
            shows
        };
        n.children.iter().enumerate().map(show).collect()
    }
}
impl Element for ColumnEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let q = Proposal::new(p.width, None);
        let heights = n.children.iter().zip(Self::shown(n)).map(|(c, on)| if on { c.measure(q, cx).height } else { 0.0 });
        Size::new(p.width.unwrap_or(MENU), heights.sum())
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let (q, mut y) = (Proposal::new(size.width, None), 0.0);
        for (c, on) in Self::shown(n).into_iter().enumerate() {
            let c = &mut n.children[c];
            c.place(Point::new(0.0, y), q, cx);
            y += if on { c.frame.height() } else { 0.0 };
        }
    }
    fn child_visible(&self, n: &Node, index: usize) -> bool {
        Self::shown(n)[index]
    }
    fn takes_any_number(&self) -> bool {
        true
    }
}
/// A line between groups of a menu.
#[derive(Clone)]
pub(crate) struct MenuGap();
primitive!([] MenuGap, |_this, cx| {
    cx.push(GapEl(Color::SEPARATOR.resolve(cx.env.look())), vec![]);
});
struct GapEl([f32; 4]);
impl Element for GapEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        Size::new(p.width.unwrap_or(MENU), 22.0)
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        cx.fill_rect(Rect::new(24.0, 10.5, cx.size.width - 24.0, 11.5), self.0);
    }
    fn is_menu_gap(&self) -> bool {
        true
    }
}
/// The title of a section in a menu.
pub(crate) fn menu_heading(title: impl View) -> impl View {
    let title = title.font(Font::FOOTNOTE.weight(FontWeight::MEDIUM)).foreground_style(Color::SECONDARY).line_limit(1);
    let title = title.accessibility_add_traits(AccessibilityTraits::IS_HEADER);
    let frame = Frame::new().max_width(f64::INFINITY).min_height(30).alignment(Alignment::TOP_LEADING);
    (MenuGap(), MenuInset(title.padding(EdgeInsets(2, 28, 0, 28)).frame(frame)))
}
/// Makes room for checkmarks when the menu has any.
#[derive(Clone)]
struct MenuInset<V>(V);
primitive!([V: View] MenuInset<V>, |this, cx| {
    let menu = if let Rows::Menu(m) = &cx.env.rows { m.clone() } else { Rc::default() };
    let kids = cx.collect("inset", |cx| this.0.build(cx));
    let room = MARKS * marks_grow(&cx.env);
    cx.push(InsetEl(menu, room), kids);
});
/// How much larger checkmarks are because of the text size.
fn marks_grow(env: &Env) -> f64 {
    (env.scaled(Font::BODY).size / Font::BODY.size).clamp(1.0, 2.0)
}
struct InsetEl(Rc<MenuPane>, f64);
impl InsetEl {
    fn insets(&self) -> Insets {
        Insets::new(if self.0.has_marks.get() { self.1 } else { 0.0 }, 0.0, 0.0, 0.0)
    }
}
impl Element for InsetEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        n.children[0].measure(p.inset(self.insets()), cx) + self.insets().size()
    }
    fn place(&self, n: &mut Node, _: Size, p: Proposal, cx: &mut LayoutCx) {
        n.children[0].place(Point::new(self.insets().x0, 0.0), p.inset(self.insets()), cx);
    }
}

/// A button as a row of a menu, of a dialog, or behind a row of a list. `mark`
/// says whether a row that can have a checkmark has one.
pub(crate) fn row(label: AnyView, rows: &Rows, pressed: bool, color: Color, mark: Option<bool>, env: &Env) -> AnyView {
    let large = env.settings.dynamic_type_size.is_accessibility_size();
    let (line, lines) = (env.scaled(Font::BODY).line_height, if large { 2 } else { 1 });
    match rows {
        Rows::Palette(_) => {
            let fill = if pressed { Color::FILL } else { Color::CLEAR };
            let label = label.foreground_style(color).frame(Frame::new().max_width(f64::INFINITY).max_height(f64::INFINITY));
            AnyView::new(label.background(RoundedRectangle(14).fill(fill)))
        }
        Rows::Swipe(_) => AnyView::new(SwipePill { label, color, pressed }),
        Rows::Dialog(_) => {
            let fill = Color::light_dark(Color::BLACK.opacity(0.135), Color::FILL);
            let fill = if pressed { fill.opacity(1.8) } else { fill };
            let label =
                label.font(Font::BODY.weight(FontWeight::MEDIUM)).foreground_style(color).line_limit(lines).multiline_text_alignment(TextAlignment::Center);
            let label = label.padding((Edge::VERTICAL, if large { 13.0 } else { 0.0 }));
            AnyView::new(label.frame(Frame::new().max_width(f64::INFINITY).min_height(48)).background(RoundedRectangle(24.0).fill(fill)))
        }
        _ => {
            let fill = if pressed { Color::FILL } else { Color::CLEAR };
            let label = label.font(Font::BODY).foreground_style(color).line_limit(lines);
            // Rows grow a little faster than their text.
            let label = label.padding((Edge::VERTICAL, (line * 0.45).round()));
            let label = MenuInset(label.frame(Frame::new().max_width(f64::INFINITY).min_height(ROW).alignment(Alignment::LEADING)));
            if let (Rows::Menu(menu), Some(_)) = (rows, mark) {
                menu.has_marks.set(true);
            }
            let check = (mark == Some(true))
                .then(|| Image::system("checkmark").font(Font::system(14.0 * marks_grow(env)).weight(FontWeight::SEMIBOLD)).foreground_style(color));
            let check = check.padding((Edge::LEADING, 9.0)).accessibility_hidden(true);
            let label = label.padding((Edge::HORIZONTAL, 18.0)).overlay_aligned(Alignment::LEADING, check);
            AnyView::new(label.background(Capsule().fill(fill)).padding((Edge::HORIZONTAL, 10.0)))
        }
    }
}
