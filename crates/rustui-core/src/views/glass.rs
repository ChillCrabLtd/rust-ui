//! Liquid Glass, the material of iOS 26's controls and bars.

use super::modifiers::ElementExt;
use super::shapes::solid;
use super::*;
use crate::accessibility::{AccessCx, AccessibilityTraits, combine};
use crate::animation::Animation;
use crate::element::*;
use crate::geometry::*;
use crate::scene::{self, DrawOp, GlassLayer, GlassShape, GlassTone};
use crate::state::{Binding, Scope, request_repaint};
use crate::style::*;
use crate::view::{View, primitive};
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;

/// A kind of glass, for [`ViewExt::glass_effect`]. As on iOS, it belongs on
/// controls that float above content rather than on the content itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    clear: bool,
    tint: Option<Color>,
    interactive: bool,
    /// The tint is the default accent colour, which turns grey behind a sheet.
    accent: bool,
}
impl Glass {
    /// Blurs what is behind it enough for text on top to stay legible.
    pub const REGULAR: Self = Glass { clear: false, tint: None, interactive: false, accent: false };
    /// Nearly transparent, for use over photos and video.
    pub const CLEAR: Self = Glass { clear: true, ..Self::REGULAR };

    /// Colours the glass.
    pub fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }
    pub(crate) fn accent(mut self) -> Self {
        self.accent = true;
        self
    }
    /// Makes the glass swell and glow under a finger.
    pub fn interactive(mut self) -> Self {
        self.interactive = true;
        self
    }
}

/// The outline of a piece of glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GlassOutline {
    Capsule,
    Rect(f64),
}
impl GlassOutline {
    pub const CAPSULE: Self = Self::Capsule;
    pub const CIRCLE: Self = Self::Capsule;
    /// A rectangle with continuous corners.
    pub fn rect(corner_radius: impl Into<f64>) -> Self {
        Self::Rect(corner_radius.into())
    }
}
impl Animatable for GlassOutline {}
impl Shape for GlassOutline {
    fn mirrors(&self) -> bool {
        false
    }
    fn path(&self, rect: Rect) -> BezPath {
        match *self {
            Self::Capsule => Capsule().path(rect),
            Self::Rect(r) => RoundedRectangle(r).path(rect),
        }
    }
}
impl From<Capsule> for GlassOutline {
    fn from(_: Capsule) -> Self {
        Self::Capsule
    }
}
impl From<Circle> for GlassOutline {
    fn from(_: Circle) -> Self {
        Self::Capsule
    }
}
impl From<RoundedRectangle> for GlassOutline {
    fn from(r: RoundedRectangle) -> Self {
        Self::Rect(r.radius())
    }
}

/// Glass resolved for an appearance.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub tone: GlassTone,
    /// How much of the picture behind stays sharp.
    pub clarity: f32,
    pub refraction: f32,
    pub shadow: bool,
    /// Added brightness while touched.
    pub light: f32,
    /// Marks the selected item of a bar.
    pub mark: Option<(Rect, f32)>,
    pub sheet: bool,
    pub tint: [f32; 4],
    /// Lets nothing through.
    pub opaque: bool,
    /// Has a line around it, so that it stands out.
    pub outlined: bool,
    /// Does not stretch or lean.
    pub still: bool,
}
impl Look {
    pub fn new(glass: Glass, appearance: impl Into<Appearance>) -> Self {
        let look = appearance.into();
        let tone = match (glass.clear && !look.reduce_transparency, look.scheme) {
            (true, _) => GlassTone::Clear,
            (_, ColorScheme::Light) => GlassTone::Light,
            (_, ColorScheme::Dark) => GlassTone::Dark,
        };
        let tint = glass.tint.map_or([0.0; 4], |t| t.resolve(look));
        let (opaque, outlined) = (look.reduce_transparency, look.contrast == ColorSchemeContrast::Increased || look.reduce_transparency);
        Look {
            opaque,
            outlined,
            still: look.reduce_motion,
            tone,
            clarity: if glass.clear { 1.0 } else { 0.32 },
            refraction: 1.0,
            shadow: true,
            light: 0.0,
            mark: None,
            sheet: false,
            tint,
        }
    }
    /// Sheets and alerts, which show no detail of what is behind them.
    pub fn frosted(appearance: impl Into<Appearance>) -> Self {
        Look { clarity: 0.0, ..Self::new(Glass::REGULAR, appearance) }
    }
}

