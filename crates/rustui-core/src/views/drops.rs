//! Dragging things from one view to another.

use crate::animation::Animation;
use crate::element::*;
use crate::geometry::*;
use crate::platform::{ImpactWeight, SensoryFeedback, feedback};
use crate::scene::{DrawOp, Effect};
use crate::state::request_repaint;
use crate::view::{View, primitive};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// How long a finger has to rest before something comes loose.
const LIFT: f64 = 0.5;
const RISE: Animation = Animation::spring(0.3, 0.75);
const HOME: Animation = Animation::spring(0.4, 0.9);
const FALL: Animation = Animation::ease_out(0.25);

thread_local! {
    static CARRIED: RefCell<Option<Rc<Carried>>> = const { RefCell::new(None) };
    /// Where things can be dropped, as last painted, back to front.
    static TARGETS: RefCell<Vec<Place>> = const { RefCell::new(Vec::new()) };
}
struct Place {
    area: Rect,
    from_window: Affine,
    target: Rc<Target>,
}
type Take = dyn Fn(&dyn Any, Point) -> bool;
struct Target {
    /// Takes the value if it is of the right type, and returns whether it did.
    take: Box<Take>,
    wants: fn(&dyn Any) -> bool,
    targeted: Rc<dyn Fn(bool)>,
}

/// What a finger is carrying.
struct Carried {
    value: Rc<dyn Any>,
    /// The view it was taken from, or its preview, and where that was.
    picture: RefCell<Option<(Vec<DrawOp>, Rect)>>,
    /// How far it has been carried.
    by: Cell<(Tween, Tween)>,
    finger: Cell<Point>,
    /// From 0 in its place to 1 under the finger.
    lifted: Cell<Tween>,
    /// Falls into a target, from 0 to 1.
    dropped: Cell<Tween>,
    over: RefCell<Option<Rc<Target>>>,
    released: Cell<bool>,
}
impl Carried {
    fn find(&self, at: Point) -> Option<(Rc<Target>, Point)> {
        TARGETS.with_borrow(|all| {
            let place = all.iter().rev().find(|p| p.area.contains(at) && (p.target.wants)(&*self.value))?;
            Some((place.target.clone(), place.from_window * at))
        })
    }
    fn point_at(&self, target: Option<Rc<Target>>) {
        let before = self.over.replace(target.clone());
        let same = match (&before, &target) {
            (Some(a), Some(b)) => Rc::ptr_eq(&a.targeted, &b.targeted),
            (a, b) => a.is_none() && b.is_none(),
        };
        if !same {
            before.iter().for_each(|t| (t.targeted)(false));
            target.iter().for_each(|t| (t.targeted)(true));
        }
    }
    fn release(&self) {
        self.released.set(true);
        let found = self.find(self.finger.get());
        self.point_at(None);
        if found.is_some_and(|(t, at)| (t.take)(&*self.value, at)) {
            feedback(SensoryFeedback::Impact(ImpactWeight::Light, 1.0));
            let mut t = Tween::at(0.0);
            t.retarget(1.0, FALL);
            self.dropped.set(t);
        } else {
            let (mut x, mut y) = self.by.get();
            x.retarget(0.0, HOME);
            y.retarget(0.0, HOME);
            self.by.set((x, y));
            let mut t = self.lifted.get();
            t.retarget(0.0, HOME);
            self.lifted.set(t);
        }
        request_repaint();
    }
}

/// Paints what is being carried over everything else.
pub(crate) fn paint_carried(cx: &mut PaintCx) {
    let Some(c) = CARRIED.with_borrow(Clone::clone) else { return };
    let ((x, a), (y, b)) = (c.by.get().0.value(), c.by.get().1.value());
    let ((lift, rising), (dropped, falling)) = (c.lifted.get().value(), c.dropped.get().value());
    cx.animating |= a || b || rising || falling;
    if c.released.get() && !(a || b || rising || falling) {
        return CARRIED.set(None);
    }
    let picture = c.picture.borrow();
    let Some((ops, place)) = &*picture else { return };
    // Bigger as it comes loose, and see-through once it moves.
    let away = (Vec2::new(x, y).hypot() / 30.0).min(1.0);
    let scale = (1.0 + (0.12 - 0.05 * away) * lift) * (1.0 - 0.35 * dropped);
    let middle = place.center().to_vec2();
    let by = Affine::translate(Vec2::new(x, y) + middle) * Affine::scale(scale) * Affine::translate(-middle);
    cx.push_opacity((1.0 - 0.2 * away * lift.clamp(0.0, 1.0)) * (1.0 - dropped));
    let color = [0.0, 0.0, 0.0, 0.25 * lift.clamp(0.0, 1.0) as f32];
    cx.group(Effect::Shadow { color, blur: 10.0, offset: Vec2::new(0.0, 4.0) }, |cx| cx.scene.ops.extend(ops.iter().map(|op| op.transformed(by))));
    cx.pop();
}
/// Forgets the targets of the last frame.
pub(crate) fn begin_frame() {
    TARGETS.with_borrow_mut(Vec::clear);
}

