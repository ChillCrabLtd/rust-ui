//! Opens a window, feeds its input to a [`Host`] and shows what it draws.

#[cfg(target_os = "android")]
mod android;
#[cfg(debug_assertions)]
mod crash;
#[cfg(any(target_os = "ios", target_os = "macos"))]
mod decode;
#[cfg(any(target_os = "ios", target_os = "macos"))]
mod fetch;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod files;
#[cfg(all(debug_assertions, not(any(target_os = "ios", target_os = "android"))))]
mod headless;
#[cfg(all(debug_assertions, target_vendor = "apple"))]
mod hot;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(any(target_os = "ios", target_os = "macos"))]
mod links;
#[cfg(any(target_os = "ios", target_os = "macos"))]
mod pasteboard;
mod surface;

use rustui_core::ScenePhase;
use rustui_core::editing::{EditCommand, Motion, TextEvent};
use rustui_core::geometry::{Insets, Point, Size, Vec2};
use rustui_core::host::{Host, NextFrame};
#[cfg(not(target_os = "ios"))]
use rustui_core::keys::{EventModifiers, KeyEquivalent, KeyPress};
use rustui_core::resource::Locale;
use rustui_core::style::ColorScheme;
use rustui_core::task;
use rustui_core::view::{AnyView, View};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use surface::Screen;
use winit::application::ApplicationHandler;
#[cfg(not(target_os = "ios"))]
use winit::dpi::LogicalPosition;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, StartCause, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
#[cfg(not(any(target_os = "ios", target_os = "android")))]
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{Theme, Window, WindowId};

#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

#[cfg(target_os = "ios")]
pub use ios::take_launch_notification;
/// The app's own folder on the device.
#[cfg(target_os = "android")]
pub fn data_directory() -> Option<std::path::PathBuf> {
    ANDROID.with_borrow(|app| app.as_ref().and_then(AndroidApp::internal_data_path))
}

/// Runs an app until its window closes. Does not return on iOS.
pub fn run<V: View>(root: impl Fn() -> V + 'static) {
    start(EventLoop::builder(), root);
}

/// Runs an app from `android_main`.
#[cfg(target_os = "android")]
pub fn run_android<V: View>(app: AndroidApp, root: impl Fn() -> V + 'static) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    let mut builder = EventLoop::builder();
    ANDROID.set(Some(app.clone()));
    builder.with_android_app(app);
    start(builder, root);
}

#[cfg(target_os = "android")]
thread_local! {
    static ANDROID: std::cell::RefCell<Option<AndroidApp>> = const { std::cell::RefCell::new(None) };
}

fn start<V: View>(mut builder: winit::event_loop::EventLoopBuilder<()>, root: impl Fn() -> V + 'static) {
    let root: Root = Rc::new(move || AnyView::new(root()));
    #[cfg(debug_assertions)]
    let root = previewed(root);
    #[cfg(all(debug_assertions, not(any(target_os = "ios", target_os = "android"))))]
    headless::run(&root);
    rustui_core::platform::set_live();
    #[cfg(target_os = "ios")]
    {
        ios::register_classes();
        rustui_core::editing::use_system_menu();
        rustui_core::platform::set_feedback(ios::feedback);
    }
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        pasteboard::connect();
        links::connect();
        fetch::connect();
        decode::connect();
    }
    #[cfg(target_os = "ios")]
    ios::storage::connect();
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    files::connect();
    #[cfg(target_os = "android")]
    eprintln!("rustui: #[app_storage] and #[scene_storage] do not outlive the app on Android yet");
    let events = builder.build().expect("the event loop starts once, on the main thread");
    let proxy = events.create_proxy();
    task::set_waker(move || {
        let _ = proxy.send_event(());
    });
    #[cfg(debug_assertions)]
    crash::listen();
    #[cfg(all(debug_assertions, target_vendor = "apple"))]
    {
        let proxy = events.create_proxy();
        hot::start(move || {
            let _ = proxy.send_event(());
        });
    }
    let mut app = App::new(root);
    #[cfg(target_os = "ios")]
    ios::watch_scene(&app.host);
    events.run_app(&mut app).expect("the event loop runs");
}

