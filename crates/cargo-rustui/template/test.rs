//! Tests need no window: they find views by what they say.

use rustui::TestApp;

#[test]
fn tapping_counts() {
    let mut app = TestApp::new(|| {{crate}}::App());
    app.tap("Tap me");
    assert!(app.shows("Tapped 1 time"));
}
