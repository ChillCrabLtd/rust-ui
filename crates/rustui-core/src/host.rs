//! Runs a view tree without knowing anything about the platform: takes input
//! and time, produces display lists.

use crate::accessibility::{AccessCx, AccessibilitySettings, AccessibilityTree, ContainerKind};
use crate::animation::Animation;
use crate::editing::{Editor, TextEvent};
use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::resource::Locale;
use crate::scene::Scene;
use crate::state::{self, Mark};
use crate::style::{Axis, Color, ColorScheme};
use crate::task;
use crate::text::TextSystem;
use crate::view::{AnyView, View};
use crate::views;
use std::cell::{Cell, RefCell, RefMut};
use std::collections::VecDeque;
use std::rc::Rc;

thread_local! {
    // One per UI thread, for its whole life: loading fonts is slow.
    static TEXT: &'static RefCell<TextSystem> = Box::leak(Box::default());
}
/// Text layout, for gesture handlers. Not available while a frame is produced.
pub(crate) fn measuring_text() -> RefMut<'static, TextSystem> {
    TEXT.with(|t| *t).borrow_mut()
}
/// Registers a font for use by the app.
pub fn register_font(data: Vec<u8>) {
    measuring_text().register_font(data);
}

/// When the next frame is needed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NextFrame {
    /// Not until there is input.
    Idle,
    /// At this time, in seconds on the clock given to [`Host::frame`].
    At(f64),
    Now,
}

struct Pointer {
    start: Point,
    last: Point,
    down_at: f64,
    samples: VecDeque<(f64, Point)>,
    hits: Vec<Hit>,
    /// Index into `hits` of the drag that won.
    drag: Option<usize>,
    /// Index into `hits` of the view shown as pressed.
    pressed: Option<usize>,
    /// The finger moved or a long press fired, so this is no longer a tap.
    tap_cancelled: bool,
}

/// How far a finger may wander before a touch stops being a tap.
const TAP_SLOP: f64 = 10.0;
const DOUBLE_TAP: f64 = 0.3;
/// How content follows the on-screen keyboard.
const KEYBOARD: Animation = Animation::spring(0.4, 1.0);

/// A window's worth of user interface.
pub struct Host {
    root: Rc<dyn Fn() -> AnyView>,
    store: Store,
    pub(crate) tree: Option<Node>,
    pub(crate) window: Size,
    insets: Insets,
    keyboard: f64,
    system_scheme: ColorScheme,
    scheme: ColorScheme,
    settings: AccessibilitySettings,
    pub(crate) locale: Locale,
    display_scale: f64,
    pointer: Option<Pointer>,
    last_tap: Option<(f64, Id)>,
    scene: Scene,
    /// The count of calls to [`state::invalidate`] that has been dealt with.
    invalidations: u64,
    /// The window or a setting of the system changed.
    changed: bool,
    always_everything: bool,
    /// What is on screen, if something has asked since the last frame.
    pub(crate) accessibility: Option<Rc<AccessibilityTree>>,
}

impl Host {
    pub fn new<V: View>(root: impl Fn() -> V + 'static) -> Self {
        thread_local! {
            static HOSTS: Cell<u32> = const { Cell::new(0) };
        }
        HOSTS.set(HOSTS.get() + 1);
        state::request_repaint();
        Host {
            root: Rc::new(move || AnyView::new(root())),
            store: Store::new(HOSTS.get()),
            tree: None,
            window: Size::ZERO,
            insets: Insets::ZERO,
            keyboard: 0.0,
            system_scheme: ColorScheme::Light,
            scheme: ColorScheme::Light,
            settings: AccessibilitySettings::default(),
            locale: Locale::choose(&[Locale("en")]),
            display_scale: 1.0,
            pointer: None,
            last_tap: None,
            scene: Scene::default(),
            invalidations: state::invalidations(),
            changed: true,
            always_everything: false,
            accessibility: None,
        }
    }

    /// Runs every body for every update, as if nothing could be reused. The
    /// result must look the same; tests compare the two.
    #[doc(hidden)]
    pub fn reuse_nothing(&mut self) {
        self.always_everything = true;
    }