type Root = Rc<dyn Fn() -> AnyView>;

/// The preview that `cargo rustui preview --window` asks for, or the app itself.
#[cfg(debug_assertions)]
fn previewed(root: Root) -> Root {
    let Ok(name) = std::env::var("RUSTUI_PREVIEW") else { return root };
    // Looked for each time, as its code may be new.
    Rc::new(move || match rustui_core::preview::Preview::named(&name).first() {
        Some(preview) => AnyView::new(preview.view()),
        None => AnyView::new(rustui_core::views::Text(format!("There is no preview {name:?}"))),
    })
}

/// Runs a part of the app, which may panic.
#[cfg(debug_assertions)]
fn guard<R>(f: impl FnOnce() -> R) -> Option<R> {
    crash::guard(f)
}
#[cfg(not(debug_assertions))]
fn guard<R>(f: impl FnOnce() -> R) -> Option<R> {
    Some(f())
}

struct App {
    /// Shared with what the system asks for in the middle of anything.
    host: Rc<RefCell<Host>>,
    window: Option<Arc<Window>>,
    screen: Screen,
    origin: Instant,
    /// When the last frame started, to pace the next one.
    last_frame: Option<Instant>,
    next: NextFrame,
    cursor: Point,
    /// The mouse stands for two fingers.
    pinching: bool,
    modifiers: ModifiersState,
    #[cfg(not(target_os = "ios"))]
    keyboard_shown: bool,
    keyboard_height: f64,
    scheme_shown: Option<ColorScheme>,
    stats: Option<Stats>,
    #[cfg(debug_assertions)]
    root: Root,
    /// The app, while something shows that it panicked.
    #[cfg(debug_assertions)]
    broken: Option<Host>,
}

/// Frame timings on the CPU, printed when `RUSTUI_STATS` is set. Drawing
/// includes waiting for the display when frames are produced faster than shown.
#[derive(Default)]
struct Stats {
    frames: u32,
    build: Duration,
    draw: Duration,
    worst: Duration,
}
impl Stats {
    fn add(&mut self, build: Duration, draw: Duration) {
        self.frames += 1;
        self.build += build;
        self.draw += draw;
        self.worst = self.worst.max(build + draw);
        if self.frames == 60 {
            let ms = |d: Duration| d.as_secs_f64() * 1000.0;
            println!("rustui: 60 frames, mean ms: layout {:.2}, draw {:.2}; worst {:.2}", ms(self.build) / 60.0, ms(self.draw) / 60.0, ms(self.worst));
            *self = Stats::default();
        }
    }
}

impl App {
    fn new(root: Root) -> Self {
        let shown = root.clone();
        App {
            #[cfg(debug_assertions)]
            root,
            #[cfg(debug_assertions)]
            broken: None,
            host: Rc::new(RefCell::new(Host::new(move || shown()))),
            window: None,
            screen: Screen::default(),
            origin: Instant::now(),
            last_frame: None,
            next: NextFrame::Now,
            cursor: Point::ZERO,
            pinching: false,
            modifiers: ModifiersState::empty(),
            #[cfg(not(target_os = "ios"))]
            keyboard_shown: false,
            keyboard_height: 0.0,
            scheme_shown: None,
            stats: std::env::var_os("RUSTUI_STATS").map(|_| Stats::default()),
        }
    }

    /// Shows what went wrong, goes on after that, and takes new code.
    #[cfg(debug_assertions)]
    fn supervise(&mut self) {
        #[cfg(target_vendor = "apple")]
        let (is_watched, new) = (hot::is_on(), hot::take());
        #[cfg(not(target_vendor = "apple"))]
        let (is_watched, new) = (false, None::<Root>);
        if crash::has_failed() {
            let mut screen = crash::screen(is_watched);
            screen.set_languages(&preferred_languages());
            if self.broken.is_some() {
                panic!("the screen that shows a panic has panicked");
            }
            screen.set_color_scheme(self.host.borrow().color_scheme());
            self.broken = Some(self.host.replace(screen));
            self.next = NextFrame::Now;
        }
        let answer = crash::answer();
        if answer == Some(crash::Answer::StartAgain) {
            let root = self.root.clone();
            let mut new = Host::new(move || root());
            new.set_color_scheme(self.host.borrow().color_scheme());
            self.broken = Some(new);
        }
        if let Some(root) = new.clone().map(previewed) {
            self.root = root.clone();
            self.broken.as_mut().unwrap_or(&mut self.host.borrow_mut()).set_root(move || root());
            self.next = NextFrame::Now;
        }
        if (answer.is_some() || new.is_some())
            && let Some(mut app) = self.broken.take()
        {
            app.recover();
            self.host.replace(app);
            self.update_languages();
            self.next = NextFrame::Now;
        }
    }

