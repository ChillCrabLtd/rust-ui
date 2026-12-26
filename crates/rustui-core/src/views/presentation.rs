//! Sheets and alerts: content shown over the whole window.

use super::modifiers::directed;
use super::shapes::{smooth_rect, solid};
use super::*;
use crate::accessibility::{AccessCx, ContainerKind};
use crate::animation::Animation;
use crate::element::{set_focus, *};
use crate::env::{Dismiss, Rows, UserInterfaceSizeClass};
use crate::geometry::*;
use crate::resource::{Locale, LocalizedStringResource, spoken};
use crate::state::{Binding, Mark, Scope, request_repaint};
use crate::style::*;
use crate::view::{AnyView, View, primitive};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The height a sheet rests at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PresentationDetent {
    Medium,
    #[default]
    Large,
    /// A fraction of the height of a large sheet.
    Fraction(f64),
    /// A fixed height in points, not counting the space at the bottom edge.
    Height(f64),
}
impl PresentationDetent {
    pub const MEDIUM: Self = Self::Medium;
    pub const LARGE: Self = Self::Large;
    /// This high: `.height(200)`.
    pub fn height(points: impl Into<f64>) -> Self {
        Self::Height(points.into())
    }
    /// A share of the screen: `.fraction(0.3)`.
    pub fn fraction(fraction: impl Into<f64>) -> Self {
        Self::Fraction(fraction.into())
    }
    /// Where the top of the sheet is, whose content can go from `highest` to
    /// `lowest`. All but the large one are `raised` further.
    fn top(self, highest: f64, lowest: f64, raised: f64) -> f64 {
        let height = match self {
            Self::Large => return highest,
            Self::Medium => (lowest - highest) * 0.56,
            Self::Fraction(f) => (lowest - highest) * f.clamp(0.0, 1.0),
            Self::Height(h) => h,
        };
        (lowest - raised - height).max(highest)
    }
}
/// One detent or several.
pub trait IntoDetents {
    /// All of them.
    fn into_detents(self) -> Vec<PresentationDetent>;
}
impl IntoDetents for PresentationDetent {
    /// All of them.
    fn into_detents(self) -> Vec<PresentationDetent> {
        vec![self]
    }
}
impl<const N: usize> IntoDetents for [PresentationDetent; N] {
    /// All of them.
    fn into_detents(self) -> Vec<PresentationDetent> {
        self.into()
    }
}
impl IntoDetents for Vec<PresentationDetent> {
    /// All of them.
    fn into_detents(self) -> Vec<PresentationDetent> {
        self
    }
}

/// Whether something that the system shows by itself is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Visibility {
    #[default]
    Automatic,
    Visible,
    Hidden,
}
impl Visibility {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const VISIBLE: Self = Self::Visible;
    pub const HIDDEN: Self = Self::Hidden;
}

/// Corner radius of sheets, at the top and at the bottom, where they follow the
/// corners of the screen.
const CORNER: f64 = 38.0;
const LOW_CORNER: f64 = 54.0;
/// The same next to the hinge of a folding iPhone.
const HINGE_CORNER: f64 = 6.0;
/// The size of a sheet on an iPad.
const FORM: Size = Size::new(580.0, 660.0);
/// Space around a sheet that does not fill the screen.
const FLOAT: f64 = 8.0;

const OPEN: Animation = Animation::spring(0.45, 1.0);

