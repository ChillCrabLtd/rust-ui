//! Modifiers: methods available on every view. As in SwiftUI, order matters.

use super::effects::{BlendEl, BlurEl, Masked, Multiplied, Tone, ToneEl, Turn, TurnEl};
use super::motion::{MatchedEl, ScrollTransitionEl};
use super::shapes::{Paint, on_screen};
use super::*;
use crate::accessibility::AccessCx;
use crate::animation::{Animation, Transition};
use crate::attributed::LineStyle;
use crate::editing::{FocusLink, KeyboardType, SubmitLabel, TextContentType, TextInputAutocapitalization};
use crate::element::*;
use crate::env::{Env, EnvironmentKey, Keyed, RedactionReasons};
use crate::geometry::*;
use crate::gesture::{Attached, Gesture as _, LongPressGesture, Priority as Rank, TapGesture};
use crate::keys::{EventModifiers, KeyEquivalent, KeyboardShortcut};
use crate::platform::{SensoryFeedback, feedback};
use crate::resource::LocalizedStringResource;
use crate::scene::{DrawOp, Effect};
use crate::state::{Binding, Observed};
use crate::style::*;
use crate::task::{LocalFuture, Task, Tied};
use crate::view::{AnyView, Dynamic, Never, View, primitive};
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// Wraps each node a view produces in an element.
pub struct Modified<V, E> {
    content: V,
    element: Rc<E>,
}
impl<V: Clone, E> Clone for Modified<V, E> {
    fn clone(&self) -> Self {
        Modified { content: self.content.clone(), element: self.element.clone() }
    }
}
primitive!([V: View, E: Element] Modified<V, E>, sections V::SECTIONS, rows |this, to| {
    to.wrapped((TypeId::of::<E>(), this.element), |to| this.content.rows(to));
}, |this, cx| {
    let element: Rc<dyn Element> = this.element;
    let kids = cx.collect("m", |cx| this.content.build(cx));
    for (i, k) in kids.into_iter().enumerate() {
        let id = cx.id.child((TypeId::of::<E>(), i));
        cx.out.push(Node::shared(id, element.clone(), vec![k]));
    }
});

/// Changes the environment of a view.
///
/// A closure has all the types of the function that it is in, so one that is
/// written in a modifier also names the view that is modified. Were it a part of
/// the type here, that view would be in there twice, and after ten modifiers a
/// thousand times. The compiler took minutes and gigabytes for such types.
#[derive(Clone)]
pub struct EnvModified<V> {
    content: V,
    change: Rc<dyn Fn(&mut Env)>,
}
impl<V> EnvModified<V> {
    fn new(content: V, change: impl FnOnce(&mut Env) + Clone + 'static) -> Self {
        EnvModified { content, change: Rc::new(move |e| change.clone()(e)) }
    }
}
primitive!([V: View] EnvModified<V>, sections V::SECTIONS, rows |this, to| {
    to.with_env(|e| (this.change)(e), |to| this.content.rows(to));
}, |this, cx| {
    cx.with_env(|e| (this.change)(e), |cx| this.content.build(cx));
});

/// Runs code while a view is being built. Its type is left out for the same
/// reason as in [`EnvModified`].
#[derive(Clone)]
pub struct Hooked<V> {
    content: V,
    hook: Rc<dyn Fn(&mut BuildCx)>,
}
primitive!([V: View] Hooked<V>, |this, cx| {
    cx.scope("hook", |cx| (this.hook)(cx));
    // A scope of its own, so hooks on the same view do not share storage.
    cx.scope("hooked", |cx| this.content.build(cx));
});

