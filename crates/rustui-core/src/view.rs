//! The `View` trait and the ways views combine: tuples, conditionals, loops.

use crate::element::*;
use crate::resource::LocalizedStringResource;
use crate::state::{Binding, State};
use crate::views::{Rows, Source};
use std::any::TypeId;
use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;

/// A piece of user interface.
///
/// Implement `body` on a struct annotated with `#[view]`. Views are cheap
/// descriptions, while `#[state]` values persist. `body` runs again when
///
/// - state that it read changes, or
/// - the parent runs again and passes different values.
///
/// A parent whose own body runs again skips the children that would get the
/// same values as before. Views are values, and the framework keeps a copy of
/// each to run it again without its parent.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a view",
    label = "expected a view here",
    note = "`Text(\"{{value}}\")` shows a value, and a struct becomes a view with `#[view]` and `impl View for`"
)]
pub trait View: Dynamic + Clone + 'static {
    /// Whether it is a section of a list, or one with modifiers, so that a
    /// `ForEach` of them is taken apart.
    #[doc(hidden)]
    const SECTIONS: bool = false;

    /// The content and behaviour of the view.
    fn body(self) -> impl View;

    #[doc(hidden)]
    fn build(self, cx: &mut BuildCx) {
        cx.component(self, Self::same, |mut this, cx| {
            this.bind(&mut BindCx::new(cx));
            this.body().build(cx);
        });
    }

    /// Takes the view apart into rows for a lazy container, without building
    /// any. A view with a `body` is one row, whatever is in it.
    #[doc(hidden)]
    fn rows(self, to: &mut Rows) {
        to.one(self);
    }
}

/// What `#[view]` knows about the fields of a view.
pub trait Dynamic {
    /// Connects `#[state]` and `#[environment]` fields.
    #[doc(hidden)]
    fn bind(&mut self, _cx: &mut BindCx) {}
    /// Whether the parent passed the same values to both. False when unknown.
    #[doc(hidden)]
    fn same(&self, _other: &Self) -> bool {
        false
    }
}

/// What `ui!` found where a view or a label belongs, unchanged. If it is none,
/// its type stays unknown, and Rust does not go on to complain about all that
/// is around it. That takes the second of each pair of implementations: with
/// only one to choose from, the type would be known in any case.
#[doc(hidden)]
#[inline]
pub fn given<T: GivenView<U>, U>(view: T) -> U {
    view.given()
}
#[doc(hidden)]
#[inline]
pub fn given_label<T: GivenLabel<U>, U>(label: T) -> U {
    label.given()
}
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a view",
    label = "expected a view here",
    note = "`Text(\"{{value}}\")` shows a value, and a struct becomes a view with `#[view]` and `impl View for`"
)]
pub trait GivenView<U> {
    fn given(self) -> U;
}
#[doc(hidden)]
#[diagnostic::on_unimplemented(message = "`{Self}` cannot be a label", label = "expected text or a view")]
pub trait GivenLabel<U> {
    fn given(self) -> U;
}
#[doc(hidden)]
pub struct Nothing;
trait Nobody {}
#[diagnostic::do_not_recommend]
impl<V: View> GivenView<V> for V {
    #[inline]
    fn given(self) -> V {
        self
    }
}
#[diagnostic::do_not_recommend]
#[allow(private_bounds)]
impl<T: Nobody> GivenView<Nothing> for T {
    fn given(self) -> Nothing {
        Nothing
    }
}
#[diagnostic::do_not_recommend]
impl<L: IntoLabel> GivenLabel<L> for L {
    #[inline]
    fn given(self) -> L {
        self
    }
}
#[diagnostic::do_not_recommend]
#[allow(private_bounds)]
impl<T: Nobody> GivenLabel<Nothing> for T {
    fn given(self) -> Nothing {
        Nothing
    }
}

/// A view of an app, whose arguments can have labels in `ui!`.
#[doc(hidden)]
#[diagnostic::on_unimplemented(message = "`{Self}` has no labels", note = "only structs with `#[view]` have them")]
pub trait Labelled {
    type Labels;
}
/// Checks the labels that `ui!` found.
#[doc(hidden)]
pub fn labelled<V: Labelled>(view: V, _: fn(&V::Labels)) -> V {
    view
}
/// Which argument a label is for.
#[doc(hidden)]
pub struct Place<const N: usize>;
impl<const N: usize> Place<N> {
    pub fn is_at<const M: usize>(&self)
    where
        Self: SamePlace<M>,
    {
    }
}
#[doc(hidden)]
#[diagnostic::on_unimplemented(message = "this label is in the wrong place", label = "arguments go in the order of the view's fields")]
pub trait SamePlace<const N: usize> {}
impl<const N: usize> SamePlace<N> for Place<N> {}

