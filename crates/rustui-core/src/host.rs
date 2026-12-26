//! Runs a view tree without knowing anything about the platform: takes input
//! and time, produces display lists.

use crate::accessibility::{AccessCx, AccessibilitySettings, AccessibilityTree, ContainerKind};
use crate::animation::Animation;
use crate::contest::{Contest, Outcome};
use crate::editing::{Editor, TextEvent};
use crate::element::*;
use crate::env::{Env, ScenePhase, SizeClasses, UserInterfaceSizeClass};
use crate::geometry::*;
use crate::platform;
use crate::resource::Locale;
use crate::scene::Scene;
use crate::state::{self, Mark, Observed};
use crate::style::{Axis, Color, ColorScheme};
use crate::task;
use crate::text::TextSystem;
use crate::view::{AnyView, View};
use crate::views;
use std::any::TypeId;
use std::cell::{Cell, RefCell, RefMut};
use std::rc::{Rc, Weak};

thread_local! {
    // One per UI thread, for its whole life: loading fonts is slow.
    static TEXT: &'static RefCell<TextSystem> = Box::leak(Box::default());
    static LAST_TOUCH: Cell<Point> = const { Cell::new(Point::ZERO) };
}
/// Text layout, for gesture handlers. Not available while a frame is produced.
pub(crate) fn measuring_text() -> RefMut<'static, TextSystem> {
    TEXT.with(|t| *t).borrow_mut()
}
/// Where in the window a finger was lifted last, for what the system shows about
/// it, such as a popover.
pub fn last_touch() -> Point {
    LAST_TOUCH.get()
}
/// Registers a font for use by the app.
pub fn register_font(data: Vec<u8>) {
    measuring_text().register_font(data);
}