    /// Sets the window's size in points and the areas covered by system UI.
    pub fn resize(&mut self, window: Size, safe_area: Insets) {
        if (self.window, self.insets) != (window, safe_area) {
            (self.window, self.insets) = (window, safe_area);
            self.changed = true;
        }
    }
    /// Height of the on-screen keyboard; content moves out of its way.
    pub fn set_keyboard_height(&mut self, height: f64) {
        if self.keyboard != height {
            self.keyboard = height;
            self.changed = true;
            state::with_animation(KEYBOARD, || self.store.scope(Id::ROOT).mark(Mark::Layout));
        }
    }
    pub fn set_color_scheme(&mut self, scheme: ColorScheme) {
        if self.system_scheme != scheme {
            self.system_scheme = scheme;
            self.changed = true;
        }
    }
    /// Sets what the user has chosen to read and use apps more easily.
    pub fn set_accessibility_settings(&mut self, settings: AccessibilitySettings) {
        if self.settings != settings {
            self.settings = settings;
            self.changed = true;
        }
    }
    pub fn accessibility_settings(&self) -> AccessibilitySettings {
        self.settings
    }
    /// Sets the user's languages, best first. The app is shown in the first one
    /// it is translated into.
    pub fn set_languages(&mut self, preferred: &[Locale]) {
        let locale = Locale::choose(preferred);
        locale.make_current();
        if self.locale != locale {
            self.locale = locale;
            self.changed = true;
        }
    }
    /// Sets how many pixels the screen has per point, which decides the version
    /// of an image to show.
    pub fn set_display_scale(&mut self, scale: f64) {
        if self.display_scale != scale {
            self.display_scale = scale;
            self.changed = true;
        }
    }
    /// The appearance in use, which the app may have overridden.
    pub fn color_scheme(&self) -> ColorScheme {
        self.scheme
    }
    /// Whether a text field has focus.
    pub fn wants_keyboard(&self) -> bool {
        focus().is_some()
    }
    /// The text field that has focus.
    pub fn focused_field(&self) -> Option<Rc<Editor>> {
        self.store.focused_field().cloned()
    }
    /// Whether anything has changed since the last frame.
    pub fn needs_frame(&self) -> bool {
        self.needs_update() || state::wants_repaint() || task::pending()
    }
    fn needs_update(&self) -> bool {
        self.tree.is_none() || self.changed || self.invalidations != state::invalidations() || state::is_marked(self.store.host)
    }

    /// Produces the frame for `time`, in seconds from any fixed origin.
    pub fn frame(&mut self, time: f64) -> (&Scene, NextFrame) {
        set_now(time);
        self.accessibility = None;
        task::check_timers();
        task::drain();
        self.check_long_press();
        let (mut animating, mut wake) = (false, None);
        // Painting can find that rows came into view that have to be built.
        for _ in 0..3 {
            self.settle();
            state::take_repaint();
            let incomplete;
            (animating, wake, incomplete) = self.paint();
            if !incomplete {
                break;
            }
        }
        self.store.drop_finished_ghosts();
        // Scrolling moves views without an update.
        self.store.noticed.take().into_iter().for_each(|f| f());
        for at in [self.long_press_due(), task::check_timers()].into_iter().flatten() {
            wake = Some(wake.map_or(at, |w| w.min(at)));
        }
        let next = if animating || self.needs_frame() { NextFrame::Now } else { wake.map_or(NextFrame::Idle, NextFrame::At) };
        (&self.scene, next)
    }

    /// Updates until nothing changes any more. Lifecycle callbacks may write
    /// state, but views that never stop changing must not hang the app.
    pub(crate) fn settle(&mut self) {
        for _ in 0..8 {
            if !self.needs_update() {
                break;
            }
            self.update();
            for f in std::mem::take(&mut self.store.callbacks) {
                f();
            }
            self.store.release();
        }
        // A change that nothing on screen depends on animates nothing later.
        state::take_transaction();
    }

    /// Fills the scene. Returns whether something is moving, when something
    /// will change by itself, and whether something visible is missing.
    fn paint(&mut self) -> (bool, Option<f64>, bool) {
        self.scene.ops.clear();
        let mut text = measuring_text();
        let mut cx = PaintCx::new(&self.store, &mut text, &mut self.scene, self.window);
        cx.fill_rect(cx.bounds(), Color::SYSTEM_BACKGROUND.resolve(self.scheme));
        if let Some(tree) = &self.tree {
            tree.paint(&mut cx);
        }
        cx.paint_ghosts();
        (cx.animating, cx.wake, cx.incomplete)
    }