/// Compares fields of a view: handles by what they lead to, other values with
/// `==` if their type has it. The rest counts as different. Rust picks the
/// first of the traits below that fits, as each needs one reference less.
#[doc(hidden)]
pub struct Input<'a, T>(pub &'a T);
#[doc(hidden)]
pub trait HandleInput<T> {
    fn same(&self, other: &T) -> bool;
}
impl<T: 'static> HandleInput<State<T>> for &&Input<'_, State<T>> {
    fn same(&self, other: &State<T>) -> bool {
        self.0.same_source(other)
    }
}
impl<T: 'static> HandleInput<Binding<T>> for &&Input<'_, Binding<T>> {
    fn same(&self, other: &Binding<T>) -> bool {
        self.0.same_source(other)
    }
}
#[doc(hidden)]
pub trait ComparableInput<T> {
    fn same(&self, other: &T) -> bool;
}
impl<T: PartialEq> ComparableInput<T> for &Input<'_, T> {
    fn same(&self, other: &T) -> bool {
        self.0 == other
    }
}
#[doc(hidden)]
pub trait OpaqueInput<T> {
    fn same(&self, other: &T) -> bool;
}
impl<T> OpaqueInput<T> for Input<'_, T> {
    fn same(&self, _: &T) -> bool {
        false
    }
}

/// The body of views that have none.
#[derive(Clone)]
pub struct Never;
impl Dynamic for Never {}
impl View for Never {
    fn body(self) -> impl View {
        Never
    }
    fn build(self, _: &mut BuildCx) {}
}

/// Implements `View` for a type that builds nodes itself.
macro_rules! primitive {
    ([$($generics:tt)*] $ty:ty, $(sections $sections:expr,)? $(rows |$that:ident, $to:ident| $rows:block,)? |$this:ident, $cx:ident| $body:block) => {
        impl<$($generics)*> $crate::view::Dynamic for $ty {}
        impl<$($generics)*> $crate::view::View for $ty {
            $(const SECTIONS: bool = $sections;)?
            fn body(self) -> impl $crate::view::View { $crate::view::Never }
            #[allow(unused_mut)]
            fn build(self, $cx: &mut $crate::element::BuildCx) {
                let mut $this = self;
                $body
            }
            $(fn rows(self, $to: &mut $crate::views::Rows) {
                let $that = self;
                $rows
            })?
        }
    };
}
pub(crate) use primitive;

/// Like [`primitive!`], for views with state of their own: when what they read
/// changes, they are built again without the view that contains them.
macro_rules! component {
    ([$($generics:tt)*] $ty:ty, |$this:ident, $cx:ident| $body:block) => {
        impl<$($generics)*> $crate::view::Dynamic for $ty {}
        impl<$($generics)*> $crate::view::View for $ty {
            fn body(self) -> impl $crate::view::View { $crate::view::Never }
            fn build(self, cx: &mut $crate::element::BuildCx) {
                #[allow(unused_mut)]
                cx.component(self, |_, _| false, |mut $this, $cx| $body);
            }
        }
    };
}
pub(crate) use component;

primitive!([](), rows | _this, _to | {}, |_this, _cx| {});

macro_rules! tuple_view {
    ($($name:ident $index:tt),+) => {
        primitive!([$($name: View),+] ($($name,)+), rows |this, to| {
            $( to.scope($index as u32, |to| this.$index.rows(to)); )+
        }, |this, cx| {
            $( cx.scope($index as u32, |cx| this.$index.build(cx)); )+
        });
    };
}
tuple_view!(A 0);
tuple_view!(A 0, B 1);
tuple_view!(A 0, B 1, C 2);
tuple_view!(A 0, B 1, C 2, D 3);
tuple_view!(A 0, B 1, C 2, D 3, E 4);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11);

primitive!([V: View] Option<V>, rows |this, to| {
    if let Some(v) = this {
        to.scope(0u8, |to| v.rows(to));
    }
}, |this, cx| {
    if let Some(v) = this {
        cx.scope(0u8, |cx| v.build(cx));
    }
});

