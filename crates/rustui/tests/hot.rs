//! What stays when the code of an app is replaced while it runs. The two roots
//! stand for the code before and after a change.

#![cfg(debug_assertions)]

use rustui::Snapshot;
use rustui::accessibility::AccessibilityAction;
use rustui::host::{Host, NextFrame};
use rustui::prelude::*;

fn settle(h: &mut Host, time: &mut f64) {
    while h.frame(*time).1 == NextFrame::Now {
        *time += 1.0 / 60.0;
    }
}
fn tap(h: &mut Host, name: &str, time: &mut f64) {
    let id = h.accessibility().element(name).unwrap_or_else(|| panic!("no {name} in\n{:?}", h.accessibility())).id;
    h.perform(id, AccessibilityAction::Activate, *time).unwrap();
    settle(h, time);
}

#[view]
struct Row {
    number: i32,
    is_new: bool,
    #[state]
    taps: i32,
    #[state]
    shown: bool,
}
impl View for Row {
    fn body(self) -> impl View {
        ui! {
            VStack {
                if self.is_new { Text("New detail {self.number}") }
                Button("Add {self.taps}") { self.taps += 1 }
                Button("Sheet") { self.shown = true }
            }
            .sheet(isPresented: $shown) { Text("Sheet, new: {self.is_new}") }
        }
    }
}

#[test]
fn state_pages_and_places_outlive_the_code() {
    let old = || {
        ui! {
            TabView {
                Tab("Rows", systemImage: "house") {
                    NavigationStack {
                        List { for i in 0..60 { NavigationLink("Row {i}") { Row(i, false) } } }.navigationTitle("Rows")
                    }
                }
                Tab("Other", systemImage: "star") { Text("Other") }
            }
        }
    };
    // The type of every container is another one here.
    let new = || {
        ui! {
            TabView {
                Tab("Rows", systemImage: "house") {
                    NavigationStack {
                        List { for i in 0..60 { NavigationLink("New row {i}") { Row(i, true).padding(4) } } }.navigationTitle("Rows").tint(.red)
                    }
                }
                Tab("Other", systemImage: "star") { VStack { Text("Another") Circle() } }
            }
        }
    };
    let (mut h, mut time) = (Snapshot::default().host(old), 0.0);
    settle(&mut h, &mut time);
    let list = h.accessibility().element("Row 3").unwrap().id;
    h.perform(list, AccessibilityAction::ScrollPage(None, true), time);
    settle(&mut h, &mut time);
    let first = |h: &mut Host| h.accessibility().elements().iter().find(|e| e.label.contains("ow ")).map(|e| (e.label.replace("New row", "Row"), e.frame));
    let place = first(&mut h);
    tap(&mut h, "Row 20", &mut time);
    tap(&mut h, "Add 0", &mut time);
    tap(&mut h, "Add 1", &mut time);

    h.set_root(new);
    settle(&mut h, &mut time);
    let shown = format!("{:?}", h.accessibility());
    assert!(shown.contains("New detail 20") && shown.contains("Add 2"), "{shown}");
    tap(&mut h, "Sheet", &mut time);
    h.set_root(old);
    settle(&mut h, &mut time);
    let shown = format!("{:?}", h.accessibility());
    assert!(shown.contains("Sheet, new: false"), "{shown}");
    h.go_back(time);
    settle(&mut h, &mut time);
    h.go_back(time);
    settle(&mut h, &mut time);
    assert_eq!(first(&mut h), place);
}
