//! What the core asks of the system it runs on. The shell fills this in.

use crate::picture::Decoded;
use crate::task::with_checked_continuation;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;
use std::time::Duration;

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
type Share = fn(&[ShareItem]);
thread_local! {
    static OPEN: Hook = const { Cell::new(None) };
    static SHARE: Cell<Option<Share>> = const { Cell::new(None) };
    static URLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static COLOR_NAME: Cell<Option<ColorName>> = const { Cell::new(None) };
    static FEEDBACK: Cell<Option<fn(SensoryFeedback)>> = const { Cell::new(None) };
}

static LIVE: AtomicBool = AtomicBool::new(false);
/// Says that this is an app that people use, whose secrets, pickers and the like
/// are real. Tests and snapshots have none of these.
#[doc(hidden)]
pub fn set_live() {
    LIVE.store(true, Ordering::Relaxed);
}
#[doc(hidden)]
pub fn is_live() -> bool {
    LIVE.load(Ordering::Relaxed)
}

/// Sets how to open an address in the browser or the app that handles it. Call
/// it from the main thread.
pub fn set_open_url(open: fn(&str)) {
    OPEN.set(Some(open));
}
/// Hands an address to the app, as if a link had opened it: `.onOpenURL` gets it.
/// Call it from the main thread.
pub fn deliver_url(url: impl Into<String>) {
    URLS.with_borrow_mut(|u| u.push(url.into()));
    crate::state::request_repaint();
}
pub(crate) fn take_urls() -> Vec<String> {
    URLS.take()
}

/// Something that a [`ShareLink`](crate::views::ShareLink) hands on.
#[derive(Clone, Debug, PartialEq)]
pub enum ShareItem {
    /// Some words, or an address.
    Text(String),
    File(PathBuf),
    /// A picture as a file, such as a PNG.
    Image(Vec<u8>),
}
impl From<&str> for ShareItem {
    fn from(text: &str) -> Self {
        ShareItem::Text(text.into())
    }
}
impl From<String> for ShareItem {
    fn from(text: String) -> Self {
        ShareItem::Text(text)
    }
}
impl From<&Path> for ShareItem {
    fn from(path: &Path) -> Self {
        ShareItem::File(path.into())
    }
}
impl From<PathBuf> for ShareItem {
    fn from(path: PathBuf) -> Self {
        ShareItem::File(path)
    }
}
impl From<crate::views::Image> for ShareItem {
    fn from(image: crate::views::Image) -> Self {
        ShareItem::Image(image.data().unwrap_or_default())
    }
}
/// One thing to share, or several.
pub trait IntoShareItems {
    /// All of them, in order.
    fn into_items(self) -> Vec<ShareItem>;
}
impl<T: Into<ShareItem>> IntoShareItems for T {
    /// All of them, in order.
    fn into_items(self) -> Vec<ShareItem> {
        vec![self.into()]
    }
}
impl<T: Into<ShareItem>> IntoShareItems for Vec<T> {
    /// All of them, in order.
    fn into_items(self) -> Vec<ShareItem> {
        self.into_iter().map(Into::into).collect()
    }
}

/// Sets how to show the system's sheet for sharing.
pub fn set_share(share: fn(&[ShareItem])) {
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

/// What to ask of which server, and what may answer instead of it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UrlRequest {
    /// The address.
    pub url: String,
    /// Whether older data is good enough.
    pub cache_policy: CachePolicy,
    /// Such as "GET", which is the default, or "POST".
    pub method: String,
    /// Header fields, such as `("Authorization", "Bearer ..")`.
    pub headers: Vec<(String, String)>,
    /// What is sent along.
    pub body: Option<Vec<u8>>,
    /// How long the server may be silent.
    pub timeout: Duration,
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
/// Asks for what is at an address, without a body and with a timeout of 60 seconds.
#[allow(non_snake_case)]
pub fn UrlRequest(url: impl Into<String>) -> UrlRequest {
    UrlRequest {
        url: url.into(),
        cache_policy: CachePolicy::default(),
        method: "GET".into(),
        headers: Vec::new(),
        body: None,
        timeout: Duration::from_secs(60),
    }
}
impl UrlRequest {
    /// Says whether data that was loaded before is good enough.
    pub fn cache_policy(mut self, policy: CachePolicy) -> Self {
        self.cache_policy = policy;
        self
    }
    /// Adds a header field: `.header("Accept", "application/json")`.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
    /// Such as `"POST"`.
    pub fn method(mut self, method: impl Into<String>) -> Self {
        self.method = method.into();
        self
    }
    /// What to send. Say what it is with a header, such as
    /// `.header("Content-Type", "application/json")`.
    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = Some(body.into());
        self
    }
    /// Gives up when the server is silent for this long.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}
/// What a server said about the data that it sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UrlResponse {
    /// Where it came from in the end.
    pub url: String,
    /// Such as 200, or 404 if there is nothing at the address.
    pub status_code: u16,
    /// Header fields, as names and values.
    pub headers: Vec<(String, String)>,
}
impl UrlResponse {
    /// Whether the server did what it was asked for.
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status_code)
    }
    /// A header field, however its name is capitalised.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}