/// Fixed or flexible dimensions, for [`ViewExt::frame`].
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    width: Option<f64>,
    height: Option<f64>,
    min: (Option<f64>, Option<f64>),
    ideal: (Option<f64>, Option<f64>),
    max: (Option<f64>, Option<f64>),
    alignment: Alignment,
}
impl Default for Frame {
    fn default() -> Self {
        Frame { width: None, height: None, min: (None, None), ideal: (None, None), max: (None, None), alignment: Alignment::CENTER }
    }
}
impl Frame {
    /// Changes nothing yet.
    pub fn new() -> Self {
        Self::default()
    }
    /// Exactly this wide.
    pub fn width(mut self, v: impl Into<f64>) -> Self {
        self.width = length(v);
        self
    }
    /// Exactly this high.
    pub fn height(mut self, v: impl Into<f64>) -> Self {
        self.height = length(v);
        self
    }
    /// At least this wide.
    pub fn min_width(mut self, v: impl Into<f64>) -> Self {
        self.min.0 = length(v);
        self
    }
    /// At least this high.
    pub fn min_height(mut self, v: impl Into<f64>) -> Self {
        self.min.1 = length(v);
        self
    }
    /// This wide if the parent leaves it open.
    pub fn ideal_width(mut self, v: impl Into<f64>) -> Self {
        self.ideal.0 = length(v);
        self
    }
    /// This high if the parent leaves it open.
    pub fn ideal_height(mut self, v: impl Into<f64>) -> Self {
        self.ideal.1 = length(v);
        self
    }
    /// `f64::INFINITY` makes the view take all the width it is offered.
    pub fn max_width(mut self, v: impl Into<f64>) -> Self {
        self.max.0 = Some(v.into()).filter(|v| *v >= 0.0);
        self
    }
    /// At most this high, or as high as offered with `f64::INFINITY`.
    pub fn max_height(mut self, v: impl Into<f64>) -> Self {
        self.max.1 = Some(v.into()).filter(|v| *v >= 0.0);
        self
    }
    /// Where a view goes that is smaller than its frame.
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    fn propose(fixed: Option<f64>, min: Option<f64>, ideal: Option<f64>, max: Option<f64>, p: Option<f64>) -> Option<f64> {
        fixed.or_else(|| p.or(ideal).map(|v| v.min(max.unwrap_or(f64::INFINITY)).max(min.unwrap_or(0.0))))
    }
    fn resolve(fixed: Option<f64>, min: Option<f64>, max: Option<f64>, p: Option<f64>, child: f64) -> f64 {
        if let Some(v) = fixed {
            return v;
        }
        if min.is_none() && max.is_none() {
            return child;
        }
        let (lo, hi) = (min.unwrap_or(child), max.unwrap_or(child));
        p.unwrap_or(child).min(hi.max(lo)).max(lo.min(hi)).max(min.unwrap_or(0.0))
    }
    fn child_proposal(&self, p: Proposal) -> Proposal {
        Proposal {
            width: Self::propose(self.width, self.min.0, self.ideal.0, self.max.0, p.width),
            height: Self::propose(self.height, self.min.1, self.ideal.1, self.max.1, p.height),
        }
    }
}
impl Element for Frame {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let q = self.child_proposal(p);
        let c = n.children[0].measure(q, cx);
        // An unspecified proposal resolves to the ideal size, when there is one.
        let (pw, ph) = (p.width.or(self.ideal.0), p.height.or(self.ideal.1));
        Size::new(Self::resolve(self.width, self.min.0, self.max.0, pw, c.width), Self::resolve(self.height, self.min.1, self.max.1, ph, c.height))
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let q = self.child_proposal(Proposal::exact(size));
        let s = n.children[0].measure(q, cx);
        n.children[0].place(self.alignment.offset(size, s), q, cx);
    }
    fn rim(&self, n: &Node, top: bool) -> Rim {
        // With a height of its own it is no longer what is inside.
        let is_free = self.height.or(self.min.1).or(self.ideal.1).or(self.max.1).is_none();
        if is_free { n.children[0].rim(top) } else { Rim::PLAIN }
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

struct Padding(Insets);
impl Element for Padding {
    fn rim(&self, n: &Node, top: bool) -> Rim {
        if (if top { self.0.y0 } else { self.0.y1 }) == 0.0 { n.children[0].rim(top) } else { Rim::PLAIN }
    }
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let s = n.children[0].measure(p.inset(self.0), cx);
        Size::new((s.width + self.0.x_value()).max(0.0), (s.height + self.0.y_value()).max(0.0))
    }
    fn place(&self, n: &mut Node, _: Size, p: Proposal, cx: &mut LayoutCx) {
        n.children[0].place(Point::new(self.0.x0, self.0.y0), p.inset(self.0), cx);
    }
    fn first_baseline(&self, n: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        let s = n.children[0].measure(Proposal::exact(size).inset(self.0), cx);
        self.0.y0 + n.children[0].first_baseline(s, cx)
    }
    fn deep_guide(&self, n: &Node, a: HorizontalAlignment, size: Size, p: Proposal, cx: &mut LayoutCx) -> Option<f64> {
        let inner = (size.to_vec2() - self.0.size().to_vec2()).to_size();
        Some(self.0.x0 + n.children[0].deep_guide(a, inner, p.inset(self.0), cx)?)
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

struct FixedSize(bool, bool);
impl FixedSize {
    fn proposal(&self, p: Proposal) -> Proposal {
        Proposal { width: p.width.filter(|_| !self.0), height: p.height.filter(|_| !self.1) }
    }
}
impl Element for FixedSize {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        n.children[0].measure(self.proposal(p), cx)
    }
    fn place(&self, n: &mut Node, _: Size, p: Proposal, cx: &mut LayoutCx) {
        n.children[0].place(Point::ZERO, self.proposal(p), cx);
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

struct AspectRatio {
    ratio: Option<f64>,
    fill: bool,
}
impl AspectRatio {
    fn proposal(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Proposal {
        let ratio = self.ratio.unwrap_or_else(|| {
            let s = n.children[0].measure(Proposal::UNSPECIFIED, cx);
            Some(s.width / s.height).filter(|r| r.is_finite() && *r > 0.0).unwrap_or(1.0)
        });
        let from_width = |w: f64| Size::new(w, w / ratio);
        let from_height = |h: f64| Size::new(h * ratio, h);
        let size = match (p.width, p.height) {
            (Some(w), Some(h)) if (w / ratio <= h) != self.fill => from_width(w),
            (Some(_), Some(h)) => from_height(h),
            (Some(w), None) => from_width(w),
            (None, Some(h)) => from_height(h),
            (None, None) => return p,
        };
        Proposal::exact(size)
    }
}
impl Element for AspectRatio {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let q = self.proposal(n, p, cx);
        n.children[0].measure(q, cx)
    }
    fn place(&self, n: &mut Node, _: Size, p: Proposal, cx: &mut LayoutCx) {
        let q = self.proposal(n, p, cx);
        n.children[0].place(Point::ZERO, q, cx);
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

struct Depth(f64);
impl Element for Depth {
    fn depth(&self) -> Option<f64> {
        Some(self.0)
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
/// The keys that stand for a tap on what is inside.
struct ShortcutEl(KeyboardShortcut);
impl Element for ShortcutEl {
    fn keyboard_shortcut(&self) -> Option<&KeyboardShortcut> {
        Some(&self.0)
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

struct Priority(f64);
impl Element for Priority {
    fn priority(&self) -> Option<f64> {
        Some(self.0)
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// A view with others behind or in front of it. The primary view alone decides
/// the size.
#[derive(Clone)]
pub struct Layered<V, W> {
    content: V,
    other: W,
    alignment: Alignment,
    behind: bool,
}
/// The colour that a background fills everything with.
fn page_color(background: &dyn Any) -> Option<Color> {
    type Past = Modified<Color, IgnoresSafeArea>;
    let past_edges = || background.downcast_ref::<Past>().map(|m| &m.content);
    // In braces it is a view among others.
    let in_braces = || background.downcast_ref::<(Past,)>().map(|m| &m.0.content);
    background.downcast_ref::<Color>().or_else(past_edges).or_else(in_braces).copied().filter(Color::is_opaque)
}
primitive!([V: View, W: View] Layered<V, W>, |this, cx| {
    // Bars over a scroll view look like what is behind it.
    let page = page_color(&this.other).filter(|_| this.behind).unwrap_or(cx.env.backdrop);
    let kids = cx.with_env(|e| e.backdrop = page, |cx| cx.collect("p", |cx| this.content.build(cx)));
    // Built once per node the primary view produces; almost always one.
    let single = kids.len() == 1;
    // Unlike a view, a colour goes on under what is at the edges of the screen.
    let spills = this.behind && shapes::is_fill(&this.other);
    let mut other = cx.with_env(|e| (e.stack, e.fills_edges) = (None, spills), |cx| cx.collect("o", |cx| this.other.build(cx)));
    let base = if single { kids } else { vec![Node::new(cx.id.child("group"), GroupEl, kids)] };
    let el = LayeredEl { alignment: this.alignment, behind: this.behind };
    let mut children = base;
    children.append(&mut other);
    cx.push(el, children);
});
pub(crate) struct GroupEl;
impl Element for GroupEl {}
struct LayeredEl {
    alignment: Alignment,
    behind: bool,
}
impl Element for LayeredEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        n.children[0].measure(p, cx)
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let q = Proposal::exact(size);
        for (i, c) in n.children.iter_mut().enumerate() {
            if i == 0 {
                c.place(Point::ZERO, p, cx);
            } else {
                let s = c.measure(q, cx);
                c.place(self.alignment.offset(size, s), q, cx);
            }
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (first, rest) = n.children.split_first().expect("a layered view has a primary child");
        if !self.behind {
            first.paint(cx);
        }
        rest.iter().for_each(|c| c.paint(cx));
        if self.behind {
            first.paint(cx);
        }
    }
    fn first_child_in_front(&self) -> bool {
        self.behind
    }
    fn silhouette(&self, n: &Node, size: Size) -> Option<f64> {
        // What a background fills hides everything behind.
        let of = |c: &Node| if c.frame.size() == size { c.el.silhouette(c, size) } else { None };
        n.children.iter().skip(usize::from(self.behind)).find_map(of).or_else(|| of(&n.children[0]))
    }
    fn is_modifier(&self) -> bool {
        // Only layout priority and transitions are forwarded, from the first child.
        true
    }
}

struct Opacity(f64);
impl Element for Opacity {
    fn animatable(&self, out: &mut Vec<f64>) {
        out.push(self.0);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let alpha = cx.data[0];
        if alpha >= 1.0 {
            n.paint_children(cx);
        } else if alpha > 0.0 {
            cx.push_opacity(alpha);
            n.paint_children(cx);
            cx.pop();
        }
    }
    fn ignores_hits(&self) -> bool {
        self.0 <= 0.0
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        if self.0 > 0.0 {
            n.access_children(cx);
        }
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// Leaves only the space of a view.
struct HiddenEl;
impl Element for HiddenEl {
    fn paint(&self, _: &Node, _: &mut PaintCx) {}
    fn access(&self, _: &Node, _: &mut AccessCx) {}
    fn ignores_hits(&self) -> bool {
        true
    }
    fn is_unreachable(&self) -> bool {
        true
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// Moves, scales or rotates without affecting layout.
struct Transform {
    offset: Vec2,
    scale: Vec2,
    degrees: f64,
    anchor: UnitPoint,
}
impl Transform {
    fn scale(x: f64, y: f64, anchor: UnitPoint) -> Self {
        Transform { scale: Vec2::new(x, y), anchor, ..Transform::default() }
    }
}
impl Default for Transform {
    fn default() -> Self {
        Transform { offset: Vec2::ZERO, scale: Vec2::new(1.0, 1.0), degrees: 0.0, anchor: Alignment::CENTER }
    }
}
impl Element for Transform {
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend([self.offset.x, self.offset.y, self.scale.x, self.scale.y, self.degrees]);
    }
    fn child_transform(&self, n: &Node, size: Size, data: &[f64]) -> Affine {
        let own = [self.offset.x, self.offset.y, self.scale.x, self.scale.y, self.degrees];
        let d = if data.len() == 5 { data } else { &own };
        let mut c = self.anchor.point(size).to_vec2();
        let side = if n.rtl { -1.0 } else { 1.0 };
        if n.rtl {
            c.x = size.width - c.x;
        }
        // A zero scale would not be invertible for hit testing.
        let nonzero = |v: f64| if v.abs() < 1e-4 { 1e-4 } else { v };
        Affine::translate((d[0] * side, d[1]))
            * Affine::translate(c)
            * Affine::rotate(d[4].to_radians() * side)
            * Affine::scale_non_uniform(nonzero(d[2]), nonzero(d[3]))
            * Affine::translate(-c)
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

struct Position(Point);
impl Element for Position {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let q = Proposal::exact(size);
        let s = n.children[0].measure(q, cx);
        n.children[0].place(self.0 - Vec2::new(s.width / 2.0, s.height / 2.0), q, cx);
    }
}

struct Clip<S>(S);
impl<S: Shape> Element for Clip<S> {
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.0.animatable_data());
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let shape = if cx.data.is_empty() { self.0.clone() } else { self.0.with_animatable_data(&cx.data) };
        cx.push_clip(on_screen(&shape, cx.bounds(), n.rtl));
        n.paint_children(cx);
        cx.pop();
    }
    fn clips_hits(&self) -> bool {
        true
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// A drop shadow, for [`ViewExt::shadow`]. It has the shape of what the view
/// draws.
#[derive(Clone, Copy, Debug)]
pub struct Shadow {
    color: Color,
    radius: f64,
    offset: Vec2,
}
impl Default for Shadow {
    fn default() -> Self {
        Shadow { color: Color::BLACK.opacity(0.33), radius: 8.0, offset: Vec2::ZERO }
    }
}
impl Shadow {
    /// Changes nothing yet.
    pub fn new() -> Self {
        Self::default()
    }
    /// The colour of the shadow.
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
    /// How soft the shadow is.
    pub fn radius(mut self, radius: impl Into<f64>) -> Self {
        self.radius = radius.into();
        self
    }
    /// How far to the side it falls.
    pub fn x(mut self, x: impl Into<f64>) -> Self {
        self.offset.x = x.into();
        self
    }
    /// How far down it falls.
    pub fn y(mut self, y: impl Into<f64>) -> Self {
        self.offset.y = y.into();
        self
    }
}
/// How many of these belong together from the first on: one, or all from the
/// beginning of a clip to its end.
fn unit(ops: &[DrawOp]) -> usize {
    let mut open = 0;
    for (i, op) in ops.iter().enumerate() {
        match op {
            DrawOp::PushClip { .. } | DrawOp::PushOpacity(_) => open += 1,
            DrawOp::Pop => open -= 1,
            _ => {}
        }
        if open <= 0 {
            return i + 1;
        }
    }
    ops.len()
}
/// Splits a drawing where something covers what was drawn before, up to a few
/// times. What only is beside something else can share its picture.
fn layers(mut ops: Vec<DrawOp>) -> Vec<Vec<DrawOp>> {
    const MOST: usize = 6;
    // Glass needs to see everything below it.
    let whole =
        |op: &DrawOp| matches!(op, DrawOp::Glass(_) | DrawOp::Lens { .. } | DrawOp::Material { .. } | DrawOp::Native { .. } | DrawOp::ScrollEdge { .. });
    if ops.iter().any(whole) {
        return vec![ops];
    }
    let area = |ops: &[DrawOp]| match ops {
        // Lines of one text are close to each other.
        [DrawOp::Glyphs { run, transform, .. }] => {
            let ((x, y, w), size) = (run.baseline, f64::from(run.size));
            transform.transform_rect_bbox(Rect::new(x, y - 0.75 * size, x + w, y + 0.22 * size))
        }
        _ => crate::scene::all_bounds(ops),
    };
    let (mut out, mut taken) = (vec![Vec::new()], Vec::<Rect>::new());
    while !ops.is_empty() {
        let rest = ops.split_off(unit(&ops));
        let place = area(&ops);
        if out.len() < MOST && taken.iter().any(|t| t.intersect(place).area() > 0.01) {
            taken.clear();
            out.push(Vec::new());
        }
        taken.push(place);
        if let Some(last) = out.last_mut() {
            last.append(&mut ops);
        }
        ops = rest;
    }
    out
}

struct ShadowEl {
    shadow: Shadow,
    color: [f32; 4],
}
impl Element for ShadowEl {
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.color.map(f64::from));
        out.extend([self.shadow.radius, self.shadow.offset.x, self.shadow.offset.y]);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let color: [f32; 4] = std::array::from_fn(|i| cx.data[i] as f32);
        let (radius, offset) = (cx.data[4].max(0.0), Vec2::new(cx.data[5], cx.data[6]));
        if color[3] <= 0.0 {
            return n.paint_children(cx);
        }
        let below = std::mem::take(&mut cx.scene.ops);
        n.paint_children(cx);
        let content = std::mem::replace(&mut cx.scene.ops, below);
        // Everything that is drawn has a shadow of its own, also on what is behind
        // it in the same view.
        let mut layers = layers(content);
        let card = n.children[0].el.silhouette(&n.children[0], n.frame.size());
        if let Some(corner) = card
            && let Some(first) = layers.first_mut()
        {
            // Cards and the like have a simple shadow, which is much cheaper.
            cx.shadow(cx.bounds() + offset, corner, radius * 2.0, color);
            let rest = first.split_off(unit(first));
            cx.scene.ops.append(first);
            *first = rest;
        }
        let scale = scale_of(cx.transform);
        let offset = cx.transform * offset.to_point() - cx.transform * Point::ZERO;
        for layer in layers {
            cx.group(Effect::Shadow { color, blur: radius * scale, offset }, |cx| cx.scene.ops = layer);
        }
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

struct Border {
    paint: Paint,
    width: f64,
}
impl Element for Border {
    fn animatable(&self, out: &mut Vec<f64>) {
        self.paint.animatable(out);
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let brush = self.paint.brush(cx.bounds(), &cx.data);
        n.paint_children(cx);
        let half = self.width / 2.0;
        cx.stroke(cx.bounds().inset(-half).to_path(0.1), self.width, brush);
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

struct TouchShape<S>(S);
impl<S: Shape> Element for TouchShape<S> {
    fn touch_shape(&self, n: &Node, p: Point) -> Option<bool> {
        Some(self.0.path(Rect::from_origin_size(Point::ZERO, n.frame.size())).contains(p))
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
struct IgnoresSafeArea(Edge);
impl Element for IgnoresSafeArea {
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let o = cx.overflow(size, self.0);
        let area = Size::new(size.width + o.x_value(), size.height + o.y_value());
        let q = Proposal { width: p.width.map(|w| w + o.x_value()), height: p.height.map(|h| h + o.y_value()) };
        let full = cx.full;
        let safe = Rect::new(cx.safe.x0 - o.x0, cx.safe.y0 - o.y0, cx.safe.x1 + o.x1, cx.safe.y1 + o.y1).intersect(full);
        cx.with_safe(safe, |cx| {
            let s = n.children[0].measure(q, cx);
            let at = Alignment::CENTER.offset(area, s) - Vec2::new(o.x0, o.y0);
            n.children[0].place(at, q, cx);
        });
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

pub(crate) struct GestureEl(pub Gesture);
impl Element for GestureEl {
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        Some(self.0.clone())
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// Whether touches reach the view, and whether that is because it is disabled.
struct HitTesting(bool, bool);
impl Element for HitTesting {
    fn ignores_hits(&self) -> bool {
        !self.0
    }
    fn is_unreachable(&self) -> bool {
        self.1
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

struct TransitionEl(Transition);
impl Element for TransitionEl {
    fn transition(&self) -> Option<Transition> {
        Some(self.0)
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

pub(crate) struct TransactionEl(Cell<Option<Animation>>);
impl TransactionEl {
    pub fn new(animation: Option<Animation>) -> Self {
        TransactionEl(Cell::new(animation))
    }
}
impl Element for TransactionEl {
    fn take_transaction(&self) -> Option<Animation> {
        self.0.take()
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// `.animation(_, value)`: animates changes below it when `value` changes.
#[derive(Clone)]
pub struct Animated<V, T> {
    content: V,
    animation: Animation,
    value: T,
}
primitive!([V: View, T: PartialEq + Clone + 'static] Animated<V, T>, |this, cx| {
    let changed = cx.shown(this.value.clone()).is_some_and(|v| v != this.value);
    let animation = changed.then_some(this.animation);
    cx.animated(animation, |cx| this.content.element(TransactionEl::new(animation)).build(cx));
});

#[derive(Clone)]
struct Equatable<V>(V);
impl<V> Dynamic for Equatable<V> {}
impl<V: View + PartialEq> View for Equatable<V> {
    fn body(self) -> impl View {
        Never
    }
    fn build(self, cx: &mut BuildCx) {
        cx.component(self.0, |a, b| a == b, |view, cx| view.build(cx));
    }
}

/// A view with an identity of its own, made by `.id(..)`.
#[derive(Clone)]
pub struct Identified<V, K> {
    content: V,
    key: K,
}
primitive!([V: View, K: Hash + Clone + 'static] Identified<V, K>, sections V::SECTIONS, rows |this, to| {
    to.scope(("id", this.key), |to| this.content.rows(to));
}, |this, cx| {
    if !cx.env.scroll_ids {
        return cx.scope(("id", this.key), |cx| this.content.build(cx));
    }
    // Something may want to scroll to it.
    let target = (hash_of(&this.key), Rc::new(this.key.clone()) as Rc<dyn std::any::Any>);
    let nodes = cx.collect(("id", this.key), |cx| this.content.build(cx));
    cx.scope(("mark", target.0), |cx| {
        for (i, n) in nodes.into_iter().enumerate() {
            cx.scope(i, |cx| cx.push(IdentifiedEl(target.clone()), vec![n]));
        }
    });
});

/// Whether content fits inside or covers the space it is offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentMode {
    Fit,
    Fill,
}
impl ContentMode {
    pub const FIT: Self = Self::Fit;
    pub const SYSTEM_FILL: Self = Self::Fill;
}

/// What [`ViewExt::line_limit`] accepts: a number of lines, or a range of it.
pub trait IntoLineLimit: Clone + 'static {
    /// The fewest lines and the most.
    fn into_line_limit(self) -> (usize, Option<usize>);
}
impl IntoLineLimit for usize {
    fn into_line_limit(self) -> (usize, Option<usize>) {
        (1, Some(self))
    }
}
impl IntoLineLimit for Option<usize> {
    fn into_line_limit(self) -> (usize, Option<usize>) {
        (1, self)
    }
}
impl IntoLineLimit for std::ops::RangeInclusive<usize> {
    fn into_line_limit(self) -> (usize, Option<usize>) {
        (*self.start(), Some(*self.end()))
    }
}
impl IntoLineLimit for std::ops::RangeFrom<usize> {
    fn into_line_limit(self) -> (usize, Option<usize>) {
        (self.start, None)
    }
}
impl IntoLineLimit for std::ops::RangeToInclusive<usize> {
    fn into_line_limit(self) -> (usize, Option<usize>) {
        (1, Some(self.end))
    }
}

macro_rules! env_modifiers {
    ($($(#[$doc:meta])* $name:ident($($arg:ident: $ty:ty),*) |$env:ident| $change:expr;)*) => {$(
        $(#[$doc])*
        fn $name(self, $($arg: $ty),*) -> impl View {
            EnvModified::new(self, move |$env: &mut Env| { $change; })
        }
    )*};
}

/// Lets an action that changes what it captured be called through a shared
/// reference. Actions never call themselves, so the borrow cannot fail.
pub(crate) fn shared(action: impl FnMut() + 'static) -> Rc<dyn Fn()> {
    let action = RefCell::new(action);
    Rc::new(move || (action.borrow_mut())())
}

fn hash(value: &impl Hash) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}
impl BuildCx<'_> {
    /// Tells the page this view is on something about its bars.
    fn tell_page(&mut self, key: Option<u64>, message: impl Fn(&NavInfo) + 'static) {
        if let Some(info) = self.env.nav.as_ref().map(|n| n.info.clone()) {
            self.tell(key, move |_| message(&info));
        }
    }
    /// Gives this child of a [`TabView`](super::TabView) a place in its bar.
    pub(crate) fn tell_tab(&mut self, item: TabItem) {
        if let Some(items) = self.env.tab_items.clone() {
            self.tell(Some(hash(&item)), move |_| items.0.borrow_mut().push(item.clone()));
        }
    }
    /// Puts a badge on the tab that was named last.
    pub(crate) fn tell_tab_badge(&mut self, badge: Option<String>) {
        if let Some(items) = self.env.tab_items.clone() {
            self.tell(Some(hash(&badge)), move |_| {
                if let Some(item) = items.0.borrow_mut().last_mut() {
                    item.badge.clone_from(&badge);
                }
            });
        }
    }
    /// Tells the tab bar whether the page this view is on hides it.
    fn tell_tab_bar(&mut self, hidden: bool) {
        let depth = self.env.nav.as_ref().map_or(0, |n| n.depth);
        if let Some(items) = self.env.tab_items.clone() {
            self.tell_tabs(Some(hash(&(depth, hidden))), move |_| items.1.borrow_mut().push((items.0.borrow().len(), depth, hidden)));
        }
    }
    /// Tells it how many pages are on the one at the start of this tab.
    pub(crate) fn tell_depth(&mut self, depth: usize) {
        if let Some(items) = self.env.tab_items.clone() {
            self.tell_tabs(Some(hash(&depth)), move |_| items.2.borrow_mut().push((items.0.borrow().len(), depth)));
        }
    }
    /// Tells the sheet this view is in what it asks for.
    fn tell_sheet(&mut self, message: impl Fn(&presentation::SheetState) + 'static) {
        if let Some(sheet) = self.env.sheet.clone() {
            self.tell(None, move |_| message(&sheet));
        }
    }
}

/// What opens over the screen, which starts from the side that this view does.
pub(super) fn directed(cx: &BuildCx, nodes: Vec<Node>) -> Vec<Node> {
    let rtl = cx.env.direction.is_rtl();
    nodes.into_iter().map(|n| Node::new(n.id.child("direction"), DirectionEl { rtl }, vec![n])).collect()
}
/// Lays out its content with the leading edge on either side.
struct DirectionEl {
    rtl: bool,
}
impl Element for DirectionEl {
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        cx.with_direction(size, self.rtl, |cx| n.children[0].place(Point::ZERO, p, cx));
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// Supplies a value to the views below.
struct Given<V, T> {
    content: V,
    value: Rc<T>,
}
impl<V: Clone, T> Clone for Given<V, T> {
    fn clone(&self) -> Self {
        Given { content: self.content.clone(), value: self.value.clone() }
    }
}
primitive!([V: View, T: PartialEq + 'static] Given<V, T>, |this, cx| {
    let key = TypeId::of::<T>();
    if let Some(direction) = (&*this.value as &dyn std::any::Any).downcast_ref::<LayoutDirection>() {
        let element = DirectionEl { rtl: direction.is_rtl() };
        return cx.with_env(|e| e.direction = *direction, |cx| this.content.element(element).build(cx));
    }
    if Env::is_builtin(key) {
        return cx.with_env(|e| e.insert(this.value, key), |cx| this.content.build(cx));
    }
    let given = cx.scope(("given", key), |cx| cx.local(|| Observed::new(this.value.clone())));
    if given.peek(|v| *v != this.value) {
        given.update(|v| *v = this.value);
    }
    cx.with_env(|e| e.insert(given, key), |cx| this.content.build(cx));
});

/// Whether text can be selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextSelectability {
    Enabled,
    Disabled,
}
impl TextSelectability {
    pub const ENABLED: Self = Self::Enabled;
    pub const DISABLED: Self = Self::Disabled;
}

/// Building blocks of the modifiers below.
pub(crate) trait ElementExt: View {
    fn element<E: Element>(self, element: E) -> Modified<Self, E> {
        Modified { content: self, element: Rc::new(element) }
    }
    /// The usual colour of a part of a control, instead of one that the app chose
    /// for what is around it.
    fn colored(self, color: Color) -> impl View {
        EnvModified::new(self, move |e: &mut Env| (e.foreground, e.foreground_given) = (Some(color.into()), false))
    }
    /// For search fields, which have nothing to submit without text.
    fn return_key_needs_text(self) -> impl View {
        EnvModified::new(self, |e: &mut Env| e.input.return_key_needs_text = true)
    }
    fn hook(self, hook: impl FnOnce(&mut BuildCx) + Clone + 'static) -> Hooked<Self> {
        Hooked { content: self, hook: Rc::new(move |cx| hook.clone()(cx)) }
    }
    fn gesture_of(self, gesture: impl crate::gesture::Gesture) -> impl View {
        attached(self, Attached::new(gesture, Rank::Normal))
    }
    /// For what shows something over the window: a component of its own, so that
    /// opening and closing it does not run the view it is attached to.
    fn presenter(self, present: impl Fn(&mut BuildCx) + 'static) -> impl View {
        let present: Rc<dyn Fn(&mut BuildCx)> = Rc::new(present);
        self.hook(move |cx| cx.component(present, |_, _| false, |present, cx| present(cx)))
    }
}
impl<V: View> ElementExt for V {}

/// Modifiers for every view.
pub trait ViewExt: View {
    // Layout

    /// Accepts `()` for the default, a length, an [`Edge`], or `(edge, length)`.
    fn padding(self, padding: impl IntoPadding) -> impl View {
        self.element(Padding(padding.into_insets()))
    }
    /// Gives the view a size. In `ui!`: `.frame(width: 100, height: 44)`,
    /// `.frame(maxWidth: .infinity, alignment: .leading)`.
    fn frame(self, frame: Frame) -> impl View {
        self.element(frame)
    }
    /// Keeps the ideal size, whatever is offered.
    fn fixed_size(self) -> impl View {
        self.element(FixedSize(true, true))
    }
    /// The same along one axis. In `ui!`: `.fixedSize(horizontal: false, vertical:
    /// true)`.
    fn fixed_size_axes(self, horizontal: bool, vertical: bool) -> impl View {
        self.element(FixedSize(horizontal, vertical))
    }
    /// Views with a higher priority choose their size first in a stack.
    fn layout_priority(self, priority: impl Into<f64>) -> impl View {
        self.element(Priority(priority.into()))
    }
    /// Puts the view in front of the others in its container, or behind them with a
    /// number below 0. Those with the same number come in the order they are
    /// written.
    fn z_index(self, value: impl Into<f64>) -> impl View {
        self.element(Depth(value.into()))
    }
    /// Keeps width / height at `ratio`, inside of the space (`.fit`) or filling all of it
    /// (`.fill`).
    fn aspect_ratio(self, ratio: impl Into<f64>, mode: ContentMode) -> impl View {
        self.element(AspectRatio { ratio: length(ratio).filter(|r| *r > 0.0), fill: mode == ContentMode::Fill })
    }
    /// As large as possible while all of it is seen, in its own proportions.
    fn scaled_to_fit(self) -> impl View {
        self.element(AspectRatio { ratio: None, fill: false })
    }
    /// Large enough to fill the space, in its own proportions. Follow it with
    /// `.clipped()`.
    fn scaled_to_fill(self) -> impl View {
        self.element(AspectRatio { ratio: None, fill: true })
    }
    /// Puts the middle of the view at a point of the space it is offered.
    fn position(self, x: impl Into<f64>, y: impl Into<f64>) -> impl View {
        self.element(Position(Point::new(x.into(), y.into())))
    }
    /// Sizes the view like the scroll view or the window it is in.
    fn container_relative_frame(self, axis: Axis) -> impl View {
        self.container_relative_part(axis, 1, 1, 0)
    }
    /// The same for `span` of `count` equal parts with `spacing` between them. In
    /// `ui!`: `.containerRelativeFrame(.horizontal, count: 3, span: 1, spacing: 8)`.
    fn container_relative_part(self, axis: Axis, count: usize, span: usize, spacing: impl Into<f64>) -> impl View {
        let axes = (axis == Axis::Horizontal, axis == Axis::Vertical);
        self.element(layout::RelativeFrame { axes, alignment: Alignment::CENTER, count: count.max(1), span: span.max(1), spacing: spacing.into() })
    }
    /// Puts a bar at one of the edges. What scrolls in the view goes on under it,
    /// and can be scrolled out from there. There are 8 points between them, as in
    /// SwiftUI.
    fn safe_area_inset(self, edge: Edge, bar: impl View) -> impl View {
        self.safe_area_inset_with(edge, HorizontalAlignment::CENTER, 8, bar)
    }
    /// The same with a bar at one end of the edge, and with space between it and
    /// the content. In `ui!`:
    /// `.safeAreaInset(edge: .bottom, alignment: .trailing, spacing: 8) { .. }`.
    fn safe_area_inset_with(self, edge: Edge, alignment: impl AnyAlignment, spacing: impl Into<f64>, bar: impl View) -> impl View {
        let alignment = match alignment.parts() {
            (Some(across), _) => across.0,
            (_, Some(VerticalAlignment::Top | VerticalAlignment::FirstTextBaseline)) => 0.0,
            (_, Some(VerticalAlignment::Bottom | VerticalAlignment::LastTextBaseline)) => 1.0,
            _ => 0.5,
        };
        layout::SafeAreaInset { content: self, bar, edge, alignment, spacing: spacing.into() }
    }
    /// Space around the view that what scrolls in it can use as well: the first
    /// card of a row starts at the margin of the page, and the others leave at the
    /// edge of the screen. Accepts what `.padding(..)` does.
    fn safe_area_padding(self, padding: impl IntoPadding) -> impl View {
        self.element(layout::SafeAreaPadding(padding.into_insets()))
    }
    /// Says where this view lines up with others in a `VStack` of this alignment:
    /// `.alignmentGuide(HorizontalAlignment::LEADING) { |d| d.width / 2.0 }`.
    fn alignment_guide<A: AnyAlignment>(self, alignment: A, value: impl Fn(ViewDimensions) -> f64 + 'static) -> impl View {
        let (horizontal, vertical) = alignment.parts();
        layout::guided(self, layout::GuideEl { horizontal, vertical, value: Box::new(value) })
    }
    /// Gives a [`Layout`] around this view a value.
    fn layout_value<K: LayoutValueKey>(self, _: K, value: impl Into<K::Value>) -> impl View {
        self.element(layout::layout_value::<K>(value.into()))
    }
    /// How many columns of a [`struct@Grid`] this cell takes.
    fn grid_cell_columns(self, count: usize) -> impl View {
        self.element(layout::cell_value::<layout::CellColumns>(count))
    }
    /// Where this view is in its cell of a [`struct@Grid`].
    fn grid_cell_anchor(self, anchor: UnitPoint) -> impl View {
        self.element(layout::cell_value::<layout::CellAnchor>(anchor))
    }
    /// How the column of a [`struct@Grid`] that this cell is in is aligned.
    fn grid_column_alignment(self, alignment: HorizontalAlignment) -> impl View {
        self.element(layout::cell_value::<layout::ColumnAlignment>(alignment))
    }
    /// Lets the view go on under bars, to the edges of the screen.
    fn ignores_safe_area(self) -> impl View {
        self.element(IgnoresSafeArea(Edge::ALL))
    }
    /// The same at some edges: `.ignoresSafeArea(edges: .bottom)`.
    fn ignores_safe_area_edges(self, edges: Edge) -> impl View {
        self.element(IgnoresSafeArea(edges))
    }

    // Layers and appearance

    /// Puts something behind the view, as large as it. In `ui!`: `.background(.yellow)`,
    /// `.background { .. }`, `.background(.yellow, in: .capsule)`. A colour goes on
    /// under bars, to the edges of the screen; views need `.ignoresSafeArea()` for that.
    fn background<W: View>(self, background: W) -> Layered<Self, W> {
        self.background_aligned(Alignment::CENTER, background)
    }
    /// The same at one side: `.background(alignment: .top) { .. }`.
    fn background_aligned<W: View>(self, alignment: Alignment, background: W) -> Layered<Self, W> {
        Layered { content: self, other: background, alignment, behind: true }
    }
    /// Puts something in front of the view, without changing its size.
    fn overlay<W: View>(self, overlay: W) -> Layered<Self, W> {
        self.overlay_aligned(Alignment::CENTER, overlay)
    }
    /// The same at one side: `.overlay(alignment: .topTrailing) { .. }`.
    fn overlay_aligned<W: View>(self, alignment: Alignment, overlay: W) -> Layered<Self, W> {
        Layered { content: self, other: overlay, alignment, behind: false }
    }
    /// Places the view on Liquid Glass of the given outline, such as
    /// `Capsule()` or `RoundedRectangle(20)`.
    fn glass_effect(self, glass: Glass, outline: impl Into<GlassOutline>) -> impl View {
        GlassModified { content: self, glass, outline: outline.into() }
    }
    /// Names the glass of this view in a [`GlassEffectContainer`](struct@super::GlassEffectContainer).
    /// When a piece takes the place of another one with this id, its glass
    /// changes from one shape to the other. In `ui!`:
    /// `.glassEffect().glassEffectID("menu", in: self.space)`.
    fn glass_effect_id(self, id: impl Hash, within: Namespace) -> impl View {
        let key = MatchKey(within.0, hash_of(&id));
        EnvModified::new(self, move |e: &mut Env| e.glass_id = Some(key))
    }
    /// Where the view can be touched, which is otherwise all of its frame:
    /// `.contentShape(Circle())` in `ui!`.
    fn content_shape(self, shape: impl Shape) -> impl View {
        self.element(TouchShape(shape))
    }
    /// Cuts the view to a shape: `.clipShape(Circle())`.
    fn clip_shape(self, shape: impl Shape) -> impl View {
        self.element(Clip(shape))
    }
    /// Cuts off what is outside of the frame.
    fn clipped(self) -> impl View {
        self.element(Clip(Rectangle()))
    }
    /// Cuts the view to a rectangle with round corners.
    fn corner_radius(self, radius: impl Into<f64>) -> impl View {
        self.element(Clip(RoundedRectangle(radius)))
    }
    /// A shadow in the shape of the view. In `ui!`: `.shadow(color: .black.opacity(0.2),
    /// radius: 8, y: 4)`.
    fn shadow(self, shadow: Shadow) -> impl View {
        ShadowModified { content: self, shadow }
    }
    /// A line inside the edges of the frame.
    fn border(self, style: impl Into<Fill>, width: impl Into<f64>) -> impl View {
        BorderModified { content: self, fill: style.into(), width: width.into() }
    }
    /// 0 is not seen at all, and 1 as usual.
    fn opacity(self, opacity: impl Into<f64>) -> impl View {
        self.element(Opacity(opacity.into()))
    }
    /// Keeps the view's space but neither shows it nor lets it be touched.
    fn hidden(self) -> impl View {
        self.element(HiddenEl)
    }
    /// Draws the view somewhere else, while its place stays empty.
    fn offset(self, x: impl Into<f64>, y: impl Into<f64>) -> impl View {
        self.element(Transform { offset: Vec2::new(x.into(), y.into()), ..Transform::default() })
    }
    /// Draws the view larger or smaller around its middle, without changing its place.
    fn scale_effect(self, scale: impl Into<f64>) -> impl View {
        self.scale_effect_anchor(scale, Alignment::CENTER)
    }
    /// The same around another point. In `ui!`: `.scaleEffect(1.5, anchor: .top)`.
    fn scale_effect_anchor(self, scale: impl Into<f64>, anchor: UnitPoint) -> impl View {
        let s = scale.into();
        self.element(Transform::scale(s, s, anchor))
    }
    /// Stretches the view. In `ui!`: `.scaleEffect(x: 1, y: 2, anchor: .bottom)`.
    fn scale_effect_xy(self, x: impl Into<f64>, y: impl Into<f64>, anchor: UnitPoint) -> impl View {
        self.element(Transform::scale(x.into(), y.into(), anchor))
    }
    /// Turns the view around its middle: `.rotationEffect(.degrees(45))`.
    fn rotation_effect(self, degrees: impl Into<f64>) -> impl View {
        self.rotation_effect_anchor(degrees, Alignment::CENTER)
    }
    /// The same around another point.
    fn rotation_effect_anchor(self, degrees: impl Into<f64>, anchor: UnitPoint) -> impl View {
        self.element(Transform { degrees: degrees.into(), anchor, ..Transform::default() })
    }
    /// Turns the view in space around an axis `(x, y, z)`. In `ui!`:
    /// `.rotation3DEffect(.degrees(40), axis: (0, 1, 0), anchor: .leading, perspective: 0.5)`.
    fn rotation_3d_effect(self, degrees: impl Into<f64>, axis: impl IntoAxis3D) -> impl View {
        self.rotation_3d_effect_with(degrees, axis, Alignment::CENTER, 0.0, 1.0)
    }
    /// `perspective` is how much smaller things get when they are further away:
    /// 0 is not at all. The axis is `anchor_z` behind the view.
    fn rotation_3d_effect_with(
        self,
        degrees: impl Into<f64>,
        axis: impl IntoAxis3D,
        anchor: UnitPoint,
        anchor_z: impl Into<f64>,
        perspective: impl Into<f64>,
    ) -> impl View {
        let turn = Turn { degrees: degrees.into(), axis: axis.into_axis(), anchor, anchor_z: anchor_z.into(), perspective: perspective.into() };
        self.element(TurnEl(turn))
    }

    /// Makes everything in the view unsharp.
    fn blur(self, radius: impl Into<f64>) -> impl View {
        self.element(BlurEl(radius.into()))
    }
    /// Adds light: 0 changes nothing, and 1 makes everything white.
    fn brightness(self, amount: impl Into<f64>) -> impl View {
        self.element(ToneEl(Tone::Brightness, amount.into()))
    }
    /// 1 changes nothing, and 0 makes everything grey.
    fn contrast(self, amount: impl Into<f64>) -> impl View {
        self.element(ToneEl(Tone::Contrast, amount.into()))
    }
    /// 1 changes nothing, and 0 takes the colour away.
    fn saturation(self, amount: impl Into<f64>) -> impl View {
        self.element(ToneEl(Tone::Saturation, amount.into()))
    }
    /// 0 changes nothing, and 1 takes the colour away.
    fn grayscale(self, amount: impl Into<f64>) -> impl View {
        self.saturation(1.0 - amount.into())
    }
    /// Moves all colours along the colour circle.
    fn hue_rotation(self, degrees: impl Into<f64>) -> impl View {
        self.element(ToneEl(Tone::Hue, degrees.into()))
    }
    /// Black becomes white, and red becomes cyan.
    fn color_invert(self) -> impl View {
        self.element(ToneEl(Tone::Invert, 1.0))
    }
    /// Multiplies all colours with this one, which makes them darker.
    fn color_multiply(self, color: Color) -> impl View {
        Multiplied(self, color)
    }
    /// Mixes the colours of the view with those behind it.
    fn blend_mode(self, mode: BlendMode) -> impl View {
        self.element(BlendEl(Some(mode)))
    }
    /// Makes one picture of the view first, so that effects outside treat it as
    /// a whole and blend modes inside do not reach what is behind.
    fn compositing_group(self) -> impl View {
        self.element(BlendEl(None))
    }
    /// Shows the view only where `mask` is opaque.
    fn mask(self, mask: impl View) -> impl View {
        self.mask_aligned(Alignment::CENTER, mask)
    }
    /// The same at one side.
    fn mask_aligned(self, alignment: Alignment, mask: impl View) -> impl View {
        Masked { content: self, mask, alignment }
    }

    // Environment

    env_modifiers! {
        /// The font of the text inside that sets none itself: `.font(.title)`.
        font(font: Font) |e| e.font = font;
        /// How bold the text inside is.
        font_weight(weight: FontWeight) |e| e.weight = Some(weight);
        /// Makes the text inside bold.
        bold() |e| e.weight = Some(FontWeight::BOLD);
        /// Slants the text inside.
        italic() |e| e.italic = true;
        /// The colour of text, icons and shapes: `.foregroundStyle(.secondary)`.
        /// Gradients go across each text, icon and shape by itself.
        foreground_style(style: impl Into<Fill> + Clone + 'static) |e| (e.foreground, e.foreground_given) = (Some(style.into()), true);
        /// The accent colour of controls.
        tint(color: Color) |e| (e.tint, e.tinted) = (color.or_tint(e.tint), true);
        /// The most lines of text to show, or a range such as `2..=5`, whose
        /// start is space that is taken even by shorter text.
        line_limit(lines: impl IntoLineLimit) |e| (e.min_lines, e.line_limit) = lines.into_line_limit();
        /// The same, taking the space of all lines if `reserves_space` is true. In
        /// `ui!`: `.lineLimit(3, reservesSpace: true)`.
        line_limit_reserving(lines: usize, reserves_space: bool) |e| (e.min_lines, e.line_limit) = (if reserves_space { lines } else { 1 }, Some(lines));
        /// Which side the lines of a text start at.
        multiline_text_alignment(alignment: TextAlignment) |e| e.text_alignment = alignment;
        /// Other letters than those of the default font: with serifs, rounded, or
        /// all as wide as each other.
        font_design(design: FontDesign) |e| e.text.attributes.font_design = Some(design);
        /// Narrow or wide letters, where the system's font has them.
        font_width(width: FontWidth) |e| e.text.attributes.font_width = Some(width);
        /// Letters that are all as wide.
        monospaced() |e| e.text.attributes.font_design = Some(FontDesign::Monospaced);
        /// Digits that are all as wide, for numbers that change.
        monospaced_digit() |e| e.text.attributes.monospaced_digit = Some(true);
        /// Adds space between lines.
        line_spacing(spacing: impl Into<f64> + Clone + 'static) |e| e.text.line_spacing = spacing.into();
        /// Adds space after every character.
        kerning(space: impl Into<f64> + Clone + 'static) |e| e.text.attributes.kerning = Some(space.into());
        /// The same, without joining letters such as f and i. It goes before kerning.
        tracking(space: impl Into<f64> + Clone + 'static) |e| e.text.attributes.tracking = Some(space.into());
        /// Moves text up, or down if below zero.
        baseline_offset(offset: impl Into<f64> + Clone + 'static) |e| e.text.attributes.baseline_offset = Some(offset.into());
        /// A line under the text inside.
        underline() |e| e.text.attributes.underline_style = Some(Some(LineStyle::SINGLE));
        /// The same with a pattern and a colour, or `None` for no line. In `ui!`:
        /// `.underline(pattern: .dot, color: .red)`.
        underline_style(line: impl Into<Option<LineStyle>> + Clone + 'static) |e| e.text.attributes.underline_style = Some(line.into());
        /// A line through the text inside.
        strikethrough() |e| e.text.attributes.strikethrough_style = Some(Some(LineStyle::SINGLE));
        /// The same with a pattern and a colour, or `None` for no line.
        strikethrough_style(line: impl Into<Option<LineStyle>> + Clone + 'static) |e| e.text.attributes.strikethrough_style = Some(line.into());
        /// Lets text get smaller to fit its space, down to this part of its size.
        minimum_scale_factor(factor: impl Into<f64> + Clone + 'static) |e| e.text.minimum_scale = Some(factor.into());
        /// Where the dots go in text that has to be cut.
        truncation_mode(mode: TruncationMode) |e| e.text.truncation = mode;
        /// Shows text in capitals or small letters; `None` leaves it as it is.
        text_case(case: impl Into<Option<TextCase>> + Clone + 'static) |e| e.text.case = case.into();
        /// Lets people select text by holding it, to copy it.
        text_selection(selectability: TextSelectability) |e| e.text.selectable = selectability == TextSelectability::Enabled;
        /// How buttons inside look: `.buttonStyle(.borderedProminent)`.
        button_style(style: ButtonStyle) |e| e.button_style = style;
        /// How pickers inside look: `.pickerStyle(.segmented)`.
        picker_style(style: PickerStyle) |e| e.picker_style = style;
        /// How large controls inside are.
        control_size(size: ControlSize) |e| e.control_size = size;
        /// How large icons inside are next to text: `.imageScale(.large)`.
        image_scale(scale: super::ImageScale) |e| e.image_scale = scale;
        /// The outline of buttons with a border, or of glass.
        button_border_shape(shape: super::ButtonBorderShape) |e| e.button_border_shape = shape;
        /// Decides whether holding a button runs its action again and again.
        button_repeat_behavior(behavior: super::ButtonRepeatBehavior) |e| e.button_repeat_behavior = behavior;
        /// How toggles inside look.
        toggle_style(style: ToggleStyle) |e| e.toggle_style = style;
        /// Whether labels inside show the icon, the title or both.
        label_style(style: LabelStyle) |e| e.label_style = style;
        /// How progress inside looks: a bar or a ring.
        progress_view_style(style: ProgressViewStyle) |e| e.progress_view_style = style;
        /// How gauges inside look.
        gauge_style(style: GaugeStyle) |e| e.gauge_style = style;
        /// How date pickers inside look: compact, a calendar or wheels.
        date_picker_style(style: DatePickerStyle) |e| e.date_picker_style = style;
        /// How lists inside look: `.listStyle(.plain)`.
        list_style(style: ListStyle) |e| e.list_style = style;
        /// How the tab view inside switches: with a bar, a sidebar, or `.page` for
        /// swiping.
        tab_view_style(style: TabViewStyle) |e| e.tab_view_style = style;
        /// Decides in which order the rows of a menu are.
        menu_order(order: super::MenuOrder) |e| e.menu_order = order;
        /// Decides whether the columns of a [`struct@NavigationSplitView`] push the last
        /// one aside or cover it.
        navigation_split_view_style(style: super::NavigationSplitViewStyle) |e| e.split_style = style;
        /// Keeps fingers from scrolling the scroll views inside. Code still can.
        scroll_disabled(disabled: bool) |e| e.scroll_disabled = disabled;
        /// Shows or hides how far the scroll views inside have scrolled.
        scroll_indicators(visibility: Visibility) |e| e.indicators_hidden = visibility == Visibility::Hidden;
        /// Shows what sticks out of the scroll views inside, such as the shadows of
        /// cards.
        scroll_clip_disabled(disabled: bool) |e| e.scroll_clip_disabled = disabled;
        /// `.scrollContentBackground(.hidden)` leaves out what lists, forms and text
        /// editors have behind their content, so that a `.background(..)` is seen.
        scroll_content_background(visibility: Visibility) |e| e.scroll_background_hidden = visibility == Visibility::Hidden;
        /// Space between the rows of the lists inside. Those of a list with cards
        /// become cards of their own.
        list_row_spacing(spacing: impl Into<f64> + Clone + 'static) |e| e.list_row_spacing = length(spacing).unwrap_or(0.0);
        /// Space between the sections of the lists inside, or around one section:
        /// `.listSectionSpacing(.compact)`, or a number of points.
        list_section_spacing(spacing: impl Into<super::ListSectionSpacing> + Clone + 'static) |e| e.list_section_spacing = spacing.into();
        /// Shows shapes in place of texts and pictures, such as while the real ones
        /// are loaded: `.redacted(reason: .placeholder)`.
        redacted(reason: RedactionReasons) |e| e.redaction = e.redaction | reason;
        /// Shows this view in one that is redacted.
        unredacted() |e| e.redaction = RedactionReasons::default();
        /// Marks what nobody else should see. It is redacted for the reason
        /// `.privacy`, and for no other.
        privacy_sensitive() |e| e.sensitive = true;
        /// Leaves out the labels of controls that are next to them.
        labels_hidden() |e| e.labels_hidden = true;
        /// Sets the text size, or a range such as `..=.xxxLarge` that the
        /// user's text size is kept in.
        dynamic_type_size(sizes: impl IntoDynamicTypeSizes) |e| e.settings.dynamic_type_size = sizes.nearest(e.settings.dynamic_type_size);
        /// How text changes when that is animated.
        content_transition(transition: ContentTransition) |e| e.content_transition = transition;
        /// Overrides the appearance for this view and what it contains.
        color_scheme(scheme: ColorScheme) |e| e.scheme = scheme;
    }

    // Charts

    env_modifiers! {
        /// `.chartXAxis(.hidden)` leaves out the lines and what is written there.
        chart_x_axis(visibility: Visibility) |e| Rc::make_mut(&mut e.chart).axis_hidden[0] = visibility == Visibility::Hidden;
        /// The same for the axis at the side.
        chart_y_axis(visibility: Visibility) |e| Rc::make_mut(&mut e.chart).axis_hidden[1] = visibility == Visibility::Hidden;
        /// Whether the names of the colours are shown.
        chart_legend(visibility: Visibility) |e| Rc::make_mut(&mut e.chart).legend_hidden = visibility == Visibility::Hidden;
        /// What an axis stands for, written at its end.
        chart_x_axis_label(label: impl Into<LocalizedStringResource> + Clone + 'static) |e| Rc::make_mut(&mut e.chart).labels[0] = Some(label.into());
        /// The same for the axis at the side.
        chart_y_axis_label(label: impl Into<LocalizedStringResource> + Clone + 'static) |e| Rc::make_mut(&mut e.chart).labels[1] = Some(label.into());
        /// The first and the last number on an axis. In `ui!`: `.chartYScale(domain: 0..=100)`.
        chart_x_scale(domain: std::ops::RangeInclusive<impl Into<f64> + Copy + 'static>) |e| Rc::make_mut(&mut e.chart).domains[0] = Some(((*domain.start()).into(), (*domain.end()).into()));
        /// The same for the axis at the side.
        chart_y_scale(domain: std::ops::RangeInclusive<impl Into<f64> + Copy + 'static>) |e| Rc::make_mut(&mut e.chart).domains[1] = Some(((*domain.start()).into(), (*domain.end()).into()));
    }
    /// The colours of values by their names: `.chartForegroundStyleScale([("Tea", Color::GREEN)])`.
    fn chart_foreground_style_scale<S: Into<String>>(self, colors: impl IntoIterator<Item = (S, Color)>) -> impl View {
        let colors: Vec<(String, Color)> = colors.into_iter().map(|(name, c)| (name.into(), c)).collect();
        EnvModified::new(self, move |e: &mut Env| Rc::make_mut(&mut e.chart).colors = colors)
    }
    /// Keeps the value under a finger that rests on a chart or moves across it,
    /// and `None` once it lifts. In `ui!`: `.chartXSelection(value: $day)`.
    fn chart_x_selection<T: Plottable + PartialEq + Clone + 'static>(self, value: impl Into<Binding<Option<T>>>) -> impl View {
        let selection = charts::ChartSelection::new(value.into());
        EnvModified::new(self, move |e: &mut Env| Rc::make_mut(&mut e.chart).selection = Some(selection))
    }
    /// The same for the slices of a pie: the sum of what is before the finger.
    fn chart_angle_selection<T: Plottable + PartialEq + Clone + 'static>(self, value: impl Into<Binding<Option<T>>>) -> impl View {
        let selection = charts::ChartSelection::new(value.into());
        EnvModified::new(self, move |e: &mut Env| Rc::make_mut(&mut e.chart).angle_selection = Some(selection))
    }
    /// Supplies a value to `#[environment]` fields of the same type below. When
    /// it changes, only the views with such a field run again.
    fn environment<T: PartialEq + 'static>(self, value: T) -> impl View {
        Given { content: self, value: Rc::new(value) }
    }
    /// Supplies the value of an [`EnvironmentKey`] to the views below.
    fn environment_value<K: EnvironmentKey>(self, _: K, value: impl Into<K::Value>) -> impl View {
        Given { content: self, value: Rc::new(Keyed::<K>(value.into())) }
    }
    /// Stops interaction and dims controls.
    fn disabled(self, disabled: bool) -> impl View {
        EnvModified::new(self.element(HitTesting(!disabled, disabled)), move |e: &mut Env| e.disabled |= disabled)
    }

    // Geometry and preferences

    /// Calls `action` when the value `of` makes from the view's geometry has
    /// changed, and once at the start: `.onGeometryChange(of: |g| g.size) { |size| .. }`.
    fn on_geometry_change<T: PartialEq + Clone + 'static>(self, of: impl Fn(GeometryProxy) -> T + 'static, action: impl Fn(T) + 'static) -> impl View {
        reader::geometry_observer(self, of, action)
    }
    /// Moves, scales, rotates or fades the view depending on its geometry and
    /// on state, without running any body: `effect` is asked for every frame.
    /// Use it for values that change all the time, such as during a drag.
    fn visual_effect(self, effect: impl Fn(VisualEffect, GeometryProxy) -> VisualEffect + 'static) -> impl View {
        self.element(reader::VisualEffectEl::new(effect))
    }
    /// Tells the views above something, for [`ViewExt::on_preference_change`].
    /// It replaces what the views inside this one say about `key`.
    fn preference<K: PreferenceKey>(self, _: K, value: impl Into<K::Value>) -> impl View {
        self.element(preference::PreferenceEl::<K>(value.into()))
    }
    /// Calls `action` when what the views below say about `key` has changed,
    /// and once at the start.
    fn on_preference_change<K: PreferenceKey>(self, key: K, action: impl Fn(K::Value) + 'static) -> impl View {
        preference::observer(self, key, action)
    }

    // Text input

    env_modifiers! {
        /// Which keys the on-screen keyboard shows for the fields inside.
        keyboard_type(keyboard: KeyboardType) |e| e.input.keyboard = keyboard;
        /// What the return key says.
        submit_label(label: SubmitLabel) |e| e.input.submit_label = label;
        /// What the fields inside are for, so that the system can fill them in.
        text_content_type(content: TextContentType) |e| e.input.content = Some(content);
        /// Keeps the system from correcting words in the fields inside.
        autocorrection_disabled(disabled: bool) |e| e.input.autocorrection = !disabled;
        /// Which letters the keyboard starts with a capital.
        text_input_autocapitalization(letters: TextInputAutocapitalization) |e| e.input.capitalization = letters;
        /// Whether the fields inside have a border.
        text_field_style(style: TextFieldStyle) |e| e.text_field_style = style;
        /// When scrolling puts the keyboard away.
        scroll_dismisses_keyboard(mode: ScrollDismissesKeyboardMode) |e| e.scroll_dismisses = mode;
    }
    /// Runs when return is pressed in a text field inside this view.
    fn on_submit(self, action: impl FnMut() + 'static) -> impl View {
        let action = shared(action);
        EnvModified::new(self, move |e: &mut Env| e.submit.insert(0, action))
    }
    /// Keeps a `#[focus_state]` true while the field has focus. Writing to the
    /// state moves the focus.
    fn focused(self, condition: impl Into<Binding<bool>>) -> impl View {
        let state = condition.into();
        let read = state.clone();
        let link = FocusLink { is_on: Rc::new(move || read.get()), set: Rc::new(move |on| state.set(on)) };
        EnvModified::new(self, move |e: &mut Env| e.focus_links.push(link))
    }
    /// [`ViewExt::focused`] for a state that says which of several fields has
    /// focus, if any.
    fn focused_equals<T: PartialEq + Clone + 'static>(self, state: impl Into<Binding<Option<T>>>, value: T) -> impl View {
        let state = state.into();
        let (read, mine) = (state.clone(), value.clone());
        let is_on = move || read.get().as_ref() == Some(&mine);
        let link = FocusLink { is_on: Rc::new(is_on), set: Rc::new(move |on| state.set(on.then(|| value.clone()))) };
        EnvModified::new(self, move |e: &mut Env| e.focus_links.push(link))
    }

    // Interaction

    /// Recognizes a gesture, unless one in a view inside comes first.
    fn gesture(self, gesture: impl crate::gesture::Gesture) -> impl View {
        attached(self, Attached::new(gesture, Rank::Normal))
    }
    /// Recognizes a gesture before those of the views inside.
    fn high_priority_gesture(self, gesture: impl crate::gesture::Gesture) -> impl View {
        attached(self, Attached::new(gesture, Rank::High))
    }
    /// Recognizes a gesture at the same time as those of the views inside.
    fn simultaneous_gesture(self, gesture: impl crate::gesture::Gesture) -> impl View {
        attached(self, Attached::new(gesture, Rank::Simultaneous))
    }
    /// Runs an action when the view is tapped. Use a [`Button`](super::Button()) where
    /// that is what it is.
    fn on_tap_gesture(self, action: impl FnMut() + 'static) -> impl View {
        self.on_tap_gesture_count(1, action)
    }
    /// The same for several taps. In `ui!`: `.onTapGesture(count: 2) { .. }`.
    fn on_tap_gesture_count(self, count: u32, action: impl FnMut() + 'static) -> impl View {
        let action = shared(action);
        self.gesture(TapGesture().count(count).on_ended(move |()| action()))
    }
    /// Runs an action when a finger rests on the view for half a second.
    fn on_long_press_gesture(self, action: impl FnMut() + 'static) -> impl View {
        self.on_long_press_gesture_with(0.5, 10.0, action, |_| {})
    }
    /// The same with a duration in seconds, how far the finger may wander, and
    /// something to tell when it lands and lifts. In `ui!`:
    /// `.onLongPressGesture(minimumDuration: 1) { .. } onPressingChanged: { |down| .. }`.
    fn on_long_press_gesture_with(
        self,
        minimum_duration: impl Into<f64>,
        maximum_distance: impl Into<f64>,
        action: impl FnMut() + 'static,
        on_pressing_changed: impl Fn(bool) + 'static,
    ) -> impl View {
        let action = shared(action);
        let press = LongPressGesture().minimum_duration(minimum_duration).maximum_distance(maximum_distance).pressing(on_pressing_changed);
        self.gesture(press.on_ended(move |_| action()))
    }
    /// Has a key on an attached keyboard do what a tap on the first button or toggle
    /// in this view does: `.keyboardShortcut("s")` for command and S. What is
    /// disabled, hidden or behind a sheet does not react.
    fn keyboard_shortcut(self, shortcut: impl Into<KeyboardShortcut>) -> impl View {
        let shortcut = shortcut.into();
        let is_default = shortcut == KeyboardShortcut::DEFAULT_ACTION;
        EnvModified::new(self.element(ShortcutEl(shortcut)), move |e: &mut Env| e.default_action = is_default)
    }
    /// The same with other modifiers, or with none. In `ui!`:
    /// `.keyboardShortcut("s", modifiers: [.command, .shift])`.
    fn keyboard_shortcut_with(self, key: impl Into<KeyEquivalent>, modifiers: impl IntoIterator<Item = EventModifiers>) -> impl View {
        self.keyboard_shortcut(KeyboardShortcut::new(key, modifiers))
    }
    /// Says when the pointer of a trackpad or a mouse comes above the view, and
    /// when it leaves. Fingers do not count.
    fn on_hover(self, action: impl Fn(bool) + 'static) -> impl View {
        self.element(hover::HoverEl(Rc::new(action)))
    }
    /// Shows when such a pointer is above the view.
    fn hover_effect(self, effect: HoverEffect) -> impl View {
        hover::Hovered(self, effect)
    }
    /// Lets touches go through to what is behind.
    fn allows_hit_testing(self, enabled: bool) -> impl View {
        self.element(HitTesting(enabled, false))
    }

    /// Lets a value be dragged out of the view, by holding it and moving the
    /// finger to a [`drop_destination`](ViewExt::drop_destination) for its type.
    fn draggable<T: Clone + 'static>(self, value: T) -> impl View {
        self.draggable_preview(value, ())
    }
    /// The same, showing another view under the finger. In `ui!`:
    /// `.draggable(card.clone()) { Label("Card", systemImage: "folder") }`.
    fn draggable_preview<T: Clone + 'static>(self, value: T, preview: impl View) -> impl View {
        drops::Draggable { content: self, value: Rc::new(move || Rc::new(value.clone())), preview }
    }
    /// Takes values of one type that are dropped on the view. `action` gets them
    /// with the place, and returns whether it wanted them. `is_targeted` is told
    /// when one is above the view. In `ui!`:
    /// `.dropDestination(for: Card) { |cards, _| .. true } isTargeted: { |over| self.over = over }`.
    fn drop_destination<T: Clone + 'static>(self, action: impl Fn(Vec<T>, Point) -> bool + 'static, is_targeted: impl Fn(bool) + 'static) -> impl View {
        self.element(drops::DropEl::new(action, is_targeted))
    }
    /// Moves the icons in the view as long as `is_active` is true, and then to the
    /// end of what they do: `.symbolEffect(.pulse)`, `.symbolEffect(.rotate, isActive:
    /// self.is_loading.get())`.
    fn symbol_effect(self, effect: SymbolEffect, is_active: bool) -> impl View {
        symbol_effect::Effected { content: self, effect, when: symbol_effect::When::Is(is_active) }
    }
    /// The same once, whenever a value changes: `.symbolEffect(.bounce, value:
    /// self.likes.get())`.
    fn symbol_effect_value<T: PartialEq + Clone + 'static>(self, effect: SymbolEffect, value: T) -> impl View {
        symbol_effect::Effected { content: self, effect, when: symbol_effect::When::Changes(motion::Trigger::new(value)) }
    }
    /// Lets the user feel something when `trigger` changes, on devices that can:
    /// `.sensoryFeedback(.success, trigger: self.saved.get())`.
    fn sensory_feedback<T: PartialEq + Clone + 'static>(self, kind: SensoryFeedback, trigger: T) -> impl View {
        self.sensory_feedback_for(trigger, move |_, _| Some(kind))
    }
    /// The same, deciding by the old and the new value what there is to feel.
    fn sensory_feedback_for<T: PartialEq + Clone + 'static>(self, trigger: T, kind: impl Fn(T, T) -> Option<SensoryFeedback> + 'static) -> impl View {
        self.on_change(trigger, move |old, new| kind(old, new).into_iter().for_each(feedback))
    }

    // Lifecycle

    /// Runs once, after the view first appears.
    fn on_appear(self, action: impl Fn() + 'static) -> impl View {
        let action = Rc::new(action);
        self.hook(move |cx| {
            cx.scope("appear", |cx| {
                if cx.first_appearance() {
                    cx.store.callbacks.push(action);
                }
            })
        })
    }
    /// Runs an action when the view is gone.
    fn on_disappear(self, action: impl Fn() + 'static) -> impl View {
        let action = Rc::new(action);
        self.hook(move |cx| cx.scope("disappear", |cx| cx.on_disappear(action)))
    }
    /// Runs when the app is opened with an address: a link of a scheme or a
    /// domain that belongs to the app. In `ui!`: `.onOpenURL { |url| .. }`.
    fn on_open_url(self, action: impl Fn(String) + 'static) -> impl View {
        let action: Rc<dyn Fn(String)> = Rc::new(action);
        self.hook(move |cx| {
            cx.scope("open url", |cx| {
                let own = cx.local(crate::element::UrlAction::default);
                if own.replace(Some(action)).is_none() {
                    cx.store.open_url.push(Rc::downgrade(&own));
                }
            })
        })
    }
    /// Runs asynchronous work from when the view appears until it is done or the
    /// view disappears. In `ui!`: `.task { self.items = load().await }`.
    ///
    /// The work runs on the main thread, where it can write state; see
    /// [`task`](crate::task) for blocking work and for Tokio.
    fn task<W: Future<Output = ()> + 'static>(self, action: impl Fn() -> W + 'static) -> impl View {
        self.task_id((), action)
    }
    /// The same, but cancels the work and starts anew whenever `id` changes. In
    /// `ui!`: `.task(id: self.query.get()) { .. }`.
    fn task_id<T: PartialEq + Clone + 'static, W: Future<Output = ()> + 'static>(self, id: T, action: impl Fn() -> W + 'static) -> impl View {
        let action = Rc::new(action);
        self.hook(move |cx| {
            let running = cx.scope("task", |cx| cx.local(|| (RefCell::new(None::<T>), RefCell::new(None::<Tied>))));
            if running.0.borrow().as_ref() == Some(&id) {
                return;
            }
            *running.0.borrow_mut() = Some(id);
            cx.store.callbacks.push(Rc::new(move || {
                // The old one ends before the new one begins.
                running.1.take();
                let task = Tied(Task::new(action()));
                running.1.replace(Some(task));
            }));
        })
    }
    /// Calls `action(old, new)` when `value` changes between updates.
    fn on_change<T: PartialEq + Clone + 'static>(self, value: T, action: impl Fn(T, T) + 'static) -> impl View {
        let action = Rc::new(action);
        self.hook(move |cx| {
            let last = cx.local(|| RefCell::new(None::<T>));
            let old = last.borrow_mut().replace(value.clone());
            if let Some(old) = old.filter(|o| *o != value) {
                cx.store.callbacks.push(Rc::new(move || action(old.clone(), value.clone())));
            }
        })
    }

    // Lists

    /// Shows `background` instead of the card behind this row of a list.
    fn list_row_background(self, background: impl View) -> impl View {
        WithTrait(self, RowTrait::Background(AnyView::new(background)))
    }
    /// Shows or hides the lines above and below this row.
    fn list_row_separator(self, visibility: Visibility) -> impl View {
        self.list_row_separator_edges(visibility, Edge::VERTICAL)
    }
    /// The same for one of them: `.listRowSeparator(.hidden, edges: .bottom)`.
    fn list_row_separator_edges(self, visibility: Visibility, edges: Edge) -> impl View {
        WithTrait(self, RowTrait::Separator(visibility, edges))
    }
    /// Space around the content of this row: `.listRowInsets(EdgeInsets(top: 0, leading: 60, bottom: 0, trailing: 0))`.
    fn list_row_insets(self, insets: Insets) -> impl View {
        WithTrait(self, RowTrait::Insets(insets))
    }
    /// Buttons that show when this row of a list is swiped. Swiping all the way
    /// runs the first of them if `allows_full_swipe` is true.
    fn swipe_actions(self, edge: HorizontalEdge, allows_full_swipe: bool, actions: impl View) -> impl View {
        WithTrait(self, RowTrait::Swipe(edge, allows_full_swipe, AnyView::new(actions)))
    }
    /// Keeps this row of a `ForEach` with `.on_delete(..)`.
    fn delete_disabled(self, disabled: bool) -> impl View {
        WithTrait(self, RowTrait::DeleteDisabled(disabled))
    }
    /// Keeps this row of a `ForEach` with `.on_move(..)` where it is.
    fn move_disabled(self, disabled: bool) -> impl View {
        WithTrait(self, RowTrait::MoveDisabled(disabled))
    }
    /// The value that this view stands for in a picker or the selection of a list.
    fn tag<T: 'static>(self, value: T) -> impl View {
        Tagged(self, Rc::new(value))
    }
    /// Shows a number or a word at the end of a row, or on the icon of a tab.
    fn badge(self, badge: impl IntoBadge) -> impl View {
        Badged(self, badge.into_badge())
    }
    /// Keeps the edit mode of the lists inside in a value of your own.
    fn edit_mode(self, mode: impl Into<Binding<EditMode>>) -> impl View {
        let mode = mode.into();
        EnvModified::new(self, move |e: &mut Env| (e.edit_mode, e.edit_given) = (Some(mode), true))
    }
    /// Lets the user pull the scroll views inside down to load anew. In `ui!`:
    /// `.refreshable { self.items = load().await }`.
    fn refreshable<W: Future<Output = ()> + 'static>(self, action: impl Fn() -> W + 'static) -> impl View {
        scroll::Refreshable { content: self, action: Rc::new(move || Box::pin(action()) as LocalFuture) }
    }

    // Scrolling

    /// Where the scroll views inside come to rest.
    fn scroll_target_behavior(self, behavior: ScrollTargetBehavior) -> impl View {
        EnvModified::new(self, move |e: &mut Env| e.scroll_targets = Some(behavior))
    }
    /// Makes the views in this stack the ones that `.viewAligned` aligns.
    fn scroll_target_layout(self) -> impl View {
        scroll::target_layout(self)
    }
    /// Keeps the id of the view at the top of a scroll view in `id`, and scrolls
    /// to a view when it is set. Ids are those of `.id(..)` and `ForEach`.
    fn scroll_position<T: Hash + Clone + 'static>(self, id: impl Into<Binding<Option<T>>>) -> impl View {
        self.scroll_position_anchor(id, Alignment::TOP_LEADING)
    }
    /// The same for another part of the scroll view, such as its middle.
    fn scroll_position_anchor<T: Hash + Clone + 'static>(self, id: impl Into<Binding<Option<T>>>, anchor: UnitPoint) -> impl View {
        scroll::WithPosition { content: self, binding: id.into(), anchor }
    }
    /// Lets code scroll the scroll view inside to an edge, a view or a point. In
    /// `ui!`: `.scrollPosition($position)`.
    fn scroll_position_goal(self, position: impl Into<Binding<super::ScrollPosition>>) -> impl View {
        scroll::WithGoal(self, position.into())
    }
    /// Which part of the content the scroll views inside show first, such as the
    /// end of a chat: `.defaultScrollAnchor(.bottom)` in `ui!`. They stay there
    /// when the content or the keyboard changes, until the user scrolls away.
    fn default_scroll_anchor(self, anchor: UnitPoint) -> impl View {
        EnvModified::new(self, move |e: &mut Env| e.scroll_anchor = Some(anchor))
    }
    /// Calls `action(old, new)` when the value that `of` makes from where a scroll
    /// view inside is has changed, and once at the start. In `ui!`:
    /// `.onScrollGeometryChange(for: bool) { |g| g.content_offset.y > 200.0 } action: { |_, far| self.far = far }`.
    /// Ask for no more than you need: a value that is new in every frame runs the
    /// action as often.
    fn on_scroll_geometry_change<T: PartialEq + Clone + 'static>(
        self,
        of: impl Fn(ScrollGeometry) -> T + 'static,
        action: impl Fn(T, T) + 'static,
    ) -> impl View {
        scroll::GeometryWatch { content: self, of: Rc::new(of), action: Rc::new(action) }
    }
    /// Calls `action(old, new)` when a scroll view inside starts to move, comes to
    /// rest, or goes on without the finger.
    fn on_scroll_phase_change(self, action: impl Fn(ScrollPhase, ScrollPhase) + 'static) -> impl View {
        self.on_scroll_phase_change_with(move |old, new, _| action(old, new))
    }
    /// The same, and says where the scroll view is and how fast. In `ui!`:
    /// `.onScrollPhaseChange { |old, new, context| .. }`.
    fn on_scroll_phase_change_with(self, action: impl Fn(ScrollPhase, ScrollPhase, ScrollPhaseChangeContext) + 'static) -> impl View {
        scroll::PhaseWatch(self, Rc::new(action))
    }
    /// Space around the content of the scroll views inside.
    fn content_margins(self, margins: impl IntoPadding) -> impl View {
        let margins = margins.into_insets();
        EnvModified::new(self, move |e: &mut Env| e.content_margins = margins)
    }

    // Identity and animation

    /// Ties the view's identity to `key`: a new key means a new view, with
    /// fresh state.
    fn id<K: Hash + Clone + 'static>(self, key: K) -> Identified<Self, K> {
        Identified { content: self, key }
    }
    /// Skips this view when `==` calls it equal to the last one. Views are
    /// skipped by themselves if every field is equal; this is for views with
    /// fields that cannot be compared, or that do not all matter.
    fn equatable(self) -> impl View
    where
        Self: PartialEq,
    {
        Equatable(self)
    }
    /// Animates changes in this view whenever `value` differs from last time.
    fn animation<T: PartialEq + Clone + 'static>(self, animation: Animation, value: T) -> impl View {
        Animated { content: self, animation, value }
    }
    /// How the view comes and goes when that is animated: `.transition(.move(edge:
    /// .bottom))`. Otherwise it fades.
    fn transition(self, transition: Transition) -> impl View {
        self.element(TransitionEl(transition))
    }
    /// Says that this view is the same thing as others with this id in the
    /// namespace. When one takes the place of another in an animation, it flies
    /// from there to its own place. In `ui!`:
    /// `.matchedGeometryEffect(id: "photo", in: self.space)`.
    fn matched_geometry_effect(self, id: impl Hash, within: Namespace) -> impl View {
        self.matched_geometry_effect_with(id, within, MatchedGeometryProperties::Frame, Alignment::CENTER, true)
    }
    /// Says what to take from the other view, and which points of the two lie on
    /// each other. A view that is not the source always follows the one that is,
    /// such as a line under the chosen one of several titles.
    fn matched_geometry_effect_with(
        self,
        id: impl Hash,
        within: Namespace,
        properties: MatchedGeometryProperties,
        anchor: UnitPoint,
        is_source: bool,
    ) -> impl View {
        self.element(MatchedEl::new(&id, within, properties, anchor, is_source))
    }
    /// Chooses how the page that this view is in appears. In `ui!`:
    /// `.navigationTransition(.zoom(sourceID: photo.id, in: self.space))`.
    fn navigation_transition(self, transition: NavigationTransition) -> impl View {
        self.hook(move |cx| cx.tell_page(None, move |nav| navigation::set_transition(nav, transition)))
    }
    /// Marks the view that a page with `.navigationTransition(.zoom(..))` grows
    /// out of.
    fn matched_transition_source(self, id: impl Hash, within: Namespace) -> impl View {
        self.element(navigation::TransitionSourceEl(MatchKey(within.0, hash_of(&id))))
    }
    /// How content disappears under the bars at some edges of the scroll views
    /// inside. In `ui!`: `.scrollEdgeEffectStyle(.soft, for: .bottom)`.
    fn scroll_edge_effect_style(self, style: ScrollEdgeEffectStyle, edges: Edge) -> impl View {
        EnvModified::new(self, move |e: &mut Env| {
            if edges.contains(Edge::TOP) {
                e.scroll_edges.0 = style;
            }
            if edges.contains(Edge::BOTTOM) {
                e.scroll_edges.1 = style;
            }
        })
    }
    /// Changes the view as it comes into sight in a scroll view and leaves again:
    /// `.scrollTransition { |effect, phase| effect.opacity(if phase.is_identity() { 1.0 } else { 0.3 }) }`.
    fn scroll_transition(self, effect: impl Fn(VisualEffect, ScrollTransitionPhase) -> VisualEffect + 'static) -> impl View {
        self.element(ScrollTransitionEl { effect: Rc::new(effect), axis: None, now: Cell::new(VisualEffect::NONE) })
    }
    /// Shows the view in one phase after the other: for ever, or once whenever
    /// `trigger` changes if that is not `None`. In `ui!`:
    /// `.phaseAnimator([0.0, 1.0]) { |view, phase| view.opacity(phase) } animation: { |_| .bouncy }`.
    fn phase_animator<P: Clone + 'static, V: View>(self, phases: impl IntoIterator<Item = P>, content: impl Fn(Self, P) -> V + 'static) -> PhaseAnimator<P> {
        PhaseAnimator(phases, move |p| content(self.clone(), p))
    }
    /// Shows the view for a value that moves along keyframes. In `ui!`:
    /// `.keyframeAnimator(initialValue: 1.0, trigger: ..) { |view, scale| view.scaleEffect(scale) } keyframes: { |_| .. }`.
    fn keyframe_animator<T: Clone + 'static, V: View>(self, initial_value: T, content: impl Fn(Self, T) -> V + 'static) -> KeyframeAnimator<T> {
        KeyframeAnimator(initial_value, move |v| content(self.clone(), v))
    }

    // Containers

    /// Sets the width of the column of a split view that this is in. In `ui!` also
    /// `.navigationSplitViewColumnWidth(min: 200, ideal: 260, max: 320)`.
    fn navigation_split_view_column_width(self, width: impl Into<f64>) -> impl View {
        super::split::ColumnWidth(self, width.into())
    }
    /// The title of the page this view is on.
    fn navigation_title(self, title: impl Into<LocalizedStringResource>) -> impl View {
        let title = title.into();
        self.hook(move |cx| {
            let title = title.plain(&cx.env.locale);
            cx.tell_page(Some(hash(&title)), move |nav| title.clone_into(&mut nav.title.borrow_mut()));
        })
    }
    /// A second line under the title of the page.
    fn navigation_subtitle(self, subtitle: impl Into<LocalizedStringResource>) -> impl View {
        let subtitle = subtitle.into();
        self.hook(move |cx| {
            let subtitle = subtitle.plain(&cx.env.locale);
            cx.tell_page(Some(hash(&subtitle)), move |nav| subtitle.clone_into(&mut nav.subtitle.borrow_mut()));
        })
    }
    /// Makes the small title of the page a button that opens a menu. In `ui!`:
    /// `.toolbarTitleMenu { Button("Rename") { .. } }`.
    fn toolbar_title_menu(self, items: impl View) -> impl View {
        self.hook(move |cx| cx.tell_page(None, move |nav| *nav.title_menu.borrow_mut() = Some(AnyView::new(items.clone()))))
    }
    /// What is behind the navigation bar once content has scrolled under it, instead
    /// of a blur: `.toolbarBackground(.orange, for: .navigationBar)`. The bar of tabs
    /// floats, and has none.
    fn toolbar_background(self, style: impl Into<Fill>, bar: ToolbarPlacement) -> impl View {
        let style = style.into();
        self.hook(move |cx| {
            if bar == ToolbarPlacement::NavigationBar {
                cx.tell_page(None, move |nav| *nav.background.borrow_mut() = Some(style.clone()));
            }
        })
    }
    /// Shows what is behind the navigation bar always, or never.
    fn toolbar_background_visibility(self, visibility: Visibility, bar: ToolbarPlacement) -> impl View {
        self.hook(move |cx| {
            if bar == ToolbarPlacement::NavigationBar {
                cx.tell_page(Some(hash(&visibility)), move |nav| nav.background_visibility.set(visibility));
            }
        })
    }
    /// Light or dark glass and text in the navigation bar, whatever the page has.
    fn toolbar_color_scheme(self, scheme: impl Into<Option<ColorScheme>>, bar: ToolbarPlacement) -> impl View {
        let scheme = scheme.into();
        self.hook(move |cx| {
            if bar == ToolbarPlacement::NavigationBar {
                cx.tell_page(None, move |nav| nav.scheme.set(scheme));
            }
        })
    }
    /// A large title that shrinks when scrolling, or always a small one.
    fn navigation_bar_title_display_mode(self, mode: TitleDisplayMode) -> impl View {
        let inline = mode == TitleDisplayMode::Inline;
        self.hook(move |cx| cx.tell_page(Some(hash(&inline)), move |nav| nav.inline.set(inline)))
    }
    /// Sets the appearance of the whole window.
    fn preferred_color_scheme(self, scheme: impl Into<Option<ColorScheme>>) -> impl View {
        let scheme = scheme.into();
        self.hook(move |cx| {
            let id = cx.id;
            cx.entry();
            match cx.store.schemes.iter_mut().find(|(i, _)| *i == id) {
                Some((_, s)) => *s = scheme,
                None => cx.store.schemes.push((id, scheme)),
            }
        })
    }
    /// Adds a search field to the page, at the bottom of the screen.
    fn searchable(self, text: impl Into<Binding<String>>, prompt: impl Into<LocalizedStringResource>) -> impl View {
        searched(self, toolbar::Search { text: text.into(), prompt: prompt.into(), presented: None })
    }
    /// The same, with a value that says whether the user is searching. Setting it
    /// begins and ends the search. In `ui!`: `.searchable(text: $query, isPresented: $searching)`.
    fn searchable_presented(
        self,
        text: impl Into<Binding<String>>,
        is_presented: impl Into<Binding<bool>>,
        prompt: impl Into<LocalizedStringResource>,
    ) -> impl View {
        searched(self, toolbar::Search { text: text.into(), prompt: prompt.into(), presented: Some(is_presented.into()) })
    }
    /// Shows views in place of the page while the user is searching, until one
    /// with `.search_completion(..)` is tapped. No views show the page.
    fn search_suggestions(self, suggestions: impl View) -> impl View {
        self.hook(move |cx| cx.tell_page(None, move |nav| *nav.suggestions.borrow_mut() = Some(AnyView::new(suggestions.clone()))))
    }
    /// Has a tap on this suggestion put `text` into the search field.
    fn search_completion(self, text: impl Into<String>) -> impl View {
        toolbar::Completion(self, text.into())
    }
    /// Lets the user narrow a search down to a part, chosen from views with a
    /// `.tag(..)` each.
    fn search_scopes<T: PartialEq + Clone + 'static>(self, scope: impl Into<Binding<T>>, scopes: impl View) -> impl View {
        self.search_scopes_activation(scope, SearchScopeActivation::Automatic, scopes)
    }
    /// The same, with when they show. In `ui!`:
    /// `.searchScopes($scope, activation: .onSearchPresentation) { .. }`.
    fn search_scopes_activation<T: PartialEq + Clone + 'static>(
        self,
        scope: impl Into<Binding<T>>,
        activation: SearchScopeActivation,
        scopes: impl View,
    ) -> impl View {
        let scopes = toolbar::Scopes { picker: AnyView::new(Picker("Scope", scope, scopes).labels_hidden()), activation };
        self.hook(move |cx| cx.tell_page(None, move |nav| *nav.scopes.borrow_mut() = Some(scopes.clone())))
    }
    /// Fills the page's bars. Items go to the trailing end of the navigation
    /// bar unless a [`struct@ToolbarItem`] says otherwise.
    fn toolbar(self, items: impl View) -> impl View {
        self.hook(move |cx| cx.tell_page(None, move |nav| *nav.toolbar.borrow_mut() = Some(AnyView::new(items.clone()))))
    }
    /// Hides a bar while this page shows, or brings it back. In `ui!`:
    /// `.toolbar(.hidden, for: .tabBar)`.
    fn toolbar_visibility(self, visibility: Visibility, bar: ToolbarPlacement) -> impl View {
        let hidden = visibility == Visibility::Hidden;
        self.hook(move |cx| match bar {
            ToolbarPlacement::NavigationBar => cx.tell_page(Some(hash(&hidden)), move |nav| nav.hides_bar.set(hidden)),
            ToolbarPlacement::TabBar => cx.tell_tab_bar(hidden),
        })
    }
    /// Leaves out the button that goes back. Swiping from the edge still does.
    fn navigation_bar_back_button_hidden(self, hidden: bool) -> impl View {
        self.hook(move |cx| cx.tell_page(Some(hash(&hidden)), move |nav| nav.hides_back.set(hidden)))
    }
    /// Names this child of a [`TabView`](struct@super::TabView) in its tab bar.
    fn tab_item(self, title: impl Into<LocalizedStringResource>, icon: impl Into<Symbol>) -> impl View {
        let (title, icon) = (title.into(), icon.into());
        self.hook(move |cx| {
            let title = title.plain(&cx.env.locale);
            let section = cx.env.tab_section.clone();
            cx.tell_tab(TabItem { title, icon, searches: false, badge: None, section });
        })
    }
    /// Shows `content` over the screen while `is_presented` is true.
    fn sheet<V: View>(self, is_presented: impl Into<Binding<bool>>, content: impl Fn() -> V + 'static) -> impl View {
        self.sheet_dismissed(is_presented, || {}, content)
    }
    /// The same, and calls `on_dismiss` once it is gone. In `ui!`:
    /// `.sheet(isPresented: $open, onDismiss: { .. }) { .. }`.
    fn sheet_dismissed<V: View>(self, is_presented: impl Into<Binding<bool>>, on_dismiss: impl Fn() + 'static, content: impl Fn() -> V + 'static) -> impl View {
        presented(self, false, is_presented.into(), Rc::new(on_dismiss), content)
    }
    /// Shows `content` for the value in `item` while there is one. In `ui!`:
    /// `.sheet(item: $chosen) { |item| .. }`.
    fn sheet_item<T: Clone + 'static, V: View>(self, item: impl Into<Binding<Option<T>>>, content: impl Fn(T) -> V + 'static) -> impl View {
        presented_item(self, false, item.into(), content)
    }
    /// Shows `content` as a screen of its own, which does not follow a finger.
    fn full_screen_cover<V: View>(self, is_presented: impl Into<Binding<bool>>, content: impl Fn() -> V + 'static) -> impl View {
        self.full_screen_cover_dismissed(is_presented, || {}, content)
    }
    /// The same, and calls `on_dismiss` once it is gone.
    fn full_screen_cover_dismissed<V: View>(
        self,
        is_presented: impl Into<Binding<bool>>,
        on_dismiss: impl Fn() + 'static,
        content: impl Fn() -> V + 'static,
    ) -> impl View {
        presented(self, true, is_presented.into(), Rc::new(on_dismiss), content)
    }
    /// Covers the screen while there is an item, with a view for it.
    fn full_screen_cover_item<T: Clone + 'static, V: View>(self, item: impl Into<Binding<Option<T>>>, content: impl Fn(T) -> V + 'static) -> impl View {
        presented_item(self, true, item.into(), content)
    }
    /// The heights a sheet can rest at, one or several; applied to the sheet's
    /// content. It opens at the lowest, and can be dragged between them.
    fn presentation_detents(self, detents: impl IntoDetents) -> impl View {
        let detents = detents.into_detents();
        self.hook(move |cx| cx.tell_sheet(move |s| s.ask_for(&detents, None)))
    }
    /// The same, and keeps the one that the sheet is at in `selection`.
    fn presentation_detents_selection(self, detents: impl IntoDetents, selection: impl Into<Binding<PresentationDetent>>) -> impl View {
        let (detents, selection) = (detents.into_detents(), selection.into());
        self.hook(move |cx| cx.tell_sheet(move |s| s.ask_for(&detents, Some(&selection))))
    }
    /// Shows or hides the grabber of the sheet this is in. By itself it shows
    /// when there are several detents.
    fn presentation_drag_indicator(self, visibility: Visibility) -> impl View {
        self.hook(move |cx| cx.tell_sheet(move |s| s.indicator.set(visibility)))
    }
    /// What is behind the content of the sheet or the cover this is in, instead of
    /// what the system has there: `.presentationBackground(.yellow)`, a material, or
    /// a view in braces. A sheet of glass stays glass where nothing covers it.
    fn presentation_background(self, background: impl View) -> impl View {
        self.hook(move |cx| cx.tell_sheet(move |s| *s.backdrop.borrow_mut() = Some(AnyView::new(background.clone()))))
    }
    /// How round the corners of the sheet are that this is in.
    fn presentation_corner_radius(self, radius: impl Into<f64>) -> impl View {
        let radius = length(radius);
        self.hook(move |cx| cx.tell_sheet(move |s| s.corner.set(radius)))
    }
    /// Keeps the sheet this is in open until a button closes it.
    fn interactive_dismiss_disabled(self, disabled: bool) -> impl View {
        self.hook(move |cx| cx.tell_sheet(move |s| s.locked.set(disabled)))
    }
    /// Shows a page for every value of type `T` in the path of the
    /// `NavigationStack` around this view. In `ui!`:
    /// `.navigationDestination(for: Fruit) { |fruit| FruitPage(fruit) }`.
    fn navigation_destination<T: Clone + 'static, V: View>(self, destination: impl Fn(T) -> V + 'static) -> impl View {
        let destination = Rc::new(destination);
        self.hook(move |cx| navigation::destination(cx, destination))
    }
    /// Shows a page while `is_presented` is true. In `ui!`:
    /// `.navigationDestination(isPresented: $open) { .. }`.
    fn navigation_destination_presented<V: View>(self, is_presented: impl Into<Binding<bool>>, destination: impl Fn() -> V + 'static) -> impl View {
        let (shown, make) = (is_presented.into(), Rc::new(move || AnyView::new(destination())));
        self.presenter(move |cx| navigation::bound_destination(cx, shown.clone(), make.clone()))
    }
    /// Shows a page for the value in `item` while there is one. In `ui!`:
    /// `.navigationDestination(item: $chosen) { |item| .. }`.
    fn navigation_destination_item<T: Clone + 'static, V: View>(
        self,
        item: impl Into<Binding<Option<T>>>,
        destination: impl Fn(T) -> V + 'static,
    ) -> impl View {
        let (item, make) = (item.into(), Rc::new(destination));
        self.presenter(move |cx| {
            // Still shown while the page goes away.
            let last = cx.scope("item", |cx| cx.local(|| RefCell::new(None::<T>)));
            if let Some(value) = item.get() {
                last.replace(Some(value));
            }
            let (read, write, make) = (item.clone(), item.clone(), make.clone());
            let shown = Binding::new(
                move || read.get().is_some(),
                move |on: bool| {
                    if !on {
                        write.set(None)
                    }
                },
            );
            let value = move || last.borrow().clone();
            navigation::bound_destination(cx, shown, Rc::new(move || AnyView::new(value().map(|v| make(v)))));
        })
    }
    /// Shows a modal alert with buttons made by `actions`. Any of them closes it.
    fn alert_with(
        self,
        title: impl Into<LocalizedStringResource>,
        is_presented: impl Into<Binding<bool>>,
        actions: impl View,
        message: impl View,
    ) -> impl View {
        let (title, binding) = (title.into(), is_presented.into());
        self.presenter(move |cx| presentation::build_alert(cx, binding.clone(), title.clone(), actions.clone(), message.clone()))
    }
    /// Asks before doing something that matters, next to the view that asks.
    /// Any button closes the dialog; so does a tap outside it. As in SwiftUI, the
    /// title is not shown: see [`ViewExt::confirmation_dialog_with`].
    fn confirmation_dialog(
        self,
        title: impl Into<LocalizedStringResource>,
        is_presented: impl Into<Binding<bool>>,
        actions: impl View,
        message: impl View,
    ) -> impl View {
        self.confirmation_dialog_with(title, is_presented, Visibility::Automatic, actions, message)
    }
    /// The same, and says whether the title is shown. In `ui!`:
    /// `.confirmationDialog("Delete it?", isPresented: $asks, titleVisibility: .visible) { .. }`.
    fn confirmation_dialog_with(
        self,
        title: impl Into<LocalizedStringResource>,
        is_presented: impl Into<Binding<bool>>,
        title_visibility: Visibility,
        actions: impl View,
        message: impl View,
    ) -> impl View {
        let title = (title_visibility == Visibility::Visible).then(|| title.into());
        popups::confirmation_dialog(self, title, is_presented.into(), actions, message)
    }
    /// Shows `content` in a pane that points at this view.
    fn popover(self, is_presented: impl Into<Binding<bool>>, content: impl View) -> impl View {
        popups::popover(self, is_presented.into(), content)
    }
    /// Shows a menu when this view is held.
    fn context_menu(self, items: impl View) -> impl View {
        popups::context_menu(self, items, None)
    }
    /// The same, with another view in place of this one while the menu is open.
    /// In `ui!`: `.contextMenu { items } preview: { view }`.
    fn context_menu_with_preview(self, items: impl View, preview: impl View) -> impl View {
        popups::context_menu(self, items, Some(AnyView::new(preview)))
    }
    /// Shows a modal alert. Any button closes it.
    fn alert(
        self,
        title: impl Into<LocalizedStringResource>,
        is_presented: impl Into<Binding<bool>>,
        message: impl Into<LocalizedStringResource>,
        buttons: impl Into<Vec<AlertButton>>,
    ) -> impl View {
        let mut buttons: Vec<AlertButton> = buttons.into();
        if buttons.is_empty() {
            buttons.push(AlertButton::cancel("OK"));
        }
        let buttons: Vec<_> = buttons.into_iter().map(AlertButton::view).collect();
        self.alert_with(title, is_presented, buttons, presentation::Message(message.into()))
    }
}
impl<V: View> ViewExt for V {}

fn searched(page: impl View, search: toolbar::Search) -> impl View {
    page.hook(move |cx| cx.tell_page(None, move |nav| *nav.search.borrow_mut() = Some(search.clone())))
}
fn presented<V: View>(on: impl View, cover: bool, shown: Binding<bool>, on_dismiss: Rc<dyn Fn()>, content: impl Fn() -> V + 'static) -> impl View {
    on.presenter(move |cx| presentation::build_sheet(cx, cover, shown.clone(), Some(on_dismiss.clone()), || AnyView::new(content())))
}
fn presented_item<T: Clone + 'static, V: View>(on: impl View, cover: bool, item: Binding<Option<T>>, content: impl Fn(T) -> V + 'static) -> impl View {
    on.presenter(move |cx| presentation::build_item_sheet(cx, cover, item.clone(), None, |v| AnyView::new(content(v))))
}

fn attached(view: impl View, gesture: Attached) -> impl View {
    view.element(GestureEl(Gesture { attached: vec![gesture], ..Gesture::default() }))
}

/// An axis in space, with numbers of any type.
pub trait IntoAxis3D {
    #[doc(hidden)]
    fn into_axis(self) -> (f64, f64, f64);
}
impl<X: Into<f64>, Y: Into<f64>, Z: Into<f64>> IntoAxis3D for (X, Y, Z) {
    fn into_axis(self) -> (f64, f64, f64) {
        (self.0.into(), self.1.into(), self.2.into())
    }
}

/// What `.alignment_guide(..)` accepts: a horizontal or a vertical alignment.
pub trait AnyAlignment {
    #[doc(hidden)]
    fn parts(self) -> (Option<HorizontalAlignment>, Option<VerticalAlignment>);
}
impl AnyAlignment for HorizontalAlignment {
    fn parts(self) -> (Option<HorizontalAlignment>, Option<VerticalAlignment>) {
        (Some(self), None)
    }
}
impl AnyAlignment for VerticalAlignment {
    fn parts(self) -> (Option<HorizontalAlignment>, Option<VerticalAlignment>) {
        (None, Some(self))
    }
}

#[derive(Clone)]
struct ShadowModified<V> {
    content: V,
    shadow: Shadow,
}
primitive!([V: View] ShadowModified<V>, |this, cx| {
    let color = this.shadow.color.resolve(cx.env.look());
    this.content.element(ShadowEl { shadow: this.shadow, color }).build(cx);
});
#[derive(Clone)]
struct BorderModified<V> {
    content: V,
    fill: Fill,
    width: f64,
}
primitive!([V: View] BorderModified<V>, |this, cx| {
    let paint = Paint::new(&this.fill, cx.env.look());
    this.content.element(Border { paint, width: this.width }).build(cx);
});
