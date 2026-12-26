//! `State`, `Binding` and `Environment`: the data flow half of the framework.
//!
//! State values live in a thread-local arena. A [`State`] is a small `Copy`
//! handle into it, so closures can capture it without cloning.
//!
//! Every value remembers the components that read it while they were being
//! built, and changing it marks exactly those to run again.

use crate::animation::Animation;
use crate::element::Id;
pub use crate::storage::{AppStorage, AppStorageValue};
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::marker::PhantomData;
use std::ops::{AddAssign, DivAssign, MulAssign, SubAssign};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct SlotId {
    index: u32,
    generation: u32,
}

struct Slot {
    generation: u32,
    value: Option<Rc<dyn Any>>,
}

#[derive(Default)]
struct Arena {
    slots: Vec<Slot>,
    free: Vec<u32>,
    /// Slots created while a body is being evaluated and not yet claimed by an
    /// identity. Anything left here after a rebuild is garbage.
    unclaimed: Vec<SlotId>,
}

thread_local! {
    static ARENA: RefCell<Arena> = RefCell::default();
    static BUILDING: Cell<bool> = const { Cell::new(false) };
    /// How often [`invalidate`] was called. Each host compares it with the last
    /// one it saw, so several can share a thread.
    static EVERYTHING: Cell<u64> = const { Cell::new(0) };
    static REPAINT: Cell<bool> = const { Cell::new(true) };
    static TRANSACTION: Cell<Option<Animation>> = const { Cell::new(None) };
    static PENDING: Cell<Option<Animation>> = const { Cell::new(None) };
    static COMPLETIONS: RefCell<Vec<Completion>> = RefCell::default();
    static MARKS: RefCell<HashMap<Scope, Mark>> = RefCell::default();
    static MARK_COUNT: Cell<u64> = const { Cell::new(0) };
    static READER: Cell<Option<Scope>> = const { Cell::new(None) };
    static READS: RefCell<Vec<Rc<Readers>>> = RefCell::default();
}

/// A component of one of the hosts on this thread.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Scope {
    pub host: u32,
    pub id: Id,
}

/// What a component needs before the next frame.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Mark {
    /// Its views stay as they are, but have to be laid out again.
    Layout,
    /// It has to be built again.
    Build,
}

impl Scope {
    /// The component being built.
    pub fn current() -> Option<Scope> {
        READER.get()
    }
    /// Builds the component again before the next frame.
    pub fn refresh(self) {
        self.mark(Mark::Build);
    }
    pub fn mark(self, mark: Mark) {
        MARKS.with_borrow_mut(|m| {
            let entry = m.entry(self).or_insert(mark);
            *entry = mark.max(*entry);
        });
        MARK_COUNT.set(MARK_COUNT.get() + 1);
        if let Some(animation) = TRANSACTION.get() {
            PENDING.set(Some(animation));
        }
    }
    pub fn needs(self) -> Option<Mark> {
        MARKS.with_borrow(|m| m.get(&self).copied())
    }
    pub fn clear(self) {
        MARKS.with_borrow_mut(|m| m.remove(&self));
    }
}
/// The marked components of a host.
pub(crate) fn marked(host: u32) -> Vec<(Id, Mark)> {
    MARKS.with_borrow(|m| m.iter().filter(|(s, _)| s.host == host).map(|(s, m)| (s.id, *m)).collect())
}
pub(crate) fn is_marked(host: u32) -> bool {
    MARKS.with_borrow(|m| m.keys().any(|s| s.host == host))
}
/// Changes whenever a component is marked.
pub(crate) fn mark_count() -> u64 {
    MARK_COUNT.get()
}
/// Forgets a host that is going away.
pub(crate) fn unmark_all(host: u32) {
    _ = MARKS.try_with(|m| m.borrow_mut().retain(|s, _| s.host != host));
}

