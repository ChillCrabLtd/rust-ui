//! Editing text: the caret, the selection, what an input method is composing,
//! undo and the pasteboard.
//!
//! The text belongs to the app, behind a [`Binding`]. An [`Editor`] keeps the
//! rest, and is the one place both the views and the system's keyboard go to.

use crate::animation::Animation;
use crate::element::{Tween, focus, now, set_focus};
use crate::geometry::*;
use crate::resource::Locale;
use crate::state::{Binding, Scope, request_repaint};
use crate::style::{Font, TextAlignment};
use crate::text::{Paragraph, ShapedSpan, TextLayout, TextSystem};
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// An enum whose values can also be written the way `ui!` writes `.camelCase`.
macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $($(#[$about:meta])* $variant:ident $constant:ident),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($(#[$about])* $variant),* }
        impl $name { $(pub const $constant: Self = Self::$variant;)* }
    };
}
choices! {
    /// Which keys the on-screen keyboard shows.
    KeyboardType {
        Default DEFAULT, AsciiCapable ASCII_CAPABLE, NumbersAndPunctuation NUMBERS_AND_PUNCTUATION, Url URL, NumberPad NUMBER_PAD,
        PhonePad PHONE_PAD, NamePhonePad NAME_PHONE_PAD, EmailAddress EMAIL_ADDRESS, DecimalPad DECIMAL_PAD, Twitter TWITTER,
        WebSearch WEB_SEARCH, AsciiCapableNumberPad ASCII_CAPABLE_NUMBER_PAD,
    }
}
choices! {
    /// What the return key says.
    SubmitLabel {
        Return RETURN, Done DONE, Go GO, Send SEND, Join JOIN, Route ROUTE, Search SEARCH, Next NEXT, Continue CONTINUE,
    }
}
choices! {
    /// Which letters the on-screen keyboard makes capitals by itself.
    TextInputAutocapitalization { Never NEVER, Words WORDS, Sentences SENTENCES, Characters CHARACTERS }
}
choices! {
    /// What a field is for, so that the system can offer to fill it in.
    TextContentType {
        Name NAME, GivenName GIVEN_NAME, FamilyName FAMILY_NAME, Nickname NICKNAME, OrganizationName ORGANIZATION_NAME, JobTitle JOB_TITLE,
        EmailAddress EMAIL_ADDRESS, TelephoneNumber TELEPHONE_NUMBER, Url URL, FullStreetAddress FULL_STREET_ADDRESS,
        AddressCity ADDRESS_CITY, AddressState ADDRESS_STATE, PostalCode POSTAL_CODE, CountryName COUNTRY_NAME,
        CreditCardNumber CREDIT_CARD_NUMBER, Username USERNAME, Password PASSWORD, NewPassword NEW_PASSWORD,
        /// A code from a text message.
        OneTimeCode ONE_TIME_CODE,
    }
}

/// What a field asks of the keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputTraits {
    pub keyboard: KeyboardType,
    pub submit_label: SubmitLabel,
    pub capitalization: TextInputAutocapitalization,
    pub autocorrection: bool,
    pub content: Option<TextContentType>,
    pub secure: bool,
    /// Return starts a new line instead of submitting.
    pub multiline: bool,
    /// False for text that can only be selected and copied.
    pub editable: bool,
    /// The key that submits is disabled on the on-screen keyboard while there is
    /// no text.
    pub return_key_needs_text: bool,
}
impl Default for InputTraits {
    fn default() -> Self {
        InputTraits {
            keyboard: KeyboardType::Default,
            submit_label: SubmitLabel::Return,
            capitalization: TextInputAutocapitalization::Sentences,
            autocorrection: true,
            content: None,
            secure: false,
            multiline: false,
            editable: true,
            return_key_needs_text: false,
        }
    }
}

/// Where a caret can go from where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    WordLeft,
    WordRight,
    LineStart,
    LineEnd,
    Start,
    End,
}

/// Keyboard input for the focused text field.
#[derive(Clone, Debug, PartialEq)]
pub enum TextEvent {
    Insert(String),
    /// Unfinished text of an input method, and the bytes of it that are selected.
    Compose(String, Range<usize>),
    /// Deletes the selection, or as far as the caret would move.
    Delete(Motion),
    Move(Motion),
    /// Moves one end of the selection.
    Extend(Motion),
    /// The return key.
    Submit,
    Command(EditCommand),
    /// Moves to the next field, or to the one before.
    Tab {
        back: bool,
    },
}

/// What the edit menu and keyboard shortcuts do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditCommand {
    Cut,
    Copy,
    Paste,
    Select,
    SelectAll,
    Undo,
    Redo,
}