pub(crate) struct Presented {
    shown: Cell<bool>,
    progress: Cell<Tween>,
    owner: Cell<Option<Scope>>,
}
impl Default for Presented {
    fn default() -> Self {
        Presented { shown: Cell::new(false), progress: Cell::new(Tween::at(0.0)), owner: Cell::new(None) }
    }
}
impl Presented {
    /// Follows the binding; returns whether anything is still on screen.
    pub fn sync(&self, wanted: bool, animation: Animation) -> bool {
        self.owner.set(Scope::current());
        if self.shown.replace(wanted) != wanted {
            self.head_for(if wanted { 1.0 } else { 0.0 }, animation);
            // The keyboard belongs to what was in front until now.
            set_focus(None);
        }
        wanted || self.progress.get().value().1
    }
    fn head_for(&self, target: f64, animation: Animation) {
        let mut t = self.progress.get();
        t.retarget(target, animation);
        self.progress.set(t);
    }
    /// Whether it is there to stay, and not on its way out.
    pub fn is_shown(&self) -> bool {
        self.shown.get()
    }
    /// Lays out what is shown again.
    pub fn lay_out(&self) {
        self.owner.get().into_iter().for_each(|o| o.mark(Mark::Layout));
        request_repaint();
    }
    pub fn is_open(&self) -> bool {
        self.shown.get() || self.progress.get().value().1
    }
    pub fn progress(&self) -> f64 {
        self.progress.get().value().0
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

/// A sheet on screen: what its content asked for, and where a finger or an
/// animation has it now. All heights are places of its top edge in the window.
pub(crate) struct SheetState {
    open: Presented,
    binding: RefCell<Binding<bool>>,
    /// Fills the screen, and does not follow a finger.
    cover: bool,
    detents: RefCell<Vec<PresentationDetent>>,
    selection: RefCell<Option<Binding<PresentationDetent>>>,
    pub indicator: Cell<Visibility>,
    pub locked: Cell<bool>,
    /// What the app wants behind the content, and the corners it wants.
    pub backdrop: RefCell<Option<AnyView>>,
    pub corner: Cell<Option<f64>>,
    chosen: Cell<Option<PresentationDetent>>,
    /// Where the detents are, highest first.
    tops: RefCell<Vec<(f64, PresentationDetent)>>,
    at: Cell<Option<Tween>>,
    grabbed: Cell<Option<f64>>,
    /// The top of a large sheet, and the bottom of the window.
    limits: Cell<(f64, f64)>,
    /// Whether it was on screen when it was built last.
    was_open: Cell<bool>,
    /// It floats in the middle of an iPad, in the size of a form.
    form: Cell<bool>,
}
impl SheetState {
    fn new(binding: Binding<bool>, cover: bool) -> Self {
        SheetState {
            open: Presented::default(),
            binding: RefCell::new(binding),
            cover,
            detents: RefCell::default(),
            selection: RefCell::default(),
            indicator: Cell::default(),
            locked: Cell::default(),
            backdrop: RefCell::default(),
            corner: Cell::default(),
            chosen: Cell::default(),
            tops: RefCell::default(),
            at: Cell::default(),
            grabbed: Cell::default(),
            limits: Cell::default(),
            was_open: Cell::default(),
            form: Cell::default(),
        }
    }
    pub fn ask_for(&self, detents: &[PresentationDetent], selection: Option<&Binding<PresentationDetent>>) {
        *self.detents.borrow_mut() = detents.to_vec();
        *self.selection.borrow_mut() = selection.cloned();
    }
    fn top(&self) -> f64 {
        self.at.get().map_or(0.0, |t| t.value().0)
    }
    fn lowest(&self) -> f64 {
        self.tops.borrow().last().map_or(0.0, |t| t.0)
    }
    fn highest(&self) -> f64 {
        self.tops.borrow().first().map_or(0.0, |t| t.0)
    }
    /// How far it is below its lowest detent, on the way out.
    fn pulled(&self) -> f64 {
        (self.top() - self.lowest()).max(0.0)
    }
    /// From 0 for a pane of glass over the screen to 1 for a screen of its own.
    pub fn solidity(&self) -> f64 {
        if self.cover {
            return 1.0;
        }
        let (highest, bottom) = self.limits.get();
        if !self.tops.borrow().iter().any(|t| t.1 == PresentationDetent::Large) {
            return 0.0;
        }
        (1.0 - (self.top() - highest) / ((bottom - highest) * 0.4).max(1.0)).clamp(0.0, 1.0)
    }
    /// Whether a drag that starts in this direction moves the sheet rather than
    /// what scrolls in it.
    pub fn takes(&self, by: f64) -> bool {
        !self.cover && (by > 0.0 || self.top() > self.highest() + 0.5)
    }
    pub fn drag(&self, by: f64) {
        let start = self.grabbed.get().unwrap_or_else(|| {
            let top = self.top();
            self.grabbed.set(Some(top));
            top
        });
        let (highest, lowest, room) = (self.highest(), self.lowest(), self.limits.get().1.max(1.0));
        let top = match start + by {
            y if y < highest => highest - super::scroll::rubber_band(highest - y, room),
            y if y > lowest && self.locked.get() => lowest + super::scroll::rubber_band(y - lowest, room),
            y => y,
        };
        self.at.set(Some(Tween::at(top)));
        self.lay_out();
    }
    pub fn release(&self, velocity: f64) {
        self.grabbed.set(None);
        if !self.open.shown.get() {
            // It was closing already, and must not come back.
            return;
        }
        let (top, lowest, bottom) = (self.top(), self.lowest(), self.limits.get().1);
        // Judged by where the finger was heading, like iOS.
        let end = top + velocity * 0.15;
        if end > lowest + (bottom - lowest) * 0.35 && !self.locked.get() {
            // Folds the pull into the progress, so that it goes on from here.
            let pulled = self.pulled() / (bottom - lowest).max(1.0);
            self.at.set(Some(Tween::at(top.min(lowest))));
            self.open.progress.set(Tween::at(1.0 - pulled));
            let binding = self.binding.borrow().clone();
            binding.set(false);
            if binding.get() {
                self.open.head_for(1.0, OPEN);
            }
            return request_repaint();
        }
        let nearest = self.tops.borrow().iter().min_by(|a, b| (a.0 - end).abs().total_cmp(&(b.0 - end).abs())).copied();
        if let Some((to, detent)) = nearest {
            self.go_to(to, detent);
        }
    }
    fn go_to(&self, to: f64, detent: PresentationDetent) {
        self.head_for(to);
        self.chosen.set(Some(detent));
        if let Some(s) = self.selection.borrow().clone().filter(|s| s.get() != detent) {
            s.set(detent);
        }
        self.lay_out();
    }
    /// The detent above the current one, or the lowest after the highest.
    fn next(&self) -> Option<(f64, PresentationDetent)> {
        let tops = self.tops.borrow();
        let at = tops.iter().position(|t| Some(t.1) == self.chosen.get())?;
        tops.get(at.checked_sub(1).unwrap_or(tops.len() - 1)).copied()
    }
    fn head_for(&self, top: f64) {
        let mut t = self.at.get().unwrap_or(Tween::at(top));
        t.retarget(top, Animation::spring(0.4, 0.9));
        self.at.set(Some(t));
    }
    /// Its content follows its size.
    fn lay_out(&self) {
        self.open.owner.get().into_iter().for_each(|o| o.mark(Mark::Layout));
        request_repaint();
    }
}

/// How dark the screen gets behind a sheet, an alert or a lifted view.
pub(crate) fn scrim(look: impl Into<Appearance>) -> f64 {
    if look.into().scheme == ColorScheme::Dark { 0.48 } else { 0.2 }
}

/// Builds what `.sheet(..)` and `.fullScreenCover(..)` show.
pub(crate) fn build_sheet(cx: &mut BuildCx, cover: bool, binding: Binding<bool>, on_dismiss: Option<Rc<dyn Fn()>>, content: impl FnOnce() -> AnyView) {
    let state = (*cx.local(|| Rc::new(SheetState::new(binding.clone(), cover)))).clone();
    let is_open = state.open.sync(binding.get(), OPEN);
    if state.was_open.replace(is_open) && !is_open {
        // It opens at its first detent again next time.
        state.chosen.set(None);
        state.at.set(None);
        cx.store.callbacks.extend(on_dismiss);
    }
    if !is_open {
        return;
    }
    *state.binding.borrow_mut() = binding.clone();
    state.detents.borrow_mut().clear();
    state.selection.take();
    state.indicator.set(Visibility::Automatic);
    state.locked.set(false);
    state.backdrop.take();
    state.corner.set(None);
    let mut env = cx.env.detached(Dismiss(Some(Rc::new(move || binding.set(false)))));
    let background = if cover { Color::SYSTEM_BACKGROUND } else { Color::light_dark(Color::SYSTEM_BACKGROUND, Color::SECONDARY_SYSTEM_BACKGROUND) };
    (env.sheet, env.in_sheet, env.backdrop) = (Some(state.clone()), !cover, background);
    state.form.set(!cover && env.pad && env.window.horizontal == UserInterfaceSizeClass::Regular);
    if !cover {
        env.room.horizontal = UserInterfaceSizeClass::Compact;
    }
    let outer = std::mem::replace(&mut cx.env, Rc::new(env));
    let mut kids = cx.collect("sheet", |cx| super::VStack(content()).build(cx));
    let own = state.backdrop.borrow().clone();
    let fills = |e: &mut crate::env::Env| (e.sheet, e.stack) = (None, None);
    let backdrop = cx.with_env(fills, |cx| cx.collect("backdrop", |cx| own.map(super::ZStack).build(cx)));
    let contents = kids.len();
    kids.extend(backdrop);
    cx.env = outer;
    let centred = state.form.get() && state.detents.borrow().is_empty();
    if state.detents.borrow().is_empty() {
        state.detents.borrow_mut().push(PresentationDetent::Large);
    }
    let wanted = state.selection.borrow().as_ref().map(Binding::get);
    if let Some(d) = wanted {
        state.chosen.set(Some(d));
    }
    let scheme = cx.env.look();
    let el = SheetEl {
        contents,
        corner: state.corner.get(),
        beside: cx.env.side_bars.is_some(),
        dim: scrim(scheme),
        background: if kids.len() > contents { [0.0; 4] } else { background.resolve(scheme) },
        state,
        centred,
        panel: Cell::new(Rect::ZERO),
        glass: Look { sheet: true, ..Look::frosted(scheme) },
        grabber: Color::TERTIARY.resolve(scheme),
        locale: cx.env.locale.clone(),
    };
    let node = Node::new(cx.id, el, directed(cx, kids));
    cx.store.overlays.push(node);
}

/// Shows `content` for the value in a binding while there is one.
pub(crate) fn build_item_sheet<T: Clone + 'static>(
    cx: &mut BuildCx,
    cover: bool,
    item: Binding<Option<T>>,
    on_dismiss: Option<Rc<dyn Fn()>>,
    content: impl FnOnce(T) -> AnyView,
) {
    // Still needed while the sheet goes away.
    let last = cx.scope("item", |cx| cx.local(|| RefCell::new(None::<T>)));
    if let Some(value) = item.get() {
        last.replace(Some(value));
    }
    let Some(value) = last.borrow().clone() else { return };
    let (read, write) = (item.clone(), item);
    let shown = Binding::new(
        move || read.get().is_some(),
        move |on| {
            if !on {
                write.set(None)
            }
        },
    );
    build_sheet(cx, cover, shown, on_dismiss, || content(value));
}

struct SheetEl {
    state: Rc<SheetState>,
    /// How many of the children are its content. What the app wants behind it
    /// comes after that.
    contents: usize,
    /// What the app wants.
    corner: Option<f64>,
    /// On a folding iPhone, where there is space around all sheets.
    beside: bool,
    /// How dark the screen behind it gets.
    dim: f64,
    /// In the middle of the window rather than at its bottom.
    centred: bool,
    panel: Cell<Rect>,
    glass: Look,
    background: [f32; 4],
    grabber: [f32; 4],
    locale: Locale,
}
impl SheetEl {
    fn place_backdrop(&self, n: &mut Node, cx: &mut LayoutCx) {
        let panel = self.panel.get();
        let full = std::mem::replace(&mut cx.full, panel);
        cx.with_safe(panel, |cx| n.children[self.contents..].iter_mut().for_each(|c| c.place(panel.origin(), Proposal::exact(panel.size()), cx)));
        cx.full = full;
    }
    fn paint_all(&self, n: &Node, cx: &mut PaintCx) {
        let (content, backdrop) = n.children.split_at(self.contents);
        backdrop.iter().chain(content).for_each(|c| c.paint(cx));
    }
    /// One that does not fill the screen is laid out as wide as the screen, and
    /// drawn a little smaller, with space around it.
    fn floating(&self) -> Affine {
        let (panel, float) = (self.panel.get(), FLOAT * (1.0 - self.state.solidity()));
        if self.state.cover || self.state.form.get() || self.beside || float == 0.0 {
            return Affine::IDENTITY;
        }
        let foot = Vec2::new(panel.center().x, panel.y1);
        Affine::translate(foot - Vec2::new(0.0, float)) * Affine::scale(1.0 - 2.0 * float / panel.width().max(1.0)) * Affine::translate(-foot)
    }
    /// From the top left, clockwise.
    fn corners(&self, solid: bool, rtl: bool) -> [f64; 4] {
        match self.corner {
            Some(own) if solid && !self.state.form.get() => [own, own, 0.0, 0.0],
            Some(own) => [own; 4],
            None if self.state.form.get() => [CORNER; 4],
            None if self.beside => {
                let low = if solid { [0.0; 2] } else { [LOW_CORNER, HINGE_CORNER] };
                let top = if solid { [HINGE_CORNER, LOW_CORNER] } else { [CORNER; 2] };
                // The hinge is where text starts.
                if rtl { [top[1], top[0], low[1], low[0]] } else { [top[0], top[1], low[0], low[1]] }
            }
            None if solid => [CORNER, CORNER, 0.0, 0.0],
            None => [CORNER, CORNER, LOW_CORNER, LOW_CORNER],
        }
    }
    fn shift(&self) -> f64 {
        (1.0 - self.state.open.progress()) * (self.state.limits.get().1 - self.panel.get().y0) + if self.state.cover { 0.0 } else { self.state.pulled() }
    }
    fn shows_grabber(&self) -> bool {
        match self.state.indicator.get() {
            Visibility::Automatic => self.state.tops.borrow().len() > 1,
            v => v == Visibility::Visible,
        }
    }
    /// The bar at the top, which changes the height of the sheet.
    fn access_grabber(&self, n: &Node, cx: &mut AccessCx) {
        let Some((to, detent)) = self.state.next().filter(|_| self.shows_grabber() && self.state.tops.borrow().len() > 1) else { return };
        let panel = self.floating().transform_rect_bbox(self.panel.get());
        let mut e = cx.element_at(n.id.child("grabber"), Rect::from_center_size((panel.center().x, panel.y0 + 12.0), (100.0, 24.0)));
        let expanded = self.state.chosen.get() == self.state.tops.borrow().first().map(|t| t.1);
        let say = |words| spoken(words, &self.locale, &[]);
        e.label = say("Sheet Grabber");
        e.value = say(if expanded { "Expanded" } else { "Half screen" });
        e.hint = say(if expanded { "Double tap to collapse the sheet." } else { "Double tap to expand the sheet." });
        e.identifier = "SheetGrabber".into();
        e.traits = AccessibilityTraits::IS_BUTTON;
        let state = self.state.clone();
        e.activate = Some(Rc::new(move || state.go_to(to, detent)));
        cx.push(e);
    }
    fn place_cover(&self, n: &mut Node, size: Size, cx: &mut LayoutCx) {
        self.panel.set(Rect::from_origin_size(Point::ZERO, size));
        self.state.limits.set((0.0, size.height));
        self.place_backdrop(n, cx);
        let (safe, p) = (cx.safe, Proposal::exact(cx.safe.size()));
        for c in &mut n.children[..self.contents] {
            let s = c.measure(p, cx);
            c.place(safe.origin() + Alignment::CENTER.offset(safe.size(), s).to_vec2(), p, cx);
        }
    }
}
impl Element for SheetEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let state = &self.state;
        if state.cover {
            return self.place_cover(n, size, cx);
        }
        let form = state.form.get();
        // The keyboard lifts the content, not the sheet.
        let bottom = cx.safe.y1 + cx.keyboard;
        let top = cx.safe.y0.max(if self.beside { FLOAT } else { 10.0 });
        let tall = FORM.height.min(bottom - top);
        // One in the middle moves up, though.
        let highest = if self.centred { ((size.height - tall) / 2.0).min(cx.safe.y1 - FLOAT - tall).max(top) } else { top };
        let lowest = if form { bottom } else { bottom.min(size.height - FLOAT) };
        let raised = if self.beside { FLOAT } else { 0.0 };
        let mut tops: Vec<_> = state.detents.borrow().iter().map(|d| (d.top(highest, lowest, raised), *d)).collect();
        tops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let same = *state.tops.borrow() == tops && state.limits.get() == (highest, size.height);
        // Opens at the lowest.
        let chosen = state.chosen.get().filter(|c| tops.iter().any(|t| t.1 == *c)).or(tops.last().map(|t| t.1));
        let rest = tops.iter().find(|t| Some(t.1) == chosen).map_or(highest, |t| t.0);
        state.chosen.set(chosen);
        state.limits.set((highest, size.height));
        *state.tops.borrow_mut() = tops;
        match state.at.get() {
            _ if state.grabbed.get().is_some() => {}
            Some(at) if same && at.to != rest && state.open.shown.get() => state.head_for(rest),
            Some(at) if same || at.to == rest => {}
            _ => state.at.set(Some(Tween::at(rest))),
        }
        let float = FLOAT * (1.0 - state.solidity());
        let at = state.top().min(state.lowest());
        let panel = if form {
            let side = ((size.width - FORM.width) / 2.0).max(FLOAT);
            Rect::new(side, at, size.width - side, if self.centred { at + tall } else { bottom.min(size.height - FLOAT) })
        } else if self.beside {
            Rect::new(FLOAT, at, size.width - FLOAT, size.height - float)
        } else {
            Rect::new(0.0, at, size.width, size.height)
        };
        self.panel.set(panel);
        self.place_backdrop(n, cx);
        let mut safe = cx.safe.intersect(panel);
        if self.beside && !form {
            // As high as its detent says, above the space that is there anyway.
            safe.y1 = safe.y1.min(lowest - raised * (1.0 - state.solidity())).max(safe.y0);
        }
        let full = std::mem::replace(&mut cx.full, panel);
        cx.with_safe(safe, |cx| {
            let p = Proposal::exact(safe.size());
            for c in &mut n.children[..self.contents] {
                let s = c.measure(p, cx);
                c.place(safe.origin() + Alignment::CENTER.offset(safe.size(), s).to_vec2(), p, cx);
            }
        });
        cx.full = full;
    }
    fn child_transform(&self, _: &Node, _: Size, _: &[f64]) -> Affine {
        Affine::translate((0.0, self.shift())) * self.floating()
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let state = &self.state;
        let p = state.open.step(cx);
        if state.at.get().is_some_and(|t| t.value().1) {
            cx.animating = true;
            state.lay_out();
        }
        let panel = self.panel.get();
        let shift = self.shift();
        if state.cover {
            return cx.with_transform(Affine::translate((0.0, shift)), |cx| {
                // Extends below the screen so a spring never uncovers the edge.
                cx.fill_rect(Rect { y1: panel.y1 + 60.0, ..panel }, self.background);
                self.paint_all(n, cx);
            });
        }
        let dim = self.dim * p.min(1.0) * (1.0 - (state.pulled() / panel.height().max(1.0)).clamp(0.0, 1.0));
        cx.fill_rect(cx.bounds(), [0.0, 0.0, 0.0, dim as f32]);
        cx.with_transform(Affine::translate((0.0, shift)) * self.floating(), |cx| {
            let solid_part = state.solidity();
            let form = state.form.get();
            let corners = self.corners(solid_part >= 1.0, n.rtl);
            if form {
                cx.shadow(panel, corners[0], 80.0, [0.0, 0.0, 0.0, 0.12 * p.min(1.0) as f32]);
            }
            let shape = if solid_part < 1.0 {
                cx.glass_with_corners(self.glass, panel, corners);
                smooth_rect(panel, corners)
            } else if form {
                smooth_rect(panel, corners)
            } else {
                smooth_rect(Rect { y1: panel.y1 + 60.0, ..panel }, corners)
            };
            let [r, g, b, a] = self.background;
            cx.fill(shape.clone(), solid([r, g, b, a * (solid_part * 1.5 - 0.5).clamp(0.0, 1.0) as f32]));
            cx.push_clip(shape);
            self.paint_all(n, cx);
            cx.pop();
            if self.shows_grabber() {
                let c = Point::new(panel.center().x, panel.y0 + 7.7);
                cx.fill(Rect::from_center_size(c, (57.6, 3.8)).to_rounded_rect(1.9).to_path(0.05), solid(self.grabber));
            }
        });
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        if !self.state.open.is_shown() {
            return;
        }
        cx.screen(("sheet", n.id));
        cx.container(n, ContainerKind::Modal, |cx| {
            n.access_children(cx);
            self.access_grabber(n, cx);
            if self.state.cover || self.state.locked.get() {
                return;
            }
            let (binding, above) =
                (self.state.binding.borrow().clone(), Rect::new(0.0, 0.0, cx.size.width, self.floating().transform_rect_bbox(self.panel.get()).y0));
            super::accessibility::dismiss_region(n, above, &self.locale, Rc::new(move || binding.set(false)), cx);
        });
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn child_takes_hits(&self, _: &Node, index: usize) -> bool {
        index < self.contents
    }
    fn presence(&self) -> f64 {
        self.state.open.progress()
    }
    fn is_modal(&self) -> bool {
        self.state.open.is_shown()
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        if self.state.cover {
            return None;
        }
        let (tapped, changed, ended, panel) =
            (self.state.clone(), self.state.clone(), self.state.clone(), self.floating().transform_rect_bbox(self.panel.get()));
        Some(Gesture {
            tap: Some(Rc::new(move |p| {
                if !panel.contains(p) && !tapped.locked.get() {
                    let binding = tapped.binding.borrow().clone();
                    binding.set(false);
                }
            })),
            tap_count: 1,
            drag: Some(Drag {
                axis: Some(Axis::Vertical),
                min_distance: 8.0,
                leading_edge: None,
                accepts: None,
                in_window: false,
                changed: Rc::new(move |v| changed.drag(v.translation.y)),
                ended: Rc::new(move |v| ended.release(v.velocity.y)),
            }),
            ..Gesture::default()
        })
    }
    fn back(&self) -> Option<Rc<dyn Fn()>> {
        let b = self.state.binding.borrow().clone();
        let locked = self.state.locked.get();
        Some(Rc::new(move || {
            if !locked {
                b.set(false);
            }
        }))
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
    cancels: bool,
    action: Rc<dyn Fn()>,
}
impl AlertButton {
    /// A button that closes the alert and runs an action.
    pub fn new(title: impl Into<LocalizedStringResource>, action: impl Fn() + 'static) -> Self {
        AlertButton { title: title.into(), destructive: false, cancels: false, action: Rc::new(action) }
    }
    /// The safe choice, which does nothing but close the alert.
    pub fn cancel(title: impl Into<LocalizedStringResource>) -> Self {
        AlertButton { cancels: true, ..Self::new(title, || {}) }
    }
    /// The same in red, for what cannot be taken back.
    pub fn destructive(title: impl Into<LocalizedStringResource>, action: impl Fn() + 'static) -> Self {
        AlertButton { destructive: true, ..Self::new(title, action) }
    }
    pub(crate) fn view(self) -> AnyView {
        let action = self.action;
        let button = Button(self.title, move || action());
        let button = if self.cancels { button.cancel() } else { button };
        AnyView::new(if self.destructive { button.destructive() } else { button })
    }
}

/// The title, message and buttons of an alert or dialog.
/// It is in the middle of a dialog on an iPad.
/// A dialog without a title has its message in that place.
pub(crate) fn dialog(title: Option<LocalizedStringResource>, message: impl View, actions: impl View, layout: ActionLayout, middle: bool) -> impl View {
    let promoted = layout == ActionLayout::Dialog && title.is_none();
    let (font, color) = if promoted { (Font::BODY, Color::PRIMARY) } else { (Font::SUBHEADLINE, ON_GLASS) };
    let message = Optional(message, HorizontalAlignment::LEADING, None).font(font).colored(color);
    let middle = middle || promoted;
    let (font, side, at) =
        if middle { (Font::BODY, HorizontalAlignment::CENTER, Alignment::CENTER) } else { (Font::HEADLINE, HorizontalAlignment::LEADING, Alignment::LEADING) };
    let heading = Optional((title.map(|t| Text(t).font(font)), message), side, Some(7.0));
    let heading = heading.multiline_text_alignment(if middle { TextAlignment::Center } else { TextAlignment::Leading });
    let heading = heading.frame(Frame::new().max_width(f64::INFINITY).alignment(at)).padding((Edge::HORIZONTAL, 14.0));
    VStack((heading, Actions { content: actions, layout })).spacing(18.0).padding(16.0).padding((Edge::TOP, 7.0))
}

/// Text that takes no space when it is empty.
#[derive(Clone)]
pub(crate) struct Message(pub LocalizedStringResource);
primitive!([] Message, |this, cx| {
    if !this.0.plain(&cx.env.locale).is_empty() {
        Text(this.0).build(cx);
    }
});
/// A stack that takes no space when nothing is in it.
#[derive(Clone)]
struct Optional<C>(C, HorizontalAlignment, Option<f64>);
primitive!([C: View] Optional<C>, |this, cx| {
    let kids = cx.collect("optional", |cx| this.0.build(cx));
    if !kids.is_empty() {
        cx.push(super::stacks::column_of(this.1, this.2), kids);
    }
});

/// Text of less weight on the glass of an alert or a search field.
pub(crate) const ON_GLASS: Color = Color::light_dark(Color::BLACK.opacity(0.415), Color::WHITE.opacity(0.345));

/// How the buttons of an alert or a dialog go together.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionLayout {
    /// Two share a line; more get a line each.
    Alert,
    /// Always below each other.
    Stacked,
    /// The same, next to the view that asks. A tap elsewhere cancels, so there is
    /// no button for that.
    Dialog,
}
/// Fields, and then the buttons.
#[derive(Clone)]
struct Actions<C> {
    content: C,
    layout: ActionLayout,
}
primitive!([C: View] Actions<C>, |this, cx| {
    let mut kids = cx.collect("actions", |cx| this.content.build(cx));
    if this.layout == ActionLayout::Dialog && kids.iter().any(|k| k.dialog_part() == DialogPart::Other) {
        kids.retain(|k| k.dialog_part() != DialogPart::Cancel);
    }
    let fields = kids.iter().filter(|k| k.dialog_part() == DialogPart::Field).count();
    let across = kids.len() - fields == 2 && this.layout == ActionLayout::Alert;
    // The one that cancels is on the left, or at the bottom.
    kids.sort_by_key(|k| match k.dialog_part() {
        DialogPart::Field => 0,
        DialogPart::Cancel if across => 1,
        DialogPart::Cancel => 3,
        DialogPart::Other => 2,
    });
    cx.push(ActionsEl { fields, across }, kids);
});
struct ActionsEl {
    /// How many of the children are fields.
    fields: usize,
    across: bool,
}
impl ActionsEl {
    const GAP: f64 = 8.0;
    /// Between the fields and the buttons.
    const BELOW_FIELDS: f64 = 18.67;
    /// Fields are closer to the message than buttons are.
    const ABOVE_FIELDS: f64 = -2.0;
    /// The places of all children, and the height.
    fn frames(&self, n: &Node, width: f64, cx: &mut LayoutCx) -> (Vec<Rect>, f64) {
        let (mut out, mut y): (Vec<Rect>, f64) = (Vec::new(), if self.fields > 0 { Self::ABOVE_FIELDS } else { 0.0 });
        let count = n.children.len();
        for (i, c) in n.children.iter().enumerate() {
            let beside = self.across && i >= self.fields;
            let w = if beside { (width - Self::GAP) / 2.0 } else { width };
            let height = c.measure(Proposal::new(w, None), cx).height;
            let last = beside && i + 1 == count;
            out.push(Rect::from_origin_size((if last { w + Self::GAP } else { 0.0 }, y), (w, height)));
            if beside && !last {
                continue;
            }
            let tallest = if last { out.iter().rev().take(2).map(|r| r.height()).fold(0.0, f64::max) } else { height };
            y += tallest
                + if i + 1 == count {
                    0.0
                } else if i + 1 == self.fields {
                    Self::BELOW_FIELDS
                } else {
                    Self::GAP
                };
        }
        (out, y)
    }
}
impl Element for ActionsEl {
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let width = p.width.unwrap_or(208.0);
        Size::new(width, self.frames(n, width, cx).1)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let frames = self.frames(n, size.width, cx).0;
        for (c, f) in n.children.iter_mut().zip(frames) {
            c.place(f.origin(), Proposal::new(f.width(), None), cx);
        }
    }
}