    fn time(&self) -> f64 {
        self.origin.elapsed().as_secs_f64()
    }

    /// Updates the host's idea of the window: size, safe area, keyboard and,
    /// on phones, the appearance chosen in the system's settings.
    fn measure_window(&mut self) -> Option<(PhysicalSize<u32>, f64)> {
        let window = self.window.as_ref()?;
        let scale = window.scale_factor();
        let size = physical_size(window);
        let logical = Size::new(size.width as f64 / scale, size.height as f64 / scale);
        let (safe, keyboard) = system_ui(window, size, scale);
        let mut host = self.host.borrow_mut();
        host.resize(logical, safe);
        host.set_display_scale(scale);
        host.set_keyboard_height(keyboard);
        // The back gesture hides Android's keyboard without telling the app.
        // Giving up focus lets the next tap on the field bring it back.
        let hidden = keyboard == 0.0 && self.keyboard_height > 0.0;
        self.keyboard_height = keyboard;
        if hidden && cfg!(target_os = "android") {
            host.resign_focus();
        }
        #[cfg(target_os = "ios")]
        {
            let (classes, pad) = ios::size_classes(window);
            host.set_size_classes(classes, pad);
            host.set_color_scheme(ios::color_scheme());
            host.set_accessibility_settings(ios::accessibility::settings());
        }
        #[cfg(target_os = "android")]
        host.set_color_scheme(android_color_scheme(window));
        Some((size, scale))
    }

    /// Phones keep apps running while the user changes the language in Settings.
    fn update_languages(&mut self) {
        let languages = preferred_languages();
        if !languages.is_empty() {
            self.host.borrow_mut().set_languages(&languages);
        }
    }

    fn draw(&mut self) {
        let Some((size, scale)) = self.measure_window() else { return };
        // The system ends apps that draw out of sight.
        if self.host.borrow().scene_phase() == ScenePhase::Background {
            return;
        }
        if size.width == 0 || size.height == 0 || !self.screen.is_ready() {
            return;
        }
        let started = Instant::now();
        self.last_frame = Some(started);
        let time = self.time();
        let shared = self.host.clone();
        let mut host = shared.borrow_mut();
        let (scene, next) = host.frame(time);
        self.next = next;
        let built = Instant::now();
        #[cfg(target_os = "ios")]
        if let Some(window) = &self.window {
            let holes = ios::native::place(window, scene, &shared, self.origin);
            if self.screen.set_see_through(holes) {
                ios::native::see_through(window, holes);
            }
        }
        self.screen.draw(scene, scale, size.into());
        drop(host);
        if let Some(stats) = &mut self.stats {
            stats.add(built - started, built.elapsed());
        }
        self.sync_system_ui();
    }

    fn sync_system_ui(&mut self) {
        let Some(window) = &self.window else { return };
        // Not borrowed any more when the system asks back.
        let field = self.host.borrow().focused_field();
        #[cfg(target_os = "ios")]
        {
            ios::input::sync(field);
            ios::accessibility::sync(self.next != NextFrame::Now);
        }
        #[cfg(not(target_os = "ios"))]
        {
            let field = field.filter(|f| f.traits().editable);
            if field.is_some() != self.keyboard_shown {
                self.keyboard_shown = field.is_some();
                window.set_ime_allowed(self.keyboard_shown);
            }
            if let Some(field) = field.filter(|f| f.marked().is_some()) {
                // Suggestions appear next to what is being composed.
                let r = field.caret(field.selection().start);
                window.set_ime_cursor_area(LogicalPosition::new(r.x0, r.y0), LogicalSize::new(r.width(), r.height()));
            }
        }
        let scheme = self.host.borrow_mut().color_scheme();
        if self.scheme_shown.replace(scheme) != Some(scheme) {
            #[cfg(target_os = "ios")]
            {
                use winit::platform::ios::{StatusBarStyle, WindowExtIOS};
                window.set_preferred_status_bar_style(match scheme {
                    ColorScheme::Light => StatusBarStyle::DarkContent,
                    ColorScheme::Dark => StatusBarStyle::LightContent,
                });
                ios::set_window_style(window, scheme);
            }
            #[cfg(target_os = "android")]
            ANDROID.with_borrow(|app| {
                if let Some(app) = app {
                    android::set_bar_icons(app, scheme);
                }
            });
        }
    }