/// What a container does with the glass inside it.
pub(crate) enum Gathering {
    /// Every piece is drawn where it is.
    Off,
    /// Pieces are collected instead of drawn.
    On(Vec<Piece>),
    /// Pieces were drawn already. These are how they were moved, and how far
    /// each has appeared, in turn.
    Done(VecDeque<(Affine, f64)>),
}

/// Glass in a container.
pub(crate) struct Piece {
    look: Look,
    shape: GlassShape,
    /// How far it has appeared.
    shown: f64,
    /// What `.glass_effect_id(..)` calls it.
    id: Option<MatchKey>,
    leaves: bool,
}

impl PaintCx<'_> {
    /// Glass over everything painted so far. `touch` is where a finger lights
    /// it up, and how brightly.
    pub(crate) fn glass(&mut self, look: Look, rect: Rect, radius: f64, touch: Option<(f64, Point)>) {
        self.glass_piece(look, rect, radius, touch, None);
    }
    /// The same with corners that differ, from the top left clockwise.
    pub(crate) fn glass_with_corners(&mut self, look: Look, rect: Rect, corners: [f64; 4]) {
        let transform = self.transform;
        let shape = GlassShape { rect, radius: corners[0], corners: Some(corners), transform, tint: look.tint, glow: 0.0, glow_at: Point::ZERO };
        self.push_glass(look, vec![shape], 0.0);
    }
    /// The same for a piece that may have an id. Returns how its content moves
    /// along with it, and how clear that is.
    fn glass_piece(&mut self, look: Look, rect: Rect, radius: f64, touch: Option<(f64, Point)>, id: Option<MatchKey>) -> Option<(Affine, f64)> {
        let (glow, glow_at) = touch.unwrap_or_default();
        let shape = GlassShape { rect, radius, corners: None, transform: self.transform, tint: look.tint, glow: glow.clamp(0.0, 1.0) as f32, glow_at };
        match &mut self.gathering {
            Gathering::Off => self.push_glass(look, vec![shape], 0.0),
            Gathering::On(pieces) => pieces.push(Piece { look, shape, shown: self.alpha, id, leaves: self.leaving }),
            Gathering::Done(moves) => return moves.pop_front().filter(|m| m.1 < 1.0),
        }
        None
    }

    /// What stands for glass when the user wants nothing transparent.
    fn push_pane(&mut self, look: Look, shapes: &[GlassShape], shadow: f64) {
        let dark = matches!(look.tone, GlassTone::Dark);
        let color = if dark { [0.078, 0.078, 0.082, 1.0] } else { [1.0; 4] };
        for s in shapes {
            let path = s.rect.to_rounded_rect(s.radius).to_path(0.05);
            if look.shadow {
                let color = [0.0, 0.0, 0.0, shadow as f32];
                self.scene.ops.push(DrawOp::Shadow { rect: s.rect + Vec2::new(0.0, 4.0), radius: s.radius, blur: 20.0, color, transform: s.transform });
            }
            for c in [color, s.tint].into_iter().filter(|c| c[3] > 0.0) {
                self.scene.ops.push(DrawOp::Fill { path: path.clone(), brush: solid(c), transform: s.transform });
            }
        }
        if let (Some((r, alpha)), Some(s)) = (look.mark.filter(|m| m.1 > 0.0), shapes.first()) {
            let v = if dark { 0.0 } else { 0.93 };
            let path = r.to_rounded_rect(r.height() / 2.0).to_path(0.05);
            self.scene.ops.push(DrawOp::Fill { path, brush: solid([v, v, v, alpha]), transform: s.transform });
        }
    }
    /// A line around pieces of glass, inside their edge.
    fn outline_glass(&mut self, look: Look, shapes: &[GlassShape]) {
        let color = if matches!(look.tone, GlassTone::Dark) { [1.0, 1.0, 1.0, 0.22] } else { [0.0, 0.0, 0.0, 0.3] };
        for s in shapes {
            let path = s.rect.inset(-0.25).to_rounded_rect((s.radius - 0.25).max(0.0)).to_path(0.05);
            self.scene.ops.push(DrawOp::Stroke { path, style: kurbo::Stroke::new(0.5), brush: solid(color), transform: s.transform });
        }
    }

    pub(crate) fn push_glass(&mut self, look: Look, shapes: Vec<GlassShape>, blend: f64) {
        let height = shapes.iter().map(|s| s.rect.width().min(s.rect.height())).fold(0.0, f64::max);
        // Larger panes float higher.
        let mix = |t: f64, a: f64, b: f64| a + (b - a) * t.clamp(0.0, 1.0);
        let shadow = if height < 120.0 { mix((height - 62.0) / 58.0, 0.012, 0.055) } else { mix((height - 120.0) / 80.0, 0.055, 0.08) };
        if look.opaque {
            self.push_pane(look, &shapes, shadow);
            return self.outline_glass(look, &shapes);
        }
        let outlined = look.outlined.then(|| shapes.clone());
        let layer = GlassLayer {
            shapes,
            blend,
            tone: look.tone,
            clarity: look.clarity,
            refraction: look.refraction,
            shadow: if look.shadow { shadow as f32 } else { 0.0 },
            light: look.light,
            mark: look.mark,
            sheet: look.sheet,
            opacity: 1.0,
        };
        self.scene.ops.push(DrawOp::Glass(Rc::new(layer)));
        if let Some(shapes) = outlined {
            self.outline_glass(look, &shapes);
        }
    }
}

