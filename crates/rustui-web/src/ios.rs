//! WebKit's web view, and what it says about its page.

use crate::WebPage;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, class, define_class, extern_class, msg_send};
use objc2_core_foundation::CGRect;
use objc2_foundation::*;
use objc2_ui_kit::{UIResponder, UIView};
use rustui::platform::CachePolicy;
use rustui::prelude::*;
use rustui::state::Observed;
use rustui::task::with_checked_continuation;
use rustui::ui_kit::{Context, UIViewRepresentable};
use std::cell::OnceCell;
use std::ffi::c_void;

#[link(name = "WebKit", kind = "framework")]
unsafe extern "C" {}
extern_class!(
    /// `objc2-web-kit` only has the one of macOS.
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    pub struct WKWebView;
);

/// The web view of a page, which exists once it is needed.
#[derive(Default)]
pub struct Page(OnceCell<(Retained<WKWebView>, Retained<Observer>)>);

impl Page {
    fn view(&self, page: &WebPage) -> &WKWebView {
        let (view, _) = self.0.get_or_init(|| {
            let mtm = MainThreadMarker::new().expect("pages are used on the main thread");
            // SAFETY: called on the main thread. The view lives as long as the
            // observer, which `Drop` removes.
            unsafe {
                let view: Retained<WKWebView> = msg_send![WKWebView::alloc(mtm), initWithFrame: CGRect::ZERO];
                let _: () = msg_send![&*view, setAllowsBackForwardNavigationGestures: true];
                let observer = Observer::new(mtm, page);
                for key in KEYS {
                    let options = NSKeyValueObservingOptions::empty();
                    view.addObserver_forKeyPath_options_context(&observer, &NSString::from_str(key), options, std::ptr::null_mut());
                }
                let _: () = msg_send![&*view, setNavigationDelegate: &*observer];
                (view, observer)
            }
        });
        view
    }

    pub fn load(&self, page: &WebPage, request: &UrlRequest) {
        let Some(url) = NSURL::URLWithString(&NSString::from_str(&request.url)) else {
            return page.error.set(Some(format!("{:?} is not an address", request.url)));
        };
        let policy = match request.cache_policy {
            CachePolicy::UseProtocolCachePolicy => NSURLRequestCachePolicy::UseProtocolCachePolicy,
            CachePolicy::ReloadIgnoringLocalCacheData => NSURLRequestCachePolicy::ReloadIgnoringLocalCacheData,
            CachePolicy::ReturnCacheDataElseLoad => NSURLRequestCachePolicy::ReturnCacheDataElseLoad,
            CachePolicy::ReturnCacheDataDontLoad => NSURLRequestCachePolicy::ReturnCacheDataDontLoad,
        };
        let own = NSMutableURLRequest::requestWithURL_cachePolicy_timeoutInterval(&url, policy, 60.0);
        for (name, value) in &request.headers {
            own.setValue_forHTTPHeaderField(Some(&NSString::from_str(value)), &NSString::from_str(name));
        }
        // SAFETY: a method of the web view with a request.
        unsafe {
            let _: Option<Retained<NSObject>> = msg_send![self.view(page), loadRequest: &*own];
        }
    }
    pub fn load_html(&self, page: &WebPage, html: &str, base_url: Option<&str>) {
        let base = base_url.and_then(|u| NSURL::URLWithString(&NSString::from_str(u)));
        // SAFETY: a method of the web view with a string, and an address or null.
        unsafe {
            let _: Option<Retained<NSObject>> = msg_send![self.view(page), loadHTMLString: &*NSString::from_str(html), baseURL: base.as_deref()];
        }
    }
    pub fn reload(&self, page: &WebPage) {
        // SAFETY: a method of the web view without arguments.
        unsafe {
            let _: Option<Retained<NSObject>> = msg_send![self.view(page), reload];
        }
    }
    pub fn stop_loading(&self, page: &WebPage) {
        // SAFETY: a method of the web view without arguments.
        unsafe { msg_send![self.view(page), stopLoading] }
    }
    pub fn go_back(&self, page: &WebPage) {
        // SAFETY: a method of the web view without arguments.
        unsafe {
            let _: Option<Retained<NSObject>> = msg_send![self.view(page), goBack];
        }
    }
    pub fn go_forward(&self, page: &WebPage) {
        // SAFETY: a method of the web view without arguments.
        unsafe {
            let _: Option<Retained<NSObject>> = msg_send![self.view(page), goForward];
        }
    }
    pub async fn call_javascript(&self, page: &WebPage, body: &str) -> Result<String, String> {
        // JSON says the same for every type, and `undefined` is nothing.
        let code = format!("const result = await (async () => {{ {body}\n }})(); return JSON.stringify(result === undefined ? null : result);");
        with_checked_continuation(|done| {
            let answer = RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
                // SAFETY: WebKit passes the string that the code returns, or an error.
                done.resume(unsafe {
                    match error.as_ref() {
                        Some(e) => Err(reason(e)),
                        None => Ok(value.as_ref().and_then(|v| v.downcast_ref::<NSString>()).map(ToString::to_string).unwrap_or_default()),
                    }
                });
            });
            // SAFETY: the arguments are of the types that WebKit declares.
            unsafe {
                let world: Retained<NSObject> = msg_send![class!(WKContentWorld), pageWorld];
                let _: () = msg_send![
                    self.view(page),
                    callAsyncJavaScript: &*NSString::from_str(&code),
                    arguments: None::<&NSObject>,
                    inFrame: None::<&NSObject>,
                    inContentWorld: &*world,
                    completionHandler: &*answer,
                ];
            }
        })
        .await
    }
}
impl Drop for Page {
    fn drop(&mut self) {
        if let Some((view, observer)) = self.0.get() {
            for key in KEYS {
                // SAFETY: each was added once.
                unsafe { view.removeObserver_forKeyPath(observer, &NSString::from_str(key)) };
            }
        }
    }
}
/// JavaScript's own words are in the details.
fn reason(e: &NSError) -> String {
    let details = e.userInfo().objectForKey(&*NSString::from_str("WKJavaScriptExceptionMessage"));
    details.and_then(|d| d.downcast::<NSString>().ok()).unwrap_or_else(|| e.localizedDescription()).to_string()
}

