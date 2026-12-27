//! Keys, and the on-screen keyboard.
//!
//! Input methods of Android read and change text at any moment, on their own
//! thread. So Java keeps a copy of the text of the field in use for them. Each
//! change comes here as the whole text, and is told back only where the app made
//! something else of it.

use jni::objects::JValue;
use jni::{jni_sig, jni_str};
use rustui_core::android_kit::on_ui_thread;
use rustui_core::editing::{Editor, InputTraits, KeyboardType, SubmitLabel, TextContentType, TextInputAutocapitalization};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::{Rc, Weak};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};

/// A key of a keyboard with keys, by Android's number for it.
pub struct Key {
    pub code: i32,
    /// What it writes.
    pub character: Option<char>,
    /// What it writes without any other key held.
    pub plain: Option<char>,
    pub modifiers: i32,
}
impl Key {
    /// The key as winit calls it, with and without the others that are held.
    pub fn logical(&self) -> Option<(WinitKey, WinitKey)> {
        let named = |k| Some((WinitKey::Named(k), WinitKey::Named(k)));
        match self.code {
            66 | 160 => named(NamedKey::Enter),
            111 => named(NamedKey::Escape),
            62 => named(NamedKey::Space),
            61 => named(NamedKey::Tab),
            67 => named(NamedKey::Backspace),
            112 => named(NamedKey::Delete),
            19 => named(NamedKey::ArrowUp),
            20 => named(NamedKey::ArrowDown),
            21 => named(NamedKey::ArrowLeft),
            22 => named(NamedKey::ArrowRight),
            122 => named(NamedKey::Home),
            123 => named(NamedKey::End),
            92 => named(NamedKey::PageUp),
            93 => named(NamedKey::PageDown),
            _ => {
                let key = |c: char| WinitKey::Character(c.to_string().into());
                let character = self.character.or(self.plain)?;
                Some((key(character), key(self.plain.unwrap_or(character))))
            }
        }
    }
    /// What it writes, such as a space.
    pub fn text(&self) -> Option<String> {
        self.character.map(String::from)
    }
    pub fn held(&self) -> ModifiersState {
        let mut held = ModifiersState::empty();
        for (bit, key) in [(1, ModifiersState::SHIFT), (2, ModifiersState::ALT), (0x1000, ModifiersState::CONTROL), (0x10000, ModifiersState::SUPER)] {
            if self.modifiers & bit != 0 {
                held |= key;
            }
        }
        held
    }
}

/// What an input method made of the text of a field.
pub struct Edit {
    pub field: i32,
    /// How often the keyboard had changed something by then.
    pub serial: i32,
    pub text: String,
    pub selection: Range<usize>,
    pub marked: Option<Range<usize>>,
}

/// What Java knows of the field in use.
struct Known {
    editor: Weak<Editor>,
    traits: InputTraits,
    text: String,
    selection: Range<usize>,
    marked: Option<Range<usize>>,
}
#[derive(Default)]
struct Keyboard {
    /// Counts the fields, so that a late change of one does not reach the next.
    field: i32,
    serial: i32,
    known: Option<Known>,
}
thread_local! {
    static KEYBOARD: RefCell<Keyboard> = RefCell::default();
}

/// The place in bytes for one in UTF-16.
pub fn to_bytes(text: &str, units: i32) -> usize {
    let mut left = units.max(0) as usize;
    for (at, c) in text.char_indices() {
        if left < c.len_utf16() {
            return at;
        }
        left -= c.len_utf16();
    }
    text.len()
}
/// The place in UTF-16 for one in bytes.
pub fn to_units(text: &str, bytes: usize) -> i32 {
    text.char_indices().take_while(|(at, _)| *at < bytes).map(|(_, c)| c.len_utf16()).sum::<usize>() as i32
}

/// Takes what the keyboard has done.
pub fn take(edit: Edit) {
    let editor = KEYBOARD.with_borrow_mut(|k| {
        k.serial = edit.serial;
        let known = k.known.as_mut().filter(|_| edit.field == k.field)?;
        known.text.clone_from(&edit.text);
        known.selection = edit.selection.clone();
        known.marked.clone_from(&edit.marked);
        known.editor.upgrade()
    });
    if let Some(editor) = editor {
        editor.adopt(&edit.text, edit.selection, edit.marked);
    }
}

