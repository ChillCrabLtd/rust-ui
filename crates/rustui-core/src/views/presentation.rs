//! Sheets and alerts: content shown over the whole window.

use super::shapes::{smooth_rect, solid};
use super::*;
use crate::animation::Animation;
use crate::element::{set_focus, *};
use crate::env::{Dismiss, Rows};
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::state::{Binding, Scope, request_repaint};
use crate::style::*;
use crate::view::{AnyView, View, primitive};
use std::any::{Any, TypeId};
use std::cell::Cell;
use std::rc::Rc;

/// The height a sheet rests at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PresentationDetent {
    Medium,
    #[default]
    Large,
    /// A fixed height in points, not counting the space at the bottom edge.
    Height(f64),
}
impl PresentationDetent {
    pub const MEDIUM: Self = Self::Medium;
    pub const LARGE: Self = Self::Large;
    pub fn height(points: impl Into<f64>) -> Self {
        Self::Height(points.into())
    }
}

/// Corner radius of sheets.
const CORNER: f64 = 38.0;
/// Space around a sheet that does not fill the screen.
const FLOAT: f64 = 8.0;

const OPEN: Animation = Animation::spring(0.45, 1.0);

pub(crate) struct Presented {
    shown: Cell<bool>,
    progress: Cell<Tween>,
    /// Distance the sheet has been pulled down.
    pulled: Cell<f64>,
    owner: Cell<Option<Scope>>,
}
impl Default for Presented {
    fn default() -> Self {
        Presented { shown: Cell::new(false), progress: Cell::new(Tween::at(0.0)), pulled: Cell::new(0.0), owner: Cell::new(None) }
    }
}
impl Presented {
    /// Follows the binding; returns whether anything is still on screen.
    pub fn sync(&self, wanted: bool, animation: Animation) -> bool {
        self.owner.set(Scope::current());
        if self.shown.replace(wanted) != wanted {
            let mut t = self.progress.get();
            t.retarget(if wanted { 1.0 } else { 0.0 }, animation);
            self.progress.set(t);
            // The keyboard belongs to what was in front until now.
            set_focus(None);
        }
        wanted || self.progress.get().value().1
    }
    pub fn is_open(&self) -> bool {
        self.shown.get() || self.progress.get().value().1
    }
    pub fn step(&self, cx: &mut PaintCx) -> f64 {
        let (p, moving) = self.progress.get().value();
        cx.animating |= moving;
        if !moving && !self.shown.get() {
            self.owner.get().into_iter().for_each(Scope::refresh);
        }
        p
    }
}

pub(crate) fn build_sheet(cx: &mut BuildCx, binding: Binding<bool>, content: impl FnOnce() -> AnyView) {
    let state = cx.local(Presented::default);
    if !state.sync(binding.get(), OPEN) {
        return;
    }
    let closing = binding.clone();
    let mut env = cx.env.detached(Dismiss(Some(Rc::new(move || closing.set(false)))));
    let detent = Rc::new(Cell::new(PresentationDetent::Large));
    let shared: Rc<dyn Any> = detent.clone();
    env.insert(shared, TypeId::of::<Cell<PresentationDetent>>());
    let background = Color::light_dark(Color::SYSTEM_BACKGROUND, Color::SECONDARY_SYSTEM_BACKGROUND);
    (env.in_sheet, env.backdrop) = (true, background);
    let outer = std::mem::replace(&mut cx.env, Rc::new(env));
    let kids = cx.collect("sheet", |cx| super::VStack(content()).build(cx));
    cx.env = outer;
    let scheme = cx.env.scheme;
    let el = SheetEl {
        state,
        binding,
        detent: detent.get(),
        panel: Cell::new(Rect::ZERO),
        background: background.resolve(scheme),
        glass: Look { shadow: false, ..Look::frosted(scheme) },
        grabber: Color::TERTIARY.resolve(scheme),
    };
    let node = Node::new(cx.id, el, kids);
    cx.store.overlays.push(node);
}

