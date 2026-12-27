//! Android's web view, and what it says about its page.

use crate::WebPage;
use jni::errors::Result as JavaResult;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::{Env, jni_sig, jni_str};
use rustui::android_kit::{AndroidView, AndroidViewRepresentable, Context, MakeView, OnMain, class, closure, number, strings, text, truth};
use rustui::platform::CachePolicy;
use rustui::prelude::*;
use rustui::state::Observed;
use std::cell::OnceCell;

/// The class with the Java side of this.
const PAGE: &str = "dev.rustui.web.Page";

/// The web view of a page, which exists once it is needed.
#[derive(Default)]
pub struct Page(OnceCell<AndroidView>);
impl Page {
    fn view(&self, page: &WebPage) -> &AndroidView {
        self.0.get_or_init(|| {
            let fields = OnMain::new(Fields::of(page));
            AndroidView::new(Box::new(move |env, activity| {
                let hear = closure(env, move |env, method, arguments| {
                    let news = News::read(env, method, arguments)?;
                    fields.with(move |fields| fields.set(news));
                    Ok(JObject::null())
                })?;
                let class = class(env, PAGE)?;
                let signature = jni_sig!("(Landroid/app/Activity;Ldev/rustui/Closure;)Landroid/webkit/WebView;");
                env.call_static_method(&class, jni_str!("make"), signature, &[JValue::Object(activity), JValue::Object(&hear)])?.l()
            }))
        })
    }
    /// Does something with the web view, and with the class for that.
    fn with(&self, page: &WebPage, f: impl FnOnce(&mut Env, &JClass, &JObject) -> JavaResult<()> + Send + 'static) {
        self.view(page).update(move |env, view| {
            let class = class(env, PAGE)?;
            f(env, &class, view)
        });
    }

    pub fn load(&self, page: &WebPage, request: &UrlRequest) {
        const DEFAULT: i32 = -1;
        let request = request.clone();
        let cache = match request.cache_policy {
            CachePolicy::UseProtocolCachePolicy => DEFAULT,
            CachePolicy::ReturnCacheDataElseLoad => 1,
            CachePolicy::ReloadIgnoringLocalCacheData => 2,
            CachePolicy::ReturnCacheDataDontLoad => 3,
        };
        self.with(page, move |env, class, view| {
            let headers: Vec<&String> = request.headers.iter().flat_map(|(n, v)| [n, v]).collect();
            let (url, headers) = (env.new_string(&request.url)?, strings(env, &headers)?);
            let signature = jni_sig!("(Landroid/webkit/WebView;Ljava/lang/String;[Ljava/lang/String;I)V");
            let arguments = [JValue::Object(view), JValue::Object(&url), JValue::Object(&headers), JValue::Int(cache)];
            env.call_static_method(class, jni_str!("load"), signature, &arguments)?;
            Ok(())
        });
    }
    pub fn load_html(&self, page: &WebPage, html: &str, base_url: Option<&str>) {
        let (html, base) = (html.to_string(), base_url.map(String::from));
        self.with(page, move |env, class, view| {
            let html = env.new_string(html)?;
            let base = match base {
                Some(base) => env.new_string(base)?,
                None => JString::null(),
            };
            let signature = jni_sig!("(Landroid/webkit/WebView;Ljava/lang/String;Ljava/lang/String;)V");
            env.call_static_method(class, jni_str!("loadHtml"), signature, &[JValue::Object(view), JValue::Object(&html), JValue::Object(&base)])?;
            Ok(())
        });
    }
    pub fn reload(&self, page: &WebPage) {
        self.with(page, |env, _, view| env.call_method(view, jni_str!("reload"), jni_sig!("()V"), &[]).map(drop));
    }
    pub fn stop_loading(&self, page: &WebPage) {
        self.with(page, |env, _, view| env.call_method(view, jni_str!("stopLoading"), jni_sig!("()V"), &[]).map(drop));
    }
    pub fn go_back(&self, page: &WebPage) {
        self.with(page, |env, _, view| env.call_method(view, jni_str!("goBack"), jni_sig!("()V"), &[]).map(drop));
    }
    pub fn go_forward(&self, page: &WebPage) {
        self.with(page, |env, _, view| env.call_method(view, jni_str!("goForward"), jni_sig!("()V"), &[]).map(drop));
    }
    pub async fn call_javascript(&self, page: &WebPage, body: &str) -> Result<String, String> {
        let body = body.to_string();
        let result = with_checked_continuation(|done| {
            self.with(page, move |env, class, view| {
                let answer = closure(env, move |env, method, arguments| {
                    let words = words(env, &arguments[0])?;
                    done.resume(if method == "done" { Ok(words) } else { Err(words) });
                    Ok(JObject::null())
                })?;
                let body = env.new_string(body)?;
                let signature = jni_sig!("(Landroid/webkit/WebView;Ljava/lang/String;Ldev/rustui/Closure;)V");
                env.call_static_method(class, jni_str!("run"), signature, &[JValue::Object(view), JValue::Object(&body), JValue::Object(&answer)])?;
                Ok(())
            });
        });
        result.await
    }
}
impl Drop for Page {
    fn drop(&mut self) {
        if let Some(view) = self.0.get() {
            view.update(|env, view| {
                let class = class(env, PAGE)?;
                env.call_static_method(&class, jni_str!("end"), jni_sig!("(Landroid/webkit/WebView;)V"), &[JValue::Object(view)])?;
                Ok(())
            });
        }
    }
}