/// The components that read a value when they were last built.
#[derive(Default)]
pub(crate) struct Readers(RefCell<HashSet<Scope>>);
impl Readers {
    fn track(self: &Rc<Self>) {
        if let Some(scope) = READER.get()
            && self.0.borrow_mut().insert(scope)
        {
            READS.with_borrow_mut(|r| r.push(self.clone()));
        }
    }
    fn changed(&self) {
        self.0.borrow().iter().for_each(|s| s.mark(Mark::Build));
        // Paint may read the value too, and is not tracked.
        request_repaint();
    }
    pub fn forget(&self, scope: Scope) {
        self.0.borrow_mut().remove(&scope);
    }
}
/// Runs `f` as the build of `scope`, and returns what it read.
pub(crate) fn tracking<R>(scope: Scope, f: impl FnOnce() -> R) -> (R, Vec<Rc<Readers>>) {
    let reader = READER.replace(Some(scope));
    let reads = READS.take();
    let result = f();
    READER.set(reader);
    (result, READS.replace(reads))
}

/// Tells whether two values are equal.
#[doc(hidden)]
pub type Same<T> = Option<fn(&T, &T) -> bool>;
/// Finds `==` for the type of a field, if it has one. Rust picks the first of the
/// traits below that fits, as it needs one reference less. This only works where
/// the type is written out, which is why the macros do it.
#[doc(hidden)]
pub struct Equality<T>(pub PhantomData<fn(T)>);
#[doc(hidden)]
pub trait HasEquality<T> {
    fn same(&self) -> Same<T>;
}
impl<T: PartialEq> HasEquality<T> for &Equality<T> {
    fn same(&self) -> Same<T> {
        Some(T::eq)
    }
}
#[doc(hidden)]
pub trait HasNoEquality<T> {
    fn same(&self) -> Same<T>;
}
impl<T> HasNoEquality<T> for Equality<T> {
    fn same(&self) -> Same<T> {
        None
    }
}

/// A value that knows who read it.
struct Tracked<T> {
    value: RefCell<T>,
    readers: Rc<Readers>,
    same: Same<T>,
}
impl<T> Tracked<T> {
    fn new(value: T, same: Same<T>) -> Self {
        Tracked { value: RefCell::new(value), readers: Rc::default(), same }
    }
    /// Puts another value in place. As in SwiftUI, nothing runs again for one
    /// that is equal.
    fn replace(&self, value: T) {
        let equal = self.same.is_some_and(|same| same(&self.value.borrow(), &value));
        // The old value is dropped after the update, as it may touch others.
        let _old = self.value.replace(value);
        if !equal {
            self.readers.changed();
        }
    }
    fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.readers.track();
        f(&self.value.borrow())
    }
    fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let result = f(&mut self.value.borrow_mut());
        self.readers.changed();
        result
    }
}

/// A field of an `#[observable]` model. Copies share the value, and the views
/// that read it run again when it changes.
pub struct Observed<T>(Rc<Tracked<T>>);
impl<T> Clone for Observed<T> {
    fn clone(&self) -> Self {
        Observed(self.0.clone())
    }
}
impl<T: 'static> Observed<T> {
    /// Starts with a value. The macros `#[state]` and `#[observable]` do this for you.
    pub fn new(value: T) -> Self {
        Self::comparing(value, None)
    }
    #[doc(hidden)]
    pub fn comparing(value: T, same: Same<T>) -> Self {
        Observed(Rc::new(Tracked::new(value, same)))
    }
    /// Reads the value in place.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.0.with(f)
    }
    /// Mutates the value in place, and runs the views that read it again.
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        self.0.update(f)
    }
    /// Replaces the value, and runs the views that read it again unless it is
    /// equal to the last one.
    pub fn set(&self, value: impl Into<T>) {
        self.0.replace(value.into());
    }
    /// Reads without being told about changes.
    pub(crate) fn peek<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.0.value.borrow())
    }
}
impl<T: Clone + 'static> Observed<T> {
    /// A copy of the value. A view that reads it runs again when it changes.
    pub fn get(&self) -> T {
        self.with(T::clone)
    }
    /// A two-way connection to this field, equivalent to `$model.field`.
    pub fn binding(&self) -> Binding<T> {
        let (read, write) = (self.clone(), self.clone());
        let source = Some(fingerprint(&("observed", Rc::as_ptr(&self.0) as usize)));
        Binding { source, ..Binding::new(move || read.get(), move |v| write.set(v)) }
    }
}
impl Observed<bool> {
    /// Turns true into false and back.
    pub fn toggle(&self) {
        self.update(|v| *v = !*v);
    }
}

