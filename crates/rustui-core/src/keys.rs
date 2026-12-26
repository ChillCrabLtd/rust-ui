//! Keys of a keyboard that is attached to the device, and the shortcuts that
//! controls have.

use crate::element::set_now;
use crate::host::Host;

/// A key, such as `"s"` or `KeyEquivalent::RETURN`. In `ui!` those with a name are
/// written `.return` and `.upArrow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyEquivalent(char);
impl KeyEquivalent {
    pub const RETURN: Self = Self('\r');
    pub const ESCAPE: Self = Self('\u{1B}');
    pub const SPACE: Self = Self(' ');
    pub const TAB: Self = Self('\t');
    /// The key that takes away what is before the caret.
    pub const DELETE: Self = Self('\u{8}');
    /// The one that takes away what is after it.
    pub const DELETE_FORWARD: Self = Self('\u{7F}');
    pub const UP_ARROW: Self = Self('\u{F700}');
    pub const DOWN_ARROW: Self = Self('\u{F701}');
    pub const LEFT_ARROW: Self = Self('\u{F702}');
    pub const RIGHT_ARROW: Self = Self('\u{F703}');
    pub const HOME: Self = Self('\u{F729}');
    pub const END: Self = Self('\u{F72B}');
    pub const PAGE_UP: Self = Self('\u{F72C}');
    pub const PAGE_DOWN: Self = Self('\u{F72D}');
    /// The letter, the digit or the sign that the key writes.
    pub fn character(self) -> char {
        self.0
    }
}
impl From<char> for KeyEquivalent {
    /// Capital and small letters are the same key.
    fn from(c: char) -> Self {
        KeyEquivalent(c.to_lowercase().next().unwrap_or(c))
    }
}
impl From<&str> for KeyEquivalent {
    /// The first character counts, as there is no key for more.
    fn from(text: &str) -> Self {
        text.chars().next().unwrap_or('\0').into()
    }
}

/// Keys that are held while another one is pressed, one or several.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EventModifiers(u8);
impl EventModifiers {
    pub const COMMAND: Self = Self(1);
    pub const SHIFT: Self = Self(2);
    pub const OPTION: Self = Self(4);
    pub const CONTROL: Self = Self(8);
    /// Whether these include all of the others.
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
    fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}
impl std::ops::BitOr for EventModifiers {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}
impl FromIterator<EventModifiers> for EventModifiers {
    fn from_iter<I: IntoIterator<Item = Self>>(all: I) -> Self {
        all.into_iter().fold(Self::default(), |a, b| a | b)
    }
}
impl IntoIterator for EventModifiers {
    type Item = Self;
    type IntoIter = std::iter::Once<Self>;
    fn into_iter(self) -> Self::IntoIter {
        std::iter::once(self)
    }
}

/// A key and what is held with it, which stand for a tap on a control. Give it to
/// one with `.keyboardShortcut("s", modifiers: [.command, .shift])` in `ui!`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyboardShortcut {
    /// The key.
    pub key: KeyEquivalent,
    /// What is held with it.
    pub modifiers: EventModifiers,
}
impl KeyboardShortcut {
    /// Return, for what one usually wants. The title of the button is heavier.
    pub const DEFAULT_ACTION: Self = Self { key: KeyEquivalent::RETURN, modifiers: EventModifiers(0) };
    /// Escape, for the way out.
    pub const CANCEL_ACTION: Self = Self { key: KeyEquivalent::ESCAPE, modifiers: EventModifiers(0) };
    /// A key with modifiers, or with none: `KeyboardShortcut::new("k", [])`.
    pub fn new(key: impl Into<KeyEquivalent>, modifiers: impl IntoIterator<Item = EventModifiers>) -> Self {
        KeyboardShortcut { key: key.into(), modifiers: modifiers.into_iter().collect() }
    }
}
macro_rules! with_command {
    ($($ty:ty),*) => {$(impl From<$ty> for KeyboardShortcut {
        /// Together with the command key, as is usual.
        fn from(key: $ty) -> Self {
            KeyboardShortcut::new(key, EventModifiers::COMMAND)
        }
    })*};
}
with_command!(&str, char, KeyEquivalent);