    fn to_points(&self, p: PhysicalPosition<f64>) -> Point {
        let scale = self.window.as_ref().map_or(1.0, |w| w.scale_factor());
        Point::new(p.x / scale, p.y / scale)
    }

    /// Across the middle of the window from the mouse.
    fn opposite(&self) -> Point {
        let Some(window) = &self.window else { return self.cursor };
        let size = window.inner_size().to_logical::<f64>(window.scale_factor());
        Point::new(size.width - self.cursor.x, size.height - self.cursor.y)
    }

    fn key(&mut self, event_loop: &ActiveEventLoop, event: KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        let time = self.time();
        // On iOS they come from UIKit.
        #[cfg(not(target_os = "ios"))]
        if let Some(press) = key_press(&event, self.modifiers)
            && self.host.borrow_mut().key_press(press, time)
        {
            return;
        }
        if matches!(event.logical_key, Key::Named(NamedKey::BrowserBack | NamedKey::GoBack | NamedKey::Escape)) {
            if !self.host.borrow_mut().go_back(time) && cfg!(target_os = "android") {
                event_loop.exit();
            }
        } else if let Some(e) = text_event(&event, self.modifiers) {
            self.host.borrow_mut().text_event(e, time);
        }
    }

    /// The shortest time between frames the display can show.
    fn frame_interval(&self) -> Duration {
        let monitor = self.window.as_ref().and_then(|w| w.current_monitor());
        let mhz = monitor.and_then(|m| m.refresh_rate_millihertz()).unwrap_or(60_000).clamp(30_000, 240_000);
        Duration::from_secs_f64(1000.0 / mhz as f64)
    }
}

/// A key as shortcuts know it. The command key is the one that the system has for
/// that.
#[cfg(not(target_os = "ios"))]
fn key_press(event: &KeyEvent, held: ModifiersState) -> Option<KeyPress> {
    let mac = cfg!(target_os = "macos");
    let mut modifiers = Vec::new();
    modifiers.extend((if mac { held.super_key() } else { held.control_key() }).then_some(EventModifiers::COMMAND));
    modifiers.extend(held.shift_key().then_some(EventModifiers::SHIFT));
    modifiers.extend(held.alt_key().then_some(EventModifiers::OPTION));
    modifiers.extend((mac && held.control_key()).then_some(EventModifiers::CONTROL));
    let named = |key: &NamedKey| {
        Some(match key {
            NamedKey::Enter => KeyEquivalent::RETURN,
            NamedKey::Escape => KeyEquivalent::ESCAPE,
            NamedKey::Space => KeyEquivalent::SPACE,
            NamedKey::Tab => KeyEquivalent::TAB,
            NamedKey::Backspace => KeyEquivalent::DELETE,
            NamedKey::Delete => KeyEquivalent::DELETE_FORWARD,
            NamedKey::ArrowUp => KeyEquivalent::UP_ARROW,
            NamedKey::ArrowDown => KeyEquivalent::DOWN_ARROW,
            NamedKey::ArrowLeft => KeyEquivalent::LEFT_ARROW,
            NamedKey::ArrowRight => KeyEquivalent::RIGHT_ARROW,
            NamedKey::Home => KeyEquivalent::HOME,
            NamedKey::End => KeyEquivalent::END,
            NamedKey::PageUp => KeyEquivalent::PAGE_UP,
            NamedKey::PageDown => KeyEquivalent::PAGE_DOWN,
            _ => return None,
        })
    };
    let (key, written) = match &event.logical_key {
        Key::Named(key) => (named(key)?, None),
        Key::Character(text) => {
            // Android does not say what the key is without them.
            #[cfg(target_os = "android")]
            let base = event.logical_key.clone();
            #[cfg(not(target_os = "android"))]
            let base = event.key_without_modifiers();
            let Key::Character(base) = &base else { return None };
            (KeyEquivalent::from(base.as_str()), text.chars().next())
        }
        _ => return None,
    };
    Some(KeyPress { key, written, modifiers: modifiers.into_iter().collect() })
}

