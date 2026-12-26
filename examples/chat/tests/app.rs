//! Uses the app like a person. The clock of a test runs as fast as it can, so
//! friends answer at once.

use chat::App;
use rustui::geometry::{Insets, Size};
use rustui::prelude::*;
use rustui::{Snapshot, TestApp};

/// The last thing that Crab said, and one from the start of the conversation.
const LAST: &str = "Yes! Bring boots.";
const FIRST: &str = "Are you at the beach?";

fn write(app: &mut TestApp, text: &str) {
    app.tap("Message");
    app.type_text(text);
    app.tap("Send");
}

#[test]
fn a_long_chat_starts_at_its_end() {
    let mut app = TestApp::new(App);
    app.tap("Crab");
    let last = app.find("Message").unwrap().frame.y0;
    let bubbles: Vec<_> = app.tree().elements().iter().filter(|e| e.frame.y1 <= last + 1.0).map(|e| e.label.clone()).collect();
    assert!(bubbles.len() > 5 && bubbles.len() < 100, "only what is near is there, of 5000 messages: {}", bubbles.len());
}

#[test]
fn a_friend_answers() {
    let mut app = TestApp::new(App);
    app.tap("Turtle");
    write(&mut app, "Hello Turtle");
    assert!(app.shows("Hello Turtle"));
    assert_eq!(app.find("Message").unwrap().value, "", "the field is empty again");
    app.wait(3.0);
    assert!(app.shows("I will answer that… soon.") && !app.shows("is writing…"));
    // The new messages are above the field.
    let (answer, field) = (app.find("I will answer that… soon.").unwrap().frame, app.find("Message").unwrap().frame);
    assert!(answer.y1 <= field.y0 && field.y0 - answer.y1 < 60.0, "{answer:?} {field:?}");
}

#[test]
fn an_answer_in_another_chat_counts() {
    let mut app = TestApp::new(App);
    app.tap("Owl");
    write(&mut app, "Hello Owl");
    app.go_back();
    app.wait(3.0);
    assert!(app.shows("Ask me again after sunset.") || app.shows("Look it up") || app.shows("Who said that?"));
    let tree = app.tree();
    let row = tree.elements().iter().find(|e| e.label.contains("Owl")).cloned().unwrap();
    assert_eq!(row.value, "1", "the badge says that there is something new: {row:?}");
}

#[test]
fn nothing_can_be_sent_without_text() {
    let mut app = TestApp::new(App);
    app.tap("Turtle");
    app.tap("Message");
    app.type_text("  ");
    app.tap("Send");
    assert_eq!(app.find("Message").unwrap().value, "  ");
}

#[test]
fn it_speaks_vietnamese() {
    let mut app = TestApp::on(Snapshot { locale: Locale("vi"), ..Snapshot::default() }, App);
    app.tap("Rùa");
    assert!(app.shows("Mình lúc nào cũng thế.") || app.shows("Sắp tới rồi."));
}

#[test]
fn an_ipad_has_the_list_beside_the_chat() {
    let ipad = Snapshot { size: Size::new(1180.0, 820.0), safe_area: Insets::new(0.0, 24.0, 0.0, 20.0), ..Snapshot::default() };
    let mut app = TestApp::on(ipad, App);
    assert!(app.shows("No chat selected"));
    app.tap("Crab");
    assert!(app.shows("Turtle") && (app.shows(LAST) || app.shows(FIRST)));
}

#[test]
fn it_is_easy_to_read_and_to_touch() {
    for color_scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut app = TestApp::on(Snapshot { color_scheme, ..Snapshot::default() }, App);
        assert_eq!(app.host.accessibility_audit(), []);
        app.tap("Turtle");
        assert_eq!(app.host.accessibility_audit(), []);
    }
}
