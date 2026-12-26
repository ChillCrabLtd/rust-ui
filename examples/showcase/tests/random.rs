//! Goes through the showcase without a plan. Each walk is made of a number, and
//! is the same every time.
//!
//! `RUSTUI_FUZZ=1000 cargo test --release -p showcase --test random` takes longer.

use rustui::accessibility::AccessibilityAction;
use rustui::prelude::*;
use rustui::{Snapshot, TestApp};
use std::panic::{AssertUnwindSafe, catch_unwind};

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 8) as usize % n
    }
}

/// Takes some steps, and notes them.
fn walk(r: &mut Random, app: &mut TestApp, size: Size, steps: &mut Vec<String>) {
    for _ in 0..40 {
        let at = Point::new(r.below(size.width as usize) as f64, r.below(size.height as usize) as f64);
        match r.below(10) {
            0..=4 => {
                let tree = app.tree();
                let all = tree.elements();
                let Some(e) = (!all.is_empty()).then(|| all[r.below(all.len())]) else { continue };
                steps.push(format!("use {:?}", e.label));
                app.host.perform(e.id, AccessibilityAction::Activate, 0.0);
                app.wait(0.3);
            }
            5 => {
                steps.push(format!("tap {at:?}"));
                app.tap_at(at);
            }
            6 => {
                let to = Point::new(r.below(size.width as usize) as f64, r.below(size.height as usize) as f64);
                steps.push(format!("drag {at:?} {to:?}"));
                app.drag(at, to);
            }
            7 => {
                steps.push("scroll".into());
                app.scroll(if r.below(2) == 0 { Edge::BOTTOM } else { Edge::TOP });
            }
            8 => {
                steps.push("back".into());
                app.host.go_back(0.0);
                app.wait(0.3);
            }
            _ => {
                let text = ["a", "🦀", "12", "\n"][r.below(4)];
                if app.host.focused_field().is_some() {
                    steps.push(format!("type {text:?}"));
                    app.type_text(text);
                }
            }
        }
    }
}

#[test]
fn wherever_somebody_goes_it_keeps_working() {
    let walks = std::env::var("RUSTUI_FUZZ").ok().and_then(|n| n.parse().ok()).unwrap_or(6u64);
    for seed in 1..=walks {
        let mut r = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let size = [Size::new(402.0, 874.0), Size::new(1180.0, 820.0)][r.below(2)];
        let mut steps = Vec::new();
        let result = catch_unwind(AssertUnwindSafe(|| {
            let mut app = TestApp::on(Snapshot { size, ..Snapshot::default() }, showcase::Showcase);
            walk(&mut r, &mut app, size, &mut steps);
        }));
        assert!(result.is_ok(), "walk {seed} failed after {steps:#?}");
    }
}