/// What a key does to text, with the shortcuts of the platform.
fn text_event(event: &KeyEvent, held: ModifiersState) -> Option<TextEvent> {
    let mac = cfg!(target_os = "macos");
    let command = if mac { held.super_key() } else { held.control_key() };
    let by_word = if mac { held.alt_key() } else { held.control_key() };
    let to_end = mac && command;
    let motion = match &event.logical_key {
        Key::Named(NamedKey::ArrowLeft | NamedKey::Backspace) if to_end => Some(Motion::LineStart),
        Key::Named(NamedKey::ArrowRight | NamedKey::Delete) if to_end => Some(Motion::LineEnd),
        Key::Named(NamedKey::ArrowUp) if to_end => Some(Motion::Start),
        Key::Named(NamedKey::ArrowDown) if to_end => Some(Motion::End),
        Key::Named(NamedKey::ArrowLeft | NamedKey::Backspace) => Some(if by_word { Motion::WordLeft } else { Motion::Left }),
        Key::Named(NamedKey::ArrowRight | NamedKey::Delete) => Some(if by_word { Motion::WordRight } else { Motion::Right }),
        Key::Named(NamedKey::ArrowUp) => Some(Motion::Up),
        Key::Named(NamedKey::ArrowDown) => Some(Motion::Down),
        Key::Named(NamedKey::Home) => Some(if command { Motion::Start } else { Motion::LineStart }),
        Key::Named(NamedKey::End) => Some(if command { Motion::End } else { Motion::LineEnd }),
        _ => None,
    };
    if let Some(motion) = motion {
        return Some(match event.logical_key {
            Key::Named(NamedKey::Backspace | NamedKey::Delete) => TextEvent::Delete(motion),
            _ if held.shift_key() => TextEvent::Extend(motion),
            _ => TextEvent::Move(motion),
        });
    }
    match &event.logical_key {
        Key::Named(NamedKey::Enter) => Some(TextEvent::Submit),
        Key::Named(NamedKey::Tab) => Some(TextEvent::Tab { back: held.shift_key() }),
        Key::Character(c) if command => {
            let command = match c.to_lowercase().as_str() {
                "x" => EditCommand::Cut,
                "c" => EditCommand::Copy,
                "v" => EditCommand::Paste,
                "a" => EditCommand::SelectAll,
                "z" if held.shift_key() => EditCommand::Redo,
                "z" => EditCommand::Undo,
                "y" if !mac => EditCommand::Redo,
                _ => return None,
            };
            Some(TextEvent::Command(command))
        }
        // Android reports characters without text.
        Key::Character(c) => Some(TextEvent::Insert(event.text.as_ref().unwrap_or(c).to_string())),
        _ => event.text.as_ref().map(|t| TextEvent::Insert(t.to_string())),
    }
}

/// The whole window on every platform; winit reports the safe area on iOS.
fn physical_size(window: &Window) -> PhysicalSize<u32> {
    if cfg!(target_os = "ios") { window.outer_size() } else { window.inner_size() }
}

