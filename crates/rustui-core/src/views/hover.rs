//! What a pointer above a view does: that of a trackpad or a mouse. Fingers
//! do not hover.

use super::modifiers::ElementExt;
use super::shapes::{smooth_rect, solid};
use crate::animation::Animation;
use crate::element::*;
use crate::geometry::*;
use crate::scene::Effect;
use crate::state::request_repaint;
use crate::style::Color;
use crate::view::{View, primitive};
use std::cell::Cell;
use std::rc::Rc;

/// How a view shows that a pointer is above it, for `.hoverEffect(..)`. What each
/// does is what Apple's documentation says. How large and how dark it is has not
/// been compared, as that takes an iPad with a pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HoverEffect {
    /// `Lift` for a view that fills its frame with a background, and `Highlight`
    /// for one that lets the page through.
    #[default]
    Automatic,
    /// Something grey appears behind the view.
    Highlight,
    /// The view comes closer, with a shadow.
    Lift,
}
impl HoverEffect {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const HIGHLIGHT: Self = Self::Highlight;
    pub const LIFT: Self = Self::Lift;
}

/// Tells an action whether a pointer is above the view.
pub(crate) struct HoverEl(pub Rc<dyn Fn(bool)>);
impl Element for HoverEl {
    fn hover(&self) -> Option<Rc<dyn Fn(bool)>> {
        Some(self.0.clone())
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

const APPEAR: Animation = Animation::spring(0.25, 1.0);
/// How far a highlight reaches beyond the view, and its corners.
const AROUND: f64 = 6.0;
const CORNER: f64 = 8.0;

#[derive(Clone)]
pub(crate) struct Hovered<V>(pub V, pub HoverEffect);
primitive!([V: View] Hovered<V>, |this, cx| {
    let near = (*cx.local(|| Rc::new(Cell::new(Tween::at(0.0))))).clone();
    let color = Color::TERTIARY_SYSTEM_FILL.resolve(cx.env.look());
    let moves = !cx.env.settings.reduce_motion;
    this.0.element(HoverEffectEl { near, effect: this.1, moves, color }).build(cx);
});
struct HoverEffectEl {
    /// Goes to 1 while a pointer is there.
    near: Rc<Cell<Tween>>,
    effect: HoverEffect,
    moves: bool,
    color: [f32; 4],
}
impl Element for HoverEffectEl {
    fn hover(&self) -> Option<Rc<dyn Fn(bool)>> {
        let near = self.near.clone();
        Some(Rc::new(move |on| {
            let mut t = near.get();
            t.retarget(if on { 1.0 } else { 0.0 }, APPEAR);
            near.set(t);
            request_repaint();
        }))
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (near, moving) = self.near.get().value();
        cx.animating |= moving;
        let near = near.clamp(0.0, 1.0);
        if near <= 0.0 {
            return n.paint_children(cx);
        }
        let own = n.children[0].el.silhouette(&n.children[0], n.frame.size());
        let lifts = match self.effect {
            HoverEffect::Automatic => own.is_some(),
            effect => effect == HoverEffect::Lift,
        };
        if lifts {
            let corner = own.unwrap_or(CORNER);
            let middle = cx.bounds().center().to_vec2();
            let grown = if self.moves { 1.0 + 0.05 * near } else { 1.0 };
            let closer = Affine::translate(middle) * Affine::scale(grown) * Affine::translate(-middle);
            return cx.with_transform(closer, |cx| {
                let color = [0.0, 0.0, 0.0, 0.2 * near as f32];
                if own.is_some() {
                    cx.shadow(cx.bounds() + Vec2::new(0.0, 4.0), corner, 24.0, color);
                    return n.paint_children(cx);
                }
                let scale = scale_of(cx.transform);
                cx.group(Effect::Shadow { color, blur: 8.0 * scale, offset: Vec2::new(0.0, 4.0 * scale) }, |cx| n.paint_children(cx));
            });
        }
        // What fills its frame hides what is behind it.
        let [r, g, b, a] = self.color;
        let color = [r, g, b, a * near as f32];
        let (area, corner) = own.map_or((cx.bounds().inflate(AROUND, AROUND), CORNER), |c| (cx.bounds(), c));
        let shape = smooth_rect(area, [corner; 4]);
        if own.is_none() {
            cx.fill(shape.clone(), solid(color));
        }
        n.paint_children(cx);
        if own.is_some() {
            cx.fill(shape, solid(color));
        }
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
