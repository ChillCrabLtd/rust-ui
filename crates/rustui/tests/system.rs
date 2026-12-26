//! What an app asks of the system, with stand-ins for it.

use rustui::Snapshot;
use rustui::prelude::*;
use rustui::scene::DrawOp;
use rustui::views_api::{Native, NativeEnv, NativeHandle, NativeView};
use std::cell::RefCell;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}
fn log(what: impl Into<String>) {
    LOG.with_borrow_mut(|l| l.push(what.into()));
}
fn logged() -> Vec<String> {
    LOG.take()
}

// Views of the system

#[derive(Clone)]
struct Fake(&'static str, i32);
struct FakeHandle(&'static str);
impl NativeHandle for FakeHandle {}
impl NativeView for Fake {
    type Handle = FakeHandle;
    fn make(&self, _: &NativeEnv) -> FakeHandle {
        log(format!("make {}", self.0));
        FakeHandle(self.0)
    }
    fn update(&self, _: &FakeHandle, env: &NativeEnv) {
        log(format!("update {} {}{}", self.0, self.1, if env.is_enabled() { "" } else { " disabled" }));
    }
    fn dismantle(handle: &FakeHandle) {
        log(format!("dismantle {}", handle.0));
    }
    fn measure(&self, _: &FakeHandle, offer: Proposal, _: &NativeEnv) -> Size {
        Size::new(offer.width.unwrap_or(50.0), offer.height.unwrap_or(30.0))
    }
}

const SMALL: Size = Size::new(200.0, 200.0);
fn small() -> Snapshot {
    Snapshot { size: SMALL, safe_area: Insets::ZERO, scale: 1.0, ..Snapshot::default() }
}
fn natives(ops: &[DrawOp]) -> Vec<Rect> {
    let place = |op: &DrawOp| match op {
        DrawOp::Native { size, transform, .. } => Some(transform.transform_rect_bbox(size.to_rect())),
        _ => None,
    };
    ops.iter().filter_map(place).collect()
}

#[test]
fn a_native_view_is_made_updated_and_dismantled() {
    #[view]
    struct Screen {
        #[state(0)]
        count: i32,
        #[state(true)]
        shown: bool,
    }
    impl View for Screen {
        fn body(self) -> impl View {
            ui! {
                VStack {
                    Button("Count") { self.count += 1 }
                    Button("Hide") { self.shown.toggle() }
                    if self.shown.get() {
                        Native(Fake("map", self.count.get())).disabled(self.count.get() > 1)
                    }
                }
            }
        }
    }
    let mut app = rustui::TestApp::new(Screen);
    app.settle();
    assert_eq!(logged(), ["make map", "update map 0"]);
    app.tap("Count");
    assert_eq!(logged(), ["update map 1"]);
    app.tap("Count");
    assert_eq!(logged(), ["update map 2 disabled"]);
    app.tap("Hide");
    app.settle();
    assert_eq!(logged(), ["dismantle map"]);
}

#[test]
fn the_picture_has_a_hole_where_a_native_view_is_seen() {
    let device = small();
    let mut host = device.host(|| {
        ui! {
            Native(Fake("map", 0))
                .frame(width: 100, height: 100)
                .clipShape(RoundedRectangle(cornerRadius: 30))
                .overlay { Color.red.frame(width: 20, height: 20) }
        }
    });
    let (width, _, pixels) = device.pixels(&mut host, 0.0);
    let at = |x: u32, y: u32| -> [u8; 4] { pixels[((y * width + x) * 4) as usize..][..4].try_into().unwrap() };
    assert_eq!(natives(&host.frame(0.0).0.ops), [Rect::new(50.0, 50.0, 150.0, 150.0)]);
    assert_eq!(at(70, 100), [0; 4], "the view shows");
    assert_eq!(at(20, 20), [255; 4], "beside it is the page");
    assert_eq!(at(52, 52), [255; 4], "its corner is cut off");
    assert_eq!(at(100, 100)[3], 255, "what is in front of it is there");
}

#[test]
fn glass_in_front_of_a_native_view_shows_the_page() {
    let device = small();
    let mut host = device.host(|| ui! { Native(Fake("map", 0)).overlay { Text("").frame(width: 100, height: 44).glassEffect() } });
    let (width, _, pixels) = device.pixels(&mut host, 0.0);
    let at = |x: u32, y: u32| -> [u8; 4] { pixels[((y * width + x) * 4) as usize..][..4].try_into().unwrap() };
    assert_eq!(at(100, 20), [0; 4]);
    assert!(at(100, 100).iter().all(|v| *v > 240), "the page is white, and not the hole: {:?}", at(100, 100));
}

#[test]
fn only_what_nothing_is_in_front_of_is_touched() {
    let mut host = small().host(|| {
        ui! {
            Native(Fake("map", 0)).overlay(alignment: .top) { Button("Over it") {}.frame(height: 50) }
        }
    });
    host.frame(0.0);
    assert!(host.native_at(Point::new(100.0, 150.0)).is_some());
    assert!(host.native_at(Point::new(100.0, 25.0)).is_none());
    // One that is switched off is not touched at all.
    let mut host = small().host(|| ui! { Native(Fake("map", 0)).disabled(true) });
    host.frame(0.0);
    assert!(host.native_at(Point::new(100.0, 150.0)).is_none());
}

#[test]
fn a_finger_on_a_native_view_scrolls_what_it_is_in() {
    let mut host = small().host(|| {
        ui! {
            ScrollView { VStack { Native(Fake("map", 0)).frame(height: 150); Color.red.frame(height: 400) } }
        }
    });
    host.frame(0.0);
    let top = natives(&host.frame(0.0).0.ops)[0].y0;
    host.touch_down(7, Point::new(100.0, 100.0), 0.0);
    assert!(!host.is_dragging(7));
    host.touch_move(7, Point::new(100.0, 70.0), 0.1);
    assert!(host.is_dragging(7));
    host.touch_move(7, Point::new(100.0, 40.0), 0.2);
    assert!(natives(&host.frame(0.2).0.ops)[0].y0 < top - 20.0);
    host.touch_cancel(7);
}

// Pickers

use rustui::TestApp;
use rustui::system::{SystemPicker, set_picker};
use std::path::PathBuf;

#[view]
struct Picking {
    #[state(false)]
    open: bool,
    #[state(false)]
    saving: bool,
    #[state(None)]
    photo: Option<PhotosPickerItem>,
    #[state(Vec::new())]
    photos: Vec<PhotosPickerItem>,
    #[state("nothing")]
    file: String,
}
impl View for Picking {
    fn body(self) -> impl View {
        let count = self.photos.with(Vec::len);
        ui! {
            VStack {
                PhotosPicker("One photo", selection: $photo, matching: .images)
                PhotosPicker(selection: $photos, maxSelectionCount: 3, matching: .any(of: [.images, .videos])) { Text("Photos") }
                Text(if self.photo.get().is_some() { "has one" } else { "has none" })
                Text("{count} photos")
                Button("Open") { self.open = true }
                    .fileImporter(isPresented: $open, allowedContentTypes: [.pdf, .plainText]) { |file|
                        self.file = file.map_or_else(|e| e, |f| f.display().to_string());
                    }
                Button("Save") { self.saving = true }
                    .fileExporter(isPresented: $saving, item: "text", contentType: .plainText, defaultFilename: "Notes") { |file| self.file = format!("{file:?}") }
                Text(self.file.get())
            }
        }
    }
}

#[test]
fn what_is_picked_ends_up_in_state() {
    set_picker(|picker| match picker {
        SystemPicker::Photos { limit, filter, done } => {
            log(format!("{limit} {filter:?}"));
            done(vec![PhotosPickerItem::from_data(vec![1]), PhotosPickerItem::from_data(vec![2])]);
        }
        SystemPicker::Import { types, multiple, done } => {
            log(format!("{types:?} {multiple}"));
            done(Ok(vec![PathBuf::from("/a.pdf")]));
        }
        // The user changed their mind.
        SystemPicker::Export { name, done, .. } => {
            log(name);
            done(Ok(Vec::new()));
        }
        SystemPicker::Preview { .. } => unreachable!(),
    });
    let mut app = TestApp::new(Picking);
    app.tap("One photo");
    assert!(app.shows("has one") && app.shows("0 photos"));
    app.tap("Photos");
    assert!(app.shows("2 photos"));
    assert_eq!(logged(), ["1 Some(Images)", "3 Some(Any([Images, Videos]))"]);
    app.tap("Open");
    assert!(app.shows("/a.pdf"));
    assert_eq!(logged(), [r#"[UTType { identifier: "com.adobe.pdf" }, UTType { identifier: "public.plain-text" }] false"#]);
    app.tap("Save");
    assert!(app.shows("/a.pdf"), "nothing was saved");
    // It can be shown again.
    app.tap("Save");
    assert_eq!(logged(), ["Notes", "Notes"]);
}

// Notifications

#[test]
fn a_tap_on_a_notification_reaches_the_app() {
    #[view]
    struct App {
        #[state("")]
        heard: String,
        #[state("")]
        url: String,
    }
    impl View for App {
        fn body(self) -> impl View {
            ui! {
                VStack { Text("heard {self.heard}"); Text("opened {self.url}") }
                    .onNotificationResponse { |response| self.heard = format!("{} {:?}", response.identifier, response.action_identifier) }
                    .onOpenURL { |url| self.url = url }
            }
        }
    }
    let response = |action: Option<&str>| NotificationResponse {
        identifier: "tea".into(),
        action_identifier: action.map(Into::into),
        user_text: None,
        url: Some("app://tea".into()),
        user_info: vec![],
    };
    // One that starts the app comes before there is a view.
    rustui::system::deliver_notification_response(response(None));
    let mut app = TestApp::new(App);
    assert!(app.shows("heard tea None") && app.shows("opened app://tea"));
    rustui::system::deliver_notification_response(response(Some("later")));
    app.settle();
    assert!(app.shows(r#"heard tea Some("later")"#));
}

/// With the real keychain it asks for `cargo test -p rustui --test system -- --ignored`,
/// as that can be locked.
#[cfg(target_os = "macos")]
#[ignore = "uses the keychain of whoever runs it"]
#[test]
fn the_system_keeps_secrets_too() {
    rustui::platform::set_live();
    secrets_are_kept_and_forgotten();
}
#[test]
fn secrets_are_kept_and_forgotten() {
    let chain = Keychain::new(format!("rustui test {}", std::process::id()));
    assert_eq!(chain.get("token"), Ok(None));
    chain.set("token", "one").unwrap();
    chain.set("token", "twó").unwrap();
    assert_eq!(chain.get("token"), Ok(Some("twó".into())));
    chain.remove("token").unwrap();
    chain.remove("token").unwrap();
    assert_eq!(chain.get("token"), Ok(None));
}

// Requests

#[test]
fn a_request_goes_out_as_it_was_written_and_any_answer_counts() {
    use rustui::platform::{UrlErrorKind, UrlResponse, set_fetch};
    #[view]
    struct Asking {
        #[state("waiting")]
        answer: String,
    }
    impl View for Asking {
        fn body(self) -> impl View {
            ui! {
                Text(self.answer.get()).task {
                    let request = UrlRequest("https://a.b/notes").method("POST").header("Content-Type", "application/json").body("{}");
                    let (data, response) = UrlSession::shared().data(request).await.unwrap();
                    self.answer.set(format!("{} {:?} {}", response.status_code, response.header("x-count"), data.len()));
                }
            }
        }
    }
    // Before there is a way to load anything.
    let kind = std::rc::Rc::new(RefCell::new(None));
    let found = kind.clone();
    rustui::task::Task::new(async move {
        found.replace(Some(UrlSession::shared().data("https://a.b").await.unwrap_err().kind));
    });
    TestApp::new(|| ui! { Text("a") }).wait(0.1);
    assert_eq!(kind.take(), Some(UrlErrorKind::Unavailable));

    set_fetch(|request, answer| {
        log(format!("{} {} {:?} {:?}", request.method, request.url, request.headers, request.body));
        let headers = vec![("X-Count".into(), "2".into())];
        answer(Ok((vec![1, 2, 3], UrlResponse { url: request.url.clone(), status_code: 404, headers })));
        Box::new(|| {})
    });
    let mut app = TestApp::new(Asking);
    app.wait_for(r#"404 Some("2") 3"#);
    assert_eq!(logged(), [r#"POST https://a.b/notes [("Content-Type", "application/json")] Some([123, 125])"#]);
}

// Waiting for the system

#[test]
fn a_task_goes_on_with_the_first_result() {
    use rustui::task::Task;
    let kept = std::rc::Rc::new(RefCell::new(None));
    let done = kept.clone();
    Task::new(async move {
        let value = with_checked_continuation(|c| {
            std::thread::spawn(move || {
                c.resume(1);
                c.resume(2);
            });
        });
        done.replace(Some(value.await));
    });
    let mut app = TestApp::new(|| ui! { Text("a") });
    while kept.borrow().is_none() {
        app.wait(0.01);
    }
    assert_eq!(kept.take(), Some(1));
    // Nobody waits any more.
    let mut given = None;
    drop(with_checked_continuation::<i32>(|c| given = Some(c)));
    assert!(!given.unwrap().is_awaited());
}