/// The system's pasteboard.
pub trait Pasteboard {
    fn read(&self) -> Option<String>;
    fn write(&self, text: &str);
    /// Whether there is text, without asking for it.
    fn has_text(&self) -> bool;
}
/// Used until the platform supplies one: works within the app only.
struct OwnPasteboard(RefCell<String>);
impl Pasteboard for OwnPasteboard {
    fn read(&self) -> Option<String> {
        Some(self.0.borrow().clone())
    }
    fn write(&self, text: &str) {
        *self.0.borrow_mut() = text.to_string();
    }
    fn has_text(&self) -> bool {
        !self.0.borrow().is_empty()
    }
}
thread_local! {
    static PASTEBOARD: RefCell<Rc<dyn Pasteboard>> = RefCell::new(Rc::new(OwnPasteboard(RefCell::default())));
    static SYSTEM_MENU: Cell<bool> = const { Cell::new(false) };
}
fn pasteboard() -> Rc<dyn Pasteboard> {
    PASTEBOARD.with_borrow(Rc::clone)
}
pub fn set_pasteboard(pasteboard: impl Pasteboard + 'static) {
    PASTEBOARD.set(Rc::new(pasteboard));
}
/// Leaves it to the platform to show the edit menu at [`Editor::menu`].
pub fn use_system_menu() {
    SYSTEM_MENU.set(true);
}
pub(crate) fn has_system_menu() -> bool {
    SYSTEM_MENU.get()
}

/// The start of the character, as a reader sees it, that contains `i`.
fn floor(text: &str, i: usize) -> usize {
    let mut i = i.min(text.len());
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    let mut c = GraphemeCursor::new(i, text.len(), true);
    if c.is_boundary(text, 0).unwrap_or(true) { i } else { previous(text, i) }
}
fn previous(text: &str, i: usize) -> usize {
    GraphemeCursor::new(i, text.len(), true).prev_boundary(text, 0).ok().flatten().unwrap_or(0)
}
fn next(text: &str, i: usize) -> usize {
    GraphemeCursor::new(i, text.len(), true).next_boundary(text, 0).ok().flatten().unwrap_or(text.len())
}
fn words(text: &str) -> impl DoubleEndedIterator<Item = Range<usize>> {
    text.unicode_word_indices().map(|(at, w)| at..at + w.len())
}
/// The word at `i` or, between words, the piece of text there.
pub(crate) fn word_around(text: &str, i: usize) -> Range<usize> {
    if let Some(w) = words(text).find(|w| w.start <= i && i <= w.end) {
        return w;
    }
    let pieces = text.split_word_bound_indices().map(|(at, w)| at..at + w.len());
    pieces.rev().find(|p| p.start <= i).unwrap_or(0..0)
}
/// Where a finger that touched `i` puts the caret: beside the word, not in it.
fn word_edge(text: &str, i: usize) -> usize {
    match words(text).find(|w| w.contains(&i)) {
        Some(w) if text[w.start..i].graphemes(true).count() * 2 > text[w.clone()].graphemes(true).count() => w.end,
        Some(w) => w.start,
        None => i,
    }
}
fn paragraph_around(text: &str, i: usize) -> Range<usize> {
    let start = text[..i].rfind('\n').map_or(0, |n| n + 1);
    start..text[i..].find('\n').map_or(text.len(), |n| i + n)
}

#[derive(Clone, Copy, PartialEq)]
enum Change {
    Typing,
    Deleting,
    Composing,
    Other,
}
#[derive(Clone)]
struct Moment {
    text: String,
    selection: (usize, usize),
}
#[derive(Default)]
struct History {
    undo: Vec<Moment>,
    redo: Vec<Moment>,
    /// The kind of the last change and where it left the caret. A run of
    /// typing is undone together.
    last: Option<(Change, usize)>,
    /// The text after the last change. When it differs the app has replaced it.
    text: String,
}

impl History {
    /// Forgets the oldest changes, as each keeps all of the text, which can be long.
    fn shorten(&mut self) {
        const STEPS: usize = 200;
        const BYTES: usize = 4 << 20;
        let mut bytes = 0;
        let kept = self.undo.iter().rev().take(STEPS).take_while(|m| {
            bytes += m.text.len();
            bytes <= BYTES
        });
        let kept = kept.count().max(1);
        self.undo.drain(..self.undo.len() - kept);
    }
}

/// Keeps a field in step with a `#[focus_state]`.
#[derive(Clone)]
pub(crate) struct FocusLink {
    /// Whether the state names this field.
    pub is_on: Rc<dyn Fn() -> bool>,
    pub set: Rc<dyn Fn(bool)>,
}

impl PartialEq for FocusLink {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.set, &other.set)
    }
}

/// How a field was last built.
#[derive(Clone)]
pub(crate) struct Setup {
    pub scope: Scope,
    pub value: Binding<String>,
    pub font: Font,
    pub align: TextAlignment,
    pub line_spacing: f64,
    pub traits: InputTraits,
    /// The actions of `.on_submit`, innermost first.
    pub submit: Vec<Rc<dyn Fn()>>,
    pub links: Vec<FocusLink>,
}