pub(crate) fn build_alert(cx: &mut BuildCx, binding: Binding<bool>, title: LocalizedStringResource, actions: impl View, message: impl View) {
    let state = cx.local(Presented::default);
    if !state.sync(binding.get(), Animation::ease_out(0.2)) {
        return;
    }
    // Large text gets most of the screen, a line for each button, and scrolls.
    let panel = if cx.env.settings.dynamic_type_size.is_accessibility_size() {
        let content = ScrollView(dialog(Some(title), message, actions, ActionLayout::Stacked, false)).frame(Frame::new().max_width(370));
        AnyView::new(GlassPanel(content).padding((Edge::HORIZONTAL, 12.0)))
    } else {
        AnyView::new(GlassPanel(dialog(Some(title), message, actions, ActionLayout::Alert, false).frame(Frame::new().width(320))))
    };
    let mut env = cx.env.detached(Dismiss(None));
    let close: Rc<dyn Fn()> = Rc::new(move || binding.set(false));
    env.rows = Rows::Dialog(close.clone());
    let outer = std::mem::replace(&mut cx.env, Rc::new(env));
    let kids = cx.collect("alert", |cx| panel.build(cx));
    cx.env = outer;
    let node = Node::new(cx.id, AlertEl { state, close, dim: scrim(cx.env.look()) }, directed(cx, kids));
    cx.store.overlays.push(node);
}