/// The safe area's insets and the height of the on-screen keyboard, in points.
#[cfg(target_os = "ios")]
fn system_ui(window: &Window, _: PhysicalSize<u32>, _: f64) -> (Insets, f64) {
    (ios::safe_area(window), ios::keyboard_height(window))
}
#[cfg(target_os = "android")]
fn system_ui(window: &Window, size: PhysicalSize<u32>, scale: f64) -> (Insets, f64) {
    use winit::platform::android::WindowExtAndroid;
    let known = ANDROID.with_borrow(|app| app.as_ref().and_then(android::insets));
    let insets = known.unwrap_or_else(|| {
        let r = window.content_rect();
        let valid = r.right > r.left && r.bottom > r.top;
        let bars = if valid { [r.left, r.top, size.width as i32 - r.right, size.height as i32 - r.bottom] } else { [0; 4] };
        android::SystemInsets { bars, keyboard: 0 }
    });
    let [left, top, right, bottom] = insets.bars.map(|v| f64::from(v.max(0)) / scale);
    (Insets::new(left, top, right, bottom), f64::from(insets.keyboard) / scale)
}
#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn system_ui(_: &Window, _: PhysicalSize<u32>, _: f64) -> (Insets, f64) {
    (Insets::ZERO, 0.0)
}

/// The languages chosen in the system's settings, best first.
#[cfg(not(target_os = "android"))]
fn preferred_languages() -> Vec<Locale> {
    let languages = sys_locale::get_locales().map(Locale);
    #[cfg(target_os = "ios")]
    let languages = {
        let twelve = ios::twelve_hours();
        languages.map(move |l| l.with_twelve_hours(twelve))
    };
    languages.collect()
}
#[cfg(target_os = "android")]
fn preferred_languages() -> Vec<Locale> {
    let tags = ANDROID.with_borrow(|app| app.as_ref().and_then(android::language_tags)).unwrap_or_default();
    tags.split(',').filter(|t| !t.is_empty()).map(Locale).collect()
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.update_languages();
        if self.window.is_none() {
            // Phone-sized on desktop, where the window is a preview of the app.
            let attributes = Window::default_attributes().with_title("rustui").with_inner_size(LogicalSize::new(402.0, 800.0));
            let attributes = if cfg!(any(target_os = "ios", target_os = "android")) { Window::default_attributes() } else { attributes };
            let create = || event_loop.create_window(attributes).expect("the system can open a window");
            #[cfg(target_os = "ios")]
            let create = || ios::in_scene(create);
            let window = Arc::new(create());
            #[cfg(target_os = "ios")]
            {
                ios::attach_to_scene(&window);
                ios::accessibility::attach(&window, self.host.clone(), self.origin);
                ios::keys::attach(&window, self.host.clone(), self.origin);
            }
            if let Some(theme) = window.theme() {
                self.host.borrow_mut().set_color_scheme(scheme_from(theme));
            }
            self.window = Some(window);
        }
        if !self.screen.is_ready()
            && let Some(window) = &self.window
        {
            match self.screen.attach(window.clone()) {
                Ok(()) if self.stats.is_some() => println!("rustui: drawing with {}", self.screen.gpu_name().unwrap_or_default()),
                Ok(()) => {}
                Err(e) => panic!("this device cannot run rustui: {e}"),
            }
            #[cfg(target_os = "ios")]
            ios::take_over_from_launch_screen(window);
        }
        self.next = NextFrame::Now;
        if cfg!(target_os = "android") {
            self.host.borrow_mut().set_scene_phase(ScenePhase::Active);
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        if cfg!(target_os = "android") {
            self.host.borrow_mut().set_scene_phase(ScenePhase::Background);
        }
        self.host.borrow_mut().pointer_cancel();
        if cfg!(target_os = "android") {
            // The native window is about to be destroyed.
            self.screen.detach();
        }
    }

    fn memory_warning(&mut self, _: &ActiveEventLoop) {
        rustui_core::host::forget_what_can_be_made_again();
    }

    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {}

    fn user_event(&mut self, _: &ActiveEventLoop, (): ()) {
        // Only wakes the loop; `about_to_wait` sees the queued work.
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        guard(|| self.handle(event_loop, event));
    }

    /// Schedules the next frame. Redraws are requested from here rather than
    /// while drawing, because iOS ignores requests made during a redraw.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(debug_assertions)]
        self.supervise();
        self.schedule(event_loop);
    }
}