/// Shows or hides the keyboard, and tells it what the app has done to the text.
/// Call it after each frame.
pub fn sync(field: Option<Rc<Editor>>) {
    let field = field.filter(|f| f.traits().editable);
    KEYBOARD.with_borrow_mut(|k| {
        let Some(editor) = field else {
            if k.known.take().is_some() {
                k.field += 1;
                on_ui_thread(|env, activity| {
                    env.call_method(activity, jni_str!("stopInput"), jni_sig!("()V"), &[])?;
                    Ok(())
                });
            }
            return;
        };
        let (text, selection, marked, traits) = (editor.text(), editor.selection(), editor.marked(), editor.traits());
        let units = |r: &Range<usize>| (to_units(&text, r.start), to_units(&text, r.end));
        let (start, end) = units(&selection);
        let same = k.known.as_ref().filter(|n| n.traits == traits && std::ptr::eq(n.editor.as_ptr(), Rc::as_ptr(&editor)));
        match same {
            None => {
                k.field += 1;
                let (field, kind, options, now) = (k.field, input_type(&traits), options(&traits), text.clone());
                on_ui_thread(move |env, activity| {
                    let now = env.new_string(now)?;
                    let arguments = [JValue::Int(field), JValue::Int(kind), JValue::Int(options), JValue::Object(&now), JValue::Int(start), JValue::Int(end)];
                    env.call_method(activity, jni_str!("startInput"), jni_sig!("(IIILjava/lang/String;II)V"), &arguments)?;
                    Ok(())
                });
            }
            Some(n) if n.text == text && n.selection == selection && n.marked == marked => return,
            Some(_) => {
                let (field, serial, now) = (k.field, k.serial, text.clone());
                let (marked_start, marked_end) = marked.as_ref().map_or((-1, -1), units);
                on_ui_thread(move |env, activity| {
                    let now = env.new_string(now)?;
                    let arguments = [
                        JValue::Int(field),
                        JValue::Int(serial),
                        JValue::Object(&now),
                        JValue::Int(start),
                        JValue::Int(end),
                        JValue::Int(marked_start),
                        JValue::Int(marked_end),
                    ];
                    env.call_method(activity, jni_str!("setInput"), jni_sig!("(IILjava/lang/String;IIII)V"), &arguments)?;
                    Ok(())
                });
            }
        }
        k.known = Some(Known { editor: Rc::downgrade(&editor), traits, text, selection, marked });
    });
}

/// `EditorInfo.inputType`.
fn input_type(traits: &InputTraits) -> i32 {
    const TEXT: i32 = 1;
    const NUMBER: i32 = 2;
    const PHONE: i32 = 3;
    const SIGNED: i32 = 0x1000;
    const DECIMAL: i32 = 0x2000;
    const NUMBER_PASSWORD: i32 = 0x10;
    let many = if traits.multiline { 0x20000 } else { 0 };
    let kind = match traits.keyboard {
        KeyboardType::NumberPad | KeyboardType::AsciiCapableNumberPad if traits.secure => return NUMBER | NUMBER_PASSWORD,
        KeyboardType::NumberPad | KeyboardType::AsciiCapableNumberPad => return NUMBER,
        KeyboardType::DecimalPad => return NUMBER | DECIMAL,
        KeyboardType::NumbersAndPunctuation => return NUMBER | DECIMAL | SIGNED,
        KeyboardType::PhonePad => return PHONE,
        KeyboardType::EmailAddress => 0x20,
        KeyboardType::Url => 0x10,
        KeyboardType::WebSearch => 0xa0,
        KeyboardType::NamePhonePad => 0x60,
        _ => match traits.content {
            Some(TextContentType::Name | TextContentType::GivenName | TextContentType::FamilyName) => 0x60,
            Some(TextContentType::FullStreetAddress) => 0x70,
            _ => 0,
        },
    };
    let kind = if traits.secure { 0x80 } else { kind };
    let capitals = match traits.capitalization {
        TextInputAutocapitalization::Never => 0,
        TextInputAutocapitalization::Characters => 0x1000,
        TextInputAutocapitalization::Words => 0x2000,
        TextInputAutocapitalization::Sentences => 0x4000,
    };
    let help = match () {
        () if traits.secure => 0,
        () if traits.autocorrection => 0x8000,
        () => 0x80000,
    };
    TEXT | kind | many | if traits.secure { 0 } else { capitals } | help
}
/// `EditorInfo.imeOptions`: what the return key does.
fn options(traits: &InputTraits) -> i32 {
    const NO_ENTER_ACTION: i32 = 0x4000_0000;
    let action = match traits.submit_label {
        SubmitLabel::Go | SubmitLabel::Join | SubmitLabel::Route => 2,
        SubmitLabel::Search => 3,
        SubmitLabel::Send => 4,
        SubmitLabel::Next | SubmitLabel::Continue => 5,
        SubmitLabel::Return | SubmitLabel::Done => 6,
    };
    let ascii = if matches!(traits.keyboard, KeyboardType::AsciiCapable) { i32::MIN } else { 0 };
    ascii | if traits.multiline { 1 | NO_ENTER_ACTION } else { action }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_converted_both_ways() {
        let text = "aé😀b";
        for (units, bytes) in [(0, 0), (1, 1), (2, 3), (4, 7), (5, 8)] {
            assert_eq!(to_bytes(text, units), bytes);
            assert_eq!(to_units(text, bytes), units);
        }
        assert_eq!(to_bytes(text, 3), 3);
        assert_eq!(to_bytes(text, 99), 8);
    }
}