pub(crate) struct Draggable<V, W> {
    pub content: V,
    pub value: Rc<dyn Fn() -> Rc<dyn Any>>,
    pub preview: W,
}
impl<V: Clone, W: Clone> Clone for Draggable<V, W> {
    fn clone(&self) -> Self {
        Draggable { content: self.content.clone(), value: self.value.clone(), preview: self.preview.clone() }
    }
}
primitive!([V: View, W: View] Draggable<V, W>, |this, cx| {
    let holding = cx.local(|| Cell::new(false));
    let content = cx.collect("dragged", |cx| this.content.build(cx));
    let mut children = if content.len() == 1 { content } else { vec![Node::new(cx.id.child("group"), super::modifiers::GroupEl, content)] };
    children.append(&mut cx.collect("preview", |cx| this.preview.build(cx)));
    cx.push(DraggableEl { value: this.value, holding }, children);
});
struct DraggableEl {
    value: Rc<dyn Fn() -> Rc<dyn Any>>,
    /// Lifted, and its picture is still to be taken.
    holding: Rc<Cell<bool>>,
}
impl Element for DraggableEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        n.children[0].measure(p, cx)
    }
    fn place(&self, n: &mut Node, size: Size, p: Proposal, cx: &mut LayoutCx) {
        let [content, preview @ ..] = &mut n.children[..] else { return };
        content.place(Point::ZERO, p, cx);
        for c in preview {
            let s = c.measure(Proposal::UNSPECIFIED, cx);
            c.place(Alignment::CENTER.offset(size, s), Proposal::UNSPECIFIED, cx);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        if self.holding.replace(false)
            && let Some(c) = CARRIED.with_borrow(Clone::clone)
        {
            let shown = n.children.get(1).unwrap_or(&n.children[0]);
            let below = std::mem::take(&mut cx.scene.ops);
            shown.paint(cx);
            let ops = std::mem::replace(&mut cx.scene.ops, below);
            let place =
                (cx.transform * Affine::translate(shown.frame.origin().to_vec2())).transform_rect_bbox(Rect::from_origin_size(Point::ZERO, shown.frame.size()));
            c.picture.replace(Some((ops, place)));
        }
        n.children[0].paint(cx);
    }
    fn child_visible(&self, _: &Node, index: usize) -> bool {
        index == 0
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        let (value, holding) = (self.value.clone(), self.holding.clone());
        let started = Cell::new(false);
        let changed = move |v: DragValue| {
            if !started.replace(true) {
                let mut lifted = Tween::at(0.0);
                lifted.retarget(1.0, RISE);
                let carried = Carried {
                    value: value(),
                    picture: RefCell::new(None),
                    by: Cell::default(),
                    finger: Cell::default(),
                    lifted: Cell::new(lifted),
                    dropped: Cell::default(),
                    over: RefCell::new(None),
                    released: Cell::new(false),
                };
                CARRIED.set(Some(Rc::new(carried)));
                holding.set(true);
            }
            if let Some(c) = CARRIED.with_borrow(Clone::clone) {
                // The finger moves in the window, whatever becomes of the view.
                c.by.set((Tween::at(v.translation.x), Tween::at(v.translation.y)));
                c.finger.set(v.location);
                c.point_at(c.find(v.location).map(|f| f.0));
            }
            request_repaint();
        };
        let ended = |_: DragValue| CARRIED.with_borrow(Clone::clone).into_iter().for_each(|c| c.release());
        let drag = Drag { axis: None, min_distance: 0.0, leading_edge: None, accepts: None, in_window: true, changed: Rc::new(changed), ended: Rc::new(ended) };
        Some(Gesture { hold: Some((LIFT, drag)), ..Gesture::default() })
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// Lets values of a type be dropped on a view.
pub(crate) struct DropEl(Rc<Target>);
impl DropEl {
    pub fn new<T: Clone + 'static>(action: impl Fn(Vec<T>, Point) -> bool + 'static, targeted: impl Fn(bool) + 'static) -> Self {
        let take = move |value: &dyn Any, at: Point| value.downcast_ref::<T>().is_some_and(|v| action(vec![v.clone()], at));
        DropEl(Rc::new(Target { take: Box::new(take), wants: |v| v.is::<T>(), targeted: Rc::new(targeted) }))
    }
}
impl Element for DropEl {
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        if CARRIED.with_borrow(Option::is_some) {
            let area = cx.transform.transform_rect_bbox(cx.bounds()).intersect(cx.clip);
            TARGETS.with_borrow_mut(|all| all.push(Place { area, from_window: cx.transform.inverse(), target: self.0.clone() }));
        }
        n.paint_children(cx);
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