/// An `#[observable]` model that a view makes when it first appears and keeps
/// for as long as it is shown, like SwiftUI's `@StateObject`.
pub struct StateObject<T: 'static> {
    make: Rc<dyn Fn() -> T>,
    value: Option<Rc<T>>,
}
impl<T> Clone for StateObject<T> {
    fn clone(&self) -> Self {
        StateObject { make: self.make.clone(), value: self.value.clone() }
    }
}
impl<T: 'static> StateObject<T> {
    /// Makes the value when the view appears. `#[state_object]` does this for you.
    pub fn new(make: impl Fn() -> T + 'static) -> Self {
        StateObject { make: Rc::new(make), value: None }
    }
    pub(crate) fn connect(&mut self, storage: impl FnOnce(&dyn Fn() -> T) -> Rc<T>) {
        // What the model reads to set itself up is not read by the view.
        self.value = Some(untracked(|| storage(&*self.make)));
    }
}
impl<T> std::ops::Deref for StateObject<T> {
    type Target = T;
    #[track_caller]
    fn deref(&self) -> &T {
        self.value.as_deref().expect("a model is made when its view appears, and can be used from `body` on")
    }
}
fn untracked<R>(f: impl FnOnce() -> R) -> R {
    let reader = READER.replace(None);
    let result = f();
    READER.set(reader);
    result
}

fn alloc(value: Rc<dyn Any>) -> SlotId {
    ARENA.with_borrow_mut(|a| {
        let id = match a.free.pop() {
            Some(index) => {
                let slot = &mut a.slots[index as usize];
                slot.value = Some(value);
                SlotId { index, generation: slot.generation }
            }
            None => {
                a.slots.push(Slot { generation: 0, value: Some(value) });
                SlotId { index: a.slots.len() as u32 - 1, generation: 0 }
            }
        };
        if BUILDING.get() {
            a.unclaimed.push(id);
        }
        id
    })
}

pub(crate) fn release(id: SlotId) {
    // The value is dropped outside the borrow: its destructor may touch state.
    // At the end of a thread all of it may be gone already.
    let _dropped = ARENA.try_with(|a| {
        let a = &mut *a.borrow_mut();
        let slot = a.slots.get_mut(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        slot.generation = slot.generation.wrapping_add(1);
        a.free.push(id.index);
        slot.value.take()
    });
}

fn lookup(id: SlotId) -> Option<Rc<dyn Any>> {
    ARENA.with_borrow(|a| {
        let slot = a.slots.get(id.index as usize)?;
        if slot.generation == id.generation { slot.value.clone() } else { None }
    })
}

/// Marks the start of a rebuild. States created until [`end_build`] are
/// temporary unless an identity claims them.
pub(crate) fn begin_build() {
    BUILDING.set(true);
}

pub(crate) fn end_build() {
    BUILDING.set(false);
    let stale = ARENA.with_borrow_mut(|a| std::mem::take(&mut a.unclaimed));
    stale.into_iter().for_each(release);
}

fn claim(id: SlotId) {
    ARENA.with_borrow_mut(|a| {
        if let Some(i) = a.unclaimed.iter().rposition(|x| *x == id) {
            a.unclaimed.swap_remove(i);
        }
    });
}

/// Forgets what was going on when a view or an action panicked.
pub(crate) fn recover() {
    READER.set(None);
    READS.take();
    TRANSACTION.set(None);
    PENDING.set(None);
    end_build();
}

#[cfg(test)]
pub(crate) fn live_slots() -> usize {
    ARENA.with_borrow(|a| a.slots.iter().filter(|s| s.value.is_some()).count())
}

/// Runs every body again before the next frame. Changes to state do not need
/// this: they run the bodies that read it.
pub fn invalidate() {
    EVERYTHING.set(EVERYTHING.get() + 1);
    if let Some(animation) = TRANSACTION.get() {
        PENDING.set(Some(animation));
    }
}
/// Requests a new frame without evaluating any body.
pub fn request_repaint() {
    REPAINT.set(true);
}
/// Counts calls of [`invalidate`].
pub(crate) fn invalidations() -> u64 {
    EVERYTHING.get()
}
pub(crate) fn wants_repaint() -> bool {
    REPAINT.get()
}
pub(crate) fn take_repaint() -> bool {
    REPAINT.replace(false)
}
pub(crate) fn take_transaction() -> Option<Animation> {
    PENDING.replace(None)
}

/// Runs `body`; every visual change caused by the state it writes animates.
///
/// The equivalent of SwiftUI's `withAnimation`.
pub fn with_animation<R>(animation: Animation, body: impl FnOnce() -> R) -> R {
    let previous = TRANSACTION.replace(Some(animation));
    let result = body();
    TRANSACTION.set(previous);
    result
}

/// The same, and calls `completion` when the animation seems to be done: a
/// spring may still settle for a moment. At once if nothing on screen changed.
///
/// In `ui!`: `withAnimation(.bouncy) { .. } completion: { .. }`.
pub fn with_animation_completion<R>(animation: Animation, body: impl FnOnce() -> R, completion: impl FnOnce() + 'static) -> R {
    let result = with_animation(animation, body);
    COMPLETIONS.with_borrow_mut(|c| c.push((animation, Box::new(completion))));
    request_repaint();
    result
}
pub(crate) type Completion = (Animation, Box<dyn FnOnce()>);
/// What waits for the animations of the next update.
pub(crate) fn take_completions() -> Vec<Completion> {
    COMPLETIONS.take()
}

/// The animation of the [`with_animation`] that is running.
pub(crate) fn current_animation() -> Option<Animation> {
    TRANSACTION.get()
}

/// Mutable state owned by a view, equivalent to SwiftUI's `@State`.
///
/// The value belongs to the view's *identity*, not to the struct: it survives
/// re-evaluation of the parent and is dropped when the view leaves the tree.
pub struct State<T: 'static> {
    id: SlotId,
    marker: PhantomData<*const T>,
}

impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for State<T> {}

impl<T: 'static> State<T> {
    /// Starts with a value. The macros `#[state]` and `#[observable]` do this for you.
    pub fn new(value: T) -> Self {
        Self::comparing(value, None)
    }
    #[doc(hidden)]
    pub fn comparing(value: T, same: Same<T>) -> Self {
        State { id: alloc(Rc::new(Tracked::new(value, same))), marker: PhantomData }
    }

    fn cell(&self) -> Option<Rc<Tracked<T>>> {
        lookup(self.id)?.downcast().ok()
    }

    /// Reads the value in place.
    ///
    /// # Panics
    /// If the owning view has left the tree. Use [`State::is_alive`] in
    /// callbacks that can outlive the view.
    #[track_caller]
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.cell().expect("State was read after its view left the tree").with(f)
    }

    /// Mutates the value in place, and runs the views that read it again. Does
    /// nothing if the owning view has left the tree.
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        Some(self.cell()?.update(f))
    }

    /// Replaces the value, and runs the views that read it again. For a state
    /// declared with `#[state]` whose type has `==`, nothing runs again if the
    /// new value is equal to the last one.
    pub fn set(&self, value: impl Into<T>) {
        if let Some(cell) = self.cell() {
            cell.replace(value.into());
        }
    }

    pub(crate) fn same_source(&self, other: &Self) -> bool {
        self.id == other.id
    }

    /// Whether the view that the state belongs to is still there.
    pub fn is_alive(&self) -> bool {
        lookup(self.id).is_some()
    }

    /// Connects this handle to the storage of `(identity, index)`, creating it
    /// from the current value the first time that identity appears.
    pub(crate) fn connect(&mut self, storage: &mut Vec<SlotId>, index: usize) {
        match storage.get(index) {
            // New code may have another type in this place.
            #[cfg(debug_assertions)]
            Some(existing) if lookup(*existing).is_some_and(|v| !v.is::<Tracked<T>>()) => {
                claim(self.id);
                release(std::mem::replace(&mut storage[index], self.id));
            }
            Some(existing) => {
                // The freshly constructed initial value is discarded, unless
                // the handle was created outside a body and is still shared.
                self.id = *existing;
            }
            None => {
                claim(self.id);
                storage.push(self.id);
            }
        }
    }
}

impl<T: Clone + 'static> State<T> {
    /// A copy of the value. A view that reads it runs again when it changes.
    #[track_caller]
    pub fn get(&self) -> T {
        self.with(T::clone)
    }

    /// A two-way connection to this state, equivalent to `$value`.
    pub fn binding(&self) -> Binding<T> {
        let state = *self;
        Binding { source: Some(fingerprint(&self.id)), ..Binding::new(move || state.get(), move |v| state.set(v)) }
    }
}

