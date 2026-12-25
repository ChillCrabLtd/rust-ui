//! Asynchronous work of views.

use rustui::Snapshot;
use rustui::host::{Host, NextFrame};
use rustui::prelude::*;
use rustui::task::Task;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

type Log = Rc<RefCell<Vec<String>>>;
fn take(log: &Log) -> String {
    log.take().join(" ")
}
/// Notes when the work is dropped, finished or not.
struct Guard(Log, String);
impl Drop for Guard {
    fn drop(&mut self) {
        self.0.borrow_mut().push(format!("end{}", self.1));
    }
}
/// Draws frames until something happened in the background.
fn wait(h: &mut Host, done: impl Fn() -> bool) {
    for i in 0..2000 {
        h.frame(100.0 + f64::from(i) / 1000.0);
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("nothing happened");
}

#[test]
fn a_task_writes_state_and_ends_with_its_view() {
    #[view]
    struct Loads {
        log: Log,
        #[state("loading")]
        text: String,
    }
    impl View for Loads {
        fn body(self) -> impl View {
            self.log.borrow_mut().push(self.text.get());
            ui! {
                Text("{self.text}").task {
                    let _guard = Guard(self.log.clone(), String::new());
                    self.text = "first";
                    sleep(Duration::from_secs(1)).await;
                    self.text = "second";
                    sleep(Duration::from_secs(1)).await;
                    self.text = "third";
                }
            }
        }
    }
    let (log, shown) = (Log::default(), State::new(true));
    let l = log.clone();
    let mut h = Snapshot::default().host(move || shown.get().then(|| Loads(l.clone())));
    assert_eq!(h.frame(1.0).1, NextFrame::At(2.0), "the app sleeps until the task goes on");
    assert_eq!(take(&log), "loading first");
    h.frame(1.5);
    assert_eq!(take(&log), "");
    h.frame(2.0);
    assert_eq!(take(&log), "second");
    shown.set(false);
    h.frame(2.5);
    assert_eq!(take(&log), "end", "cancelled in the middle");
    assert_eq!(h.frame(9.0).1, NextFrame::Idle);
    assert_eq!(take(&log), "");
}

#[test]
fn a_new_id_replaces_the_work_so_only_the_latest_result_counts() {
    #[view]
    struct Search {
        log: Log,
        query: State<String>,
        #[state]
        result: String,
    }
    impl View for Search {
        fn body(self) -> impl View {
            ui! {
                Text("{self.result}").task(id: self.query.get()) {
                    let query = self.query.get();
                    let _guard = Guard(self.log.clone(), query.clone());
                    // Waits for a pause in typing.
                    sleep(Duration::from_millis(300)).await;
                    self.log.borrow_mut().push(format!("search-{query}"));
                    self.result = query.clone();
                }
            }
        }
    }
    let (log, query) = (Log::default(), State::new("r".to_string()));
    let l = log.clone();
    let mut h = Snapshot::default().host(move || Search(l.clone(), query));
    h.frame(1.0);
    for (i, text) in ["ru", "rus", "rust"].into_iter().enumerate() {
        query.set(text);
        h.frame(1.1 + i as f64 * 0.1);
    }
    assert_eq!(take(&log), "endr endru endrus");
    h.frame(1.5);
    assert_eq!(take(&log), "");
    h.frame(1.61);
    assert_eq!(take(&log), "search-rust endrust");
    query.update(|_| {});
    h.frame(2.0);
    h.frame(3.0);
    assert_eq!(take(&log), "", "the same value again changes nothing");
}

#[test]
fn background_work_can_be_awaited() {
    let done = State::new(0);
    let mut h = Snapshot::default().host(move || {
        Text(format!("{done}")).task(move || async move {
            let main = std::thread::current().id();
            let (sum, thread) = detached(|| ((1..=10).sum::<i32>(), std::thread::current().id())).await;
            assert!(thread != main && std::thread::current().id() == main);
            done.set(sum);
        })
    });
    wait(&mut h, || done.get() == 55);
}

#[test]
fn tasks_outside_views_go_on_until_cancelled() {
    let steps = Rc::new(Cell::new(0));
    let mut h = Snapshot::default().host(|| Text("x"));
    h.frame(1.0);
    let s = steps.clone();
    let task = Task::new(async move {
        loop {
            s.set(s.get() + 1);
            sleep(Duration::from_secs(1)).await;
        }
    });
    assert_eq!(steps.get(), 1, "it starts at once");
    (2..5).for_each(|t| _ = h.frame(f64::from(t)));
    assert_eq!(steps.get(), 4);
    task.cancel();
    (5..9).for_each(|t| _ = h.frame(f64::from(t)));
    assert_eq!((steps.get(), Rc::strong_count(&steps)), (4, 1));
}

#[test]
fn a_runtime_can_wrap_every_poll() {
    thread_local! {
        static INSIDE: Cell<bool> = const { Cell::new(false) };
    }
    rustui::task::set_context(|poll| {
        INSIDE.set(true);
        poll();
        INSIDE.set(false);
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    let mut h = Snapshot::default().host(|| Text("x"));
    h.frame(1.0);
    let _ = Task::new(async move {
        s.borrow_mut().push(INSIDE.get());
        sleep(Duration::from_secs(1)).await;
        s.borrow_mut().push(INSIDE.get());
    });
    h.frame(2.0);
    assert_eq!(*seen.borrow(), [true, true]);
    assert!(!INSIDE.get());
}