/// One of two view types. The branches have different identities, so switching
/// resets state, as `if`/`else` does in SwiftUI.
#[derive(Clone)]
pub enum Either<A, B> {
    Left(A),
    Right(B),
}
primitive!([A: View, B: View] Either<A, B>, rows |this, to| {
    match this {
        Either::Left(v) => to.scope(0u8, |to| v.rows(to)),
        Either::Right(v) => to.scope(1u8, |to| v.rows(to)),
    }
}, |this, cx| {
    match this {
        Either::Left(v) => cx.scope(0u8, |cx| v.build(cx)),
        Either::Right(v) => cx.scope(1u8, |cx| v.build(cx)),
    }
});

/// A type-erased view. Prefer concrete types; use this to store mixed views.
pub struct AnyView {
    view: Box<dyn Erased>,
}
trait Erased {
    fn build(self: Box<Self>, cx: &mut BuildCx);
    fn rows(self: Box<Self>, to: &mut Rows);
    fn copy(&self) -> Box<dyn Erased>;
}
impl<V: View> Erased for V {
    fn build(self: Box<Self>, cx: &mut BuildCx) {
        cx.scope(TypeId::of::<V>(), |cx| V::build(*self, cx));
    }
    fn rows(self: Box<Self>, to: &mut Rows) {
        to.scope(TypeId::of::<V>(), |to| V::rows(*self, to));
    }
    fn copy(&self) -> Box<dyn Erased> {
        Box::new(self.clone())
    }
}
/// Hides the type of a view, so that a variable can hold one of several. `if` and `match`
/// in `ui!` need no such thing.
#[allow(non_snake_case)]
pub fn AnyView(view: impl View) -> AnyView {
    AnyView::new(view)
}
impl AnyView {
    /// Hides the type of a view.
    pub fn new<V: View>(view: V) -> Self {
        AnyView { view: Box::new(view) }
    }
}
impl Clone for AnyView {
    fn clone(&self) -> Self {
        AnyView { view: self.view.copy() }
    }
}
primitive!([] AnyView, rows |this, to| { this.view.rows(to) }, |this, cx| { this.view.build(cx) });

primitive!([V: View] Vec<V>, rows |this, to| {
    for (i, v) in this.into_iter().enumerate() {
        to.scope(i, |to| v.rows(to));
    }
}, |this, cx| {
    for (i, v) in this.into_iter().enumerate() {
        cx.scope(i, |cx| v.build(cx));
    }
});

/// Groups views without affecting layout.
#[allow(non_snake_case)]
pub fn Group<V: View>(content: V) -> V {
    content
}

/// An element with a stable identity, for [`struct@ForEach`].
pub trait Identifiable {
    /// What tells two items apart.
    type Id: Hash + 'static;
    /// The same for an item as long as it is the same item, whatever changes about it.
    fn id(&self) -> Self::Id;
}
macro_rules! self_identifiable {
    ($($t:ty),*) => {$(impl Identifiable for $t {
        type Id = $t;
        fn id(&self) -> $t { self.clone() }
    })*};
}
self_identifiable!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, char, bool, String, &'static str);

