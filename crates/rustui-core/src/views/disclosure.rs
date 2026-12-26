//! Groups that open and close, and trees made of them.

use super::accessibility::opens;
use super::*;
use crate::animation::Animation;
use crate::element::*;
use crate::geometry::Edge;
use crate::state::{Binding, with_animation};
use crate::style::*;
use crate::view::{AnyView, Dynamic, Identifiable, IntoLabel, Never, View, component};
use std::rc::Rc;

/// How far each level is inside the one around it.
const INDENT: f64 = 20.0;

/// A title that shows and hides what belongs to it. In a list each view inside
/// is a row of its own. In `ui!`:
/// `DisclosureGroup("Details", isExpanded: $open) { Text("..") }`.
#[derive(Clone)]
pub struct DisclosureGroup<L, C> {
    label: L,
    content: C,
    expanded: Option<Binding<bool>>,
}
/// In `ui!`: `DisclosureGroup("More") { .. }`.
#[allow(non_snake_case)]
pub fn DisclosureGroup<C: View>(label: impl IntoLabel, content: C) -> DisclosureGroup<impl View, C> {
    DisclosureGroup { label: label.into_label(), content, expanded: None }
}
impl<L, C> DisclosureGroup<L, C> {
    /// Keeps in your own value whether it is open.
    pub fn is_expanded(mut self, expanded: impl Into<Binding<bool>>) -> Self {
        self.expanded = Some(expanded.into());
        self
    }
}
impl<L, C> Dynamic for DisclosureGroup<L, C> {}
impl<L: View, C: View> View for DisclosureGroup<L, C> {
    const SECTIONS: bool = true;
    fn body(self) -> impl View {
        Never
    }
    fn build(self, cx: &mut BuildCx) {
        cx.component(
            self,
            |_, _| false,
            |this, cx| {
                let own = cx.state(false);
                let expanded = this.expanded.unwrap_or_else(|| own.binding());
                let open = expanded.get();
                let content = open.then(|| VStack(this.content).spacing(2.0).frame(Frame::new().max_width(f64::INFINITY)));
                VStack((Title { label: this.label, expanded, in_list: cx.env.in_list }, content)).spacing(0.0).build(cx);
            },
        );
    }
    fn rows(self, to: &mut Rows) {
        let Some(own) = to.disclosure().filter(|_| !to.expands) else { return to.one(self) };
        let expanded = self.expanded.unwrap_or_else(|| own.binding());
        let open = expanded.get();
        to.scope("label", |to| to.one(Title { label: self.label, expanded, in_list: true }));
        if open {
            to.scope("content", |to| to.with_env(|e| e.indent += INDENT, |to| self.content.rows(to)));
        }
    }
}

/// The title with an arrow, all of which can be tapped.
#[derive(Clone)]
struct Title<L> {
    label: L,
    expanded: Binding<bool>,
    in_list: bool,
}
component!([L: View] Title<L>, |this, cx| {
    let open = this.expanded.get();
    let turn = if open { 90.0 } else { 0.0 };
    let arrow = Image::system("chevron.forward").font(Font::system(14).weight(FontWeight::SEMIBOLD)).foreground_style(Color::PRIMARY);
    let arrow = arrow.rotation_effect(turn).frame(Frame::new().width(10.33)).accessibility_hidden(true);
    let expanded = this.expanded;
    let switch = move || with_animation(Animation::DEFAULT, || expanded.set(!expanded.get()));
    let label = HStack((this.label, Spacer(), arrow));
    if this.in_list {
        opens(Button(label, switch).button_style(ButtonStyle::Plain), open).build(cx);
    } else {
        let tint = cx.env.tint;
        let label = label.padding((Edge::VERTICAL, 4.0)).foreground_style(tint);
        opens(Button(label, switch).button_style(ButtonStyle::Plain), open).build(cx);
    }
});

/// A tree: every item with children is a [`struct@DisclosureGroup`]. In `ui!`:
/// `OutlineGroup(files, children: |f| f.children.clone()) { |f| Text(f.name) }`.
#[allow(clippy::type_complexity)]
pub struct OutlineGroup<T> {
    items: Rc<Vec<T>>,
    children: Rc<dyn Fn(&T) -> Option<Vec<T>>>,
    content: Rc<dyn Fn(T) -> AnyView>,
}
impl<T> Clone for OutlineGroup<T> {
    fn clone(&self) -> Self {
        OutlineGroup { items: self.items.clone(), children: self.children.clone(), content: self.content.clone() }
    }
}
/// `children` returns `None` for an item that can have none.
#[allow(non_snake_case)]
pub fn OutlineGroup<T: Identifiable + Clone + 'static, V: View>(
    items: impl IntoIterator<Item = T>,
    children: impl Fn(&T) -> Option<Vec<T>> + 'static,
    content: impl Fn(T) -> V + 'static,
) -> OutlineGroup<T> {
    OutlineGroup { items: Rc::new(items.into_iter().collect()), children: Rc::new(children), content: Rc::new(move |t| AnyView::new(content(t))) }
}
impl<T: Identifiable + Clone + 'static> OutlineGroup<T> {
    /// The view of one item, with those below it.
    fn item(&self, item: &T) -> AnyView {
        let view = (self.content)(item.clone());
        match (self.children)(item) {
            Some(children) => {
                let inside = OutlineGroup { items: Rc::new(children), children: self.children.clone(), content: self.content.clone() };
                AnyView::new(DisclosureGroup { label: view, content: AnyView::new(inside), expanded: None })
            }
            None => view,
        }
    }
}
impl<T> Dynamic for OutlineGroup<T> {}
impl<T: Identifiable + Clone + 'static> View for OutlineGroup<T> {
    const SECTIONS: bool = true;
    fn body(self) -> impl View {
        Never
    }
    fn build(self, cx: &mut BuildCx) {
        for item in self.items.iter() {
            cx.scope(item.id(), |cx| self.item(item).build(cx));
        }
    }
    fn rows(self, to: &mut Rows) {
        for item in self.items.iter() {
            to.scope(item.id(), |to| to.with_tag(None, |to| self.item(item).rows(to)));
        }
    }
}
