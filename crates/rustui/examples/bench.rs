//! How long updates take without a window or GPU, and how many bodies they run:
//! `cargo run --release -p rustui --example bench`.

use rustui::Snapshot;
use rustui::geometry::{Point, Vec2};
use rustui::host::Host;
use rustui::prelude::*;
use std::cell::Cell;
use std::time::Instant;

thread_local! {
    static BODIES: Cell<usize> = const { Cell::new(0) };
}
fn count_body() {
    BODIES.set(BODIES.get() + 1);
}

#[view]
struct Row {
    number: usize,
    #[state(0)]
    count: i32,
}
impl View for Row {
    fn body(self) -> impl View {
        count_body();
        ui! {
            HStack {
                VStack(alignment: .leading) {
                    Text("Row {self.number}").font(.headline)
                    Text("Tapped {self.count} times").font(.subheadline).foregroundStyle(.secondary)
                }
                Spacer()
                Image(systemName: "chevron.right").foregroundStyle(.tertiary)
            }
            .contentTap(self.count)
        }
    }
}
trait ContentTap: View {
    fn content_tap(self, mut count: State<i32>) -> impl View {
        self.background(Color::WHITE).on_tap_gesture(move || count += 1)
    }
}
impl<V: View> ContentTap for V {}

#[view]
struct Rows {
    count: usize,
    list: bool,
    #[state(0)]
    header: i32,
}
impl View for Rows {
    fn body(self) -> impl View {
        count_body();
        let rows = self.count;
        ui! {
            VStack(spacing: 0) {
                Text("Header {self.header}").frame(height: 40).onTapGesture { self.header += 1 }
                if self.list {
                    List { ForEach(0..rows) { |i| Row(i) } }
                } else {
                    ScrollView { VStack { ForEach(0..rows) { |i| Row(i) } } }
                }
            }
        }
    }
}

/// Text that changes in many places at once.
#[view]
struct Wall {
    #[state(0)]
    tick: i32,
}
impl View for Wall {
    fn body(self) -> impl View {
        count_body();
        ui! {
            VStack(spacing: 2) {
                for row in 0..30 {
                    HStack(spacing: 4) {
                        for column in 0..8 { Text("{row * column + self.tick.get()}").font(.caption) }
                    }
                }
            }
            .onTapGesture { self.tick += 1 }
        }
    }
}

/// Shapes that all move at the same time.
#[view]
struct Dance {
    #[state(false)]
    moved: bool,
}
impl View for Dance {
    fn body(self) -> impl View {
        count_body();
        ui! {
            VStack(spacing: 2) {
                for row in 0..25 {
                    Rectangle().fill(.blue).frame(width: if self.moved.get() { 40.0 + row as f64 * 8.0 } else { 300.0 }, height: 20)
                }
            }
            .onTapGesture { withAnimation(.linear(duration: 100.0)) { self.moved.toggle() } }
        }
    }
}

fn tap(h: &mut Host, x: f64, y: f64, t: f64) {
    h.pointer_down(Point::new(x, y), t);
    h.pointer_up(Point::new(x, y), t);
}

/// Runs `step` before each of 60 frames and prints the median time of a frame.
fn measure(name: &str, h: &mut Host, step: impl Fn(&mut Host, f64)) {
    let mut times = Vec::new();
    BODIES.set(0);
    for i in 0..60 {
        let t = 10.0 + i as f64 / 60.0;
        let start = Instant::now();
        step(h, t);
        h.frame(t);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let bodies = BODIES.get() as f64 / 60.0;
    times.sort_by(f64::total_cmp);
    println!("{name:<34} {:>8.3} ms   worst {:>8.3} ms   {bodies:>8.1} bodies", times[30], times[59]);
}

fn open<V: View>(name: &str, root: impl Fn() -> V + 'static) -> Host {
    BODIES.set(0);
    let start = Instant::now();
    let mut h = Snapshot::default().host(root);
    h.frame(0.0);
    println!("{:<34} {:>8.3} ms {:>31} bodies", format!("{name}: open"), start.elapsed().as_secs_f64() * 1000.0, BODIES.get());
    (1..4).for_each(|i| _ = h.frame(i as f64));
    h
}

fn main() {
    for (name, count, list) in [("2 000 rows in a stack", 2000, false), ("2 000 rows in a List", 2000, true), ("100 000 rows in a List", 100_000, true)] {
        let mut h = open(name, move || Rows(count, list));
        measure("  a row's own state changes", &mut h, |h, t| tap(h, 100.0, 200.0, t));
        measure("  the parent's state changes", &mut h, |h, t| tap(h, 201.0, 80.0, t));
        measure("  scrolling", &mut h, |h, t| h.wheel(Point::new(200.0, 400.0), Vec2::new(0.0, -20.0), t));
        measure("  flinging", &mut h, |h, t| h.wheel(Point::new(200.0, 400.0), Vec2::new(0.0, -900.0), t));
    }
    let mut h = open("240 changing texts", Wall);
    measure("  every text changes", &mut h, |h, t| tap(h, 201.0, 440.0, t));
    let mut h = open("25 animated shapes", Dance);
    tap(&mut h, 201.0, 440.0, 9.0);
    measure("  animating", &mut h, |_, _| {});
}
