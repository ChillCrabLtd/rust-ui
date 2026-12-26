//! Uses the app like a person, with notes in a folder that is thrown away.

use notes::App;
use rustui::geometry::{Insets, Size};
use rustui::prelude::*;
use rustui::{Snapshot, TestApp};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// A folder of its own for each test.
fn folder() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let folder = std::env::temp_dir().join(format!("rustui-notes-{}-{}", std::process::id(), NEXT.fetch_add(1, Relaxed)));
    _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}
fn with(notes: &[(&str, &str)]) -> PathBuf {
    let folder = folder();
    notes.iter().for_each(|(name, text)| std::fs::write(folder.join(name), text).unwrap());
    folder
}
fn files(folder: &Path) -> Vec<String> {
    let mut all: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap()).collect();
    all.sort();
    all
}
fn open(folder: &Path) -> TestApp {
    let folder = folder.to_path_buf();
    TestApp::new(move || App(folder.clone()))
}

#[test]
fn a_note_is_kept() {
    let folder = folder();
    let mut app = open(&folder);
    assert!(app.shows("No notes yet"));
    app.tap("New note");
    app.type_text("Shopping");
    app.wait(1.0);
    assert_eq!(files(&folder), ["Shopping"], "saved when typing paused");
    app.go_back();
    assert!(app.shows("1 note"));
    // After a new start it is still there.
    let mut app = open(&folder);
    app.tap("Shopping");
    assert_eq!(app.find("Note").unwrap().value, "Shopping");
}

#[test]
fn an_empty_note_goes_away() {
    let folder = folder();
    let mut app = open(&folder);
    app.tap("New note");
    app.go_back();
    assert!(app.shows("No notes yet"));
    assert!(files(&folder).is_empty());
}

#[test]
fn search_finds_words_in_the_text() {
    let mut app = open(&with(&[("1.txt", "Trip\nTickets and a map"), ("2.txt", "Recipe\nTwo eggs")]));
    app.tap("Search");
    app.type_text("EGGS");
    assert!(app.shows("Recipe") && !app.shows("Trip"));
    app.type_text(" none");
    assert!(app.shows("No Results"));
}

#[test]
fn rows_can_be_pinned_and_deleted() {
    let folder = with(&[("1.txt", "Trip"), ("2.txt", "Recipe")]);
    let mut app = open(&folder);
    app.long_press("Trip", 1.0);
    app.tap("Pin");
    assert!(app.shows("Pinned"));
    app.long_press("Recipe", 1.0);
    app.tap("Delete");
    assert!(!app.shows("Recipe"));
    assert_eq!(files(&folder), ["Trip"]);
}

#[test]
fn an_ipad_has_both_side_by_side() {
    let folder = with(&[("1.txt", "Trip\nTickets")]);
    let ipad = Snapshot { size: Size::new(1180.0, 820.0), safe_area: Insets::new(0.0, 24.0, 0.0, 20.0), ..Snapshot::default() };
    let mut app = TestApp::on(ipad, move || App(folder.clone()));
    app.tap("Trip");
    assert!(app.shows("No more text") || app.shows("Tickets"));
    assert_eq!(app.find("Note").unwrap().value, "Trip\nTickets");
}

#[test]
fn it_speaks_vietnamese() {
    let folder = with(&[("1.txt", "Đi chợ")]);
    let mut app = TestApp::on(Snapshot { locale: Locale("vi"), ..Snapshot::default() }, move || App(folder.clone()));
    assert!(app.shows("Ghi chú") && app.shows("1 ghi chú"));
    app.tap("Đi chợ");
    assert!(app.shows("2 từ"));
}

#[test]
fn it_is_easy_to_read_and_to_touch() {
    let folder = with(&[("1.txt", "Trip\nTickets"), ("2.txt", "Recipe")]);
    for color_scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let folder = folder.clone();
        let mut app = TestApp::on(Snapshot { color_scheme, ..Snapshot::default() }, move || App(folder.clone()));
        let mut issues = app.host.accessibility_audit();
        // The grey of the search field is that of iOS.
        issues.retain(|i| i.element != "Search");
        assert_eq!(issues, []);
        app.tap("Trip");
        assert_eq!(app.host.accessibility_audit(), []);
    }
}