struct SheetEl {
    state: Rc<Presented>,
    binding: Binding<bool>,
    detent: PresentationDetent,
    panel: Cell<Rect>,
    glass: Look,
    background: [f32; 4],
    grabber: [f32; 4],
}
impl SheetEl {
    /// Whether the sheet is a pane of glass over the screen, not a new screen.
    fn floats(&self) -> bool {
        self.detent != PresentationDetent::Large
    }
    fn shift(&self) -> f64 {
        (1.0 - self.state.progress.get().value().0) * self.panel.get().height() + self.state.pulled.get()
    }
}
impl Element for SheetEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let highest = cx.safe.y0.max(10.0);
        let top = match self.detent {
            PresentationDetent::Large => highest,
            PresentationDetent::Medium => size.height * 0.475,
            PresentationDetent::Height(h) => (cx.safe.y1.min(size.height - FLOAT) - h).max(highest),
        };
        let float = if self.floats() { FLOAT } else { 0.0 };
        // The keyboard lifts the content, not the sheet.
        let panel = Rect::new(float, top, size.width - float, size.height - float);
        self.panel.set(panel);
        let safe = cx.safe.intersect(panel);
        let full = std::mem::replace(&mut cx.full, panel);
        cx.with_safe(safe, |cx| {
            let p = Proposal::exact(safe.size());
            for c in &mut n.children {
                let s = c.measure(p, cx);
                c.place(safe.origin() + Alignment::TOP.offset(safe.size(), s).to_vec2(), p, cx);
            }
        });
        cx.full = full;
    }
    fn child_transform(&self, _: &Node, _: Size, _: &[f64]) -> Affine {
        Affine::translate((0.0, self.shift()))
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let p = self.state.step(cx);
        let panel = self.panel.get();
        let shift = self.shift();
        let dim = 0.2 * p.min(1.0) * (1.0 - (self.state.pulled.get() / panel.height().max(1.0)).clamp(0.0, 1.0));
        cx.fill_rect(cx.bounds(), [0.0, 0.0, 0.0, dim as f32]);
        cx.with_transform(Affine::translate((0.0, shift)), |cx| {
            let shape = if self.floats() {
                cx.glass(self.glass, panel, CORNER, None);
                smooth_rect(panel, [CORNER; 4])
            } else {
                // Extends below the screen so a spring never uncovers the edge.
                let shape = smooth_rect(Rect { y1: panel.y1 + 60.0, ..panel }, [CORNER, CORNER, 0.0, 0.0]);
                cx.fill(shape.clone(), solid(self.background));
                shape
            };
            cx.push_clip(shape);
            n.paint_children(cx);
            cx.pop();
            let c = Point::new(panel.center().x, panel.y0 + 7.7);
            cx.fill(Rect::from_center_size(c, (57.6, 3.8)).to_rounded_rect(1.9).to_path(0.05), solid(self.grabber));
        });
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        let (state, changed) = (self.state.clone(), self.state.clone());
        let (tapped, dragged, panel) = (self.binding.clone(), self.binding.clone(), self.panel.get());
        Some(Gesture {
            tap: Some(Rc::new(move |p| {
                if p.y < panel.y0 {
                    tapped.set(false);
                }
            })),
            tap_count: 1,
            drag: Some(Drag {
                axis: Some(Axis::Vertical),
                min_distance: 8.0,
                leading_edge: None,
                changed: Rc::new(move |v| {
                    changed.pulled.set(v.translation.y.max(0.0));
                    request_repaint();
                }),
                ended: Rc::new(move |v| {
                    // Folds the pull into the progress so either way starts from here.
                    let pulled = state.pulled.replace(0.0);
                    if !state.shown.get() {
                        // It was closing already, and must not come back.
                        return;
                    }
                    state.progress.set(Tween::at(1.0 - pulled / panel.height().max(1.0)));
                    if pulled + v.velocity.y * 0.15 > panel.height() * 0.35 {
                        dragged.set(false);
                    } else {
                        let mut t = state.progress.get();
                        t.retarget(1.0, OPEN);
                        state.progress.set(t);
                    }
                    request_repaint();
                }),
            }),
            keeps_focus: true,
            ..Gesture::default()
        })
    }
    fn back(&self) -> Option<Rc<dyn Fn()>> {
        let b = self.binding.clone();
        Some(Rc::new(move || b.set(false)))
    }
    fn allows_transition(&self) -> bool {
        false
    }
}

/// A choice in an alert.
#[derive(Clone)]
pub struct AlertButton {
    title: LocalizedStringResource,
    destructive: bool,
    action: Rc<dyn Fn()>,
}
impl AlertButton {
    pub fn new(title: impl Into<LocalizedStringResource>, action: impl Fn() + 'static) -> Self {
        AlertButton { title: title.into(), destructive: false, action: Rc::new(action) }
    }
    /// The safe choice, which does nothing but close the alert.
    pub fn cancel(title: impl Into<LocalizedStringResource>) -> Self {
        Self::new(title, || {})
    }
    pub fn destructive(title: impl Into<LocalizedStringResource>, action: impl Fn() + 'static) -> Self {
        AlertButton { destructive: true, ..Self::new(title, action) }
    }
    pub(crate) fn view(self) -> AnyView {
        let action = self.action;
        let button = Button(self.title, move || action());
        AnyView::new(if self.destructive { button.destructive() } else { button })
    }
}

