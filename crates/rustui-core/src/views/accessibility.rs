//! What an app says about its views to those who cannot see them, and what the
//! built-in views have in common in that respect.

use crate::accessibility::*;
use crate::editing::FocusLink;
use crate::element::*;
use crate::geometry::*;
use crate::resource::{Locale, LocalizedStringResource, spoken};
use crate::state::Binding;
use crate::view::{View, primitive};
use std::any::TypeId;
use std::rc::Rc;

pub use crate::accessibility::{AccessibilityAdjustmentDirection, AccessibilityChildBehavior, AccessibilityNotification, AccessibilityTraits};

/// A gesture of VoiceOver that an element can answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessibilityActionKind {
    /// Tapping twice.
    Default,
    /// Scrubbing with two fingers, to leave or close something.
    Escape,
    /// Tapping twice with two fingers, for the most important thing to do.
    MagicTap,
}
impl AccessibilityActionKind {
    pub const DEFAULT: Self = Self::Default;
    pub const ESCAPE: Self = Self::Escape;
    pub const MAGIC_TAP: Self = Self::MagicTap;
}

#[derive(Clone)]
enum Change {
    Nothing,
    Hidden,
    Element(AccessibilityChildBehavior),
    Label(LocalizedStringResource),
    Value(LocalizedStringResource),
    /// The same for the first element only.
    First(LocalizedStringResource),
    Hint(LocalizedStringResource),
    Identifier(String),
    Add(AccessibilityTraits),
    Remove(AccessibilityTraits),
    Priority(f64),
    Expanded(bool),
    Action(AccessibilityActionKind, Rc<dyn Fn()>),
    Named(LocalizedStringResource, Rc<dyn Fn()>),
    Adjust(Rc<dyn Fn(AccessibilityAdjustmentDirection)>),
    Focus(FocusLink),
}

/// A view with something said about it.
#[derive(Clone)]
struct Described<V> {
    content: V,
    change: Change,
}
primitive!([V: View] Described<V>, rows |this, to| {
    let element = Rc::new(DescribedEl { change: this.change, locale: to.locale() });
    to.wrapped((TypeId::of::<DescribedEl>(), element), |to| this.content.rows(to));
}, |this, cx| {
    let el = DescribedEl { change: this.change, locale: cx.env.locale.clone() };
    super::modifiers::ElementExt::element(this.content, el).build(cx);
});

