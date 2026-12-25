//! What the core asks of the system it runs on. The shell fills this in.

use std::cell::Cell;

/// A tap that the user feels, for `.sensoryFeedback(..)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SensoryFeedback {
    Success,
    Warning,
    Error,
    /// Something else is chosen, as when a wheel turns.
    Selection,
    Increase,
    Decrease,
    Start,
    Stop,
    /// Something lines up with something else.
    Alignment,
    LevelChange,
    /// Two things bump into each other, this hard from 0 to 1.
    Impact(ImpactWeight, f64),
}
/// How heavy the things are that bump into each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImpactWeight {
    Light,
    #[default]
    Medium,
    Heavy,
    /// Made of rubber.
    Soft,
    /// Made of metal.
    Rigid,
}
impl ImpactWeight {
    pub const LIGHT: Self = Self::Light;
    pub const MEDIUM: Self = Self::Medium;
    pub const HEAVY: Self = Self::Heavy;
    pub const SOFT: Self = Self::Soft;
    pub const RIGID: Self = Self::Rigid;
}
impl SensoryFeedback {
    pub const SUCCESS: Self = Self::Success;
    pub const WARNING: Self = Self::Warning;
    pub const ERROR: Self = Self::Error;
    pub const SELECTION: Self = Self::Selection;
    pub const INCREASE: Self = Self::Increase;
    pub const DECREASE: Self = Self::Decrease;
    pub const START: Self = Self::Start;
    pub const STOP: Self = Self::Stop;
    pub const ALIGNMENT: Self = Self::Alignment;
    pub const LEVEL_CHANGE: Self = Self::LevelChange;
    pub const IMPACT: Self = Self::Impact(ImpactWeight::Medium, 1.0);
    /// `.impact(weight: .heavy, intensity: 0.5)` in `ui!`.
    pub fn impact(weight: ImpactWeight, intensity: impl Into<f64>) -> Self {
        Self::Impact(weight, intensity.into())
    }
}

type Hook = Cell<Option<fn(&str)>>;
type ColorName = fn([f32; 4]) -> String;
thread_local! {
    static OPEN: Hook = const { Cell::new(None) };
    static SHARE: Hook = const { Cell::new(None) };
    static COLOR_NAME: Cell<Option<ColorName>> = const { Cell::new(None) };
    static FEEDBACK: Cell<Option<fn(SensoryFeedback)>> = const { Cell::new(None) };
}

/// Sets how to open an address in the browser or the app that handles it. Call
/// it from the main thread.
pub fn set_open_url(open: fn(&str)) {
    OPEN.set(Some(open));
}
/// Sets how to show the system's sheet for sharing text or an address.
pub fn set_share(share: fn(&str)) {
    SHARE.set(Some(share));
}
/// Sets how to describe a colour in words, such as "dark blue".
pub fn set_color_name(name: ColorName) {
    COLOR_NAME.set(Some(name));
}
pub(crate) fn color_name(color: [f32; 4]) -> String {
    let [r, g, b, _] = color.map(|v| (v * 255.0).round() as u8);
    COLOR_NAME.get().map_or_else(|| format!("#{r:02X}{g:02X}{b:02X}"), |name| name(color))
}
/// Sets how to let the user feel something.
pub fn set_feedback(play: fn(SensoryFeedback)) {
    FEEDBACK.set(Some(play));
}
/// Lets the user feel something, on devices that can.
pub fn feedback(feedback: SensoryFeedback) {
    if let Some(f) = FEEDBACK.get() {
        f(feedback);
    }
}
fn run(hook: Option<fn(&str)>, what: &str, value: &str) {
    match hook {
        Some(f) => f(value),
        None => eprintln!("rustui: {what} is not available on this platform yet: {value}"),
    }
}
pub(crate) fn open_url(url: &str) {
    run(OPEN.get(), "opening links", url);
}
pub(crate) fn share(text: &str) {
    run(SHARE.get(), "sharing", text);
}
