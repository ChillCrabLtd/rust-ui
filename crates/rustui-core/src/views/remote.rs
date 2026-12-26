//! Pictures from the network.

use super::*;
use crate::animation::Animation;
use crate::element::now;
use crate::picture::{self, Picture};
use crate::platform::{self, CachePolicy, UrlRequest};
use crate::state::{Scope, with_animation};
use crate::style::Color;
use crate::task::{Task, Tied, detached};
use crate::view::{AnyView, View, component};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

/// Why a picture could not be loaded, in the user's language if the system says
/// it.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageError(Rc<str>);
impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ImageError {}

/// How far an [`struct@AsyncImage`] has come.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum AsyncImagePhase {
    /// Nothing has been loaded yet.
    #[default]
    Empty,
    Success(Image),
    Failure(ImageError),
}
impl AsyncImagePhase {
    /// The picture, once it is there.
    pub fn image(&self) -> Option<Image> {
        if let Self::Success(image) = self { Some(image.clone()) } else { None }
    }
    /// What went wrong, if something did.
    pub fn error(&self) -> Option<&ImageError> {
        if let Self::Failure(error) = self { Some(error) } else { None }
    }
}

/// What [`struct@AsyncImage`] loads: an address, perhaps none yet, or a [`struct@UrlRequest`].
pub trait IntoUrlRequest {
    /// The request, if there is one.
    fn into_request(self) -> Option<UrlRequest>;
}
impl IntoUrlRequest for UrlRequest {
    /// The request, if there is one.
    fn into_request(self) -> Option<UrlRequest> {
        Some(self)
    }
}
impl IntoUrlRequest for &str {
    /// The request, if there is one.
    fn into_request(self) -> Option<UrlRequest> {
        Some(UrlRequest(self))
    }
}
impl IntoUrlRequest for String {
    /// The request, if there is one.
    fn into_request(self) -> Option<UrlRequest> {
        Some(UrlRequest(self))
    }
}
impl<T: IntoUrlRequest> IntoUrlRequest for Option<T> {
    /// The request, if there is one.
    fn into_request(self) -> Option<UrlRequest> {
        self.and_then(T::into_request)
    }
}

/// Loads a picture and shows it as soon as it is there. In `ui!`:
///
/// ```ignore
/// AsyncImage(url: photo.url) { |image| image.resizable().scaledToFill() } placeholder: { ProgressView() }
/// AsyncImage(url: photo.url) { |phase|
///     match phase {
///         AsyncImagePhase::Success(image) => image.resizable()
///         AsyncImagePhase::Failure(_) => Image(systemName: "photo")
///         AsyncImagePhase::Empty => ProgressView()
///     }
/// }
/// ```
///
/// Pictures are kept in memory, and by the system on disk for as long as the
/// server allows. They are decoded in the background at about the size they are
/// shown. Loading stops when the view goes away.
#[derive(Clone)]
pub struct AsyncImage {
    request: Option<UrlRequest>,
    scale: f64,
    animation: Option<Animation>,
    content: Rc<dyn Fn(AsyncImagePhase) -> AnyView>,
}
/// Shows the picture in its own size, and a grey area until then.
#[allow(non_snake_case)]
pub fn AsyncImage(url: impl IntoUrlRequest) -> AsyncImage {
    AsyncImage::content(url, |image| image, Color::GRAY.opacity(0.16))
}
impl AsyncImage {
    /// With a view for the picture, and one to show until it is there.
    pub fn content<V: View>(url: impl IntoUrlRequest, content: impl Fn(Image) -> V + 'static, placeholder: impl View) -> Self {
        Self::phases(url, move |phase| match phase.image() {
            Some(image) => crate::view::Either::Left(content(image)),
            None => crate::view::Either::Right(placeholder.clone()),
        })
    }
    /// With a view for every phase.
    pub fn phases<V: View>(url: impl IntoUrlRequest, content: impl Fn(AsyncImagePhase) -> V + 'static) -> Self {
        AsyncImage { request: url.into_request(), scale: 1.0, animation: None, content: Rc::new(move |phase| AnyView::new(content(phase))) }
    }
    /// How many pixels of the file make a point.
    pub fn scale(mut self, scale: impl Into<f64>) -> Self {
        self.scale = scale.into();
        self
    }
    /// Animates the change from one phase to the next.
    pub fn transaction(mut self, animation: Animation) -> Self {
        self.animation = Some(animation);
        self
    }
}