/// Where a field's text was last drawn.
#[derive(Clone, Copy, Default)]
pub(crate) struct Placement {
    /// From the text's coordinates to the window's.
    pub to_window: Affine,
    /// Where lines wrap, if they do.
    pub wrap: Option<f64>,
    /// The part of the window the text shows in.
    pub visible: Rect,
}

/// The state of a text field. All positions are byte indices.
pub struct Editor {
    setup: RefCell<Setup>,
    pub(crate) placement: Cell<Placement>,
    /// The end of the selection that stays, and the one that moves: the caret.
    selection: Cell<(usize, usize)>,
    marked: Cell<Option<(usize, usize)>>,
    /// How text that is not edited here was laid out, whatever is in it.
    pub(crate) laid_out: RefCell<Option<Rc<TextLayout>>>,
    history: RefCell<History>,
    /// When the caret last moved; it stays solid for a moment after that.
    pub(crate) touched: Cell<Option<f64>>,
    /// Set when the caret has to be scrolled into view.
    pub(crate) reveal: Cell<bool>,
    /// The column that moving up and down aims for.
    column: Cell<Option<f64>>,
    menu: Cell<bool>,
    /// What a finger is dragging, for the loupe.
    pub(crate) held: Cell<Option<Point>>,
    taps: Cell<(f64, Point, u32)>,

    /// From the field's own coordinates.
    pub(crate) frame: Cell<Affine>,
    /// How far a single line is moved to keep the caret visible.
    pub(crate) scroll: Cell<f64>,
    pub(crate) caret_shown: Cell<Rect>,
    /// The carets at both ends of the selection, and everything it covers.
    pub(crate) selected: Cell<Option<(Rect, Rect, Rect)>>,
    /// Size of the scroll views around the field.
    pub(crate) viewport: Cell<f64>,
    /// How far the loupe and the menu have appeared.
    pub(crate) loupe: Cell<Tween>,
    pub(crate) menu_shown: Cell<Tween>,
    /// Whether the focus state has been told that this field has focus.
    linked: Cell<bool>,
}

impl Editor {
    pub(crate) fn new(setup: Setup) -> Self {
        Editor {
            setup: RefCell::new(setup),
            placement: Cell::default(),
            selection: Cell::default(),
            marked: Cell::default(),
            laid_out: RefCell::default(),
            history: RefCell::default(),
            touched: Cell::default(),
            reveal: Cell::default(),
            column: Cell::default(),
            menu: Cell::default(),
            held: Cell::default(),
            taps: Cell::new((f64::NEG_INFINITY, Point::ZERO, 0)),
            linked: Cell::default(),
            frame: Cell::default(),
            scroll: Cell::default(),
            caret_shown: Cell::default(),
            selected: Cell::default(),
            viewport: Cell::default(),
            loupe: Cell::default(),
            menu_shown: Cell::default(),
        }
    }
    pub(crate) fn set_up(&self, setup: Setup) {
        *self.setup.borrow_mut() = setup;
    }