/// What the web view tells.
enum News {
    Now { title: String, url: Option<String>, is_loading: bool, progress: f64, can_go_back: bool, can_go_forward: bool },
    Started,
    Failed(String),
}
impl News {
    fn read(env: &mut Env, method: &str, arguments: &[JObject]) -> JavaResult<News> {
        Ok(match method {
            "now" => News::Now {
                title: words(env, &arguments[0])?,
                url: if arguments[1].is_null() { None } else { Some(words(env, &arguments[1])?) },
                is_loading: truth(env, &arguments[2])?,
                progress: number(env, &arguments[3])?,
                can_go_back: truth(env, &arguments[4])?,
                can_go_forward: truth(env, &arguments[5])?,
            },
            "failed" => News::Failed(words(env, &arguments[0])?),
            _ => News::Started,
        })
    }
}
fn words(env: &mut Env, object: &JObject) -> JavaResult<String> {
    let object = env.new_local_ref(object)?;
    text(env, object)
}

/// The fields of a page, without the view that this belongs to.
struct Fields {
    title: Observed<String>,
    url: Observed<Option<String>>,
    is_loading: Observed<bool>,
    progress: Observed<f64>,
    can_go_back: Observed<bool>,
    can_go_forward: Observed<bool>,
    error: Observed<Option<String>>,
}
impl Fields {
    fn of(page: &WebPage) -> Self {
        Fields {
            title: page.title.clone(),
            url: page.url.clone(),
            is_loading: page.is_loading.clone(),
            progress: page.estimated_progress.clone(),
            can_go_back: page.can_go_back.clone(),
            can_go_forward: page.can_go_forward.clone(),
            error: page.error.clone(),
        }
    }
    fn set(&self, news: News) {
        match news {
            News::Now { title, url, is_loading, progress, can_go_back, can_go_forward } => {
                self.title.set(title);
                if url.is_some() {
                    self.url.set(url);
                }
                self.is_loading.set(is_loading);
                self.progress.set(progress);
                self.can_go_back.set(can_go_back);
                self.can_go_forward.set(can_go_forward);
            }
            News::Started => self.error.set(None),
            News::Failed(why) => self.error.set(Some(why)),
        }
    }
}

#[view]
pub struct PageView {
    page: WebPage,
}
#[view]
impl AndroidViewRepresentable for PageView {
    fn make_android_view(&self, _: &Context<()>) -> MakeView {
        self.page.system.view(&self.page).shared()
    }
}
