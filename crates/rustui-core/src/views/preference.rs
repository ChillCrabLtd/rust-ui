//! Values that views send up to the ones that contain them.

use super::modifiers::ElementExt;
use crate::element::*;
use crate::geometry::*;
use crate::view::{View, primitive};
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::rc::Rc;

/// Something views tell the ones above them, like SwiftUI's `PreferenceKey`.
///
/// ```ignore
/// struct Widest;
/// impl PreferenceKey for Widest {
///     type Value = f64;
///     fn default_value() -> f64 { 0.0 }
///     fn reduce(value: &mut f64, next: f64) { *value = value.max(next) }
/// }
/// ```
pub trait PreferenceKey: 'static {
    /// The type of the value.
    type Value: Clone + PartialEq + 'static;
    /// The value when no view has one.
    fn default_value() -> Self::Value;
    /// Combines what several views say, in the order they are shown.
    fn reduce(value: &mut Self::Value, next: Self::Value);
}

pub(crate) struct PreferenceEl<K: PreferenceKey>(pub K::Value);
impl<K: PreferenceKey> Element for PreferenceEl<K> {
    fn preference(&self, key: TypeId) -> Option<Rc<dyn Any>> {
        (key == TypeId::of::<K>()).then(|| Rc::new(self.0.clone()) as Rc<dyn Any>)
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

struct Observer<V, K: PreferenceKey> {
    content: V,
    action: Rc<dyn Fn(K::Value)>,
}
impl<V: Clone, K: PreferenceKey> Clone for Observer<V, K> {
    fn clone(&self) -> Self {
        Observer { content: self.content.clone(), action: self.action.clone() }
    }
}
pub(crate) fn observer<K: PreferenceKey>(content: impl View, _: K, action: impl Fn(K::Value) + 'static) -> impl View {
    Observer::<_, K> { content, action: Rc::new(action) }
}
primitive!([V: View, K: PreferenceKey] Observer<V, K>, |this, cx| {
    let last = cx.local(|| RefCell::new(None));
    this.content.element(ObserverEl::<K> { action: this.action, last }).build(cx);
});
struct ObserverEl<K: PreferenceKey> {
    action: Rc<dyn Fn(K::Value)>,
    last: Rc<RefCell<Option<K::Value>>>,
}
fn collect<K: PreferenceKey>(n: &Node, value: &mut Option<K::Value>) {
    let own = n.el.preference(TypeId::of::<K>()).and_then(|v| v.downcast::<K::Value>().ok());
    match (own, &mut *value) {
        (Some(own), Some(value)) => K::reduce(value, (*own).clone()),
        (Some(own), None) => *value = Some((*own).clone()),
        (None, _) => n.children.iter().for_each(|c| collect::<K>(c, value)),
    }
}
impl<K: PreferenceKey> Element for ObserverEl<K> {
    fn updated(&self, n: &Node, _: Rect, notify: &mut Vec<Rc<dyn Fn()>>) {
        let mut value = None;
        n.children.iter().for_each(|c| collect::<K>(c, &mut value));
        let value = value.unwrap_or_else(K::default_value);
        if self.last.borrow().as_ref() != Some(&value) {
            *self.last.borrow_mut() = Some(value.clone());
            let action = self.action.clone();
            notify.push(Rc::new(move || action(value.clone())));
        }
    }
    fn is_modifier(&self) -> bool {
        true
    }
}