impl<T: Clone + 'static> State<T> {
    #[doc(hidden)]
    pub fn __field<U: Clone + 'static>(&self, get: fn(&T) -> &U, get_mut: fn(&mut T) -> &mut U) -> Binding<U> {
        self.binding().__field(get, get_mut)
    }
}
impl State<bool> {
    /// Turns true into false and back.
    pub fn toggle(&self) {
        self.update(|v| *v = !*v);
    }
}

/// Any type at all, where the macros below want a trait.
trait Anything {}
impl<T> Anything for T {}
macro_rules! like_its_value {
    ($($ty:ident: $value:ident),*) => {$(
        impl<T: fmt::Display + $value + 'static> fmt::Display for $ty<T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.with(|v| v.fmt(f))
            }
        }
        impl<T: fmt::Debug + $value + 'static> fmt::Debug for $ty<T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.with(|v| v.fmt(f))
            }
        }
        impl<T: PartialEq + $value + 'static> PartialEq<T> for $ty<T> {
            fn eq(&self, other: &T) -> bool {
                self.with(|v| v == other)
            }
        }
        impl<T: PartialOrd + $value + 'static> PartialOrd<T> for $ty<T> {
            fn partial_cmp(&self, other: &T) -> Option<std::cmp::Ordering> {
                self.with(|v| v.partial_cmp(other))
            }
        }
    )*};
}
like_its_value!(State: Anything, Observed: Anything, AppStorage: AppStorageValue);
/// Text can be compared with literals.
macro_rules! like_text {
    ($($ty:ident),*) => {$(impl PartialEq<&str> for $ty<String> {
        fn eq(&self, other: &&str) -> bool {
            self.with(|v| v == other)
        }
    })*};
}
like_text!(State, Observed, AppStorage);
macro_rules! assign_op {
    ($($trait:ident $method:ident $op:tt),*) => {$(
        impl<T: $trait<R>, R> $trait<R> for State<T> {
            fn $method(&mut self, rhs: R) { self.update(|v| *v $op rhs); }
        }
        impl<T: $trait<R> + Clone, R> $trait<R> for Binding<T> {
            fn $method(&mut self, rhs: R) { self.update(|v| *v $op rhs); }
        }
        impl<T: $trait<R> + AppStorageValue, R> $trait<R> for AppStorage<T> {
            fn $method(&mut self, rhs: R) { self.update(|v| *v $op rhs); }
        }
    )*};
}
assign_op!(AddAssign add_assign +=, SubAssign sub_assign -=, MulAssign mul_assign *=, DivAssign div_assign /=);