/// What a view is loading.
#[derive(Default)]
struct Loader {
    request: RefCell<Option<UrlRequest>>,
    phase: RefCell<Phase>,
    task: RefCell<Option<Tied>>,
}
#[derive(Clone, Default)]
enum Phase {
    #[default]
    Empty,
    Success(Rc<Picture>),
    Failure(ImageError),
}
component!([] AsyncImage, |this, cx| {
    let loader = (*cx.local(|| Rc::new(Loader::default()))).clone();
    if *loader.request.borrow() != this.request {
        loader.request.replace(this.request.clone());
        loader.task.take();
        let known = this.request.as_ref().and_then(recall);
        let is_new = known.is_none();
        loader.phase.replace(known.map_or(Phase::Empty, Phase::Success));
        if let Some(request) = this.request.filter(|_| is_new) {
            let (scope, animation) = (cx.store.scope(cx.id), this.animation);
            let loader = Rc::downgrade(&loader);
            cx.store.callbacks.push(Rc::new(move || {
                let (request, own) = (request.clone(), loader.clone());
                let work = async move {
                    let phase = match load(&request).await {
                        Ok(picture) => Phase::Success(picture),
                        Err(e) => Phase::Failure(ImageError(e.into())),
                    };
                    if let Some(loader) = own.upgrade() {
                        loader.phase.replace(phase);
                        show(scope, animation);
                    }
                };
                if let Some(loader) = loader.upgrade() {
                    let task = Tied(Task::new(work));
                    loader.task.replace(Some(task));
                }
            }));
        }
    }
    let phase = match &*loader.phase.borrow() {
        Phase::Empty => AsyncImagePhase::Empty,
        Phase::Success(picture) => AsyncImagePhase::Success(Image::picture(picture.clone(), this.scale)),
        Phase::Failure(e) => AsyncImagePhase::Failure(e.clone()),
    };
    (this.content)(phase).build(cx);
});
fn show(scope: Scope, animation: Option<Animation>) {
    match animation {
        Some(animation) => with_animation(animation, || scope.refresh()),
        None => scope.refresh(),
    }
}
async fn load(request: &UrlRequest) -> Result<Rc<Picture>, String> {
    // The size on screen is not known yet. A phone's width is a good guess, and
    // the picture is decoded again if that turns out to be far off.
    const GUESS: u32 = 1536;
    let (bytes, response) = platform::fetch(request).await.map_err(|e| e.message)?;
    if !response.is_success() {
        return Err(format!("The server answered with {}", response.status_code));
    }
    let bytes: Arc<[u8]> = bytes.into();
    let data = bytes.clone();
    let decoded = detached(move || picture::in_turn(|| picture::decode(&data, GUESS))).await?;
    let picture = Picture::decoded(bytes, decoded, GUESS);
    keep(request, &picture);
    Ok(picture)
}

// Memory

/// How many bytes of pictures that are not on screen are kept, and for how many
/// seconds they are shown without asking the server.
const MOST: usize = 64 << 20;
const FRESH: f64 = 300.0;
struct Kept {
    request: UrlRequest,
    picture: Rc<Picture>,
    loaded: f64,
    used: Cell<f64>,
}
thread_local! {
    static KEPT: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
}
fn recall(request: &UrlRequest) -> Option<Rc<Picture>> {
    let age = match request.cache_policy {
        CachePolicy::ReloadIgnoringLocalCacheData => return None,
        CachePolicy::UseProtocolCachePolicy => FRESH,
        CachePolicy::ReturnCacheDataElseLoad | CachePolicy::ReturnCacheDataDontLoad => f64::INFINITY,
    };
    KEPT.with_borrow(|all| {
        let found = all.iter().find(|k| k.request.url == request.url && k.request.headers == request.headers && now() - k.loaded < age)?;
        found.used.set(now());
        Some(found.picture.clone())
    })
}
fn keep(request: &UrlRequest, picture: &Rc<Picture>) {
    KEPT.with_borrow_mut(|all| {
        all.retain(|k| k.request.url != request.url || k.request.headers != request.headers);
        all.push(Kept { request: request.clone(), picture: picture.clone(), loaded: now(), used: Cell::new(now()) });
        all.sort_by(|a, b| b.used.get().total_cmp(&a.used.get()));
        let mut total = 0;
        all.retain(|k| {
            total += k.picture.weight();
            total <= MOST || Rc::strong_count(&k.picture) > 1
        });
    });
}
/// Forgets the pictures that are not on screen, when memory runs out.
pub fn forget_unused_images() {
    KEPT.with_borrow_mut(|all| all.retain(|k| Rc::strong_count(&k.picture) > 1));
}