impl App {
    fn handle(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        let time = self.time();
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(_) => self.next = NextFrame::Now,
            WindowEvent::ScaleFactorChanged { .. } => {
                // winit reports every change of Android's configuration this way.
                self.update_languages();
                self.next = NextFrame::Now;
            }
            // On phones the system says more about it than this.
            WindowEvent::Focused(on) if !cfg!(any(target_os = "ios", target_os = "android")) => {
                self.host.borrow_mut().set_scene_phase(if on { ScenePhase::Active } else { ScenePhase::Inactive });
                if on {
                    rustui_core::storage::reload();
                }
            }
            WindowEvent::ThemeChanged(theme) => self.host.borrow_mut().set_color_scheme(scheme_from(theme)),
            WindowEvent::Touch(t) => {
                let at = self.to_points(t.location);
                match t.phase {
                    TouchPhase::Started => self.host.borrow_mut().touch_down(t.id, at, time),
                    TouchPhase::Moved => self.host.borrow_mut().touch_move(t.id, at, time),
                    TouchPhase::Ended => self.host.borrow_mut().touch_up(t.id, at, time),
                    TouchPhase::Cancelled => self.host.borrow_mut().touch_cancel(t.id),
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = self.to_points(position);
                self.host.borrow_mut().hover(Some(self.cursor), time);
                self.host.borrow_mut().pointer_move(self.cursor, time);
                if self.pinching {
                    self.host.borrow_mut().touch_move(1, self.opposite(), time);
                }
            }
            WindowEvent::CursorLeft { .. } => self.host.borrow_mut().hover(None, time),
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.host.borrow_mut().pointer_down(self.cursor, time);
                // As in Apple's simulator, the option key adds a second finger
                // on the other side of the middle.
                self.pinching = self.modifiers.alt_key();
                if self.pinching {
                    self.host.borrow_mut().touch_down(1, self.opposite(), time);
                }
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                if std::mem::take(&mut self.pinching) {
                    self.host.borrow_mut().touch_up(1, self.opposite(), time);
                }
                self.host.borrow_mut().pointer_up(self.cursor, time);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let delta = match delta {
                    MouseScrollDelta::LineDelta(x, y) => Vec2::new(f64::from(x), f64::from(y)) * 20.0,
                    MouseScrollDelta::PixelDelta(p) => self.to_points(p).to_vec2(),
                };
                self.host.borrow_mut().wheel(self.cursor, delta, time);
            }
            WindowEvent::KeyboardInput { event, .. } => self.key(event_loop, event),
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::Ime(Ime::Commit(text)) => self.host.borrow_mut().text_event(TextEvent::Insert(text), time),
            WindowEvent::Ime(Ime::Preedit(text, selected)) => {
                let (start, end) = selected.unwrap_or((text.len(), text.len()));
                self.host.borrow_mut().text_event(TextEvent::Compose(text, start..end), time);
            }
            _ => {}
        }
    }

    fn schedule(&mut self, event_loop: &ActiveEventLoop) {
        // These change without an event of their own; the loop does wake up.
        self.measure_window();
        let Some(window) = self.window.clone().filter(|_| self.screen.is_ready()) else {
            return event_loop.set_control_flow(ControlFlow::Wait);
        };
        let now = Instant::now();
        let earliest = self.last_frame.map_or(now, |t| t + self.frame_interval());
        let due = match self.next {
            _ if self.host.borrow_mut().needs_frame() => earliest,
            NextFrame::Now => earliest,
            NextFrame::At(t) => (self.origin + Duration::from_secs_f64(t.max(0.0))).max(earliest),
            NextFrame::Idle => return event_loop.set_control_flow(ControlFlow::Wait),
        };
        if due <= now {
            window.request_redraw();
            event_loop.set_control_flow(ControlFlow::Wait);
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(due));
        }
    }
}

#[cfg(target_os = "android")]
fn android_color_scheme(window: &Window) -> ColorScheme {
    use winit::platform::android::{WindowExtAndroid, activity::ndk::configuration::UiModeNight};
    if window.config().ui_mode_night() == UiModeNight::Yes { ColorScheme::Dark } else { ColorScheme::Light }
}

fn scheme_from(theme: Theme) -> ColorScheme {
    match theme {
        Theme::Light => ColorScheme::Light,
        Theme::Dark => ColorScheme::Dark,
    }
}
