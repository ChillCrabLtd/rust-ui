//! Tests need no window: they find views by what they say.

use rustui::Snapshot;
use rustui::accessibility::AccessibilityAction;

#[test]
fn tapping_counts() {
    let mut app = Snapshot::default().host(|| {{crate}}::App());
    app.frame(0.0);
    let button = app.accessibility().element("Tap me").expect("there is a button").id;
    app.perform(button, AccessibilityAction::Activate, 0.1);
    app.frame(1.0);
    assert!(app.accessibility().element("Tapped 1 time").is_some());
}