/// A two-way connection to a value owned elsewhere, like SwiftUI's `@Binding`.
pub struct Binding<T: 'static> {
    get: Rc<dyn Fn() -> T>,
    set: Rc<dyn Fn(T)>,
    /// Identifies where the value lives, when that is known. Bindings with the
    /// same source are interchangeable.
    source: Option<u64>,
}
fn fingerprint(value: &impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

impl<T> Clone for Binding<T> {
    fn clone(&self) -> Self {
        Binding { get: self.get.clone(), set: self.set.clone(), source: self.source }
    }
}

impl<T: 'static> Binding<T> {
    /// A binding to anything that can be read and written: `Binding::new(move || a.get(),
    /// move |v| a.set(v))`.
    pub fn new(get: impl Fn() -> T + 'static, set: impl Fn(T) + 'static) -> Self {
        Binding { get: Rc::new(get), set: Rc::new(set), source: None }
    }
    /// The same, known to lead to the value that `source` names.
    pub(crate) fn leading_to(self, source: &impl Hash) -> Self {
        Binding { source: Some(fingerprint(source)), ..self }
    }
    /// A copy of the value. A view that reads it runs again when it changes.
    pub fn get(&self) -> T {
        (self.get)()
    }
    /// Writes another value.
    pub fn set(&self, value: impl Into<T>) {
        (self.set)(value.into())
    }
    /// Changes the value in place, and returns what the closure returns.
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let mut value = self.get();
        let result = f(&mut value);
        (self.set)(value);
        result
    }
    /// So `$value` works on a binding as it does on a state.
    pub fn binding(&self) -> Binding<T> {
        self.clone()
    }
    /// Derives a binding to part of the value, like `$model.name`.
    pub fn project<U: 'static, G: Fn(&T) -> U + 'static, S: Fn(&mut T, U) + 'static>(&self, get: G, set: S) -> Binding<U> {
        // Closures that capture nothing are told apart by their types.
        let known = size_of::<G>() == 0 && size_of::<S>() == 0;
        let source = self.source.filter(|_| known).map(|s| fingerprint(&(s, TypeId::of::<G>(), TypeId::of::<S>())));
        let (read, write) = (self.clone(), self.clone());
        Binding { source, ..Binding::new(move || get(&read.get()), move |u| write.update(|t| set(t, u))) }
    }
    /// `$name.field` in `ui!`. Functions that select a field are known by their
    /// address: if two shared one, they would do the same.
    #[doc(hidden)]
    pub fn __field<U: Clone + 'static>(&self, get: fn(&T) -> &U, get_mut: fn(&mut T) -> &mut U) -> Binding<U> {
        let source = self.source.map(|s| fingerprint(&(s, get as usize)));
        Binding { source, ..self.project(move |v| get(v).clone(), move |v, new| *get_mut(v) = new) }
    }
    /// Whether both lead to the same value.
    pub(crate) fn same_source(&self, other: &Self) -> bool {
        self.source.is_some() && self.source == other.source
    }
    /// Writes through this binding animate.
    pub fn animation(&self, animation: Animation) -> Binding<T> {
        let (read, write) = (self.clone(), self.clone());
        Binding::new(move || read.get(), move |v| with_animation(animation, || (write.set)(v)))
    }
}
impl<T: Clone + 'static> Binding<T> {
    /// A binding whose value never changes.
    pub fn constant(value: T) -> Self {
        Binding::new(move || value.clone(), |_| {})
    }
}
impl Binding<bool> {
    /// Turns true into false and back.
    pub fn toggle(&self) {
        self.update(|v| *v = !*v);
    }
}
impl<T: fmt::Display> fmt::Display for Binding<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.get().fmt(f)
    }
}
impl<T: PartialEq> PartialEq<T> for Binding<T> {
    fn eq(&self, other: &T) -> bool {
        self.get() == *other
    }
}
impl<T: Clone + 'static> From<Observed<T>> for Binding<T> {
    fn from(field: Observed<T>) -> Self {
        field.binding()
    }
}
impl<T: Clone + 'static> From<State<T>> for Binding<T> {
    fn from(state: State<T>) -> Self {
        state.binding()
    }
}

/// A value read from the environment, like SwiftUI's `@Environment`.
///
/// Values are looked up by type; supply them with `.environment(value)`.
pub struct Environment<T: 'static> {
    pub(crate) value: Option<Rc<T>>,
}
impl<T> Default for Environment<T> {
    fn default() -> Self {
        Environment { value: None }
    }
}
impl<T> Clone for Environment<T> {
    fn clone(&self) -> Self {
        Environment { value: self.value.clone() }
    }
}
impl<T> std::ops::Deref for Environment<T> {
    type Target = T;
    #[track_caller]
    fn deref(&self) -> &T {
        self.value.as_deref().unwrap_or_else(|| panic!("no `{}` in the environment; add `.environment(..)` to an ancestor view", std::any::type_name::<T>()))
    }
}

/// A number that grows with the user's text size, like SwiftUI's
/// `@ScaledMetric`: `#[scaled_metric(16)] space: f64`, or as much as another
/// text style than that of the body: `#[scaled_metric(16, relativeTo: .title)]`.
#[derive(Clone, Copy, Debug)]
pub struct ScaledMetric {
    pub(crate) base: f64,
    pub(crate) style: crate::style::Font,
    pub(crate) now: f64,
}
impl ScaledMetric {
    #[doc(hidden)]
    pub fn new(base: impl Into<f64>, style: crate::style::Font) -> Self {
        let base = base.into();
        ScaledMetric { base, style, now: base }
    }
    /// The size for the text size of the user.
    pub fn get(&self) -> f64 {
        self.now
    }
}
impl std::ops::Deref for ScaledMetric {
    type Target = f64;
    fn deref(&self) -> &f64 {
        &self.now
    }
}
impl From<ScaledMetric> for f64 {
    fn from(value: ScaledMetric) -> f64 {
        value.now
    }
}
