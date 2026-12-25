//! Moving work off the main thread and its results back on.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::thread::{self, ThreadId};

struct Job {
    /// The UI thread this must run on, if it matters.
    thread: Option<ThreadId>,
    run: Box<dyn FnOnce() + Send>,
}
impl Job {
    fn is_mine(&self) -> bool {
        self.thread.is_none_or(|t| t == thread::current().id())
    }
}
type Completion = Box<dyn FnOnce(Box<dyn Any + Send>)>;

static QUEUE: Mutex<Vec<Job>> = Mutex::new(Vec::new());
static WAKER: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

thread_local! {
    static COMPLETIONS: RefCell<HashMap<u64, Completion>> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// Lets the platform be told that work is waiting for the main thread.
pub fn set_waker(wake: impl Fn() + Send + Sync + 'static) {
    let _ = WAKER.set(Box::new(wake));
}

/// Queues `f` to run on the main thread. Callable from any thread.
pub fn run_on_main(f: impl FnOnce() + Send + 'static) {
    enqueue(Job { thread: None, run: Box::new(f) });
}

fn enqueue(job: Job) {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner()).push(job);
    if let Some(wake) = WAKER.get() {
        wake();
    }
}

/// Runs `work` on a background thread, then `then` with its result on the main
/// thread, where it can write to state. Call it from the main thread.
pub fn spawn<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(T) + 'static) {
    let id = NEXT.replace(NEXT.get() + 1);
    let completion: Completion = Box::new(move |r| then(*r.downcast().expect("the result has the type of the task")));
    COMPLETIONS.with_borrow_mut(|c| c.insert(id, completion));
    let ui = thread::current().id();
    thread::spawn(move || {
        let result: Box<dyn Any + Send> = Box::new(work());
        let run = Box::new(move || {
            if let Some(f) = COMPLETIONS.with_borrow_mut(|c| c.remove(&id)) {
                f(result);
            }
        });
        enqueue(Job { thread: Some(ui), run });
    });
}

pub(crate) fn drain() {
    let mine: Vec<Job> = QUEUE.lock().unwrap_or_else(|e| e.into_inner()).extract_if(.., |j| j.is_mine()).collect();
    mine.into_iter().for_each(|j| (j.run)());
}
pub(crate) fn pending() -> bool {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner()).iter().any(Job::is_mine)
}