    /// Brings the tree up to date with everything that changed.
    fn update(&mut self) {
        let animation = state::take_transaction();
        let invalidations = state::invalidations();
        self.store.everything = self.always_everything || self.invalidations != invalidations;
        (self.invalidations, self.changed) = (invalidations, false);
        self.store.updates += 1;
        state::begin_build();
        let mut tree = self.tree.take().unwrap_or_else(|| Node::new(Id::ROOT, RootEl { screens: 1 }, vec![]));
        // Layout builds some views, and learns the size of others by doing so.
        for _ in 0..4 {
            self.store.presented = tree.children.split_off(tree.children.len().min(1));
            self.build(&mut tree);
            self.layout(&mut tree);
            self.store.everything = false;
            if !state::is_marked(self.store.host) {
                break;
            }
        }
        if focus().is_some_and(|f| f.host == self.store.host && !self.store.fields.contains_key(&f.id)) {
            set_focus(None);
        }
        state::end_build();
        self.store.diff(&tree, animation);
        // A view that went away under a finger has nothing to do with it any more.
        for h in self.pointer.iter_mut().flat_map(|p| &mut p.hits).filter(|h| !self.store.shows(h.id)) {
            h.gesture = Gesture::default();
        }
        self.tree = Some(tree);
    }

    fn build(&mut self, tree: &mut Node) {
        // The content decides the appearance, which decides how to build it.
        for _ in 0..2 {
            let env = Rc::new(Env {
                scheme: self.scheme,
                settings: self.settings,
                direction: self.locale.layout_direction(),
                locale: self.locale.clone(),
                display_scale: self.display_scale,
                ..Env::default()
            });
            if tree.children.is_empty() {
                let root = |root: Rc<dyn Fn() -> AnyView>, cx: &mut BuildCx| cx.scope("root", |cx| views::VStack(root()).build(cx));
                tree.children = self.store.build_root(self.root.clone(), root, env);
            } else if self.store.everything || !self.store.is_root_env(&env) {
                self.store.set_root_env(env);
            }
            self.store.refresh(tree);
            let wanted = self.store.schemes.last().and_then(|s| s.1).unwrap_or(self.system_scheme);
            if wanted == self.scheme {
                break;
            }
            self.scheme = wanted;
        }
    }

    fn layout(&mut self, tree: &mut Node) {
        let mut text = measuring_text();
        let full = Rect::from_origin_size(Point::ZERO, self.window);
        let bottom = self.insets.y1.max(self.keyboard);
        let safe = Rect::new(self.insets.x0, self.insets.y0, full.x1 - self.insets.x1, full.y1 - bottom);
        let mut cx = LayoutCx {
            store: &mut self.store,
            text: &mut text,
            origin: Point::ZERO,
            safe,
            full,
            keyboard: bottom - self.insets.y1,
            container: safe.size(),
            container_matters: false,
            rtl: false,
            to_window: (1.0, 0.0),
        };
        let rtl = self.locale.layout_direction().is_rtl();
        cx.with_direction(self.window, rtl, |cx| Self::place(tree, self.window, cx));
    }
    fn place(tree: &mut Node, window: Size, cx: &mut LayoutCx) {
        tree.forget_layout();
        tree.place(Point::ZERO, Proposal::exact(window), cx);
        // Views built during layout can present too.
        while !cx.store.presented.is_empty() {
            let mut o = cx.store.presented.remove(0);
            // Popups follow what they point at, wherever it went.
            o.forget_layout();
            o.place(Point::ZERO, Proposal::exact(window), cx);
            tree.children.push(o);
        }
    }

    // Input

    pub fn pointer_down(&mut self, at: Point, time: f64) {
        set_now(time);
        self.pointer_cancel();
        let mut hits = Vec::new();
        if let Some(tree) = &self.tree {
            tree.hit(at, Affine::IDENTITY, &mut hits);
        }
        for h in &hits {
            if let Some(f) = &h.gesture.touch_down {
                f();
            }
            h.track(Some(at));
        }
        let pressed = hits.iter().position(|h| h.gesture.press.is_some());
        let mut pointer =
            Pointer { start: at, last: at, down_at: time, samples: VecDeque::from([(time, at)]), hits, drag: None, pressed, tap_cancelled: false };
        pointer.set_pressed(true);
        self.pointer = Some(pointer);
        state::request_repaint();
    }

    pub fn pointer_move(&mut self, at: Point, time: f64) {
        set_now(time);
        let Some(p) = &mut self.pointer else { return };
        p.last = at;
        p.samples.push_back((time, at));
        while p.samples.len() > 2 && time - p.samples[0].0 > 0.1 {
            p.samples.pop_front();
        }
        p.hits.iter().for_each(|h| h.track(Some(at)));
        let moved = at - p.start;
        if moved.hypot() > TAP_SLOP && !p.tap_cancelled {
            p.tap_cancelled = true;
            p.set_pressed(false);
        }
        if p.drag.is_none() {
            p.drag = p.winning_drag(moved);
            if let Some(winner) = p.drag {
                p.tap_cancelled = true;
                p.set_pressed(false);
                // Scrolling takes the finger away from what is being scrolled.
                if p.hits[winner].gesture.wheel.is_some() {
                    p.hits.iter_mut().for_each(|h| {
                        h.track(None);
                        h.gesture.track = None;
                    });
                }
            }
        }
        if let Some((drag, value)) = p.drag_value() {
            (drag.changed)(value);
        }
    }