    fn value(&self) -> Binding<String> {
        self.setup.borrow().value.clone()
    }
    pub fn text(&self) -> String {
        self.value().get()
    }
    pub fn traits(&self) -> InputTraits {
        self.setup.borrow().traits
    }
    /// Both ends of the selection, in bounds even if the app changed the text.
    fn ends(&self, text: &str) -> (usize, usize) {
        let (a, b) = self.selection.get();
        (floor(text, a), floor(text, b))
    }
    /// The selected bytes; empty for a caret.
    pub fn selection(&self) -> Range<usize> {
        self.selection_in(&self.text())
    }
    pub(crate) fn selection_in(&self, text: &str) -> Range<usize> {
        let (a, b) = self.ends(text);
        a.min(b)..a.max(b)
    }
    /// The bytes an input method is still composing.
    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked_in(&self.text())
    }
    pub(crate) fn marked_in(&self, text: &str) -> Option<Range<usize>> {
        let (a, b) = self.marked.get()?;
        (a < b && b <= text.len() && text.is_char_boundary(a) && text.is_char_boundary(b)).then_some(a..b)
    }
    pub fn is_focused(&self) -> bool {
        focus() == Some(self.setup.borrow().scope)
    }

    pub fn select(&self, range: Range<usize>) {
        self.set_ends(range.start, range.end);
    }
    fn set_ends(&self, anchor: usize, caret: usize) {
        if self.selection.replace((anchor, caret)) != (anchor, caret) {
            self.history.borrow_mut().last = None;
            self.reveal.set(true);
        }
        self.column.set(None);
        self.touched.set(None);
        self.close_menu();
        request_repaint();
    }
    /// Where a motion leads from the caret.
    fn destination(&self, text: &str, motion: Motion) -> usize {
        let (_, at) = self.ends(text);
        match motion {
            Motion::Left => previous(text, at),
            Motion::Right => next(text, at),
            Motion::WordLeft => words(text).rev().map(|w| w.start).find(|s| *s < at).unwrap_or(0),
            Motion::WordRight => words(text).map(|w| w.end).find(|e| *e > at).unwrap_or(text.len()),
            Motion::Start => 0,
            Motion::End => text.len(),
            Motion::LineStart | Motion::LineEnd => self.with_layout(text, |l| {
                let line = l.line_around(self.to_shown(text, at));
                self.of_shown(text, if motion == Motion::LineStart { line.start } else { line.end })
            }),
            Motion::Up | Motion::Down => self.with_layout(text, |l| {
                let caret = l.caret(self.to_shown(text, at));
                let x = self.column.get().unwrap_or(caret.x0);
                let y = if motion == Motion::Up { caret.y0 - 1.0 } else { caret.y1 + 1.0 };
                self.column.set(Some(x));
                match y {
                    y if y < 0.0 => 0,
                    y if y > l.size.height => text.len(),
                    y => self.of_shown(text, l.index_at(Point::new(x, y))),
                }
            }),
        }
    }
    pub fn move_caret(&self, motion: Motion, extend: bool) {
        let text = self.text();
        let (anchor, _) = self.ends(&text);
        let selection = self.selection_in(&text);
        let to = match motion {
            Motion::Left if !extend && !selection.is_empty() => selection.start,
            Motion::Right if !extend && !selection.is_empty() => selection.end,
            _ => self.destination(&text, motion),
        };
        let column = self.column.get().filter(|_| matches!(motion, Motion::Up | Motion::Down));
        self.marked.set(None);
        self.set_ends(if extend { anchor } else { to }, to);
        self.column.set(column);
    }

    /// Replaces `range` and puts the selection at `ends`.
    fn change(&self, range: Range<usize>, with: &str, ends: (usize, usize), kind: Change) {
        if !self.traits().editable {
            return;
        }
        let mut text = self.text();
        let before = Moment { selection: self.ends(&text), text: text.clone() };
        text.replace_range(range.clone(), with);
        if text != before.text {
            let mut h = self.history.borrow_mut();
            if h.text != before.text {
                *h = History::default();
            }
            let goes_on = h.last.is_some_and(|(k, at)| k == kind && kind != Change::Other && (kind == Change::Composing || at == range.end));
            if !goes_on {
                h.undo.push(before);
                h.shorten();
            }
            h.redo.clear();
            h.last = Some((kind, ends.1));
            h.text = text.clone();
            drop(h);
            self.value().set(text);
            self.history.borrow_mut().text = self.text();
        }
        self.selection.set(ends);
        self.column.set(None);
        self.touched.set(None);
        self.reveal.set(true);
        self.close_menu();
        request_repaint();
    }
    /// What typing replaces.
    fn target(&self, text: &str) -> Range<usize> {
        self.marked_in(text).unwrap_or_else(|| self.selection_in(text))
    }
    /// Leaves out what the field cannot hold.
    fn accepted(&self, text: &str) -> String {
        let multiline = self.traits().multiline;
        let text = text.replace("\r\n", "\n").replace(['\r', '\u{2028}', '\u{2029}'], "\n");
        let text = if multiline { text } else { text.replace('\n', " ") };
        text.chars().filter(|c| !c.is_control() || (multiline && matches!(c, '\n' | '\t'))).collect()
    }
    /// Types text in place of the selection, or finishes what is being composed.
    pub fn insert(&self, s: &str) {
        if !self.traits().multiline && matches!(s, "\n" | "\r") {
            return self.submit();
        }
        let s = self.accepted(s);
        let text = self.text();
        let kind = if self.marked_in(&text).is_some() { Change::Composing } else { Change::Typing };
        let range = self.target(&text);
        let end = range.start + s.len();
        self.marked.set(None);
        self.change(range, &s, (end, end), kind);
        if kind == Change::Composing || s.ends_with(['\n', ' ']) {
            self.history.borrow_mut().last = None;
        }
    }
    /// Replaces a part of the text, as autocorrection does.
    pub fn replace(&self, range: Range<usize>, s: &str) {
        let text = self.text();
        let range = self.within(&text, range);
        let s = self.accepted(s);
        let end = range.start + s.len();
        self.marked.set(None);
        self.change(range, &s, (end, end), Change::Other);
    }
    /// Shows unfinished text of an input method. `selected` is a part of it.
    pub fn compose(&self, s: &str, selected: Range<usize>) {
        let s = self.accepted(s);
        let text = self.text();
        let range = self.target(&text);
        let start = range.start;
        self.marked.set((!s.is_empty()).then_some((start, start + s.len())));
        let at = |i: usize| start + floor(&s, i);
        self.change(range, &s, (at(selected.start), at(selected.end)), Change::Composing);
    }
    /// Takes all of the text from an input method that edits a copy of it, with its
    /// selection and what it is composing. Only what differs counts as a change.
    pub fn adopt(&self, new: &str, selection: Range<usize>, marked: Option<Range<usize>>) {
        let old = self.text();
        let same = |a: &mut dyn Iterator<Item = (char, char)>| a.take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum::<usize>();
        let start = same(&mut old.chars().zip(new.chars()));
        let end = same(&mut old[start..].chars().rev().zip(new[start..].chars().rev()));
        let (range, typed) = (start..old.len() - end, self.accepted(&new[start..new.len() - end]));
        let selection = self.within(new, selection);
        let marked = marked.map(|m| self.within(new, m)).filter(|m| !m.is_empty());
        let as_typed = typed == new[start..new.len() - end];
        let ends = if as_typed { (selection.start, selection.end) } else { (start + typed.len(), start + typed.len()) };
        let marked = marked.filter(|_| as_typed).map(|m| (m.start, m.end));
        let was_marked = self.marked.replace(marked).is_some();
        if range.is_empty() && typed.is_empty() {
            return self.set_ends(ends.0, ends.1);
        }
        let kind = match () {
            () if marked.is_some() || was_marked => Change::Composing,
            () if typed.is_empty() => Change::Deleting,
            () => Change::Typing,
        };
        self.change(range, &typed, ends, kind);
        if marked.is_none() && (was_marked || typed.ends_with(['\n', ' '])) {
            self.history.borrow_mut().last = None;
        }
    }
    /// Accepts what is being composed as it is.
    pub fn finish_composing(&self) {
        if self.marked.take().is_some() {
            self.history.borrow_mut().last = None;
            request_repaint();
        }
    }
    /// Deletes the selection or, without one, from the caret to where `motion` leads.
    pub fn delete(&self, motion: Motion) {
        let text = self.text();
        let selection = self.selection_in(&text);
        let (_, caret) = self.ends(&text);
        let range = if selection.is_empty() {
            let to = self.destination(&text, motion);
            caret.min(to)..caret.max(to)
        } else {
            selection
        };
        let marked = self.marked_in(&text).and_then(|m| {
            let left = m.start.min(range.start)..m.end.saturating_sub(range.len()).max(m.start);
            (range.start >= m.start && range.end <= m.end && !left.is_empty()).then_some((left.start, left.end))
        });
        let kind = if marked.is_some() { Change::Composing } else { Change::Deleting };
        self.marked.set(marked);
        self.change(range.clone(), "", (range.start, range.start), kind);
    }
    /// A range moved to the edges of characters.
    fn within(&self, text: &str, range: Range<usize>) -> Range<usize> {
        let snap = |i: usize| (0..=i.min(text.len())).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
        let start = snap(range.start);
        start..snap(range.end).max(start)
    }

    pub fn submit(&self) {
        self.finish_composing();
        let (submit, links) = {
            let s = self.setup.borrow();
            (s.submit.clone(), s.links.clone())
        };
        set_focus(None);
        if self.linked.replace(false) {
            links.iter().filter(|l| (l.is_on)()).for_each(|l| (l.set)(false));
        }
        submit.iter().for_each(|f| f());
    }

    /// Whether a command would do anything.
    pub fn can(&self, command: EditCommand) -> bool {
        let text = self.text();
        let (selected, secure) = (!self.selection_in(&text).is_empty(), self.traits().secure);
        match command {
            EditCommand::Cut | EditCommand::Paste | EditCommand::Undo | EditCommand::Redo if !self.traits().editable => false,
            EditCommand::Cut | EditCommand::Copy => selected && !secure,
            EditCommand::Paste => pasteboard().has_text(),
            EditCommand::Select => !selected && !text.is_empty() && !secure,
            EditCommand::SelectAll => !text.is_empty() && self.selection_in(&text) != (0..text.len()),
            EditCommand::Undo => self.history.borrow().text == text && !self.history.borrow().undo.is_empty(),
            EditCommand::Redo => self.history.borrow().text == text && !self.history.borrow().redo.is_empty(),
        }
    }
    pub fn perform(&self, command: EditCommand) {
        if !self.can(command) {
            return;
        }
        let text = self.text();
        let selection = self.selection_in(&text);
        match command {
            EditCommand::Copy => {
                pasteboard().write(&text[selection].replace(crate::text::PICTURE, ""));
                self.close_menu();
            }
            EditCommand::Cut => {
                pasteboard().write(&text[selection.clone()]);
                self.replace(selection, "");
            }
            EditCommand::Paste => {
                if let Some(s) = pasteboard().read() {
                    self.replace(self.target(&text), &s);
                }
            }
            EditCommand::Select => {
                let w = word_around(&text, selection.start);
                self.finish_composing();
                self.set_ends(w.start, w.end);
                self.open_menu();
            }
            EditCommand::SelectAll => {
                self.finish_composing();
                self.set_ends(0, text.len());
                self.open_menu();
            }
            EditCommand::Undo | EditCommand::Redo => self.travel(command == EditCommand::Undo),
        }
    }
    fn travel(&self, back: bool) {
        let text = self.text();
        let now = Moment { selection: self.ends(&text), text };
        let mut h = self.history.borrow_mut();
        let Some(then) = (if back { h.undo.pop() } else { h.redo.pop() }) else { return };
        if back {
            h.redo.push(now)
        } else {
            h.undo.push(now)
        }
        h.last = None;
        h.text = then.text.clone();
        drop(h);
        self.marked.set(None);
        self.value().set(then.text);
        self.set_ends(then.selection.0, then.selection.1);
    }
    pub(crate) fn handle(&self, event: TextEvent) {
        match event {
            TextEvent::Insert(s) => self.insert(&s),
            TextEvent::Compose(s, selected) => self.compose(&s, selected),
            TextEvent::Delete(motion) => self.delete(motion),
            TextEvent::Move(motion) => self.move_caret(motion, false),
            TextEvent::Extend(motion) => self.move_caret(motion, true),
            TextEvent::Submit => self.insert("\n"),
            TextEvent::Command(command) => self.perform(command),
            TextEvent::Tab { .. } => {}
        }
    }

    /// Builds the field again, with what surrounds its text.
    fn refresh(&self) {
        self.setup.borrow().scope.refresh();
    }

    pub fn open_menu(&self) {
        if !self.menu.replace(true) {
            let mut shown = Tween::at(0.0);
            shown.retarget(1.0, Animation::ease_out(0.2));
            self.menu_shown.set(shown);
            self.refresh();
        }
    }
    pub fn close_menu(&self) {
        if self.menu.replace(false) {
            self.refresh();
        }
    }
    pub(crate) fn menu_is_open(&self) -> bool {
        self.menu.get() && self.held.get().is_none()
    }
    /// What the edit menu points at while it is wanted, in window coordinates.
    pub fn menu(&self) -> Option<Rect> {
        if !self.menu_is_open() {
            return None;
        }
        let all = self.selected.get().map_or(self.caret_shown.get(), |s| s.2);
        let shown = all.intersect(self.placement.get().visible.inflate(2.0, 2.0));
        (shown.height() > 0.0).then_some(shown)
    }

    /// Gives the field focus with the caret at the end, as when an app does it.
    pub(crate) fn focus(&self) {
        if !self.is_focused() {
            let end = self.text().len();
            self.set_ends(end, end);
            self.reveal.set(true);
            set_focus(Some(self.setup.borrow().scope));
        }
    }
    /// Gives up focus, as when the system hides the keyboard.
    pub fn resign(&self) {
        if self.is_focused() {
            self.finish_composing();
            set_focus(None);
        }
    }
    /// Brings the focus state and the focus itself in line. Returns what is to
    /// be written to the state once views have been built.
    pub(crate) fn sync_focus(self: &Rc<Self>) -> Vec<Rc<dyn Fn()>> {
        let (links, scope) = {
            let s = self.setup.borrow();
            (s.links.clone(), s.scope)
        };
        let (has, had) = (focus() == Some(scope), self.linked.get());
        if !has {
            self.marked.set(None);
            self.menu.set(false);
            self.held.set(None);
        }
        if links.is_empty() {
            return Vec::new();
        }
        let wanted = links.iter().any(|l| (l.is_on)());
        if wanted != had && has == had {
            self.linked.set(wanted);
            if wanted {
                self.focus()
            } else {
                self.resign()
            }
            return Vec::new();
        }
        let stale: Vec<_> = links.into_iter().filter(|l| (l.is_on)() != has).collect();
        if stale.is_empty() {
            self.linked.set(has);
        }
        let write = |l: FocusLink| {
            let this = self.clone();
            Rc::new(move || {
                this.linked.set(has);
                if (l.is_on)() != has {
                    (l.set)(has)
                }
            }) as Rc<dyn Fn()>
        };
        stale.into_iter().map(write).collect()
    }

    /// What is drawn for the text: itself, or bullets.
    pub(crate) fn shown(&self, text: &str) -> String {
        if self.traits().secure { "•".repeat(text.graphemes(true).count()) } else { text.to_string() }
    }
    pub(crate) fn to_shown(&self, text: &str, i: usize) -> usize {
        if self.traits().secure { text[..i].graphemes(true).count() * '•'.len_utf8() } else { i }
    }
    fn of_shown(&self, text: &str, i: usize) -> usize {
        if self.traits().secure { text.grapheme_indices(true).nth(i / '•'.len_utf8()).map_or(text.len(), |(at, _)| at) } else { floor(text, i) }
    }
    /// From where the font puts bullets to the middle of their places.
    pub(crate) fn bullet_shift(&self) -> Vec2 {
        if self.traits().secure { Vec2::new(-0.07, 0.04) * self.setup.borrow().font.size } else { Vec2::ZERO }
    }
    pub(crate) fn layout(&self, text: &str, wrap: Option<f64>, system: &mut TextSystem) -> Rc<TextLayout> {
        if let Some(own) = self.laid_out.borrow().clone() {
            return own;
        }
        let (font, align, line_spacing) = {
            let s = self.setup.borrow();
            (s.font, s.align, s.line_spacing)
        };
        let align = if wrap.is_some() { align } else { TextAlignment::Leading };
        let mut span = ShapedSpan::new(self.shown(text), font);
        if self.traits().secure {
            span.font.size *= 1.38;
            span.spacing = -0.165 * font.size;
        }
        system.layout(&[span], wrap, &Paragraph { line_spacing, ..Paragraph::new(usize::MAX, align) })
    }
    fn with_layout<R>(&self, text: &str, f: impl FnOnce(&TextLayout) -> R) -> R {
        let layout = self.layout(text, self.placement.get().wrap, &mut crate::host::measuring_text());
        f(&layout)
    }
    /// The caret for a position, in window coordinates.
    pub fn caret(&self, index: usize) -> Rect {
        let text = self.text();
        let caret = self.with_layout(&text, |l| l.caret(self.to_shown(&text, floor(&text, index))));
        self.placement.get().to_window.transform_rect_bbox(Rect::new(caret.x0 - 1.0, caret.y0 - 1.0, caret.x0 + 1.0, caret.y1 + 1.0))
    }
    /// The areas a range covers, in window coordinates.
    pub fn areas(&self, range: Range<usize>) -> Vec<Rect> {
        let text = self.text();
        let range = self.within(&text, range);
        let areas = self.with_layout(&text, |l| l.areas(self.to_shown(&text, range.start)..self.to_shown(&text, range.end)));
        let to_window = self.placement.get().to_window;
        areas.into_iter().map(|r| to_window.transform_rect_bbox(r)).collect()
    }
    /// The position nearest to a point in the window.
    pub fn index_at(&self, at: Point) -> usize {
        let text = self.text();
        let p = self.placement.get().to_window.inverse() * at;
        self.with_layout(&text, |l| self.of_shown(&text, l.index_at(p)))
    }

    /// A tap: the first places the caret, the second selects a word and the
    /// third a paragraph.
    pub(crate) fn tap(&self, at: Point) {
        const DOUBLE_TAP: f64 = 0.35;
        let (time, place, count) = self.taps.get();
        let count = if now() - time < DOUBLE_TAP && at.distance(place) < 30.0 { count + 1 } else { 1 };
        self.taps.set((now(), at, count));
        let (text, focused) = (self.text(), self.is_focused());
        let selection = self.selection_in(&text);
        let i = self.index_at(at);
        let secure = self.traits().secure;
        self.finish_composing();
        match count {
            _ if secure && count > 1 => self.perform(EditCommand::SelectAll),
            1 => {
                let menu = self.menu.get();
                let i = if cfg!(any(target_os = "ios", target_os = "android")) && !secure { word_edge(&text, i) } else { i };
                let again = focused && (selection == (i..i) || (!selection.is_empty() && selection.start <= i && i <= selection.end));
                if again {
                    if menu { self.close_menu() } else { self.open_menu() }
                } else {
                    self.set_ends(i, i);
                }
            }
            2 => self.select_and_offer(word_around(&text, i)),
            _ => self.select_and_offer(paragraph_around(&text, i)),
        }
        if !focused {
            self.reveal.set(true);
            set_focus(Some(self.setup.borrow().scope));
        }
        request_repaint();
    }
    fn select_and_offer(&self, range: Range<usize>) {
        self.set_ends(range.start, range.end);
        if !self.text().is_empty() {
            self.open_menu();
        }
    }
    /// Selects the word at a point, or goes on to the one that a finger has moved to.
    pub(crate) fn select_words(&self, from: Point, to: Point) {
        let text = self.text();
        let (a, b) = (word_around(&text, self.index_at(from)), word_around(&text, self.index_at(to)));
        if !self.is_focused() {
            set_focus(Some(self.setup.borrow().scope));
        }
        self.set_ends(a.start.min(b.start), a.end.max(b.end));
    }
    /// Moves the caret, or one end of the selection, along with a finger.
    pub(crate) fn hold(&self, at: Point, end: Option<HeldEnd>) {
        if !self.is_focused() {
            set_focus(Some(self.setup.borrow().scope));
        }
        self.finish_composing();
        let text = self.text();
        let i = self.index_at(at);
        let selection = self.selection_in(&text);
        let (anchor, i) = match end {
            None => (i, i),
            Some(HeldEnd::Start) => (selection.end, i.min(previous(&text, selection.end))),
            Some(HeldEnd::End) => (selection.start, i.max(next(&text, selection.start))),
        };
        self.set_ends(anchor, i);
        self.held.set(Some(at));
    }
    pub(crate) fn let_go(&self) {
        self.held.set(None);
        if !self.selection().is_empty() {
            self.open_menu();
        }
        self.refresh();
    }
    /// The end of the selection that moves.
    pub(crate) fn caret_in(&self, text: &str) -> usize {
        self.ends(text).1
    }
}