/// The pane an alert is written on.
#[derive(Clone)]
struct GlassPanel<V>(V);
primitive!([V: View] GlassPanel<V>, |this, cx| {
    let look = Look::frosted(cx.env.look());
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

struct AlertEl {
    state: Rc<Presented>,
    close: Rc<dyn Fn()>,
    /// How dark the screen behind it gets.
    dim: f64,
}
impl Element for AlertEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        for c in &mut n.children {
            let area = cx.safe;
            let p = Proposal::new(size.width, None);
            let p = Proposal::new(size.width, Some(area.height()).filter(|h| c.measure(p, cx).height > *h));
            let s = c.measure(p, cx);
            c.place(area.origin() + Alignment::CENTER.offset(area.size(), s).to_vec2(), p, cx);
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let p = self.state.step(cx).clamp(0.0, 1.0);
        cx.fill_rect(cx.bounds(), [0.0, 0.0, 0.0, (self.dim * p) as f32]);
        // Shrinks into place when opening, only fades when closing.
        let scale = if self.state.shown.get() { 1.15 - 0.15 * p } else { 1.0 };
        let c = cx.bounds().center().to_vec2();
        cx.push_opacity(p);
        cx.with_transform(Affine::translate(c) * Affine::scale(scale) * Affine::translate(-c), |cx| n.paint_children(cx));
        cx.pop();
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        if self.state.is_shown() {
            cx.screen(("alert", n.id));
            cx.container(n, ContainerKind::Modal, |cx| n.access_children(cx));
        }
    }
    /// Going back means choosing nothing, and not leaving the page behind it.
    fn back(&self) -> Option<Rc<dyn Fn()>> {
        Some(self.close.clone())
    }
    fn is_opaque(&self) -> bool {
        true
    }
    fn presence(&self) -> f64 {
        self.state.progress()
    }
    fn is_modal(&self) -> bool {
        self.state.is_shown()
    }
    fn allows_transition(&self) -> bool {
        false
    }
}