/// What changes while a page loads.
const KEYS: [&str; 6] = ["title", "URL", "loading", "estimatedProgress", "canGoBack", "canGoForward"];

/// The fields of a page, without the view that this belongs to.
pub struct Fields {
    title: Observed<String>,
    url: Observed<Option<String>>,
    is_loading: Observed<bool>,
    progress: Observed<f64>,
    can_go_back: Observed<bool>,
    can_go_forward: Observed<bool>,
    error: Observed<Option<String>>,
}
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUIPageObserver"]
    #[ivars = Fields]
    pub struct Observer;

    unsafe impl NSObjectProtocol for Observer {}

    impl Observer {
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn changed(&self, key: Option<&NSString>, view: Option<&WKWebView>, _: Option<&AnyObject>, _: *mut c_void) {
            let (Some(key), Some(view), f) = (key, view, self.ivars()) else { return };
            // SAFETY: called on the main thread with the observed view, whose
            // properties have these types.
            unsafe {
                match &*key.to_string() {
                    "title" => {
                        let title: Option<Retained<NSString>> = msg_send![view, title];
                        f.title.set(title.map(|t| t.to_string()).unwrap_or_default());
                    }
                    "URL" => {
                        let url: Option<Retained<NSURL>> = msg_send![view, URL];
                        if let Some(url) = url.and_then(|u| u.absoluteString()) {
                            f.url.set(Some(url.to_string()));
                        }
                    }
                    "loading" => f.is_loading.set({ let on: bool = msg_send![view, isLoading]; on }),
                    "estimatedProgress" => f.progress.set({ let part: f64 = msg_send![view, estimatedProgress]; part }),
                    "canGoBack" => f.can_go_back.set({ let can: bool = msg_send![view, canGoBack]; can }),
                    _ => f.can_go_forward.set({ let can: bool = msg_send![view, canGoForward]; can }),
                }
            }
        }
    }

    // WKNavigationDelegate
    impl Observer {
        #[unsafe(method(webView:didStartProvisionalNavigation:))]
        fn started(&self, _: &WKWebView, _: Option<&NSObject>) {
            self.ivars().error.set(None);
        }
        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn not_found(&self, _: &WKWebView, _: Option<&NSObject>, error: &NSError) {
            self.failed(error);
        }
        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn interrupted(&self, _: &WKWebView, _: Option<&NSObject>, error: &NSError) {
            self.failed(error);
        }
    }
);
impl Observer {
    fn new(mtm: MainThreadMarker, page: &WebPage) -> Retained<Self> {
        let fields = Fields {
            title: page.title.clone(),
            url: page.url.clone(),
            is_loading: page.is_loading.clone(),
            progress: page.estimated_progress.clone(),
            can_go_back: page.can_go_back.clone(),
            can_go_forward: page.can_go_forward.clone(),
            error: page.error.clone(),
        };
        let this = Self::alloc(mtm).set_ivars(fields);
        // SAFETY: the initializer of NSObject.
        unsafe { msg_send![super(this), init] }
    }
    fn failed(&self, error: &NSError) {
        // NSURLErrorCancelled: another address took its place.
        if error.code() != -999 {
            self.ivars().error.set(Some(error.localizedDescription().to_string()));
        }
    }
}

#[view]
pub struct PageView {
    page: WebPage,
}
#[view]
impl UIViewRepresentable for PageView {
    type UIViewType = WKWebView;
    fn make_ui_view(&self, _: &Context<()>) -> Retained<WKWebView> {
        self.page.system.view(&self.page).retain()
    }
    fn update_ui_view(&self, _: &WKWebView, _: &Context<()>) {}
}
