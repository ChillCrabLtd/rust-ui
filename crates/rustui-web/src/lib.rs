//! Web pages, with the names of WebKit for SwiftUI.
//!
//! ```ignore
//! WebView(url: "https://www.rust-lang.org")
//!
//! // Or with a page to follow and steer.
//! WebView(self.page.clone()).navigationTitle(self.page.title.get())
//! Button("Reload") { self.page.reload() }
//! ```
//!
//! iOS only loads addresses with `https`, unless the app's `Cargo.toml` says
//! otherwise under `[package.metadata.rustui.info_plist]`. Android never loads
//! others.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod other;

#[cfg(target_os = "android")]
use android as system;
#[cfg(target_os = "ios")]
use ios as system;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
use other as system;

use rustui::prelude::*;
use rustui::state::StateObject;
use rustui::view::Place;

/// A web page, on screen or not. Views that read its fields follow them.
#[observable]
#[derive(Default)]
pub struct WebPage {
    pub title: String,
    pub url: Option<String>,
    pub is_loading: bool,
    /// From 0 to 1.
    pub estimated_progress: f64,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// Why the last address could not be loaded, in the user's language.
    pub error: Option<String>,
    #[observation_ignored]
    system: system::Page,
}
impl WebPage {
    /// Goes to an address.
    pub fn load(&self, request: impl Into<PageRequest>) {
        let request = request.into().0;
        self.url.set(Some(request.url.clone()));
        self.system.load(self, &request);
    }
    /// Shows this text. Links in it are relative to `base_url`.
    pub fn load_html(&self, html: &str, base_url: Option<&str>) {
        self.system.load_html(self, html, base_url);
    }
    /// Loads the page again.
    pub fn reload(&self) {
        self.system.reload(self);
    }
    /// Stops loading.
    pub fn stop_loading(&self) {
        self.system.stop_loading(self);
    }
    /// Goes to the page before.
    pub fn go_back(&self) {
        self.system.go_back(self);
    }
    /// Goes to the page after, if the user went back.
    pub fn go_forward(&self) {
        self.system.go_forward(self);
    }
    /// Runs the body of an asynchronous JavaScript function in the page, and
    /// returns its result as JSON: `page.call_javascript("return document.title")`.
    pub async fn call_javascript(&self, body: &str) -> Result<String, String> {
        self.system.call_javascript(self, body).await
    }
}

/// An address, or a [`struct@UrlRequest`].
pub struct PageRequest(UrlRequest);
impl From<UrlRequest> for PageRequest {
    fn from(request: UrlRequest) -> Self {
        PageRequest(request)
    }
}
impl From<&str> for PageRequest {
    fn from(url: &str) -> Self {
        PageRequest(UrlRequest(url))
    }
}
impl From<String> for PageRequest {
    fn from(url: String) -> Self {
        PageRequest(UrlRequest(url))
    }
}

/// What a [`struct@WebView`] shows: an address or a [`struct@WebPage`].
#[derive(Clone)]
pub enum WebContent {
    Url(String),
    Page(WebPage),
}
impl From<&str> for WebContent {
    fn from(url: &str) -> Self {
        WebContent::Url(url.into())
    }
}
impl From<String> for WebContent {
    fn from(url: String) -> Self {
        WebContent::Url(url)
    }
}
impl From<WebPage> for WebContent {
    fn from(page: WebPage) -> Self {
        WebContent::Page(page)
    }
}
impl From<StateObject<WebPage>> for WebContent {
    fn from(page: StateObject<WebPage>) -> Self {
        WebContent::Page((*page).clone())
    }
}

/// Shows a web page: `WebView(url: "https://..")` or `WebView(self.page.clone())`.
#[derive(Clone)]
pub struct WebView {
    content: WebContent,
}
/// In `ui!`: `WebView(url: "https://example.com")`, or `WebView(self.page.clone())` with
/// a [`struct@WebPage`] to control it.
#[allow(non_snake_case)]
pub fn WebView(content: impl Into<WebContent>) -> WebView {
    WebView { content: content.into() }
}
#[doc(hidden)]
pub struct WebViewLabels {
    pub url: Place<0>,
}
impl rustui::view::Labelled for WebView {
    type Labels = WebViewLabels;
}
impl rustui::view::Dynamic for WebView {}
impl View for WebView {
    fn body(self) -> impl View {
        match self.content {
            WebContent::Url(url) => Either::Left(OwnPage(url)),
            WebContent::Page(page) => Either::Right(system::PageView(page)),
        }
    }
}

/// Keeps a page for a view that only has an address.
#[view]
struct OwnPage {
    url: String,
    #[state_object]
    page: WebPage,
}
impl View for OwnPage {
    fn body(self) -> impl View {
        ui! {
            system::PageView((*self.page).clone())
                .task(id: self.url.clone()) { self.page.load(self.url.clone()) }
        }
    }
}
