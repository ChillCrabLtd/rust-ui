//! Asynchronous work, on the main thread and off it.
//!
//! Futures given to `.task { .. }` run on the main thread between frames, so
//! they can read and write state directly, and stop when their view goes away.
//! They work with any library whose futures do not need a runtime of their own.
//! For those that do, such as Tokio's, let polling happen inside it once:
//!
//! ```ignore
//! static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().unwrap());
//! rustui::task::set_context(|poll| {
//!     let _guard = RUNTIME.enter();
//!     poll();
//! });
//! ```

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, ThreadId};
use std::time::Duration;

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
type Enter = Box<dyn Fn(&mut dyn FnMut()) + Send + Sync>;
static CONTEXT: OnceLock<Enter> = OnceLock::new();
pub(crate) type LocalFuture = Pin<Box<dyn Future<Output = ()>>>;

thread_local! {
    static COMPLETIONS: RefCell<HashMap<u64, Completion>> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(0) };
    /// Unfinished tasks. A task that is being polled is taken out meanwhile.
    static TASKS: RefCell<HashMap<u64, Option<LocalFuture>>> = RefCell::default();
    static TIMERS: RefCell<Vec<(f64, Waker)>> = RefCell::default();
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

/// Runs every poll of a task through `enter`, which has to call the function it
/// is given once. Only the first call for the whole app counts.
pub fn set_context(enter: impl Fn(&mut dyn FnMut()) + Send + Sync + 'static) {
    let _ = CONTEXT.set(Box::new(enter));
}

/// Asynchronous work on the main thread, like SwiftUI's `Task`. It goes on
/// until it is finished or cancelled, whether this handle is kept or not.
///
/// Prefer `.task { .. }`, which ties the work to a view.
#[derive(Debug)]
pub struct Task {
    id: u64,
    /// Only the main thread can cancel it.
    thread: PhantomData<*const ()>,
}
struct Alarm {
    id: u64,
    thread: ThreadId,
}
impl Wake for Alarm {
    fn wake(self: Arc<Self>) {
        let id = self.id;
        enqueue(Job { thread: Some(self.thread), run: Box::new(move || poll(id)) });
    }
}
impl Task {
    /// Starts at once, and runs up to the first `.await` that has to wait.
    /// Call it from the main thread.
    pub fn new(work: impl Future<Output = ()> + 'static) -> Self {
        let id = NEXT.replace(NEXT.get() + 1);
        TASKS.with_borrow_mut(|t| t.insert(id, Some(Box::pin(work))));
        poll(id);
        Task { id, thread: PhantomData }
    }
    /// Drops the work where it is waiting. Does nothing once it is finished.
    pub fn cancel(&self) {
        // Dropped outside the borrow, as its destructor may start or stop others.
        let _dropped = TASKS.with_borrow_mut(|t| t.remove(&self.id));
    }
}
fn poll(id: u64) {
    let Some(mut work) = TASKS.with_borrow_mut(|t| t.get_mut(&id).and_then(Option::take)) else { return };
    let waker = Waker::from(Arc::new(Alarm { id, thread: thread::current().id() }));
    let mut result = Poll::Pending;
    let mut run = || result = work.as_mut().poll(&mut Context::from_waker(&waker));
    match CONTEXT.get() {
        Some(enter) => enter(&mut run),
        None => run(),
    }
    let _finished = TASKS.with_borrow_mut(|t| match result {
        Poll::Ready(()) => {
            t.remove(&id);
            Some(work)
        }
        // Unless it was cancelled from within.
        Poll::Pending => match t.get_mut(&id) {
            Some(place) => place.replace(work),
            None => Some(work),
        },
    });
}

/// A task that is cancelled when this is dropped.
pub(crate) struct Tied(pub Task);
impl Drop for Tied {
    fn drop(&mut self) {
        // The thread may be ending, and its tasks with it.
        let _dropped = TASKS.try_with(|t| t.borrow_mut().remove(&self.0.id));
    }
}

/// Waits without blocking anything, for use in tasks. With `.task(id: ..)` it
/// makes work wait until input pauses.
pub fn sleep(duration: Duration) -> Sleep {
    Sleep { duration, until: None, thread: PhantomData }
}
pub struct Sleep {
    duration: Duration,
    until: Option<f64>,
    /// The clock is that of the main thread.
    thread: PhantomData<*const ()>,
}
impl Future for Sleep {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let now = crate::element::now();
        let wanted = now + self.duration.as_secs_f64();
        let until = *self.until.get_or_insert(wanted);
        if now >= until {
            return Poll::Ready(());
        }
        TIMERS.with_borrow_mut(|t| t.push((until, cx.waker().clone())));
        Poll::Pending
    }
}
/// Wakes tasks whose time has come, and returns when the next one is due.
pub(crate) fn check_timers() -> Option<f64> {
    let now = crate::element::now();
    let due: Vec<_> = TIMERS.with_borrow_mut(|t| t.extract_if(.., |(at, _)| *at <= now).collect());
    due.into_iter().for_each(|(_, waker)| waker.wake());
    TIMERS.with_borrow(|t| t.iter().map(|(at, _)| *at).reduce(f64::min))
}

/// Runs `work` on a thread of its own, and waits for the result without
/// blocking the main thread: `let photo = detached(move || decode(&data)).await`.
/// The work runs to its end even if nobody waits for it any more.
pub fn detached<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> impl Future<Output = T> + Send {
    struct Shared<T> {
        result: Option<T>,
        waiting: Option<Waker>,
    }
    let shared = Arc::new(Mutex::new(Shared { result: None, waiting: None }));
    let sender = shared.clone();
    thread::spawn(move || {
        let result = work();
        let mut s = sender.lock().unwrap_or_else(|e| e.into_inner());
        s.result = Some(result);
        if let Some(w) = s.waiting.take() {
            w.wake();
        }
    });
    std::future::poll_fn(move |cx| {
        let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
        match s.result.take() {
            Some(r) => Poll::Ready(r),
            None => {
                s.waiting = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    })
}

pub(crate) fn drain() {
    let mine: Vec<Job> = QUEUE.lock().unwrap_or_else(|e| e.into_inner()).extract_if(.., |j| j.is_mine()).collect();
    mine.into_iter().for_each(|j| (j.run)());
}
pub(crate) fn pending() -> bool {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner()).iter().any(Job::is_mine)
}