/// One of the two handles of a selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeldEnd {
    Start,
    End,
}

const LANGUAGES: [&str; 35] = [
    "en", "ar", "ca", "cs", "da", "de", "el", "es", "fi", "fr", "he", "hi", "hr", "hu", "id", "it", "ja", "ko", "ms", "nb", "nl", "pl", "pt", "pt-PT", "ro",
    "ru", "sk", "sl", "sv", "th", "tr", "uk", "vi", "zh-Hans", "zh-Hant",
];
const WORDS: [[&str; 5]; 35] = [
    ["Cut", "Copy", "Paste", "Select", "Select All"],
    ["قص", "نسخ", "لصق", "تحديد", "تحديد الكل"],
    ["Retalla", "Copia", "Enganxa", "Selecciona", "Selecciona‑ho tot"],
    ["Vyjmout", "Zkopírovat", "Vložit", "Vybrat", "Vybrat vše"],
    ["Klip", "Kopier", "Sæt ind", "Vælg", "Vælg alt"],
    ["Ausschneiden", "Kopieren", "Einsetzen", "Auswählen", "Alles auswählen"],
    ["Αποκοπή", "Αντιγραφή", "Επικόλληση", "Επιλογή", "Επιλογή όλων"],
    ["Cortar", "Copiar", "Pegar", "Seleccionar", "Seleccionar todo"],
    ["Leikkaa", "Kopioi", "Sijoita", "Valitse", "Valitse kaikki"],
    ["Couper", "Copier", "Coller", "Sélectionner", "Tout sélectionner"],
    ["גזירה", "העתקה", "הדבקה", "בחירה", "בחירת הכול"],
    ["कट", "कॉपी", "पेस्ट", "चुनें", "सभी चुनें"],
    ["Izreži", "Kopiraj", "Zalijepi", "Odaberi", "Odaberi sve"],
    ["Kivágás", "Másolás", "Beillesztés", "Kijelölés", "Az összes kijelölése"],
    ["Potong", "Salin", "Tempel", "Pilih", "Pilih Semua"],
    ["Taglia", "Copia", "Incolla", "Seleziona", "Seleziona tutto"],
    ["カット", "コピー", "ペースト", "選択", "すべてを選択"],
    ["오려두기", "복사하기", "붙여넣기", "선택", "전체 선택"],
    ["Potong", "Salin", "Tampal", "Pilih", "Pilih Semua"],
    ["Klipp ut", "Kopier", "Lim inn", "Marker", "Marker alt"],
    ["Knip", "Kopieer", "Plak", "Selecteer", "Selecteer alles"],
    ["Wytnij", "Kopiuj", "Wklej", "Zaznacz", "Zaznacz wszystko"],
    ["Cortar", "Copiar", "Colar", "Selecionar", "Selecionar Tudo"],
    ["Cortar", "Copiar", "Colar", "Selecionar", "Selecionar tudo"],
    ["Tăiați", "Copiați", "Lipiți", "Selectați", "Selectați tot"],
    ["Вырезать", "Скопировать", "Вставить", "Выбрать", "Выбрать все"],
    ["Vystrihnúť", "Kopírovať", "Vložiť", "Vybrať", "Vybrať všetko"],
    ["Izreži", "Kopiraj", "Prilepi", "Izberi", "Izberi vse"],
    ["Klipp ut", "Kopiera", "Klistra in", "Markera", "Markera allt"],
    ["ตัด", "คัดลอก", "วาง", "เลือก", "เลือกทั้งหมด"],
    ["Kes", "Kopyala", "Yapıştır", "Seç", "Tümünü Seç"],
    ["Вирізати", "Скопіювати", "Вставити", "Вибрати", "Вибрати все"],
    ["Cắt", "Sao chép", "Dán", "Chọn", "Chọn tất cả"],
    ["剪切", "拷贝", "粘贴", "选择", "全选"],
    ["剪下", "拷貝", "貼上", "選取", "全選"],
];

pub(crate) fn command_name(command: EditCommand, locale: &Locale) -> &'static str {
    let words = &WORDS[locale.best_of(&LANGUAGES).unwrap_or(0)];
    match command {
        EditCommand::Cut => words[0],
        EditCommand::Copy => words[1],
        EditCommand::Paste => words[2],
        EditCommand::Select => words[3],
        EditCommand::SelectAll => words[4],
        EditCommand::Undo | EditCommand::Redo => "",
    }
}