    pub fn pointer_up(&mut self, at: Point, time: f64) {
        self.pointer_move(at, time);
        self.check_long_press();
        let Some(mut p) = self.pointer.take() else { return };
        p.set_pressed(false);
        p.hits.iter().for_each(|h| h.track(None));
        if let Some((drag, value)) = p.drag_value() {
            (drag.ended)(value);
        } else if !p.tap_cancelled {
            self.tap(&p, time);
        }
    }

    /// Ends the current touch without triggering anything.
    pub fn pointer_cancel(&mut self) {
        if let Some(mut p) = self.pointer.take() {
            p.set_pressed(false);
            p.hits.iter().for_each(|h| h.track(None));
            if let Some((drag, value)) = p.drag_value() {
                (drag.ended)(DragValue { velocity: Vec2::ZERO, ..value });
            }
        }
    }

    fn tap(&mut self, p: &Pointer, time: f64) {
        let previous = self.last_tap.take();
        if let Some(h) = p.hits.iter().find(|h| h.gesture.tap_count == 2) {
            if previous.is_some_and(|(t, id)| id == h.id && time - t < DOUBLE_TAP) {
                return h.run_tap(p.last);
            }
            self.last_tap = Some((time, h.id));
        }
        let target = p.hits.iter().find(|h| h.gesture.tap.is_some() && h.gesture.tap_count == 1);
        match target {
            // As on iOS, using a control does not put the keyboard away.
            Some(h) => h.run_tap(p.last),
            None => self.resign_focus(),
        }
    }

    /// Mouse wheel or trackpad scrolling, in points.
    pub fn wheel(&mut self, at: Point, delta: Vec2, time: f64) {
        set_now(time);
        let mut hits = Vec::new();
        if let Some(tree) = &self.tree {
            tree.hit(at, Affine::IDENTITY, &mut hits);
        }
        let mainly = if delta.x.abs() > delta.y.abs() { Axis::Horizontal } else { Axis::Vertical };
        let matching = hits.iter().find(|h| h.gesture.wheel.is_some() && h.gesture.drag.as_ref().is_some_and(|d| d.axis == Some(mainly)));
        if let Some(f) = matching.and_then(|h| h.gesture.wheel.as_ref()) {
            f(delta);
        }
    }

    /// Delivers keyboard input to the focused text field, if there is one.
    pub fn text_event(&mut self, event: TextEvent, time: f64) {
        set_now(time);
        let Some(field) = self.focused_field() else { return };
        if let TextEvent::Tab { back } = event {
            // In reading order.
            let place = |e: &Editor| e.frame.get() * Point::ZERO;
            let mut fields: Vec<&Rc<Editor>> = self.store.fields.values().collect();
            fields.sort_by(|a, b| (place(a).y, place(a).x).partial_cmp(&(place(b).y, place(b).x)).unwrap_or(std::cmp::Ordering::Equal));
            let at = fields.iter().position(|f| Rc::ptr_eq(f, &field)).unwrap_or(0);
            let step = if back { fields.len() - 1 } else { 1 };
            fields[(at + step) % fields.len()].focus();
        } else {
            field.handle(event);
        }
    }

    /// Handles the system's back button. Returns false when there is nothing
    /// to go back from.
    pub fn go_back(&mut self, time: f64) -> bool {
        set_now(time);
        let action = self.tree.as_ref().and_then(Node::back);
        if let Some(f) = &action {
            f();
        }
        action.is_some()
    }

    /// Removes focus, as when the system hides the keyboard.
    pub fn resign_focus(&mut self) {
        match self.focused_field() {
            Some(field) => field.resign(),
            None => set_focus(None),
        }
    }

