//! What the core asks of the system it runs on. The shell fills this in.

use crate::picture::Decoded;
use std::cell::Cell;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Poll, Waker};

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

/// How to get data from an address, and what may answer instead of the server.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UrlRequest {
    pub url: String,
    pub cache_policy: CachePolicy,
    /// Header fields, such as `("Authorization", "Bearer ..")`.
    pub headers: Vec<(String, String)>,
}
/// Whether data that was loaded before is good enough.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CachePolicy {
    /// As the server said when it sent the data.
    #[default]
    UseProtocolCachePolicy,
    /// Always asks the server.
    ReloadIgnoringLocalCacheData,
    /// Data of any age, and the server only if there is none.
    ReturnCacheDataElseLoad,
    /// Data of any age, and never the server.
    ReturnCacheDataDontLoad,
}
impl CachePolicy {
    pub const USE_PROTOCOL_CACHE_POLICY: Self = Self::UseProtocolCachePolicy;
    pub const RELOAD_IGNORING_LOCAL_CACHE_DATA: Self = Self::ReloadIgnoringLocalCacheData;
    pub const RETURN_CACHE_DATA_ELSE_LOAD: Self = Self::ReturnCacheDataElseLoad;
    pub const RETURN_CACHE_DATA_DONT_LOAD: Self = Self::ReturnCacheDataDontLoad;
}
#[allow(non_snake_case)]
pub fn UrlRequest(url: impl Into<String>) -> UrlRequest {
    UrlRequest { url: url.into(), cache_policy: CachePolicy::default(), headers: Vec::new() }
}
impl UrlRequest {
    pub fn cache_policy(mut self, policy: CachePolicy) -> Self {
        self.cache_policy = policy;
        self
    }
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}
/// Takes the data, or says in the user's language what went wrong. It can be
/// called on any thread.
pub type Answer = Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>;
/// Starts loading, and returns how to stop that.
pub type Fetch = fn(&UrlRequest, Answer) -> Box<dyn FnOnce()>;
thread_local! {
    static FETCH: Cell<Option<Fetch>> = const { Cell::new(None) };
}
/// Sets how to load data from an address. Call it from the main thread. iOS and
/// macOS have the system's own way; elsewhere an app can bring one.
pub fn set_fetch(fetch: Fetch) {
    FETCH.set(Some(fetch));
}
/// Loads data without blocking. Dropping the future stops it.
pub(crate) fn fetch(request: &UrlRequest) -> impl Future<Output = Result<Vec<u8>, String>> + 'static {
    #[derive(Default)]
    struct Shared {
        result: Option<Result<Vec<u8>, String>>,
        waiting: Option<Waker>,
    }
    struct Stop(Option<Box<dyn FnOnce()>>);
    impl Drop for Stop {
        fn drop(&mut self) {
            self.0.take().into_iter().for_each(|stop| stop());
        }
    }
    let shared = Arc::new(Mutex::new(Shared::default()));
    let sender = shared.clone();
    let answer: Answer = Box::new(move |result| {
        let mut s = sender.lock().unwrap_or_else(|e| e.into_inner());
        s.result = Some(result);
        s.waiting.take().into_iter().for_each(Waker::wake);
    });
    let mut stop = Stop(None);
    if let Some(path) = request.url.strip_prefix("file://") {
        let path = path.to_string();
        std::thread::spawn(move || answer(std::fs::read(path).map_err(|e| e.to_string())));
    } else if let Some(fetch) = FETCH.get() {
        stop.0 = Some(fetch(request, answer));
    } else {
        answer(Err("Loading from the network is not available on this platform yet".into()));
    }
    let mut asked = false;
    std::future::poll_fn(move |cx| {
        let stop = &mut stop;
        // Even an answer that is there at once waits for what is shown until then.
        if !std::mem::replace(&mut asked, true) {
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
        match s.result.take() {
            Some(result) => {
                stop.0 = None;
                Poll::Ready(result)
            }
            None => {
                s.waiting = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    })
}

type DecodeImage = fn(&[u8], u32) -> Option<Result<Decoded, String>>;
static DECODE: OnceLock<DecodeImage> = OnceLock::new();
/// Sets how the system decodes pictures, with neither side longer than a number
/// of pixels. It is called from any thread, and returns `None` to leave a file to
/// the decoders that come with the core: PNG, JPEG, WebP and GIF.
pub fn set_decode_image(decode: DecodeImage) {
    let _ = DECODE.set(decode);
}
pub(crate) fn decode_image(bytes: &[u8], limit: u32) -> Option<Result<Decoded, String>> {
    DECODE.get().and_then(|decode| decode(bytes, limit))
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
