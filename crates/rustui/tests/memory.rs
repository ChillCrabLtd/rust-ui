//! An app that runs for a long time does not take more and more memory.
//!
//! `RUSTUI_ROUNDS=20000 cargo test --release -p rustui --test memory` runs for
//! hours of the app's time.

use rustui::TestApp;
use rustui::prelude::*;
use std::alloc::{GlobalAlloc, Layout as Room, System};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};

/// Counts the bytes that are in use.
struct Counting;
static USED: AtomicIsize = AtomicIsize::new(0);
// SAFETY: all the work is left to the system's allocator, with the same arguments.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, room: Room) -> *mut u8 {
        USED.fetch_add(room.size() as isize, Relaxed);
        // SAFETY: as the caller promises.
        unsafe { System.alloc(room) }
    }
    unsafe fn dealloc(&self, at: *mut u8, room: Room) {
        USED.fetch_sub(room.size() as isize, Relaxed);
        // SAFETY: as the caller promises, and it came from there.
        unsafe { System.dealloc(at, room) }
    }
}
#[global_allocator]
static MEMORY: Counting = Counting;

#[observable]
#[derive(Default)]
struct Model {
    items: Vec<String>,
}

/// Something of everything that comes and goes.
#[view]
struct Everything {
    #[state_object]
    model: Model,
    #[state(false)]
    sheet: bool,
    #[state]
    text: String,
    #[state(0)]
    round: i32,
}
impl View for Everything {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                List {
                    TextField("Text", text: $text)
                    Button("Sheet") { self.sheet = true }
                    Button("Next") { withAnimation { self.round += 1 } }
                    Text("Round {self.round}").contentTransition(.numericText())
                    NavigationLink("Page") {
                        ScrollView { LazyVStack { ForEach(0..500) { |i| Text("Line {i}").transition(.scale) } } }
                            .navigationTitle("Page")
                            .task { loop { sleep(std::time::Duration::from_secs(1)).await } }
                    }
                    ForEach(self.model.items.get(), id: |i| i.clone()) { |item| Text(item).transition(.move(edge: .leading)) }
                }
                .navigationTitle("Everything")
                .toolbar { Button("Add") { let n = self.round.get(); withAnimation { self.model.items.update(|all| { all.insert(0, format!("Item {n}")); all.truncate(5) }) } } }
            }
            .sheet(isPresented: $sheet) { VStack { Text("Inside"); TimelineView(.periodic(by: 1)) { |_| Text("Clock") }; Close() } }
        }
    }
}
#[view]
struct Close {
    #[environment]
    dismiss: Dismiss,
}
impl View for Close {
    fn body(self) -> impl View {
        ui! { Button("Close") { self.dismiss.call() } }
    }
}

/// The bytes in use, without what is kept to be fast.
fn used() -> isize {
    rustui::host::forget_what_can_be_made_again();
    USED.load(Relaxed)
}

fn round(app: &mut TestApp, i: usize) {
    app.tap("Next");
    app.tap("Add");
    app.tap("Text");
    app.type_text("abc");
    app.delete_text(3);
    app.tap("Sheet");
    app.tap("Close");
    app.tap("Page");
    app.scroll(Edge::BOTTOM);
    app.go_back();
    let size = if i.is_multiple_of(2) { Size::new(402.0, 874.0) } else { Size::new(1180.0, 820.0) };
    app.host.resize(size, Insets::ZERO);
    app.settle();
}

/// All threads count together, so the tests take turns.
static TURN: Mutex<()> = Mutex::new(());
fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn memory_does_not_grow() {
    let _turn = turn();
    let rounds = std::env::var("RUSTUI_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(60);
    let mut app = TestApp::new(Everything);
    // Until caches are full and buffers have their size.
    (0..20).for_each(|i| round(&mut app, i));
    let before = used();
    (0..rounds).for_each(|i| round(&mut app, i));
    let grown = used() - before;
    println!("{} kB in use, {grown} bytes more after {rounds} rounds", before / 1024);
    assert!(grown < 64 * 1024, "{grown} bytes more after {rounds} rounds");
}

/// A view that is gone leaves nothing behind.
#[test]
fn an_app_that_ends_gives_its_memory_back() {
    let _turn = turn();
    let run = || {
        let mut app = TestApp::new(Everything);
        round(&mut app, 0);
    };
    (0..5).for_each(|_| run());
    let before = used();
    (0..20).for_each(|_| run());
    let grown = used() - before;
    println!("{grown} bytes more after 20 apps");
    assert!(grown < 64 * 1024, "{grown} bytes more after 20 apps");
}

/// Each step that can be undone keeps the text as it was.
#[test]
fn long_text_can_be_changed_often() {
    use rustui::editing::TextEvent;
    let _turn = turn();
    let text = State::new("Some words. ".repeat(10_000));
    let mut app = TestApp::new(move || TextEditor(text).accessibility_label("Long"));
    app.tap("Long");
    let before = used();
    for i in 0..400 {
        app.host.text_event(if i % 2 == 0 { TextEvent::Insert("a".into()) } else { TextEvent::Delete(rustui::editing::Motion::Left) }, 10.0);
    }
    let grown = used() - before;
    assert!(grown < 10 << 20, "{} kB more after 400 changes", grown / 1024);
}