/// One view per item, with identity taken from the item rather than its index.
pub struct ForEach<T, K, F> {
    items: Rc<Vec<T>>,
    key: Rc<K>,
    content: Rc<RefCell<F>>,
    edits: Edits,
}
impl<T, K, F> ForEach<T, K, F> {
    /// Lets the rows be deleted in a list, by swiping or in edit mode. `action`
    /// gets the places of the items: `.onDelete { |at| self.items.update(|i| i.remove_at(&at)) }`.
    pub fn on_delete(mut self, action: impl Fn(IndexSet) + 'static) -> Self {
        self.edits.delete = Some(Rc::new(action));
        self
    }
    /// Lets the rows of a list be put in another order. `action` gets the places
    /// of the items and the place to put them before:
    /// `.onMove { |from, to| self.items.update(|i| i.move_to(&from, to)) }`.
    pub fn on_move(mut self, action: impl Fn(IndexSet, usize) + 'static) -> Self {
        self.edits.reorder = Some(Rc::new(action));
        self
    }
}
impl<T, K, F> Clone for ForEach<T, K, F> {
    fn clone(&self) -> Self {
        ForEach { items: self.items.clone(), key: self.key.clone(), content: self.content.clone(), edits: self.edits.clone() }
    }
}
/// A view for each item: `ForEach(self.notes.get()) { |note| NoteRow(note) }`. Items that
/// do not implement [`Identifiable`] need `id:` in `ui!`: `ForEach(names, id: |n|
/// n.clone()) { .. }`.
#[allow(non_snake_case)]
#[allow(clippy::type_complexity)]
pub fn ForEach<T, I, V, F>(items: I, content: F) -> ForEach<T, fn(&T) -> T::Id, F>
where
    I: IntoIterator<Item = T>,
    T: Identifiable + Clone + 'static,
    V: View,
    F: FnMut(T) -> V + 'static,
{
    ForEach {
        items: Rc::new(items.into_iter().collect()),
        key: Rc::new(T::id as fn(&T) -> T::Id),
        content: Rc::new(RefCell::new(content)),
        edits: Edits::default(),
    }
}
/// [`struct@ForEach`] over items that do not implement [`Identifiable`].
#[allow(non_snake_case)]
pub fn ForEachBy<T, I, K, Q, V, F>(items: I, key: Q, content: F) -> ForEach<T, Q, F>
where
    I: IntoIterator<Item = T>,
    T: Clone + 'static,
    K: Hash + 'static,
    Q: Fn(&T) -> K + 'static,
    V: View,
    F: FnMut(T) -> V + 'static,
{
    ForEach { items: Rc::new(items.into_iter().collect()), key: Rc::new(key), content: Rc::new(RefCell::new(content)), edits: Edits::default() }
}
impl<T, K, F> Dynamic for ForEach<T, K, F> {}
impl<T, H, K, V, F> View for ForEach<T, K, F>
where
    T: Clone + 'static,
    H: Hash + 'static,
    K: Fn(&T) -> H + KeyOutput<T, H> + 'static,
    V: View,
    F: FnMut(T) -> V + ViewOutput<T, V> + 'static,
{
    fn body(self) -> impl View {
        Never
    }
    fn build(self, cx: &mut BuildCx) {
        for item in self.items.iter() {
            let view = (self.content.borrow_mut())(item.clone());
            let key = (self.key)(item);
            let id = cx.id.child(&key);
            if cx.env.scroll_ids {
                // Can be scrolled to by the item.
                let target: crate::views::Target = (crate::views::hash_of(&key), Rc::new(key));
                let nodes = cx.collect(IdKey(id), |cx| view.build(cx));
                let mark = |(i, n): (usize, Node)| Node::new(id.child(i), crate::views::IdentifiedEl(target.clone()), vec![n]);
                cx.out.extend(nodes.into_iter().enumerate().map(mark));
            } else {
                cx.scope(key, |cx| view.build(cx));
            }
        }
    }
    fn rows(self, to: &mut Rows) {
        let count = self.items.len();
        if !to.expands && !(to.in_sections && V::SECTIONS) {
            return to.many(self, count);
        }
        for item in self.items.iter() {
            let view = (self.content.borrow_mut())(item.clone());
            let key = (self.key)(item);
            to.scope(&key, |to| to.with_tag(None, |to| view.rows(to)));
            to.tag_rest(Rc::new(key));
        }
    }
}
impl<T, H, K, V, F> Source for ForEach<T, K, F>
where
    T: Clone + 'static,
    H: Hash + 'static,
    K: Fn(&T) -> H + KeyOutput<T, H> + 'static,
    V: View,
    F: FnMut(T) -> V + ViewOutput<T, V> + 'static,
{
    fn id(&self, within: Id, index: usize) -> Id {
        within.child((self.key)(&self.items[index]))
    }
    fn build(&self, index: usize, cx: &mut BuildCx) {
        let view = (self.content.borrow_mut())(self.items[index].clone());
        view.build(cx);
    }
    fn key(&self, index: usize) -> Option<crate::views::Target> {
        let key = (self.key)(&self.items[index]);
        Some((crate::views::hash_of(&key), Rc::new(key)))
    }
    fn edits(&self) -> Option<&Edits> {
        Some(&self.edits)
    }
}
/// An identity as a key of its own.
#[derive(Hash)]
struct IdKey(Id);

/// What can be done to the rows of a `ForEach` in a list.
#[derive(Clone, Default)]
#[allow(clippy::type_complexity)]
pub(crate) struct Edits {
    pub delete: Option<Rc<dyn Fn(IndexSet)>>,
    pub reorder: Option<Rc<dyn Fn(IndexSet, usize)>>,
}