/// Adds a value to what a row of a list says, once.
pub(super) fn valued(content: impl View, value: LocalizedStringResource) -> impl View {
    Described { content, change: Change::First(value) }
}
/// Says whether what a view opens and closes is open.
pub(super) fn opens(content: impl View, open: bool) -> impl View {
    Described { content, change: Change::Expanded(open) }
}
struct DescribedEl {
    change: Change,
    locale: Locale,
}
impl DescribedEl {
    fn apply(&self, e: &mut AccessibilityNode) {
        match &self.change {
            Change::Nothing | Change::Hidden | Change::Element(_) => {}
            Change::Label(text) => e.label = text.plain(&self.locale),
            Change::Value(text) | Change::First(text) => e.value = text.plain(&self.locale),
            Change::Hint(text) => e.hint = text.plain(&self.locale),
            Change::Identifier(name) => e.identifier.clone_from(name),
            Change::Add(traits) => e.traits.insert(*traits),
            Change::Remove(traits) => e.traits.remove(*traits),
            Change::Priority(priority) => e.priority = *priority,
            Change::Expanded(open) => e.expanded = Some(*open),
            Change::Action(AccessibilityActionKind::Default, f) => {
                e.activate = Some(f.clone());
                e.traits.insert(AccessibilityTraits::IS_BUTTON);
            }
            Change::Action(AccessibilityActionKind::Escape, f) => e.escape = Some(f.clone()),
            Change::Action(AccessibilityActionKind::MagicTap, f) => e.magic_tap = Some(f.clone()),
            Change::Named(name, f) => e.actions.push((name.plain(&self.locale), f.clone())),
            Change::Adjust(f) => e.adjust = Some(f.clone()),
            Change::Focus(link) => e.focus.push(link.clone()),
        }
    }
}
impl Element for DescribedEl {
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        match &self.change {
            Change::Nothing => return n.access_children(cx),
            Change::Hidden => return,
            Change::Element(AccessibilityChildBehavior::Ignore) => return cx.push(cx.element(n)),
            Change::Element(AccessibilityChildBehavior::Contain) => return cx.container(n, ContainerKind::Group, |cx| n.access_children(cx)),
            Change::Element(AccessibilityChildBehavior::Combine) => {
                let parts = cx.collect(|cx| n.access_children(cx));
                return cx.push(combine(cx.element(n), parts));
            }
            _ => {}
        }
        let mut parts = cx.collect(|cx| n.access_children(cx));
        // Shapes and the like are nothing until something is said about them.
        if parts.is_empty() {
            parts.push(cx.element(n));
        }
        let only_first = matches!(self.change, Change::First(_));
        for (i, mut p) in parts.into_iter().enumerate() {
            if i == 0 || !only_first {
                self.apply(&mut p);
            }
            cx.push(p);
        }
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// Modifiers for VoiceOver and other assistive technology, on every view.
///
/// As in SwiftUI, one on a stack applies to each element in it. To have one
/// element for the whole stack, start with `.accessibilityElement(..)`.
pub trait AccessibilityExt: View {
    /// What the view is, in a word or two.
    fn accessibility_label(self, label: impl Into<LocalizedStringResource>) -> impl View {
        Described { content: self, change: Change::Label(label.into()) }
    }
    /// The state it is in, when that can change.
    fn accessibility_value(self, value: impl Into<LocalizedStringResource>) -> impl View {
        Described { content: self, change: Change::Value(value.into()) }
    }
    /// What happens when it is used, if the label does not make that clear.
    fn accessibility_hint(self, hint: impl Into<LocalizedStringResource>) -> impl View {
        Described { content: self, change: Change::Hint(hint.into()) }
    }
    /// A name for UI tests to find the view by. It is never spoken.
    fn accessibility_identifier(self, identifier: impl Into<String>) -> impl View {
        Described { content: self, change: Change::Identifier(identifier.into()) }
    }
    /// Leaves out what is only decoration.
    fn accessibility_hidden(self, hidden: bool) -> impl View {
        Described { content: self, change: if hidden { Change::Hidden } else { Change::Nothing } }
    }
    /// Makes one element of everything inside, or a container.
    fn accessibility_element(self, children: AccessibilityChildBehavior) -> impl View {
        Described { content: self, change: Change::Element(children) }
    }
    /// Says what a view is: `.accessibilityAddTraits(.isHeader)`.
    fn accessibility_add_traits(self, traits: impl Into<AccessibilityTraits>) -> impl View {
        Described { content: self, change: Change::Add(traits.into()) }
    }
    /// Takes back what a view says that it is.
    fn accessibility_remove_traits(self, traits: impl Into<AccessibilityTraits>) -> impl View {
        Described { content: self, change: Change::Remove(traits.into()) }
    }
    /// Elements with a higher priority are read first among those around them.
    fn accessibility_sort_priority(self, priority: impl Into<f64>) -> impl View {
        Described { content: self, change: Change::Priority(priority.into()) }
    }
    /// Answers a gesture of VoiceOver.
    fn accessibility_action(self, kind: AccessibilityActionKind, action: impl FnMut() + 'static) -> impl View {
        Described { content: self, change: Change::Action(kind, super::modifiers::shared(action)) }
    }
    /// Adds something to do, which VoiceOver offers by name.
    fn accessibility_action_named(self, name: impl Into<LocalizedStringResource>, action: impl FnMut() + 'static) -> impl View {
        Described { content: self, change: Change::Named(name.into(), super::modifiers::shared(action)) }
    }
    /// Lets VoiceOver change the value by swiping up and down.
    fn accessibility_adjustable_action(self, action: impl Fn(AccessibilityAdjustmentDirection) + 'static) -> impl View {
        Described { content: self, change: Change::Adjust(Rc::new(action)) }
    }
    /// Keeps a state true while VoiceOver is on the view. Writing to the state
    /// moves VoiceOver.
    fn accessibility_focused(self, condition: impl Into<Binding<bool>>) -> impl View {
        let state = condition.into();
        let read = state.clone();
        let link = FocusLink { is_on: Rc::new(move || read.get()), set: Rc::new(move |on| state.set(on)) };
        Described { content: self, change: Change::Focus(link) }
    }
    /// The same for a state that says which of several views VoiceOver is on.
    fn accessibility_focused_equals<T: PartialEq + Clone + 'static>(self, state: impl Into<Binding<Option<T>>>, value: T) -> impl View {
        let state = state.into();
        let (read, mine) = (state.clone(), value.clone());
        let is_on = move || read.get().as_ref() == Some(&mine);
        let link = FocusLink { is_on: Rc::new(is_on), set: Rc::new(move |on| state.set(on.then(|| value.clone()))) };
        Described { content: self, change: Change::Focus(link) }
    }
}
impl<V: View> AccessibilityExt for V {}

