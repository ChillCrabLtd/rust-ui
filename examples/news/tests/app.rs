//! Uses the app like a person, with a server that is only a few files.

use news::App;
use rustui::geometry::{Insets, Size};
use rustui::platform::{Answer, UrlError, UrlErrorKind, UrlResponse, set_fetch};
use rustui::prelude::*;
use rustui::{Snapshot, TestApp};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq)]
enum Server {
    Works,
    /// Answers with an error to everything.
    Broken,
    Unreachable,
}
thread_local! {
    static SERVER: Cell<Server> = const { Cell::new(Server::Works) };
    static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}
/// Stands in for the network.
fn fetch(request: &UrlRequest, answer: Answer) -> Box<dyn FnOnce()> {
    ASKED.with_borrow_mut(|a| a.push(request.url.clone()));
    let url = request.url.clone();
    let file = match &url {
        u if u.starts_with("https://vi.wikipedia.org/") => "vi.json".to_string(),
        u if u.starts_with("https://en.wikipedia.org/") => "en.json".to_string(),
        u => u.rsplit('/').next().unwrap_or_default().to_string(),
    };
    let ok = |status_code, data| Ok((data, UrlResponse { url, status_code, headers: Vec::new() }));
    answer(match SERVER.get() {
        Server::Works => ok(200, std::fs::read(format!("tests/data/{file}")).unwrap()),
        Server::Broken => ok(500, Vec::new()),
        Server::Unreachable => Err(UrlError { kind: UrlErrorKind::NotConnectedToInternet, message: "The Internet connection appears to be offline.".into() }),
    });
    Box::new(|| {})
}
fn folder() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let folder = std::env::temp_dir().join(format!("rustui-news-{}-{}", std::process::id(), NEXT.fetch_add(1, Relaxed)));
    _ = std::fs::remove_dir_all(&folder);
    folder
}
fn open(device: Snapshot, server: Server, folder: &Path) -> TestApp {
    set_fetch(fetch);
    SERVER.set(server);
    let folder = folder.to_path_buf();
    TestApp::on(device, move || App(folder.clone()))
}
fn ipad() -> Snapshot {
    Snapshot { size: Size::new(1180.0, 820.0), safe_area: Insets::new(0.0, 24.0, 0.0, 20.0), ..Snapshot::default() }
}

#[test]
fn the_news_of_the_day_is_there() {
    let mut app = open(Snapshot::default(), Server::Works, &folder());
    assert!(app.shows("Coastal hills"));
    let today = Date::now();
    let address = format!("https://en.wikipedia.org/api/rest_v1/feed/featured/{}/{:02}/{:02}", today.year(), today.month(), today.day());
    assert_eq!(ASKED.with_borrow(|a| a[0].clone()), address);
    app.scroll_to("On this day");
    assert!(app.shows("1968"));
}

#[test]
fn an_article_opens_and_closes() {
    let mut app = open(Snapshot::default(), Server::Works, &folder());
    app.scroll_to("Hermit crab");
    app.tap("Hermit crab");
    assert!(app.shows("sometimes they stand in line"));
    assert!(app.shows("Read on Wikipedia"));
    app.go_back();
    assert!(app.shows("Hermit crab") && !app.shows("Read on Wikipedia"));
}

#[test]
fn a_server_that_fails_can_be_asked_again() {
    let mut app = open(Snapshot::default(), Server::Broken, &folder());
    assert!(app.shows("Wikipedia does not answer"));
    SERVER.set(Server::Works);
    app.tap("Try again");
    assert!(app.shows("Coastal hills"));
}

#[test]
fn without_a_connection_there_is_the_last_news() {
    let folder = folder();
    let mut app = open(Snapshot::default(), Server::Unreachable, &folder);
    assert!(app.shows("You are offline"));
    open(Snapshot::default(), Server::Works, &folder);
    let mut app = open(Snapshot::default(), Server::Unreachable, &folder);
    assert!(app.shows("This is what was loaded last") && app.shows("Coastal hills"));
}

#[test]
fn it_reads_vietnamese_news_in_vietnamese() {
    let mut app = open(Snapshot { locale: Locale("vi"), ..Snapshot::default() }, Server::Works, &folder());
    assert!(app.shows("Hôm nay") && app.shows("Đồi ven biển"));
}

#[test]
fn an_ipad_has_the_picture_beside_the_text() {
    let mut app = open(ipad(), Server::Works, &folder());
    assert!(app.shows("Coastal hills") && app.shows("Most read"));
    app.tap("Full moon");
    assert!(app.shows("Read on Wikipedia"));
}

#[test]
fn it_is_easy_to_read_and_to_touch() {
    for color_scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut app = open(Snapshot { color_scheme, ..Snapshot::default() }, Server::Works, &folder());
        assert_eq!(app.host.accessibility_audit(), []);
        app.tap("Mountain lake");
        assert_eq!(app.host.accessibility_audit(), []);
    }
}
