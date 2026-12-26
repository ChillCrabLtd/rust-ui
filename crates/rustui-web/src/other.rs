//! Where there is no web view yet.

use crate::WebPage;
use rustui::prelude::*;

#[derive(Default)]
pub struct Page;
impl Page {
    pub fn load(&self, page: &WebPage, _: &UrlRequest) {
        page.error.set(Some(MISSING.into()));
    }
    pub fn load_html(&self, page: &WebPage, _: &str, _: Option<&str>) {
        page.error.set(Some(MISSING.into()));
    }
    pub fn reload(&self, _: &WebPage) {}
    pub fn stop_loading(&self, _: &WebPage) {}
    pub fn go_back(&self, _: &WebPage) {}
    pub fn go_forward(&self, _: &WebPage) {}
    pub async fn call_javascript(&self, _: &WebPage, _: &str) -> Result<String, String> {
        Err(MISSING.into())
    }
}
const MISSING: &str = "Web pages are not available on this platform yet";

#[view]
pub struct PageView {
    page: WebPage,
}
#[view]
impl UIViewRepresentable for PageView {}