/// Places in a collection, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndexSet(pub(crate) Vec<usize>);
impl IndexSet {
    /// The first of the places.
    pub fn first(&self) -> Option<usize> {
        self.0.first().copied()
    }
    /// How many places there are.
    pub fn count(&self) -> usize {
        self.0.len()
    }
    /// The places in order.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.0.iter().copied()
    }
}
impl FromIterator<usize> for IndexSet {
    fn from_iter<I: IntoIterator<Item = usize>>(places: I) -> Self {
        let mut places: Vec<usize> = places.into_iter().collect();
        places.sort_unstable();
        places.dedup();
        IndexSet(places)
    }
}
/// What `onDelete` and `onMove` need of a list of items, like Swift's
/// `remove(atOffsets:)` and `move(fromOffsets:toOffset:)`.
pub trait RemoveAndMove {
    /// Removes the items at these places.
    fn remove_at(&mut self, places: &IndexSet);
    /// Puts the items before the one that is at `to` now.
    fn move_to(&mut self, places: &IndexSet, to: usize);
}
impl<T> RemoveAndMove for Vec<T> {
    /// Removes the items at these places.
    fn remove_at(&mut self, places: &IndexSet) {
        for i in places.iter().rev().filter(|i| *i < self.len()).collect::<Vec<_>>() {
            self.remove(i);
        }
    }
    fn move_to(&mut self, places: &IndexSet, to: usize) {
        let places: Vec<usize> = places.iter().filter(|i| *i < self.len()).collect();
        let at = to.min(self.len()) - places.iter().filter(|i| **i < to).count();
        let mut moved: Vec<T> = places.iter().rev().map(|i| self.remove(*i)).collect();
        moved.reverse();
        self.splice(at..at, moved);
    }
}
#[doc(hidden)]
pub trait KeyOutput<T, H> {}
impl<T, H, F: Fn(&T) -> H> KeyOutput<T, H> for F {}
#[doc(hidden)]
pub trait ViewOutput<T, V> {}
impl<T, V, F: FnMut(T) -> V> ViewOutput<T, V> for F {}

/// What `Text` shows.
#[diagnostic::on_unimplemented(message = "`{Self}` cannot be shown as text", label = "write `\"{{value}}\"` to put a value into text")]
pub trait IntoText {
    /// The text to show.
    fn into_text(self) -> LocalizedStringResource;
}
#[diagnostic::do_not_recommend]
impl<T: Into<LocalizedStringResource>> IntoText for T {
    /// The text to show.
    fn into_text(self) -> LocalizedStringResource {
        self.into()
    }
}

/// Text or a view used as the label of a control.
#[diagnostic::on_unimplemented(message = "`{Self}` cannot be a label", label = "expected text or a view")]
pub trait IntoLabel: Sized {
    /// The view to show.
    fn into_label(self) -> impl View;
    /// The same with this icon, for text that a control puts one next to.
    #[doc(hidden)]
    fn into_label_with(self, _icon: &'static str) -> impl View {
        self.into_label()
    }
}
impl IntoLabel for &str {
    fn into_label(self) -> impl View {
        crate::views::Text(self)
    }
    fn into_label_with(self, icon: &'static str) -> impl View {
        crate::views::Label(self, icon)
    }
}
impl IntoLabel for String {
    fn into_label(self) -> impl View {
        crate::views::Text(self)
    }
    fn into_label_with(self, icon: &'static str) -> impl View {
        crate::views::Label(self, icon)
    }
}
impl IntoLabel for LocalizedStringResource {
    fn into_label(self) -> impl View {
        crate::views::Text(self)
    }
    fn into_label_with(self, icon: &'static str) -> impl View {
        crate::views::Label(self, icon)
    }
}
#[diagnostic::do_not_recommend]
impl<V: View> IntoLabel for V {
    fn into_label(self) -> impl View {
        self
    }
}

/// Converts what `selection:`, `is_on:` and similar parameters accept.
pub trait IntoBinding<T: 'static> {
    /// The binding.
    fn into_binding(self) -> Binding<T>;
}
impl<T: 'static, B: Into<Binding<T>>> IntoBinding<T> for B {
    /// The binding.
    fn into_binding(self) -> Binding<T> {
        self.into()
    }
}