/// Drops what can be made again: pictures that are not on screen, and where the
/// letters of texts go. For when the system runs out of memory; call it between
/// frames.
pub fn forget_what_can_be_made_again() {
    views::forget_unused_images();
    measuring_text().forget();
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

/// A view below a pointer, and what to tell when that leaves.
type Hovered = (Id, Rc<dyn Fn(bool)>);

/// How content follows the on-screen keyboard.
const KEYBOARD: Animation = Animation::spring(0.4, 1.0);

/// A window's worth of user interface.
pub struct Host {
    root: Rc<dyn Fn() -> AnyView>,
    store: Store,
    pub(crate) tree: Option<Node>,
    pub(crate) window: Size,
    insets: Insets,
    /// What the system says about the window: how much room it has, and whether
    /// it is on an iPad.
    room: Option<(SizeClasses, bool)>,
    /// Addresses that no view has taken yet.
    urls: Vec<String>,
    keyboard: f64,
    system_scheme: ColorScheme,
    scheme: ColorScheme,
    settings: AccessibilitySettings,
    pub(crate) locale: Locale,
    display_scale: f64,
    contest: Contest,
    /// Where a pointer is that touches nothing, and the views that know of it.
    pointer: Option<Point>,
    hovered: Vec<Hovered>,
    /// Callbacks for when animations are done, and when that is.
    completions: Vec<(f64, Box<dyn FnOnce()>)>,
    /// In the environment as it is, so that only views that read it run again.
    phase: Rc<Observed<Rc<ScenePhase>>>,
    scene: Scene,
    /// The count of calls to [`state::invalidate`] that has been dealt with.
    invalidations: u64,
    /// The window or a setting of the system changed.
    changed: bool,
    /// The user changed how everything looks, which does not move there slowly
    /// even if something else is animated just now.
    jumps: bool,
    always_everything: bool,
    /// What is on screen, if something has asked since the last frame.
    pub(crate) accessibility: Option<Rc<AccessibilityTree>>,
}

/// Where bars begin beside the page: below the clock of a folding iPhone, which
/// keeps one side free instead of the top. As measured.
fn side_bars(window: Size, insets: Insets) -> Option<f64> {
    const FREE: f64 = 60.0;
    let one_side = (insets.x0 >= FREE) != (insets.x1 >= FREE);
    (one_side && insets.y0 < 30.0).then_some(match window {
        w if w.height < 500.0 => 82.0,
        w if w.width < 640.0 => 174.0,
        _ => 124.0,
    })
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
            room: None,
            urls: Vec::new(),
            keyboard: 0.0,
            system_scheme: ColorScheme::Light,
            scheme: ColorScheme::Light,
            settings: AccessibilitySettings::default(),
            locale: Locale::choose(&[Locale("en")]),
            display_scale: 1.0,
            contest: Contest::default(),
            pointer: None,
            hovered: Vec::new(),
            completions: Vec::new(),
            phase: Rc::new(Observed::new(Rc::default())),
            scene: Scene::default(),
            invalidations: state::invalidations(),
            changed: true,
            jumps: false,
            always_everything: false,
            accessibility: None,
        }
    }

    /// Shows the same with new code. Views keep their state if they are still
    /// there, in the same order.
    #[cfg(debug_assertions)]
    pub fn set_root<V: View>(&mut self, root: impl Fn() -> V + 'static) {
        self.root = Rc::new(move || AnyView::new(root()));
        self.store.set_root(self.root.clone(), build_root);
        self.store.moved.code_is_new = true;
        state::invalidate();
    }

    /// Goes on after a view or an action has panicked, with the state as it was
    /// then. If the cause is still there, the next frame panics again.
    pub fn recover(&mut self) {
        state::recover();
        self.contest = Contest::default();
        self.store.recover();
        self.accessibility = None;
        state::invalidate();
    }

    #[cfg(debug_assertions)]
    pub(crate) fn store(&self) -> &Store {
        &self.store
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
    /// Hands over an address that the app was opened with, as soon as there is a
    /// view with `.onOpenURL`.
    pub fn open_url(&mut self, url: impl Into<String>) {
        self.urls.push(url.into());
        self.changed = true;
    }
    fn deliver_urls(&mut self) {
        self.store.open_url.retain(|a| a.strong_count() > 0);
        if self.store.open_url.is_empty() {
            return;
        }
        for url in std::mem::take(&mut self.urls) {
            for action in self.store.open_url.iter().filter_map(Weak::upgrade) {
                let (action, url) = (action.borrow().clone(), url.clone());
                self.store.callbacks.push(Rc::new(move || action.iter().for_each(|f| f(url.clone()))));
            }
        }
    }
    /// Sets how much room the system says the window has, and whether it is on an
    /// iPad. Without this the size of the window decides.
    pub fn set_size_classes(&mut self, classes: SizeClasses, pad: bool) {
        if self.room != Some((classes, pad)) {
            self.room = Some((classes, pad));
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
            (self.changed, self.jumps) = (true, true);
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
    /// Tells the app what its window is doing. What it does about that is done
    /// when this returns, as there may be no other frame.
    pub fn set_scene_phase(&mut self, phase: ScenePhase) {
        if self.phase.peek(|p| **p) != phase {
            self.phase.set(phase);
            if self.tree.is_some() {
                self.settle();
            }
        }
    }
    pub fn scene_phase(&self) -> ScenePhase {
        self.phase.peek(|p| **p)
    }
    /// The appearance in use, which the app may have overridden.
    pub fn color_scheme(&self) -> ColorScheme {
        self.scheme
    }
    /// Whether a text field has focus.
    pub fn wants_keyboard(&self) -> bool {
        self.focused_field().is_some_and(|f| f.traits().editable)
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
        self.contest(Contest::check_time);
        self.store.ticks.borrow_mut().retain(|(at, scope)| {
            let due = *at <= time;
            if due {
                scope.refresh();
            }
            !due
        });
        self.run_completions();
        let (mut animating, mut wake) = (false, None);
        // Painting can find that rows came into view that have to be built.
        for _ in 0..3 {
            self.settle();
            self.fly(false);
            state::take_repaint();
            let incomplete;
            (animating, wake, incomplete) = self.paint();
            if !incomplete {
                break;
            }
        }
        self.store.drop_finished_ghosts();
        self.follow_pointer();
        // Scrolling moves views without an update.
        self.store.noticed.take().into_iter().for_each(|f| f());
        let tick = self.store.ticks.borrow().iter().map(|t| t.0).reduce(f64::min);
        let completion = self.completions.iter().map(|c| c.0).reduce(f64::min);
        for at in [self.contest.wake(), task::check_timers(), tick, completion].into_iter().flatten() {
            wake = Some(wake.map_or(at, |w| w.min(at)));
        }
        let next = if animating || self.needs_frame() { NextFrame::Now } else { wake.map_or(NextFrame::Idle, NextFrame::At) };
        (&self.scene, next)
    }

    /// Updates until nothing changes any more. Lifecycle callbacks may write
    /// state, but views that never stop changing must not hang the app.
    pub(crate) fn settle(&mut self) {
        platform::take_urls().into_iter().for_each(|url| self.open_url(url));
        for _ in 0..8 {
            if !self.needs_update() {
                break;
            }
            self.update();
            self.deliver_urls();
            for f in std::mem::take(&mut self.store.callbacks) {
                f();
            }
            self.store.release();
        }
        // A change that nothing on screen depends on animates nothing later.
        state::take_transaction();
        self.completions.extend(state::take_completions().into_iter().map(|(_, f)| (now(), f)));
    }

    /// Runs what waited for animations that are done now.
    fn run_completions(&mut self) {
        for (_, f) in self.completions.extract_if(.., |c| c.0 <= now()).collect::<Vec<_>>() {
            f();
        }
    }

    /// Puts views that fly from one place to another where they are now, or, if
    /// `home`, where they belong.
    fn fly(&mut self, home: bool) {
        if !self.store.is_flying() {
            return;
        }
        let Some(mut tree) = self.tree.take() else { return };
        let mut text = measuring_text();
        let whole = Rect::from_origin_size(Point::ZERO, self.window);
        let mut ghosts = std::mem::take(&mut self.store.ghosts);
        let mut cx = LayoutCx {
            store: &mut self.store,
            text: &mut text,
            origin: Point::ZERO,
            safe: NOWHERE,
            full: whole,
            keyboard: 0.0,
            container: self.window,
            container_matters: false,
            rtl: false,
            to_window: (1.0, 0.0),
        };
        tree.fly(Affine::IDENTITY, home, &mut cx);
        if !home {
            ghosts.iter_mut().for_each(|g| g.fly(&mut cx));
            if self.store.land() {
                state::request_repaint();
            }
        }
        self.store.ghosts = ghosts;
        self.tree = Some(tree);
    }

    /// Fills the scene. Returns whether something is moving, when something
    /// will change by itself, and whether something visible is missing.
    fn paint(&mut self) -> (bool, Option<f64>, bool) {
        self.scene.ops.clear();
        views::drops::begin_frame();
        let mut text = measuring_text();
        let mut cx = PaintCx::new(&self.store, &mut text, &mut self.scene, self.window);
        cx.display_scale = self.display_scale;
        cx.fill_rect(cx.bounds(), Color::SYSTEM_BACKGROUND.resolve(self.scheme));
        if let Some(tree) = &self.tree {
            tree.paint(&mut cx);
        }
        cx.paint_ghosts(None);
        views::drops::paint_carried(&mut cx);
        (cx.animating, cx.wake, cx.incomplete)
    }

    /// Brings the tree up to date with everything that changed.
    fn update(&mut self) {
        self.fly(true);
        let animation = state::take_transaction().filter(|_| !std::mem::take(&mut self.jumps));
        self.store.animation = animation;
        let started = self.store.started;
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
        #[cfg(debug_assertions)]
        self.store.end_new_code();
        if focus().is_some_and(|f| f.host == self.store.host && !self.store.fields.contains_key(&f.id)) {
            set_focus(None);
        }
        state::end_build();
        self.store.diff(&tree, animation);
        self.tree = Some(tree);
        // If nothing on screen changed, there is nothing to wait for.
        let animates = self.store.started != started;
        for (animation, f) in state::take_completions() {
            self.completions.push((now() + if animates { animation.seeming_duration() } else { 0.0 }, f));
        }
        // A view that went away under a finger has nothing to do with it any more.
        if !self.contest.is_empty() {
            let mut out = Outcome::default();
            self.contest.forget(|id| self.store.shows(id), &mut out);
            self.store.callbacks.extend(out.calls.into_iter().map(|f| {
                let f = Cell::new(Some(f));
                Rc::new(move || f.take().into_iter().for_each(|f| f())) as Rc<dyn Fn()>
            }));
        }
    }

    fn build(&mut self, tree: &mut Node) {
        // The content decides the appearance, which decides how to build it.
        for _ in 0..2 {
            let (room, pad) = self.room.unwrap_or_else(|| {
                let room = SizeClasses::of(self.window);
                let is_large = room == SizeClasses { horizontal: UserInterfaceSizeClass::Regular, vertical: UserInterfaceSizeClass::Regular };
                (room, is_large && side_bars(self.window, self.insets).is_none())
            });
            let mut env = Env {
                room,
                window: room,
                pad,
                side_bars: side_bars(self.window, self.insets),
                scheme: self.scheme,
                settings: self.settings,
                direction: self.locale.layout_direction(),
                locale: self.locale.clone(),
                display_scale: self.display_scale,
                ..Env::default()
            };
            env.insert(self.phase.clone(), TypeId::of::<ScenePhase>());
            let env = Rc::new(env);
            if tree.children.is_empty() {
                tree.children = self.store.build_root(self.root.clone(), build_root, env);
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

    /// A finger lands. Fingers have numbers that stay the same until they lift.
    pub fn touch_down(&mut self, finger: u64, at: Point, time: f64) {
        set_now(time);
        let mut hits = Vec::new();
        if let Some(tree) = &self.tree {
            tree.hit(at, Affine::IDENTITY, Seeks::Touches, &mut hits);
        }
        // Around a view of the system things can scroll, but what it is touched
        // for is its own affair.
        if hits.first().is_some_and(|h| h.gesture.native.is_some()) {
            for h in &mut hits {
                let g = std::mem::take(&mut h.gesture);
                h.gesture = Gesture { drag: g.drag, attached: g.attached, wheel: g.wheel, ..Gesture::default() };
            }
        }
        self.contest(|c, out| c.down(finger, at, time, hits, out));
        state::request_repaint();
    }
    /// The view of the system that a touch here is for. At an edge where a swipe
    /// goes back it is for that.
    pub fn native_at(&self, at: Point) -> Option<u64> {
        let mut hits = Vec::new();
        self.tree.as_ref()?.hit(at, Affine::IDENTITY, Seeks::Touches, &mut hits);
        let id = hits.first()?.gesture.native?;
        (!hits.iter().any(|h| h.gesture.drag.as_ref().is_some_and(|d| d.starts_at_edge((h.to_local * at).x).unwrap_or(false)))).then_some(id)
    }
    /// Whether a finger moves something, or belongs to a gesture of the app.
    pub fn is_dragging(&self, finger: u64) -> bool {
        self.contest.is_dragging(finger)
    }
    pub fn touch_move(&mut self, finger: u64, at: Point, time: f64) {
        set_now(time);
        self.contest(|c, out| c.moved(finger, at, time, out));
    }
    pub fn touch_up(&mut self, finger: u64, at: Point, time: f64) {
        set_now(time);
        LAST_TOUCH.set(at);
        self.contest(|c, out| c.up(finger, at, time, out));
    }
    /// The system took the finger away: nothing it did counts.
    pub fn touch_cancel(&mut self, finger: u64) {
        self.contest(|c, out| c.cancel(Some(finger), out));
    }

    /// The same for the only finger, or a mouse.
    pub fn pointer_down(&mut self, at: Point, time: f64) {
        set_now(time);
        self.contest(|c, out| c.lift_all(out));
        self.touch_down(0, at, time);
    }
    pub fn pointer_move(&mut self, at: Point, time: f64) {
        self.touch_move(0, at, time);
    }
    pub fn pointer_up(&mut self, at: Point, time: f64) {
        self.touch_up(0, at, time);
    }
    /// A pointer moves without touching anything, or is gone. Fingers never do.
    pub fn hover(&mut self, at: Option<Point>, time: f64) {
        set_now(time);
        self.pointer = at;
        self.follow_pointer();
    }
    /// Tells views when the pointer comes above them and when it leaves, also when
    /// it is they who move.
    fn follow_pointer(&mut self) {
        if self.pointer.is_none() && self.hovered.is_empty() {
            return;
        }
        let mut hits = Vec::new();
        if let (Some(at), Some(tree)) = (self.pointer, &self.tree) {
            tree.hit(at, Affine::IDENTITY, Seeks::Hover, &mut hits);
        }
        let now: Vec<Hovered> = hits.into_iter().filter_map(|h| Some((h.id, h.gesture.press?))).collect();
        let before = std::mem::take(&mut self.hovered);
        before.iter().filter(|b| now.iter().all(|n| n.0 != b.0)).for_each(|b| (b.1)(false));
        now.iter().filter(|n| before.iter().all(|b| b.0 != n.0)).for_each(|n| (n.1)(true));
        self.hovered = now;
    }
    /// What keys do on the screen in front.
    pub(crate) fn shortcuts(&self) -> Vec<Shortcut> {
        let mut all = Vec::new();
        self.tree.iter().for_each(|t| t.shortcuts(None, &mut all));
        all
    }
    /// Takes all fingers away without triggering anything.
    pub fn pointer_cancel(&mut self) {
        self.contest(|c, out| c.cancel(None, out));
    }

    fn contest(&mut self, f: impl FnOnce(&mut Contest, &mut Outcome)) {
        let mut out = Outcome::default();
        f(&mut self.contest, &mut out);
        out.calls.into_iter().for_each(|call| call());
        // As on iOS, using a control does not put the keyboard away.
        if out.unused_tap {
            self.resign_focus();
        }
    }

    /// Mouse wheel or trackpad scrolling, in points.
    pub fn wheel(&mut self, at: Point, delta: Vec2, time: f64) {
        set_now(time);
        let mut hits = Vec::new();
        if let Some(tree) = &self.tree {
            tree.hit(at, Affine::IDENTITY, Seeks::Touches, &mut hits);
        }
        let mainly = if delta.x.abs() > delta.y.abs() { Axis::Horizontal } else { Axis::Vertical };
        let matching = hits.iter().find(|h| h.gesture.wheel.is_some() && h.gesture.drag.as_ref().is_some_and(|d| d.axis.is_none_or(|a| a == mainly)));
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
            let mut fields: Vec<&Rc<Editor>> = self.store.fields.values().filter(|f| f.traits().editable).collect();
            fields.sort_by(|a, b| (place(a).y, place(a).x).partial_cmp(&(place(b).y, place(b).x)).unwrap_or(std::cmp::Ordering::Equal));
            if fields.is_empty() {
                return;
            }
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

    #[cfg(test)]
    pub(crate) fn tree(&self) -> &Node {
        self.tree.as_ref().expect("a frame has been produced")
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        state::unmark_all(self.store.host);
        self.store.release_all();
    }
}

fn build_root(root: Rc<dyn Fn() -> AnyView>, cx: &mut BuildCx) {
    cx.scope("root", |cx| views::VStack(root()).build(cx));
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