/// Merges the glass inside it into one liquid surface.
#[derive(Clone)]
pub struct GlassEffectContainer<C> {
    spacing: f64,
    content: C,
}
/// Pieces of glass closer than about `spacing` flow together. Use `0` to draw
/// them in one pass without merging.
#[allow(non_snake_case)]
pub fn GlassEffectContainer<C: View>(content: C) -> GlassEffectContainer<C> {
    GlassEffectContainer { spacing: 0.0, content }
}
impl<C> GlassEffectContainer<C> {
    /// How near pieces of glass have to be to flow into each other.
    pub fn spacing(mut self, spacing: impl Into<f64>) -> Self {
        self.spacing = spacing.into();
        self
    }
}
primitive!([C: View] GlassEffectContainer<C>, |this, cx| {
    let kids = cx.collect("glass", |cx| super::VStack(this.content).build(cx));
    cx.push(ContainerEl { spacing: this.spacing }, kids);
});
struct ContainerEl {
    spacing: f64,
}
/// Moves pieces that are appearing or going away: from or to the piece with
/// the same id that they take turns with, or else out of or into the nearest one
/// that stays. Returns how each was moved.
fn emerge(pieces: &mut Vec<Piece>) -> VecDeque<(Affine, f64)> {
    let place = |s: &GlassShape| s.transform.transform_rect_bbox(s.rect);
    let settled: Vec<Point> = pieces.iter().filter(|p| p.shown >= 1.0).map(|p| place(&p.shape).center()).collect();
    let leaving: Vec<(MatchKey, Rect, f64, f64)> =
        pieces.iter().filter(|p| p.leaves).filter_map(|p| Some((p.id?, place(&p.shape), p.shape.radius * scale_of(p.shape.transform), p.shown))).collect();
    let arriving: Vec<(MatchKey, Rect, f64)> =
        pieces.iter().filter(|p| !p.leaves && p.shown < 1.0).filter_map(|p| Some((p.id?, place(&p.shape), p.shown))).collect();
    let mut moves = VecDeque::new();
    for p in pieces.iter_mut() {
        if p.shown >= 1.0 {
            moves.push_back((Affine::IDENTITY, 1.0));
            continue;
        }
        let (own, before) = (place(&p.shape), p.shape.transform);
        if p.leaves
            && let Some((_, to, share)) = p.id.and_then(|id| arriving.iter().find(|a| a.0 == id))
        {
            // The other one draws the glass for both.
            moves.push_back((Affine::translate((to.center() - own.center()) * *share), p.shown));
            p.shape.rect = Rect::ZERO;
        } else if let Some((_, from, round, _)) = p.id.filter(|_| !p.leaves).and_then(|id| leaving.iter().find(|l| l.0 == id)) {
            let mix = |a: f64, b: f64| a + (b - a) * p.shown;
            let r = Rect::new(mix(from.x0, own.x0), mix(from.y0, own.y0), mix(from.x1, own.x1), mix(from.y1, own.y1));
            let radius = mix(*round, p.shape.radius * scale_of(before));
            moves.push_back((Affine::translate(r.center() - own.center()), p.shown));
            (p.shape.rect, p.shape.radius, p.shape.transform) = (r, radius, Affine::IDENTITY);
        } else if p.look.still {
            moves.push_back((Affine::IDENTITY, p.shown));
        } else {
            let from = own.center();
            let to = settled.iter().min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from))).copied().unwrap_or(from);
            let (scale, c) = (p.shown.max(0.01), p.shape.rect.center().to_vec2());
            p.shape.transform = Affine::translate((to - from) * (1.0 - p.shown)) * before * Affine::translate(c) * Affine::scale(scale) * Affine::translate(-c);
            moves.push_back((p.shape.transform * before.inverse(), p.shown));
        }
    }
    pieces.retain(|p| p.shape.rect.area() > 0.0);
    moves
}
impl Element for ContainerEl {
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        if !matches!(cx.gathering, Gathering::Off) {
            return n.paint_children(cx);
        }
        // The first pass only finds the glass, so that all of it can be drawn
        // beneath all of the content.
        let mark = cx.scene.ops.len();
        let alpha = std::mem::replace(&mut cx.alpha, 1.0);
        cx.gathering = Gathering::On(Vec::new());
        // With those that are on their way out.
        let paint = |cx: &mut PaintCx| {
            n.paint_children(cx);
            cx.leaving = true;
            cx.paint_ghosts(Some(n.id));
            cx.leaving = false;
        };
        paint(cx);
        cx.scene.ops.truncate(mark);
        cx.alpha = alpha;
        let Gathering::On(mut pieces) = std::mem::replace(&mut cx.gathering, Gathering::Off) else { return };
        let moves = emerge(&mut pieces);
        for group in pieces.chunks(GlassLayer::MAX_SHAPES) {
            let shapes = group.iter().map(|p| p.shape.clone()).collect();
            cx.push_glass(group[0].look, shapes, self.spacing * 0.8);
        }
        cx.gathering = Gathering::Done(moves);
        paint(cx);
        cx.gathering = Gathering::Off;
    }
    fn gathers_glass(&self) -> bool {
        true
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// A view on glass, made by `.glassEffect()`.
#[derive(Clone)]
pub struct GlassModified<V> {
    pub(crate) content: V,
    pub(crate) glass: Glass,
    pub(crate) outline: GlassOutline,
}
primitive!([V: View] GlassModified<V>, |this, cx| {
    let touch = this.glass.interactive.then(|| (*cx.local(|| Rc::new(Touch::default()))).clone());
    let look = Look::new(this.glass, cx.env.look());
    let grey = this.glass.accent.then(|| super::controls::INACTIVE_GLASS.resolve(cx.env.look()));
    let id = cx.env.glass_id;
    // It is for this piece, and not for one inside it.
    cx.with_env(|e| e.glass_id = None, |cx| this.content.element(GlassEl { look, grey, outline: this.outline, touch, id }).build(cx));
});
struct GlassEl {
    look: Look,
    grey: Option<[f32; 4]>,
    outline: GlassOutline,
    touch: Option<Rc<Touch>>,
    id: Option<MatchKey>,
}
/// How unsharp the content of glass is while it appears.
const CONTENT_BLUR: f64 = 8.0;
impl GlassEl {
    fn paint_glass(&self, look: Look, rect: Rect, radius: f64, touch: Option<(f64, Point)>, n: &Node, cx: &mut PaintCx) {
        match cx.glass_piece(look, rect, radius, touch, self.id) {
            Some((by, shown)) => {
                let outer = cx.transform;
                cx.transform = by * outer;
                let blur = if look.still { 0.0 } else { CONTENT_BLUR * (1.0 - shown) };
                cx.blurred(blur, |cx| n.paint_children(cx));
                cx.transform = outer;
            }
            None => n.paint_children(cx),
        }
    }
}
impl Element for GlassEl {
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.look.tint.map(f64::from));
        if let GlassOutline::Rect(r) = self.outline {
            out.push(r);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let mut look = self.look;
        look.tint.iter_mut().zip(&cx.data).for_each(|(c, v)| *c = *v as f32);
        if let Some(grey) = self.grey {
            look.tint.iter_mut().zip(grey).for_each(|(c, g)| *c += (g - *c) * cx.behind as f32);
        }
        let bounds = cx.bounds();
        let radius = cx.data.get(4).copied().unwrap_or(f64::MAX).min(bounds.width().min(bounds.height()) / 2.0);
        let Some(touch) = &self.touch else {
            return self.paint_glass(look, bounds, radius, None, n, cx);
        };
        let lift = touch.step(cx);
        let give = if look.still { Affine::IDENTITY } else { touch.transform(bounds.size(), lift) };
        cx.with_transform(give, |cx| {
            self.paint_glass(look, bounds, radius, Some((lift, touch.at.get())), n, cx);
        });
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        self.touch.as_ref().map(Touch::gesture)
    }
    fn wears_glass(&self) -> bool {
        true
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// A finger on a piece of glass.
#[derive(Default)]
pub(crate) struct Touch {
    /// From 0 at rest to 1 under a finger; springs past both.
    lift: Cell<Tween>,
    start: Cell<Point>,
    at: Cell<Point>,
}
impl Touch {
    pub fn set(&self, down: bool) {
        let mut t = self.lift.get();
        let to = if down { 1.0 } else { 0.0 };
        if t.to != to {
            t.retarget(to, if down { Animation::spring(0.25, 0.7) } else { Animation::spring(0.45, 0.6) });
            self.lift.set(t);
            request_repaint();
        }
    }
    pub fn step(&self, cx: &mut PaintCx) -> f64 {
        let (lift, moving) = self.lift.get().value();
        cx.animating |= moving;
        lift
    }
    pub fn location(&self) -> Point {
        self.at.get()
    }
    /// Swells towards the finger, and leans after it when it is dragged.
    fn transform(&self, size: Size, lift: f64) -> Affine {
        let grow = 1.0 + lift * 9.0 / size.width.max(size.height).max(60.0);
        let pull = self.at.get() - self.start.get();
        let lean = pull * (0.16 * lift / (1.0 + pull.hypot() / 60.0));
        let c = size.to_vec2() / 2.0;
        Affine::translate(c + lean) * Affine::scale(grow) * Affine::translate(-c)
    }
    pub fn gesture(self: &Rc<Self>) -> Gesture {
        let touch = self.clone();
        let track = move |p: Option<Point>| {
            if let Some(p) = p {
                if touch.lift.get().to == 0.0 {
                    touch.start.set(p);
                }
                touch.at.set(p);
                request_repaint();
            }
            touch.set(p.is_some());
        };
        Gesture { track: Some(Rc::new(track)), ..Gesture::default() }
    }
}

/// The resting look of what a finger moves: an opaque capsule, which gives way
/// to a [`lens`] as `lift` goes to 1.
pub(crate) fn marker(cx: &mut PaintCx, rect: Rect, lift: f64, color: [f32; 4]) {
    let fade = (1.0 - lift.clamp(0.0, 1.0)) as f32;
    if fade > 0.0 {
        cx.fill(super::shapes::capsule(rect), solid([color[0], color[1], color[2], color[3] * fade]));
    }
}

/// A drop of clear glass over what a finger is moving. `content` is painted
/// only for the lens, and hides nothing outside it.
pub(crate) fn lens(cx: &mut PaintCx, rect: Rect, lift: f64, prism: bool, content: impl FnOnce(&mut PaintCx)) {
    let below = std::mem::take(&mut cx.scene.ops);
    content(cx);
    let content = Rc::new(std::mem::replace(&mut cx.scene.ops, below));
    let lens = scene::Lens { rect, transform: cx.transform, strength: lift.clamp(0.0, 1.0) as f32, prism };
    cx.scene.ops.push(DrawOp::Lens { lens, content });
}

/// Paints everywhere except in a capsule.
fn outside(cx: &mut PaintCx, capsule: Rect, paint: impl FnOnce(&mut PaintCx)) {
    // The hole is wound the other way than what surrounds it.
    let mut path = cx.bounds().inflate(1000.0, 1000.0).to_path(0.1);
    path.extend(super::shapes::capsule(capsule).reverse_subpaths());
    cx.push_clip(path);
    paint(cx);
    cx.pop();
}

/// Labels under a [`marker`] or lens that marks the selected one. They change
/// colour exactly at its edge, and grow by `magnify` inside the lens, which
/// reaches `grow` beyond the pill.
pub(crate) fn labels(cx: &mut PaintCx, pill: Rect, grow: Vec2, lift: f64, magnify: f64, plain: &[Node], selected: &[Node]) {
    let paint = |cx: &mut PaintCx, nodes: &[Node]| nodes.iter().for_each(|n| n.paint(cx));
    let r = pill.inflate(grow.x, grow.y);
    if lift <= 0.01 {
        outside(cx, r, |cx| paint(cx, plain));
        cx.push_clip(super::shapes::capsule(r));
        paint(cx, selected);
        return cx.pop();
    }
    let c = pill.center().to_vec2();
    lens(cx, r, lift, true, |cx| {
        cx.with_transform(Affine::translate(c) * Affine::scale(1.0 + magnify * lift) * Affine::translate(-c), |cx| paint(cx, selected));
    });
    outside(cx, r, |cx| paint(cx, plain));
}

/// The white thumb of toggles and sliders.
pub(crate) fn knob(cx: &mut PaintCx, rect: Rect, lift: f64, shadow: f32) {
    let fade = (1.0 - lift.clamp(0.0, 1.0)) as f32;
    let grow = Vec2::new(10.4, 7.1);
    let r = rect.inflate(grow.x * lift, grow.y * lift);
    if shadow > 0.0 {
        cx.shadow(r + Vec2::new(0.0, 1.15), r.height() / 2.0, 9.0, [0.0, 0.0, 0.0, shadow * fade]);
    }
    marker(cx, r, lift, [1.0; 4]);
    if lift > 0.01 {
        lens(cx, r, lift, false, |_| {});
    }
}

/// A marker that slides between positions, and can be dragged between them, as
/// in tab bars and segmented controls.
#[derive(Default)]
pub(crate) struct Slide {
    at: Cell<Option<Tween>>,
    lift: Cell<Tween>,
    /// A finger is dragging the marker, or resting on it.
    held: Cell<bool>,
    pressed: Cell<bool>,
    wobble: Cell<Wobble>,
    /// The control it belongs to.
    owner: Cell<Option<Scope>>,
}
/// How the lens gives when it moves: flat and wide at speed, then tall and
/// narrow for a moment after it stops.
#[derive(Clone, Copy, Default)]
struct Wobble {
    /// 1 at full speed; negative when tall.
    stretch: f64,
    change: f64,
    speed: f64,
    position: f64,
    time: f64,
}
impl Wobble {
    /// Moves on to `time`, with the marker at `position` in points.
    fn step(&mut self, position: f64, time: f64) {
        let dt = time - self.time;
        if !(0.0..0.1).contains(&dt) {
            return *self = Wobble { position, time, ..Wobble::default() };
        }
        if dt < 1e-4 {
            return;
        }
        let speed = ((position - self.position).abs() / dt / 400.0).min(1.25);
        self.change += 36.0 * (speed - self.speed).min(0.0);
        let steps = (dt * 240.0).ceil();
        let (h, w) = (dt / steps, 10.5);
        for _ in 0..steps as u32 {
            self.change += h * (w * w * (speed.min(1.0) - self.stretch) - 1.2 * w * self.change);
            self.stretch += h * self.change;
        }
        (self.speed, self.position, self.time) = (speed, position, time);
    }
}
impl Slide {
    /// Heads for `position`, unless a finger is holding the marker.
    pub fn rest_at(&self, position: f64) {
        self.owner.set(Scope::current().or(self.owner.get()));
        match self.at.get() {
            Some(t) if t.to != position && !self.held.get() => {
                let mut t = t;
                t.retarget(position, Animation::spring(0.4, 0.82));
                self.at.set(Some(t));
                self.raise(true);
            }
            None => self.at.set(Some(Tween::at(position))),
            _ => {}
        }
    }
    /// Has the control say again where the marker belongs.
    pub fn refresh(&self) {
        self.owner.get().into_iter().for_each(Scope::refresh);
    }
    fn raise(&self, up: bool) {
        let mut t = self.lift.get();
        let to = if up { 1.0 } else { 0.0 };
        if t.to != to {
            t.retarget(to, if up { Animation::spring(0.22, 0.9) } else { Animation::spring(0.3, 0.8) });
            self.lift.set(t);
        }
        request_repaint();
    }
    pub fn drag_to(&self, position: f64) {
        self.held.set(true);
        let mut t = self.at.get().unwrap_or(Tween::at(position));
        // Follows closely, without jumping to a finger that starts elsewhere.
        t.retarget(position, Animation::spring(0.12, 1.0));
        self.at.set(Some(t));
        self.raise(true);
    }
    /// Sends the marker to the finger at once, as in tab bars.
    pub fn fly_to(&self, position: f64) {
        self.held.set(true);
        let mut t = self.at.get().unwrap_or(Tween::at(position));
        if t.to != position {
            t.retarget(position, Animation::spring(0.28, 1.0));
            self.at.set(Some(t));
        }
        self.raise(true);
    }
    /// How much a lens of `height`, whose positions are `step` points apart,
    /// grows sideways and upwards because it moves.
    pub fn give(&self, cx: &mut PaintCx, step: f64, height: f64, still: bool) -> Vec2 {
        if still {
            return Vec2::ZERO;
        }
        let mut w = self.wobble.get();
        w.step(self.position() * step, now());
        if w.stretch.abs() < 0.004 && w.change.abs() < 0.05 {
            (w.stretch, w.change) = (0.0, 0.0);
        } else {
            cx.animating = true;
        }
        self.wobble.set(w);
        Vec2::new(4.5, -3.0) * (w.stretch * height / 54.0)
    }
    pub fn release(&self) {
        self.held.set(false);
    }
    /// Lifts the marker while a finger rests on it.
    pub fn press(&self, down: bool) {
        if self.pressed.replace(down) != down {
            if down {
                self.raise(true);
            }
            request_repaint();
        }
    }
    /// Where it is going to rest.
    pub fn target(&self) -> f64 {
        self.at.get().map_or(0.0, |t| t.to)
    }
    pub fn position(&self) -> f64 {
        self.at.get().map_or(0.0, |t| t.value().0)
    }
    /// The marker's position and how far it is lifted off the control.
    pub fn step(&self, cx: &mut PaintCx) -> (f64, f64) {
        let at = self.at.get().unwrap_or(Tween::at(0.0));
        let (position, moving) = at.value();
        if !self.held.get() && !self.pressed.get() && self.lift.get().to > 0.0 && (position - at.to).abs() < 0.06 {
            self.raise(false);
        }
        let (lift, changing) = self.lift.get().value();
        cx.animating |= moving || changing;
        (position, lift)
    }
}

/// Reads and writes a choice as an index.
#[derive(Clone)]
pub(crate) struct Choice {
    pub count: usize,
    pub choose: Rc<dyn Fn(usize)>,
    /// What a tap does, when that is more than choosing.
    pub tap: Option<Rc<dyn Fn(usize)>>,
}
impl Choice {
    pub fn binding(count: usize, selection: Binding<usize>) -> Self {
        Choice { count, choose: Rc::new(move |i| selection.set(i)), tap: None }
    }
    /// One element for each choice, with a label from the children of `n` that
    /// start at `first`.
    pub fn access(&self, n: &Node, first: usize, selected: Option<usize>, traits: AccessibilityTraits, cell: impl Fn(usize) -> Rect, cx: &mut AccessCx) {
        for i in 0..self.count {
            let Some(label) = n.children.get(first + i) else { return };
            let parts = cx.collect(|cx| n.access_some([first + i], cx));
            let mut e = combine(cx.element_at(label.id, cell(i)), parts);
            e.traits = traits | AccessibilityTraits::IS_BUTTON;
            if selected == Some(i) {
                e.traits.insert(AccessibilityTraits::IS_SELECTED);
            }
            if !traits.contains(AccessibilityTraits::IS_DISABLED) {
                let choose = self.tap.clone().unwrap_or(self.choose.clone());
                e.activate = Some(Rc::new(move || choose(i)));
            }
            cx.push(e);
        }
    }
    /// Tapping or dragging across `count` cells. `position` turns a place into
    /// a fractional index. With `flies`, the marker comes to a finger that
    /// lands on another cell instead of waiting for it to lift.
    pub fn gesture(&self, slide: &Rc<Slide>, flies: bool, position: impl Fn(f64) -> f64 + 'static) -> Gesture {
        self.gesture_along(Axis::Horizontal, slide, flies, position)
    }
    /// The same for cells that may be below each other.
    pub fn gesture_along(&self, axis: Axis, slide: &Rc<Slide>, flies: bool, position: impl Fn(f64) -> f64 + 'static) -> Gesture {
        let pick = move |p: Point| if axis == Axis::Horizontal { p.x } else { p.y };
        let last = self.count.saturating_sub(1) as f64;
        let position = Rc::new(move |x: f64| position(x).clamp(0.0, last));
        let (tapped, dragged) = (self.tap.clone().unwrap_or(self.choose.clone()), self.choose.clone());
        let (a, b, moved, ended) = (position.clone(), position, slide.clone(), slide.clone());
        let (a2, a3, pressed) = (a.clone(), a.clone(), slide.clone());
        Gesture {
            track: Some(Rc::new(move |p| match p {
                Some(p) if flies => {
                    if !pressed.pressed.replace(true) {
                        pressed.fly_to(a3(pick(p)).round());
                    }
                }
                None if flies => {
                    pressed.pressed.set(false);
                    pressed.release();
                    // Goes back unless lifting the finger chose something.
                    pressed.refresh();
                }
                Some(p) => {
                    if (a3(pick(p)) - pressed.position()).abs() < 0.5 {
                        pressed.press(true);
                    }
                }
                None => pressed.press(false),
            })),
            tap: Some(Rc::new(move |p| tapped(a(pick(p)).round() as usize))),
            tap_count: 1,
            drag: Some(Drag {
                axis: Some(axis),
                min_distance: 4.0,
                leading_edge: None,
                accepts: None,
                in_window: false,
                changed: Rc::new(move |v| moved.drag_to(a2(pick(v.location)))),
                ended: Rc::new(move |v| {
                    let nearest = b(pick(v.location)).round();
                    ended.release();
                    ended.rest_at(nearest);
                    dragged(nearest as usize);
                    // Returns to the selection if the choice was refused.
                    ended.refresh();
                }),
            }),
            ..Gesture::default()
        }
    }
}
