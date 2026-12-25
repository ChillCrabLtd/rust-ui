//! The `View` trait and the ways views combine: tuples, conditionals, loops.

use crate::element::*;
use crate::resource::LocalizedStringResource;
use crate::state::Binding;
use std::any::TypeId;
use std::hash::Hash;

/// A piece of user interface.
///
/// Implement `body` on a struct annotated with `#[view]`. Views are cheap,
/// short-lived descriptions: `body` runs again whenever state it may depend on
/// changes, while `#[state]` values persist.
pub trait View: Dynamic + Sized + 'static {
    /// The content and behaviour of the view.
    fn body(self) -> impl View;

    #[doc(hidden)]
    fn build(mut self, cx: &mut BuildCx) {
        cx.scope(TypeId::of::<Self>(), |cx| {
            self.bind(&mut BindCx::new(cx));
            self.body().build(cx);
        });
    }
}

/// Connects `#[state]` and `#[environment]` fields. Implemented by `#[view]`.
pub trait Dynamic {
    #[doc(hidden)]
    fn bind(&mut self, _cx: &mut BindCx) {}
}

/// The body of views that have none.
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
    ([$($generics:tt)*] $ty:ty, |$this:ident, $cx:ident| $body:block) => {
        impl<$($generics)*> $crate::view::Dynamic for $ty {}
        impl<$($generics)*> $crate::view::View for $ty {
            fn body(self) -> impl $crate::view::View { $crate::view::Never }
            #[allow(unused_mut)]
            fn build(self, $cx: &mut $crate::element::BuildCx) {
                let mut $this = self;
                $body
            }
        }
    };
}
pub(crate) use primitive;

primitive!([](), |_this, _cx| {});

macro_rules! tuple_view {
    ($($name:ident $index:tt),+) => {
        primitive!([$($name: View),+] ($($name,)+), |this, cx| {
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

primitive!([V: View] Option<V>, |this, cx| {
    if let Some(v) = this {
        cx.scope(0u8, |cx| v.build(cx));
    }
});

/// One of two view types. The branches have different identities, so switching
/// resets state, as `if`/`else` does in SwiftUI.
pub enum Either<A, B> {
    Left(A),
    Right(B),
}
primitive!([A: View, B: View] Either<A, B>, |this, cx| {
    match this {
        Either::Left(v) => cx.scope(0u8, |cx| v.build(cx)),
        Either::Right(v) => cx.scope(1u8, |cx| v.build(cx)),
    }
});

/// A type-erased view. Prefer concrete types; use this to store mixed views.
pub struct AnyView {
    build: Box<dyn FnOnce(&mut BuildCx)>,
}
#[allow(non_snake_case)]
pub fn AnyView(view: impl View) -> AnyView {
    AnyView::new(view)
}
impl AnyView {
    pub fn new<V: View>(view: V) -> Self {
        AnyView { build: Box::new(move |cx| cx.scope(TypeId::of::<V>(), |cx| view.build(cx))) }
    }
}
primitive!([] AnyView, |this, cx| { (this.build)(cx) });

primitive!([V: View] Vec<V>, |this, cx| {
    for (i, v) in this.into_iter().enumerate() {
        cx.scope(i, |cx| v.build(cx));
    }
});

/// Groups views without affecting layout.
#[allow(non_snake_case)]
pub fn Group<V: View>(content: V) -> V {
    content
}

/// An element with a stable identity, for [`ForEach`].
pub trait Identifiable {
    type Id: Hash + 'static;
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
pub struct ForEach<I, K, F> {
    items: I,
    key: K,
    content: F,
}
#[allow(non_snake_case)]
#[allow(clippy::type_complexity)]
pub fn ForEach<T, I, V, F>(items: I, content: F) -> ForEach<I, fn(&T) -> T::Id, F>
where
    I: IntoIterator<Item = T> + 'static,
    T: Identifiable + 'static,
    V: View,
    F: FnMut(T) -> V + 'static,
{
    ForEach { items, key: T::id, content }
}
/// [`ForEach`] over items that do not implement [`Identifiable`].
#[allow(non_snake_case)]
pub fn ForEachBy<T, I, K, V, F>(items: I, key: impl Fn(&T) -> K + 'static, content: F) -> ForEach<I, impl Fn(&T) -> K + 'static, F>
where
    I: IntoIterator<Item = T> + 'static,
    K: Hash,
    V: View,
    F: FnMut(T) -> V + 'static,
{
    ForEach { items, key, content }
}
impl<I, K, F> Dynamic for ForEach<I, K, F> {}
impl<T, I, H, K, V, F> View for ForEach<I, K, F>
where
    I: IntoIterator<Item = T> + 'static,
    H: Hash,
    K: Fn(&T) -> H + KeyOutput<T, H> + 'static,
    V: View,
    F: FnMut(T) -> V + ViewOutput<T, V> + 'static,
{
    fn body(self) -> impl View {
        Never
    }
    fn build(mut self, cx: &mut BuildCx) {
        for item in self.items {
            let key = (self.key)(&item);
            cx.scope(key, |cx| (self.content)(item).build(cx));
        }
    }
}
#[doc(hidden)]
pub trait KeyOutput<T, H> {}
impl<T, H, F: Fn(&T) -> H> KeyOutput<T, H> for F {}
#[doc(hidden)]
pub trait ViewOutput<T, V> {}
impl<T, V, F: FnMut(T) -> V> ViewOutput<T, V> for F {}

/// Text or a view used as the label of a control.
pub trait IntoLabel {
    fn into_label(self) -> impl View;
}
impl IntoLabel for &str {
    fn into_label(self) -> impl View {
        crate::views::Text(self)
    }
}
impl IntoLabel for String {
    fn into_label(self) -> impl View {
        crate::views::Text(self)
    }
}
impl IntoLabel for LocalizedStringResource {
    fn into_label(self) -> impl View {
        crate::views::Text(self)
    }
}
impl<V: View> IntoLabel for V {
    fn into_label(self) -> impl View {
        self
    }
}

/// Converts what `selection:`, `is_on:` and similar parameters accept.
pub trait IntoBinding<T: 'static> {
    fn into_binding(self) -> Binding<T>;
}
impl<T: 'static, B: Into<Binding<T>>> IntoBinding<T> for B {
    fn into_binding(self) -> Binding<T> {
        self.into()
    }
}