/// The touches of a button, and what it is without them: one element, whatever
/// its label is made of.
pub(crate) struct ButtonEl {
    pub gesture: Gesture,
    pub disabled: bool,
    /// It changes nothing.
    pub cancels: bool,
}
impl Element for ButtonEl {
    fn dialog_part(&self) -> DialogPart {
        if self.cancels { DialogPart::Cancel } else { DialogPart::Other }
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        Some(self.gesture.clone())
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let parts = cx.collect(|cx| n.access_children(cx));
        let mut e = combine(cx.element(n), parts);
        e.traits.insert(AccessibilityTraits::IS_BUTTON);
        e.traits.remove(AccessibilityTraits::IS_STATIC_TEXT | AccessibilityTraits::IS_IMAGE);
        if self.disabled {
            e.traits.insert(AccessibilityTraits::IS_DISABLED);
        } else if let Some(tap) = self.gesture.tap.clone() {
            let center = cx.size.to_vec2() / 2.0;
            e.activate = Some(Rc::new(move || tap(center.to_point())));
        }
        cx.push(e);
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// A control with its label beside it: together they are one element, or for a
/// stepper its two buttons.
pub(crate) struct LabeledEl {
    /// What a control does not say itself.
    pub value: String,
}
impl Element for LabeledEl {
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        // The control is the last view of the row.
        let row = &n.children[0];
        let Some(control) = row.children.len().checked_sub(1) else { return };
        let mut gather = |parts: std::ops::Range<usize>| {
            cx.collect(|cx| cx.with_transform(Affine::translate(row.frame.origin().to_vec2()), |cx| row.access_some(parts, cx)))
        };
        let (label, mut controls) = (gather(0..control), gather(control..control + 1));
        let label = combine(cx.element(n), label);
        for c in &mut controls {
            c.label = [&label.label[..], &c.label].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
            c.hint = if c.hint.is_empty() { label.hint.clone() } else { std::mem::take(&mut c.hint) };
            c.value = if c.value.is_empty() { self.value.clone() } else { std::mem::take(&mut c.value) };
        }
        if let [only] = &mut controls[..] {
            only.point = only.point.or(Some(only.frame.center()));
            only.frame = label.frame.union(only.frame);
        }
        controls.into_iter().for_each(|c| cx.push(c));
    }
    fn is_modifier(&self) -> bool {
        true
    }
}

/// Takes no space and shows nothing, but is still read.
pub(crate) struct Unseen;
impl Element for Unseen {
    fn is_unseen(&self) -> bool {
        true
    }
    fn measure(&self, _: &Node, _: Proposal, _: &mut LayoutCx) -> Size {
        Size::ZERO
    }
    fn paint(&self, _: &Node, _: &mut PaintCx) {}
    fn ignores_hits(&self) -> bool {
        true
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let parts = cx.collect(|cx| n.access_children(cx));
        cx.push(combine(cx.element(n), parts));
    }
}

/// The region around a pane that closes it, which nothing on screen shows.
pub(crate) fn dismiss_region(n: &Node, area: Rect, locale: &Locale, close: Rc<dyn Fn()>, cx: &mut AccessCx) {
    let mut e = cx.element_at(n.id.child("dismiss"), area);
    e.label = spoken("Dismiss popup", locale, &[]);
    e.hint = spoken("Activate to dismiss pop-up window.", locale, &[]);
    e.traits.insert(AccessibilityTraits::IS_BUTTON);
    e.activate = Some(close);
    cx.push(e);
}

/// What an icon shows, in the words Apple has for it.
pub(crate) fn icon_words(name: &str) -> String {
    let known = match name {
        "plus" | "plus.circle" | "plus.circle.fill" => "Add",
        "minus" | "minus.circle" | "minus.circle.fill" => "Remove",
        "xmark" | "xmark.circle" | "xmark.circle.fill" => "Close",
        "checkmark" | "checkmark.circle" | "checkmark.circle.fill" => "Selected",
        "chevron.right" | "chevron.forward" | "arrow.forward" | "forward.fill" => "Forward",
        "chevron.left" | "chevron.backward" | "arrow.backward" | "backward.fill" => "Back",
        "chevron.down" => "Go down",
        "chevron.up" => "Go up",
        "chevron.up.chevron.down" => "Up and down Chevrons",
        "arrow.left" => "Left",
        "arrow.right" => "Right",
        "arrow.up" => "Up",
        "arrow.down" => "Down",
        "arrow.clockwise" => "Refresh",
        "info.circle" => "Info",
        "exclamationmark.triangle" => "Warning",
        "heart" | "heart.fill" => "Love",
        "sparkles" => "Sparkle",
        "star" | "star.fill" => "Favorite",
        "house" | "house.fill" => "Home",
        "bell" | "bell.fill" => "Notifications",
        "person" => "Person silhouette",
        "person.fill" => "Person silhouette, filled",
        "magnifyingglass" => "Search",
        "gearshape" => "Gear shape",
        "gearshape.fill" => "Gear shape, filled",
        "ellipsis" => "More",
        "list.bullet" => "List",
        "pencil" => "Edit",
        "envelope" | "envelope.fill" => "Get mail",
        "moon" | "moon.fill" => "Do not disturb",
        "sun.max" | "sun.max.fill" => "Brightness higher",
        "bolt.fill" => "Flash",
        "cart" | "cart.fill" => "Shopping cart",
        "folder" | "folder.fill" => "Move",
        "wifi" => "Wi-Fi",
        "square.grid.2x2" => "Grid view",
        "square.grid.2x2.fill" => "Grid 2x2",
        "doc.on.doc" => "Copy",
        "line.3.horizontal" => "Drag",
        "square.and.pencil" => "Compose",
        "music.note" => "Song",
        "person.2.fill" => "Two people, filled",
        "square.and.arrow.up" => "Share",
        "questionmark.circle" => "Question mark in a circle",
        "exclamationmark.circle" => "Error",
        "person.crop.circle" => "Account",
        "doc" => "Document",
        "doc.text" => "Plain text document",
        "eye" => "Show",
        "eye.slash" => "Hide",
        "paperclip" => "Attachments",
        "phone" | "phone.fill" => "Call",
        "map" => "Show map",
        "location" | "location.fill" => "Location services",
        "paperplane" | "paperplane.fill" => "Send",
        "creditcard" => "Card",
        "chart.bar" | "chart.bar.fill" => "Chart column",
        "cloud" | "cloud.fill" => "Mostly cloudy",
        "book" => "Bookmark",
        "speaker.wave.2" => "Volume high",
        "mic" | "mic.fill" => "Microphone",
        "drop" => "Water droplet",
        "drop.fill" => "Water drop",
        "square.and.arrow.down" => "Download",
        "arrow.up.right" => "Up-right diagonal arrow",
        "arrow.counterclockwise" => "Counterclockwise curved arrow",
        _ => {
            let plain = name.trim_end_matches(".fill").replace('.', " ");
            let mut letters = plain.chars();
            return letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default();
        }
    };
    known.to_string()
}
