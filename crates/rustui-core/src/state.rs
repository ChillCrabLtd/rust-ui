//! `State`, `Binding` and `Environment`: the data flow half of the framework.
//!
//! State values live in a thread-local arena. A [`State`] is a small `Copy`
//! handle into it, so closures can capture it without cloning.

use crate::animation::Animation;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt;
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
    static DIRTY: Cell<bool> = const { Cell::new(true) };
    static REPAINT: Cell<bool> = const { Cell::new(true) };
    static TRANSACTION: Cell<Option<Animation>> = const { Cell::new(None) };
    static PENDING: Cell<Option<Animation>> = const { Cell::new(None) };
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
    let _dropped = ARENA.with_borrow_mut(|a| {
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

#[cfg(test)]
pub(crate) fn live_slots() -> usize {
    ARENA.with_borrow(|a| a.slots.iter().filter(|s| s.value.is_some()).count())
}

/// Requests that view bodies are evaluated again on the next frame.
pub fn invalidate() {
    DIRTY.set(true);
    if let Some(animation) = TRANSACTION.get() {
        PENDING.set(Some(animation));
    }
}
/// Requests a new frame without evaluating any body.
pub fn request_repaint() {
    REPAINT.set(true);
}
pub(crate) fn needs_frame() -> bool {
    DIRTY.get() || REPAINT.get()
}
pub(crate) fn take_dirty() -> bool {
    DIRTY.replace(false)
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
    pub fn new(value: T) -> Self {
        State { id: alloc(Rc::new(RefCell::new(value))), marker: PhantomData }
    }

    fn cell(&self) -> Option<Rc<RefCell<T>>> {
        lookup(self.id)?.downcast().ok()
    }

    /// Reads the value in place.
    ///
    /// # Panics
    /// If the owning view has left the tree. Use [`State::is_alive`] in
    /// callbacks that can outlive the view.
    #[track_caller]
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let cell = self.cell().expect("State was read after its view left the tree");
        let value = cell.borrow();
        f(&value)
    }

    /// Mutates the value in place and invalidates the UI. Does nothing if the
    /// owning view has left the tree.
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        let cell = self.cell()?;
        let result = f(&mut cell.borrow_mut());
        invalidate();
        Some(result)
    }

    /// Replaces the value and invalidates the UI.
    pub fn set(&self, value: impl Into<T>) {
        let value = value.into();
        self.update(|v| std::mem::replace(v, value));
    }

    pub fn is_alive(&self) -> bool {
        lookup(self.id).is_some()
    }

    /// Connects this handle to the storage of `(identity, index)`, creating it
    /// from the current value the first time that identity appears.
    pub(crate) fn connect(&mut self, storage: &mut Vec<SlotId>, index: usize) {
        match storage.get(index) {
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
    #[track_caller]
    pub fn get(&self) -> T {
        self.with(T::clone)
    }

    /// A two-way connection to this state, equivalent to `$value`.
    pub fn binding(&self) -> Binding<T> {
        let state = *self;
        Binding::new(move || state.get(), move |v| state.set(v))
    }
}

impl State<bool> {
    pub fn toggle(&self) {
        self.update(|v| *v = !*v);
    }
}

impl<T: fmt::Display> fmt::Display for State<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.with(|v| v.fmt(f))
    }
}
impl<T: fmt::Debug> fmt::Debug for State<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.with(|v| v.fmt(f))
    }
}
impl<T: PartialEq> PartialEq<T> for State<T> {
    fn eq(&self, other: &T) -> bool {
        self.with(|v| v == other)
    }
}
impl<T: PartialOrd> PartialOrd<T> for State<T> {
    fn partial_cmp(&self, other: &T) -> Option<std::cmp::Ordering> {
        self.with(|v| v.partial_cmp(other))
    }
}
macro_rules! assign_op {
    ($($trait:ident $method:ident $op:tt),*) => {$(
        impl<T: $trait<R>, R> $trait<R> for State<T> {
            fn $method(&mut self, rhs: R) { self.update(|v| *v $op rhs); }
        }
        impl<T: $trait<R> + Clone, R> $trait<R> for Binding<T> {
            fn $method(&mut self, rhs: R) { self.update(|v| *v $op rhs); }
        }
    )*};
}
assign_op!(AddAssign add_assign +=, SubAssign sub_assign -=, MulAssign mul_assign *=, DivAssign div_assign /=);

/// A two-way connection to a value owned elsewhere, like SwiftUI's `@Binding`.
pub struct Binding<T: 'static> {
    get: Rc<dyn Fn() -> T>,
    set: Rc<dyn Fn(T)>,
}

impl<T> Clone for Binding<T> {
    fn clone(&self) -> Self {
        Binding { get: self.get.clone(), set: self.set.clone() }
    }
}

impl<T: 'static> Binding<T> {
    pub fn new(get: impl Fn() -> T + 'static, set: impl Fn(T) + 'static) -> Self {
        Binding { get: Rc::new(get), set: Rc::new(set) }
    }
    pub fn get(&self) -> T {
        (self.get)()
    }
    pub fn set(&self, value: impl Into<T>) {
        (self.set)(value.into())
    }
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
    pub fn project<U: 'static>(&self, get: impl Fn(&T) -> U + 'static, set: impl Fn(&mut T, U) + 'static) -> Binding<U> {
        let (read, write) = (self.clone(), self.clone());
        Binding::new(move || get(&read.get()), move |u| write.update(|t| set(t, u)))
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