/// A key that has gone down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyPress {
    /// The key by itself, whatever is held with it.
    pub key: KeyEquivalent,
    /// What it writes together with the shift key, such as "+" on many keyboards.
    pub written: Option<char>,
    pub modifiers: EventModifiers,
}
impl KeyPress {
    /// What it can be the shortcut of.
    fn shortcuts(&self) -> impl Iterator<Item = KeyboardShortcut> {
        let own = KeyboardShortcut { key: self.key, modifiers: self.modifiers };
        // Nobody thinks of "+" as a key that is pressed with shift.
        let sign = self.written.filter(|c| !c.is_alphabetic() && *c != self.key.0 && self.modifiers.contains(EventModifiers::SHIFT));
        let sign = sign.map(|c| KeyboardShortcut { key: KeyEquivalent(c), modifiers: self.modifiers.without(EventModifiers::SHIFT) });
        std::iter::once(own).chain(sign)
    }
    /// Whether a text field that is in use has first say about it.
    fn is_for_text(&self) -> bool {
        const EDITS: [char; 5] = ['a', 'c', 'v', 'x', 'z'];
        let commands = EventModifiers::COMMAND | EventModifiers::CONTROL;
        let has_command = self.modifiers.without(commands) != self.modifiers;
        !has_command && self.key != KeyEquivalent::ESCAPE || has_command && EDITS.contains(&self.key.0)
    }
}

impl Host {
    /// Runs the first control on screen that has this shortcut. Returns false if
    /// there is none, or if the key is for the text field in use.
    pub fn key_press(&mut self, press: KeyPress, time: f64) -> bool {
        set_now(time);
        if press.is_for_text() && self.wants_keyboard() {
            return false;
        }
        let known = self.shortcuts();
        let action = press.shortcuts().find_map(|keys| known.iter().find(|s| s.keys == keys));
        action.inspect(|s| (s.run)()).is_some()
    }
    /// The shortcuts that work now, with what their controls say, for systems that
    /// want to know them before a key is pressed.
    pub fn keyboard_shortcuts(&mut self) -> Vec<(KeyboardShortcut, String)> {
        let types = self.wants_keyboard();
        let all = self.shortcuts();
        if all.is_empty() {
            return Vec::new();
        }
        let tree = self.accessibility();
        let press = |k: KeyboardShortcut| KeyPress { key: k.key, written: None, modifiers: k.modifiers };
        let label = |id| tree.elements().iter().find(|e| e.id == id).map(|e| e.label.clone()).unwrap_or_default();
        all.into_iter().filter(|s| !(types && press(s.keys).is_for_text())).map(|s| (s.keys, label(s.control))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_the_shortcut_of_what_it_writes() {
        let press = |key: char, written, modifiers: &[EventModifiers]| {
            let press = KeyPress { key: key.into(), written, modifiers: modifiers.iter().copied().collect() };
            press.shortcuts().collect::<Vec<_>>()
        };
        let (command, shift) = (EventModifiers::COMMAND, EventModifiers::SHIFT);
        assert_eq!(press('s', Some('s'), &[command]), ["S".into()]);
        assert_eq!(press('s', Some('S'), &[command, shift]), [KeyboardShortcut::new("s", [command, shift])]);
        assert!(press('=', Some('+'), &[command, shift]).contains(&"+".into()));
        assert_eq!(press('k', Some('k'), &[]), [KeyboardShortcut::new("k", [])]);
        assert_eq!(KeyboardShortcut::DEFAULT_ACTION, KeyboardShortcut::new(KeyEquivalent::RETURN, []));
    }
}