/// Why there was no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UrlError {
    /// What to tell apart in code.
    pub kind: UrlErrorKind,
    /// In the user's language.
    pub message: String,
}
/// Why there was no answer, as far as an app may want to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrlErrorKind {
    BadUrl,
    NotConnectedToInternet,
    TimedOut,
    /// This platform cannot load anything yet.
    Unavailable,
    Other,
}
impl std::fmt::Display for UrlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for UrlError {}

/// Takes the data, or what went wrong. It can be called on any thread.
pub type Answer = Box<dyn FnOnce(Result<(Vec<u8>, UrlResponse), UrlError>) + Send>;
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
/// Loads data, like Swift's `URLSession`.
pub struct UrlSession(());
impl UrlSession {
    /// The session that all of the app uses.
    pub fn shared() -> Self {
        UrlSession(())
    }
    /// Sends a request and waits for all of the answer, without blocking anything:
    ///
    /// ```ignore
    /// let request = UrlRequest("https://example.com/notes").method("POST").body(json);
    /// let (data, response) = UrlSession::shared().data(request).await?;
    /// ```
    ///
    /// Any answer is a success, also one that says that there is nothing: see
    /// [`UrlResponse::is_success`]. Dropping the future stops the request, as when
    /// the view with the `.task` goes away.
    pub async fn data(&self, request: impl Into<UrlRequest>) -> Result<(Vec<u8>, UrlResponse), UrlError> {
        fetch(&request.into()).await
    }
}
impl From<&str> for UrlRequest {
    fn from(url: &str) -> Self {
        UrlRequest(url)
    }
}
impl From<String> for UrlRequest {
    fn from(url: String) -> Self {
        UrlRequest(url)
    }
}

pub(crate) fn fetch(request: &UrlRequest) -> impl Future<Output = Result<(Vec<u8>, UrlResponse), UrlError>> + 'static {
    struct Stop(Option<Box<dyn FnOnce()>>);
    impl Drop for Stop {
        fn drop(&mut self) {
            self.0.take().into_iter().for_each(|stop| stop());
        }
    }
    let mut stop = Stop(None);
    let waiting = with_checked_continuation(|done| {
        let answer: Answer = Box::new(move |result| done.resume(result));
        if let Some(path) = request.url.strip_prefix("file://") {
            let (path, url) = (path.to_string(), request.url.clone());
            std::thread::spawn(move || {
                let data = std::fs::read(path).map_err(|e| UrlError { kind: UrlErrorKind::Other, message: e.to_string() });
                answer(data.map(|d| (d, UrlResponse { url, status_code: 200, headers: Vec::new() })));
            });
        } else if let Some(fetch) = FETCH.get() {
            stop.0 = Some(fetch(request, answer));
        } else {
            let message = "Loading from the network is not available on this platform yet".into();
            answer(Err(UrlError { kind: UrlErrorKind::Unavailable, message }));
        }
    });
    async move {
        let mut stop = stop;
        // Even an answer that is there at once waits for what is shown until then.
        let mut asked = false;
        std::future::poll_fn(|cx| {
            if std::mem::replace(&mut asked, true) {
                return Poll::Ready(());
            }
            cx.waker().wake_by_ref();
            Poll::Pending
        })
        .await;
        let result = waiting.await;
        stop.0 = None;
        result
    }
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
pub(crate) fn share(items: &[ShareItem]) {
    match SHARE.get() {
        Some(share) => share(items),
        None => eprintln!("rustui: sharing is not available on this platform yet"),
    }
}