/// The title, message and buttons of an alert or dialog.
pub(crate) fn dialog(title: LocalizedStringResource, message: impl View, actions: impl View, stacked: bool) -> impl View {
    let message = Optional(message).font(Font::SUBHEADLINE).foreground_style(Color::SECONDARY);
    let heading = VStack((Text(title).font(Font::HEADLINE), message)).alignment(HorizontalAlignment::LEADING).spacing(7.0);
    let heading = heading.frame(Frame::new().max_width(f64::INFINITY).alignment(Alignment::LEADING)).padding((Edge::HORIZONTAL, 14.0));
    VStack((heading, Actions { content: actions, stacked })).spacing(19.0).padding(16.0).padding((Edge::TOP, 7.7))
}

/// Text that takes no space when it is empty.
#[derive(Clone)]
pub(crate) struct Message(pub LocalizedStringResource);
primitive!([] Message, |this, cx| {
    let text = this.0.resolve(&cx.env.locale);
    if !text.is_empty() {
        Text(text).build(cx);
    }
});
/// A stack that takes no space when nothing is in it.
#[derive(Clone)]
struct Optional<C>(C);
primitive!([C: View] Optional<C>, |this, cx| {
    let kids = cx.collect("optional", |cx| this.0.build(cx));
    if !kids.is_empty() {
        cx.push(super::stacks::column(), kids);
    }
});

/// Two buttons share a line unless `stacked`; more get a line each.
#[derive(Clone)]
struct Actions<C> {
    content: C,
    stacked: bool,
}
primitive!([C: View] Actions<C>, |this, cx| {
    let kids = cx.collect("actions", |cx| this.content.build(cx));
    cx.push(ActionsEl { across: kids.len() == 2 && !this.stacked }, kids);
});
struct ActionsEl {
    across: bool,
}
impl ActionsEl {
    const GAP: f64 = 8.0;
    fn cell(&self, n: &Node, width: f64) -> Proposal {
        let count = if self.across { n.children.len() as f64 } else { 1.0 };
        Proposal::new((width - Self::GAP * (count - 1.0)) / count, None)
    }
}
impl Element for ActionsEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let width = p.width.unwrap_or(208.0);
        let q = self.cell(n, width);
        let heights = n.children.iter().map(|c| c.measure(q, cx).height);
        let gaps = Self::GAP * n.children.len().saturating_sub(1) as f64;
        Size::new(width, if self.across { heights.fold(0.0, f64::max) } else { heights.sum::<f64>() + gaps })
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let q = self.cell(n, size.width);
        let mut at = Point::ZERO;
        for c in &mut n.children {
            let s = c.measure(q, cx);
            c.place(at, q, cx);
            if self.across { at.x += s.width + Self::GAP } else { at.y += s.height + Self::GAP }
        }
    }
}

pub(crate) fn build_alert(cx: &mut BuildCx, binding: Binding<bool>, title: LocalizedStringResource, actions: impl View, message: impl View) {
    let state = cx.local(Presented::default);
    if !state.sync(binding.get(), Animation::ease_out(0.2)) {
        return;
    }
    let panel = GlassPanel(dialog(title, message, actions, false).frame(Frame::new().width(320)));
    let mut env = cx.env.detached(Dismiss(None));
    env.rows = Rows::Dialog(Rc::new(move || binding.set(false)));
    let outer = std::mem::replace(&mut cx.env, Rc::new(env));
    let kids = cx.collect("alert", |cx| panel.build(cx));
    cx.env = outer;
    let node = Node::new(cx.id, AlertEl(state), kids);
    cx.store.overlays.push(node);
}

/// The pane an alert is written on.
#[derive(Clone)]
struct GlassPanel<V>(V);
primitive!([V: View] GlassPanel<V>, |this, cx| {
    let look = Look::frosted(cx.env.scheme);
    let kids = cx.collect("panel", |cx| this.0.build(cx));
    cx.push(PanelEl(look), kids);
});
struct PanelEl(Look);
impl Element for PanelEl {
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        cx.glass(self.0, cx.bounds(), 34.0, None);
        n.paint_children(cx);
    }
}

struct AlertEl(Rc<Presented>);
impl Element for AlertEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        for c in &mut n.children {
            let p = Proposal::exact(size);
            let s = c.measure(p, cx);
            let area = cx.safe;
            c.place(area.origin() + Alignment::CENTER.offset(area.size(), s).to_vec2(), p, cx);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let p = self.0.step(cx).clamp(0.0, 1.0);
        cx.fill_rect(cx.bounds(), [0.0, 0.0, 0.0, 0.2 * p as f32]);
        // Shrinks into place when opening, only fades when closing.
        let scale = if self.0.shown.get() { 1.15 - 0.15 * p } else { 1.0 };
        let c = cx.bounds().center().to_vec2();
        cx.push_opacity(p);
        cx.with_transform(Affine::translate(c) * Affine::scale(scale) * Affine::translate(-c), |cx| n.paint_children(cx));
        cx.pop();
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn allows_transition(&self) -> bool {
        false
    }
}