    fn long_press_due(&self) -> Option<f64> {
        let p = self.pointer.as_ref().filter(|p| !p.tap_cancelled)?;
        let delay = p.hits.iter().find_map(|h| h.long_press_delay())?;
        Some(p.down_at + delay)
    }
    fn check_long_press(&mut self) {
        if self.long_press_due().is_none_or(|t| now() < t) {
            return;
        }
        let Some(p) = &mut self.pointer else { return };
        p.tap_cancelled = true;
        p.set_pressed(false);
        let Some(i) = p.hits.iter().position(|h| h.long_press_delay().is_some()) else { return };
        let gesture = &mut p.hits[i].gesture;
        if let Some((_, f)) = &gesture.long_press {
            f();
        } else if let Some((_, drag)) = gesture.hold.take() {
            gesture.drag = Some(drag);
            p.drag = Some(i);
            if let Some((drag, value)) = p.drag_value() {
                (drag.changed)(value);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn tree(&self) -> &Node {
        self.tree.as_ref().expect("a frame has been produced")
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        state::unmark_all(self.store.host);
    }
}

impl Hit {
    fn long_press_delay(&self) -> Option<f64> {
        let g = &self.gesture;
        g.long_press.as_ref().map(|l| l.0).or(g.hold.as_ref().map(|h| h.0))
    }
    fn track(&self, at: Option<Point>) {
        if let Some(f) = &self.gesture.track {
            f(at.map(|p| self.to_local * p));
        }
    }
    fn run_tap(&self, at: Point) {
        if let Some(f) = &self.gesture.tap {
            f(self.to_local * at);
        }
    }
}

impl Pointer {
    fn set_pressed(&mut self, pressed: bool) {
        let target = if pressed { self.pressed } else { self.pressed.take() };
        if let Some(f) = target.and_then(|i| self.hits[i].gesture.press.as_ref()) {
            f(pressed);
        }
    }

    /// The innermost drag that accepts the movement so far. Drags from the
    /// screen's edge go first, as the system's own do.
    fn winning_drag(&self, moved: Vec2) -> Option<usize> {
        let accepts = |h: &Hit, edge: bool| {
            let Some(d) = &h.gesture.drag else { return false };
            let from_edge = |w: f64| {
                let x = (h.to_local * self.start).x;
                if w < 0.0 { x >= -w && moved.x < 0.0 } else { x <= w && moved.x > 0.0 }
            };
            if d.leading_edge.is_some() != edge || !d.leading_edge.is_none_or(from_edge) {
                return false;
            }
            let distance = match d.axis {
                None => moved.hypot(),
                Some(Axis::Horizontal) if moved.x.abs() >= moved.y.abs() => moved.x.abs(),
                Some(Axis::Vertical) if moved.y.abs() >= moved.x.abs() => moved.y.abs(),
                Some(_) => return false,
            };
            distance >= d.min_distance
        };
        self.hits.iter().position(|h| accepts(h, true)).or_else(|| self.hits.iter().position(|h| accepts(h, false)))
    }

    fn drag_value(&self) -> Option<(Drag, DragValue)> {
        let h = &self.hits[self.drag?];
        let drag = h.gesture.drag.clone()?;
        let (start, at) = (h.to_local * self.start, h.to_local * self.last);
        let (first, last) = (self.samples.front()?, self.samples.back()?);
        let dt = last.0 - first.0;
        // A finger that rested before lifting has no velocity.
        let resting = now() - last.0 > 0.05;
        let velocity = if dt > 0.001 && !resting { (h.to_local * last.1 - h.to_local * first.1) / dt } else { Vec2::ZERO };
        Some((drag, DragValue { start_location: start, location: at, translation: at - start, velocity }))
    }
}

/// The app's content inside the safe area, and presented content above it.
struct RootEl {
    screens: usize,
}
impl Element for RootEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn place(&self, n: &mut Node, _: Size, p: Proposal, cx: &mut LayoutCx) {
        let safe = cx.safe;
        for (i, c) in n.children.iter_mut().enumerate() {
            if i < self.screens {
                let q = Proposal::exact(safe.size());
                let s = c.measure(q, cx);
                c.place(safe.origin() + Alignment::CENTER.offset(safe.size(), s).to_vec2(), q, cx);
            } else {
                c.place(Point::ZERO, p, cx);
            }
        }
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        for (i, c) in n.children.iter().enumerate() {
            // Controls turn grey behind a sheet or an alert.
            cx.behind = n.children[i + 1..].iter().map(|o| o.el.presence()).fold(0.0, f64::max);
            c.paint(cx);
        }
        cx.behind = 0.0;
    }
    fn allows_transition(&self) -> bool {
        true
    }
    /// Only what is in front of the screen, if something is.
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut all = Vec::new();
        for i in 0..n.children.len() {
            let found = cx.collect(|cx| n.access_some([i], cx));
            if found.iter().any(|n| n.container == Some(ContainerKind::Modal)) {
                all.clear();
            }
            all.extend(found);
        }
        all.into_iter().for_each(|n| cx.push(n));
    }
}
