//! Connects the system's keyboards and edit menu to the text field in use.
//!
//! An invisible view takes the keyboard's messages. It stores no text: every
//! question and change goes straight to the field's [`Editor`]. UIKit asks in
//! the middle of anything, also while winit is busy, so nothing here goes
//! through the event loop.

use super::accessibility as access;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message, class, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSAttributedStringKey, NSComparisonResult, NSDictionary, NSInteger, NSRange, NSString, NSUndoManager};
use objc2_ui_kit::*;
use rustui_core::accessibility::{AccessibilityNode, Id};
use rustui_core::editing::{EditCommand, Editor, InputTraits, KeyboardType, Motion, SubmitLabel, TextContentType, TextInputAutocapitalization};
use rustui_core::geometry::{Point, Rect};
use std::cell::{Cell, OnceCell, RefCell};
use std::ops::Range;
use std::rc::Rc;

thread_local! {
    static VIEW: OnceCell<Retained<InputView>> = const { OnceCell::new() };
}
fn view() -> Option<Retained<InputView>> {
    let overlay = access::overlay()?;
    VIEW.with(|v| Some(v.get_or_init(|| InputView::attached_to(&overlay)).clone()))
}

/// The view, as the element for the field it writes to.
pub fn element_for(field: &Rc<Editor>, id: Id) -> Option<Retained<AnyObject>> {
    let view = view().filter(|v| v.ivars().field.borrow().as_ref().is_some_and(|f| Rc::ptr_eq(f, field)))?;
    view.ivars().element.set(Some(id));
    Some(view.into_super().into_super().into_super().into_super())
}
/// What the system says about a text field that is not in use.
pub fn resting_traits(secure: bool) -> UIAccessibilityTraits {
    thread_local! {
        static TRAITS: OnceCell<[UIAccessibilityTraits; 2]> = const { OnceCell::new() };
    }
    let ask = || {
        // SAFETY: a text field that is only asked, and never shown.
        unsafe {
            let field: Retained<NSObject> = msg_send![class!(UITextField), new];
            let plain = msg_send![&*field, accessibilityTraits];
            let _: () = msg_send![&*field, setSecureTextEntry: true];
            [plain, msg_send![&*field, accessibilityTraits]]
        }
    };
    TRAITS.with(|t| t.get_or_init(ask)[usize::from(secure)])
}
/// A trait without a name that views with text get and native fields do not:
/// VoiceOver would say "empty line", and put the caret at the start.
const EMPTY_LINE: UIAccessibilityTraits = 0x8000_0000_0000;

/// Shows the keyboard for the field that has focus, hides it when none has,
/// and tells it about changes that did not come from it. Call after each frame.
pub fn sync(field: Option<Rc<Editor>>) {
    if (field.is_some() || VIEW.with(|v| v.get().is_some()))
        && let Some(view) = view()
    {
        view.follow(field);
    }
}

define_class!(
    /// A place in the text, as bytes from its start.
    #[unsafe(super(UITextPosition))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUITextPosition"]
    #[ivars = usize]
    struct Position;

    unsafe impl NSObjectProtocol for Position {}
);
impl Position {
    fn new(at: usize) -> Retained<Self> {
        let this = Self::alloc(main_thread()).set_ivars(at);
        // SAFETY: NSObject's plain initializer.
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    #[unsafe(super(UITextRange))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUITextRange"]
    #[ivars = (usize, usize)]
    struct TextRange;

    unsafe impl NSObjectProtocol for TextRange {}

    impl TextRange {
        #[unsafe(method(isEmpty))]
        fn is_empty(&self) -> bool {
            self.ivars().0 == self.ivars().1
        }
        #[unsafe(method_id(start))]
        fn start(&self) -> Retained<UITextPosition> {
            Position::new(self.ivars().0).into_super()
        }
        #[unsafe(method_id(end))]
        fn end(&self) -> Retained<UITextPosition> {
            Position::new(self.ivars().1).into_super()
        }
    }
);
impl TextRange {
    fn over(range: Range<usize>) -> Retained<UITextRange> {
        let this = Self::alloc(main_thread()).set_ivars((range.start, range.end));
        // SAFETY: NSObject's plain initializer.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        this.into_super()
    }
}

define_class!(
    #[unsafe(super(UITextSelectionRect))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUITextSelectionRect"]
    #[ivars = (CGRect, bool, bool)]
    struct SelectionRect;

    unsafe impl NSObjectProtocol for SelectionRect {}

    impl SelectionRect {
        #[unsafe(method(rect))]
        fn rect(&self) -> CGRect {
            self.ivars().0
        }
        #[unsafe(method(writingDirection))]
        fn writing_direction(&self) -> NSWritingDirection {
            NSWritingDirection::LeftToRight
        }
        #[unsafe(method(containsStart))]
        fn contains_start(&self) -> bool {
            self.ivars().1
        }
        #[unsafe(method(containsEnd))]
        fn contains_end(&self) -> bool {
            self.ivars().2
        }
        #[unsafe(method(isVertical))]
        fn is_vertical(&self) -> bool {
            false
        }
    }
);

fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("UIKit calls on the main thread")
}
fn byte(p: &UITextPosition) -> usize {
    p.downcast_ref::<Position>().map_or(0, |p| *p.ivars())
}
fn bytes(r: &UITextRange) -> Range<usize> {
    r.downcast_ref::<TextRange>().map_or(0..0, |r| r.ivars().0.min(r.ivars().1)..r.ivars().0.max(r.ivars().1))
}
/// The part of `text` in a range that may be out of date.
fn part(text: &str, r: Range<usize>) -> &str {
    let r = floor(text, r.start)..floor(text, r.end);
    &text[r]
}
fn floor(text: &str, i: usize) -> usize {
    (0..=i.min(text.len())).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0)
}
// UIKit counts in UTF-16.
fn units(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}
fn from_units(text: &str, units: usize) -> usize {
    let mut left = units;
    let end = text.char_indices().find(|(_, c)| {
        let done = left < c.len_utf16();
        left = left.saturating_sub(c.len_utf16());
        done
    });
    end.map_or(text.len(), |(i, _)| i)
}
fn cg(r: Rect) -> CGRect {
    CGRect::new(CGPoint::new(r.x0, r.y0), CGSize::new(r.width(), r.height()))
}

/// What the keyboard was last told.
#[derive(Clone, PartialEq, Default)]
struct Known {
    text: String,
    selection: Range<usize>,
    marked: Option<Range<usize>>,
}
impl Known {
    fn of(e: &Editor) -> Self {
        Known { text: e.text(), selection: e.selection(), marked: e.marked() }
    }
}

#[derive(Default)]
pub struct Ivars {
    field: RefCell<Option<Rc<Editor>>>,
    delegate: RefCell<Option<Weak<ProtocolObject<dyn UITextInputDelegate>>>>,
    tokenizer: OnceCell<Retained<UITextInputStringTokenizer>>,
    menu: OnceCell<Retained<UIEditMenuInteraction>>,
    undo: OnceCell<Retained<UndoManager>>,
    /// The menu on screen, where it points and the text it was opened for.
    shown: RefCell<Option<ShownMenu>>,
    known: RefCell<Known>,
    traits: Cell<Option<InputTraits>>,
    /// Set while the keyboard is hidden from this side.
    leaving: Cell<bool>,
    /// The field's place among the elements on screen.
    element: Cell<Option<Id>>,
}

define_class!(
    /// What shaking, swiping with three fingers and hardware keyboards talk to.
    /// The field itself remembers what there is to undo.
    #[unsafe(super(NSUndoManager))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUIUndoManager"]
    struct UndoManager;

    unsafe impl NSObjectProtocol for UndoManager {}

    impl UndoManager {
        #[unsafe(method(canUndo))]
        fn can_undo(&self) -> bool {
            on_view(false, |v| v.with(false, |e| e.can(EditCommand::Undo)))
        }
        #[unsafe(method(canRedo))]
        fn can_redo(&self) -> bool {
            on_view(false, |v| v.with(false, |e| e.can(EditCommand::Redo)))
        }
        #[unsafe(method(undo))]
        fn undo(&self) {
            on_view((), |v| v.perform(EditCommand::Undo));
        }
        #[unsafe(method(redo))]
        fn redo(&self) {
            on_view((), |v| v.perform(EditCommand::Redo));
        }
    }
);
fn on_view<R>(otherwise: R, f: impl FnOnce(&InputView) -> R) -> R {
    VIEW.with(|v| v.get().cloned()).map_or(otherwise, |v| f(&v))
}

struct ShownMenu {
    configuration: Retained<UIEditMenuConfiguration>,
    at: Rect,
    selection: Range<usize>,
}

define_class!(
    #[unsafe(super(UIView, UIResponder))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUIInputView"]
    #[ivars = Ivars]
    struct InputView;

    unsafe impl NSObjectProtocol for InputView {}

    impl InputView {
        #[unsafe(method(canBecomeFirstResponder))]
        fn can_become_first_responder(&self) -> bool {
            true
        }
        /// Text that is only selected takes no keyboard: nothing is in its place.
        #[unsafe(method_id(inputView))]
        fn input_view(&self) -> Option<Retained<UIView>> {
            // SAFETY: a view without a size.
            (!self.input_traits().editable).then(|| unsafe { msg_send![UIView::class(), new] })
        }
        /// UIKit also calls this itself, for the key that hides the keyboard.
        #[unsafe(method(resignFirstResponder))]
        fn resign_first_responder(&self) -> bool {
            // SAFETY: what this overrides, with the same signature.
            let done: bool = unsafe { msg_send![super(self), resignFirstResponder] };
            if done && !self.ivars().leaving.get() {
                self.with((), |e| e.resign());
            }
            done
        }

        // The edit menu and the shortcuts of hardware keyboards. The system
        // lets an app paste without asking when these are what it calls.
        #[unsafe(method(canPerformAction:withSender:))]
        fn can_perform(&self, action: Sel, sender: Option<&AnyObject>) -> bool {
            match command(action) {
                Some(c) => self.with(false, |e| e.can(c)),
                // SAFETY: what this overrides, with the same arguments.
                None => unsafe { msg_send![super(self), canPerformAction: action, withSender: sender] },
            }
        }
        #[unsafe(method(cut:))]
        fn cut(&self, _: Option<&AnyObject>) {
            self.perform(EditCommand::Cut);
        }
        #[unsafe(method(copy:))]
        fn copy_text(&self, _: Option<&AnyObject>) {
            self.perform(EditCommand::Copy);
        }
        #[unsafe(method(paste:))]
        fn paste(&self, _: Option<&AnyObject>) {
            self.perform(EditCommand::Paste);
        }
        #[unsafe(method(select:))]
        fn select(&self, _: Option<&AnyObject>) {
            self.perform(EditCommand::Select);
        }
        #[unsafe(method(selectAll:))]
        fn select_all(&self, _: Option<&AnyObject>) {
            self.perform(EditCommand::SelectAll);
        }
        #[unsafe(method_id(undoManager))]
        fn undo_manager(&self) -> Retained<UndoManager> {
            // SAFETY: NSObject's plain initializer.
            self.ivars().undo.get_or_init(|| unsafe { msg_send![UndoManager::class(), new] }).clone()
        }
    }

    // As the field that is in use, for VoiceOver.
    impl InputView {
        #[unsafe(method(isAccessibilityElement))]
        fn is_element(&self) -> bool {
            self.ivars().element.get().is_some()
        }
        #[unsafe(method_id(accessibilityContainer))]
        fn container(&self) -> Option<Retained<AnyObject>> {
            self.ivars().element.get().and_then(access::container)
        }
        #[unsafe(method_id(accessibilityLabel))]
        fn label(&self) -> Option<Retained<NSString>> {
            self.ask(None, |n| access::text(&n.label))
        }
        #[unsafe(method_id(accessibilityValue))]
        fn value(&self) -> Option<Retained<NSString>> {
            self.ask(None, |n| Some(NSString::from_str(&n.value)))
        }
        #[unsafe(method_id(accessibilityHint))]
        fn hint(&self) -> Option<Retained<NSString>> {
            self.ask(None, |n| access::text(&n.hint))
        }
        #[unsafe(method_id(accessibilityIdentifier))]
        fn identifier(&self) -> Option<Retained<NSString>> {
            self.ask(None, |n| access::text(&n.identifier))
        }
        #[unsafe(method(accessibilityTraits))]
        fn traits(&self) -> UIAccessibilityTraits {
            // SAFETY: what this overrides, with the same signature.
            let own: UIAccessibilityTraits = unsafe { msg_send![super(self), accessibilityTraits] };
            self.ask(own, |n| own & !EMPTY_LINE | access::traits(n))
        }
        #[unsafe(method(accessibilityFrame))]
        fn accessibility_frame(&self) -> CGRect {
            UIAccessibilityConvertFrameToScreenCoordinates(self.ask(CGRect::ZERO, |n| cg(n.frame)), self)
        }
        #[unsafe(method(accessibilityPerformEscape))]
        fn escape(&self) -> bool {
            self.ivars().element.get().is_some_and(access::escape)
        }
        #[unsafe(method(accessibilityScroll:))]
        fn scroll(&self, direction: UIAccessibilityScrollDirection) -> bool {
            self.ivars().element.get().is_some_and(|id| access::scroll(id, direction))
        }
        #[unsafe(method_id(accessibilityCustomActions))]
        fn custom_actions(&self) -> Option<Retained<NSArray<UIAccessibilityCustomAction>>> {
            self.ivars().element.get().and_then(|id| access::custom_actions(id, self))
        }
        #[unsafe(method(runCustomAction:))]
        fn run_custom_action(&self, action: &UIAccessibilityCustomAction) -> bool {
            self.ivars().element.get().is_some_and(|id| access::run_custom_action(id, action))
        }
        #[unsafe(method(accessibilityElementDidBecomeFocused))]
        fn did_become_focused(&self) {
            self.ivars().element.get().into_iter().for_each(|id| access::focused(id, true));
        }
        #[unsafe(method(accessibilityElementDidLoseFocus))]
        fn did_lose_focus(&self) {
            self.ivars().element.get().into_iter().for_each(|id| access::focused(id, false));
        }
    }

    unsafe impl UIKeyInput for InputView {
        #[unsafe(method(hasText))]
        fn has_text(&self) -> bool {
            self.with(false, |e| !e.text().is_empty())
        }
        #[unsafe(method(insertText:))]
        fn insert_text(&self, text: &NSString) {
            self.change(|e| e.insert(&text.to_string()));
        }
        #[unsafe(method(deleteBackward))]
        fn delete_backward(&self) {
            self.change(|e| e.delete(Motion::Left));
        }
    }

    unsafe impl UITextInputTraits for InputView {
        #[unsafe(method(keyboardType))]
        fn keyboard_type(&self) -> UIKeyboardType {
            match self.input_traits().keyboard {
                KeyboardType::Default => UIKeyboardType::Default,
                KeyboardType::AsciiCapable => UIKeyboardType::ASCIICapable,
                KeyboardType::NumbersAndPunctuation => UIKeyboardType::NumbersAndPunctuation,
                KeyboardType::Url => UIKeyboardType::URL,
                KeyboardType::NumberPad => UIKeyboardType::NumberPad,
                KeyboardType::PhonePad => UIKeyboardType::PhonePad,
                KeyboardType::NamePhonePad => UIKeyboardType::NamePhonePad,
                KeyboardType::EmailAddress => UIKeyboardType::EmailAddress,
                KeyboardType::DecimalPad => UIKeyboardType::DecimalPad,
                KeyboardType::Twitter => UIKeyboardType::Twitter,
                KeyboardType::WebSearch => UIKeyboardType::WebSearch,
                KeyboardType::AsciiCapableNumberPad => UIKeyboardType::ASCIICapableNumberPad,
            }
        }
        #[unsafe(method(returnKeyType))]
        fn return_key_type(&self) -> UIReturnKeyType {
            match self.input_traits().submit_label {
                SubmitLabel::Return => UIReturnKeyType::Default,
                SubmitLabel::Done => UIReturnKeyType::Done,
                SubmitLabel::Go => UIReturnKeyType::Go,
                SubmitLabel::Send => UIReturnKeyType::Send,
                SubmitLabel::Join => UIReturnKeyType::Join,
                SubmitLabel::Route => UIReturnKeyType::Route,
                SubmitLabel::Search => UIReturnKeyType::Search,
                SubmitLabel::Next => UIReturnKeyType::Next,
                SubmitLabel::Continue => UIReturnKeyType::Continue,
            }
        }
        #[unsafe(method(enablesReturnKeyAutomatically))]
        fn enables_return_key_automatically(&self) -> bool {
            self.input_traits().return_key_needs_text
        }
        #[unsafe(method(autocapitalizationType))]
        fn autocapitalization_type(&self) -> UITextAutocapitalizationType {
            match self.input_traits().capitalization {
                TextInputAutocapitalization::Never => UITextAutocapitalizationType::None,
                TextInputAutocapitalization::Words => UITextAutocapitalizationType::Words,
                TextInputAutocapitalization::Sentences => UITextAutocapitalizationType::Sentences,
                TextInputAutocapitalization::Characters => UITextAutocapitalizationType::AllCharacters,
            }
        }
        #[unsafe(method(autocorrectionType))]
        fn autocorrection_type(&self) -> UITextAutocorrectionType {
            if self.input_traits().autocorrection { UITextAutocorrectionType::Default } else { UITextAutocorrectionType::No }
        }
        #[unsafe(method(spellCheckingType))]
        fn spell_checking_type(&self) -> UITextSpellCheckingType {
            if self.input_traits().autocorrection { UITextSpellCheckingType::Default } else { UITextSpellCheckingType::No }
        }
        /// Predictions in grey after the caret would need text in two colours.
        #[unsafe(method(inlinePredictionType))]
        fn inline_prediction_type(&self) -> UITextInlinePredictionType {
            UITextInlinePredictionType::No
        }
        #[unsafe(method(isSecureTextEntry))]
        fn is_secure(&self) -> bool {
            self.input_traits().secure
        }
        #[unsafe(method_id(textContentType))]
        fn text_content_type(&self) -> Option<Retained<UITextContentType>> {
            self.input_traits().content.map(|c| content_type(c).retain())
        }
    }

    unsafe impl UITextInput for InputView {
        #[unsafe(method_id(textInRange:))]
        fn text_in_range(&self, range: &UITextRange) -> Option<Retained<NSString>> {
            self.with(None, |e| Some(NSString::from_str(part(&e.text(), bytes(range)))))
        }
        #[unsafe(method(replaceRange:withText:))]
        fn replace_range(&self, range: &UITextRange, text: &NSString) {
            self.change(|e| e.replace(bytes(range), &text.to_string()));
        }
        #[unsafe(method_id(selectedTextRange))]
        fn selected_text_range(&self) -> Option<Retained<UITextRange>> {
            self.with(None, |e| Some(TextRange::over(e.selection())))
        }
        #[unsafe(method(setSelectedTextRange:))]
        fn set_selected_text_range(&self, range: Option<&UITextRange>) {
            if let Some(range) = range {
                self.change(|e| e.select(bytes(range)));
            }
        }
        #[unsafe(method_id(markedTextRange))]
        fn marked_text_range(&self) -> Option<Retained<UITextRange>> {
            self.with(None, |e| e.marked().map(TextRange::over))
        }
        #[unsafe(method_id(markedTextStyle))]
        fn marked_text_style(&self) -> Option<Retained<NSDictionary<NSAttributedStringKey, AnyObject>>> {
            None
        }
        #[unsafe(method(setMarkedTextStyle:))]
        fn set_marked_text_style(&self, _: Option<&NSDictionary<NSAttributedStringKey, AnyObject>>) {}
        #[unsafe(method(setMarkedText:selectedRange:))]
        fn set_marked_text(&self, text: Option<&NSString>, selected: NSRange) {
            let text = text.map(NSString::to_string).unwrap_or_default();
            let start = from_units(&text, selected.location);
            let end = from_units(&text, selected.location.saturating_add(selected.length));
            self.change(|e| e.compose(&text, start..end));
        }
        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            self.change(Editor::finish_composing);
        }

        #[unsafe(method_id(beginningOfDocument))]
        fn beginning_of_document(&self) -> Retained<UITextPosition> {
            Position::new(0).into_super()
        }
        #[unsafe(method_id(endOfDocument))]
        fn end_of_document(&self) -> Retained<UITextPosition> {
            Position::new(self.with(0, |e| e.text().len())).into_super()
        }
        #[unsafe(method_id(textRangeFromPosition:toPosition:))]
        fn text_range(&self, from: &UITextPosition, to: &UITextPosition) -> Option<Retained<UITextRange>> {
            let (a, b) = (byte(from), byte(to));
            Some(TextRange::over(a.min(b)..a.max(b)))
        }
        #[unsafe(method_id(positionFromPosition:offset:))]
        fn position_offset(&self, from: &UITextPosition, offset: NSInteger) -> Option<Retained<UITextPosition>> {
            self.offset_by(byte(from), offset).map(|at| Position::new(at).into_super())
        }
        #[unsafe(method_id(positionFromPosition:inDirection:offset:))]
        fn position_in_direction(&self, from: &UITextPosition, direction: UITextLayoutDirection, offset: NSInteger) -> Option<Retained<UITextPosition>> {
            let back = matches!(direction, UITextLayoutDirection::Left | UITextLayoutDirection::Up);
            let to = if matches!(direction, UITextLayoutDirection::Left | UITextLayoutDirection::Right) {
                self.offset_by(byte(from), if back { offset.saturating_neg() } else { offset })
            } else {
                Some(self.lines_away(byte(from), back, offset))
            };
            to.map(|at| Position::new(at).into_super())
        }
        #[unsafe(method(comparePosition:toPosition:))]
        fn compare(&self, a: &UITextPosition, b: &UITextPosition) -> NSComparisonResult {
            byte(a).cmp(&byte(b)).into()
        }
        #[unsafe(method(offsetFromPosition:toPosition:))]
        fn offset(&self, from: &UITextPosition, to: &UITextPosition) -> NSInteger {
            let text = self.with(String::new(), |e| e.text());
            units(part(&text, 0..byte(to))) as NSInteger - units(part(&text, 0..byte(from))) as NSInteger
        }

        #[unsafe(method_id(inputDelegate))]
        fn input_delegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
            self.delegate()
        }
        #[unsafe(method(setInputDelegate:))]
        fn set_input_delegate(&self, delegate: Option<&ProtocolObject<dyn UITextInputDelegate>>) {
            *self.ivars().delegate.borrow_mut() = delegate.map(Weak::new);
        }
        #[unsafe(method_id(tokenizer))]
        fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
            let t = self.ivars().tokenizer.get_or_init(|| {
                let new = UITextInputStringTokenizer::alloc(self.mtm());
                // SAFETY: this view is a text input and a responder.
                unsafe { msg_send![new, initWithTextInput: self] }
            });
            ProtocolObject::from_retained(t.clone())
        }
        #[unsafe(method_id(positionWithinRange:farthestInDirection:))]
        fn farthest(&self, range: &UITextRange, direction: UITextLayoutDirection) -> Option<Retained<UITextPosition>> {
            let back = matches!(direction, UITextLayoutDirection::Left | UITextLayoutDirection::Up);
            let r = bytes(range);
            Some(Position::new(if back { r.start } else { r.end }).into_super())
        }
        #[unsafe(method_id(characterRangeByExtendingPosition:inDirection:))]
        fn extending(&self, from: &UITextPosition, direction: UITextLayoutDirection) -> Option<Retained<UITextRange>> {
            let back = matches!(direction, UITextLayoutDirection::Left | UITextLayoutDirection::Up);
            let (at, end) = (byte(from), self.with(0, |e| e.text().len()));
            Some(TextRange::over(if back { 0..at } else { at.min(end)..end }))
        }
        #[unsafe(method(baseWritingDirectionForPosition:inDirection:))]
        fn writing_direction(&self, _: &UITextPosition, _: UITextStorageDirection) -> NSWritingDirection {
            NSWritingDirection::Natural
        }
        #[unsafe(method(setBaseWritingDirection:forRange:))]
        fn set_writing_direction(&self, _: NSWritingDirection, _: &UITextRange) {}

        #[unsafe(method(firstRectForRange:))]
        fn first_rect(&self, range: &UITextRange) -> CGRect {
            self.with(CGRect::ZERO, |e| cg(e.areas(bytes(range)).first().copied().unwrap_or_else(|| e.caret(bytes(range).start))))
        }
        #[unsafe(method(caretRectForPosition:))]
        fn caret_rect(&self, at: &UITextPosition) -> CGRect {
            self.with(CGRect::ZERO, |e| cg(e.caret(byte(at))))
        }
        #[unsafe(method_id(selectionRectsForRange:))]
        fn selection_rects(&self, range: &UITextRange) -> Retained<NSArray<UITextSelectionRect>> {
            let areas = self.with(Vec::new(), |e| e.areas(bytes(range)));
            let last = areas.len().saturating_sub(1);
            let rects = areas.iter().enumerate().map(|(i, r)| {
                let this = SelectionRect::alloc(self.mtm()).set_ivars((cg(*r), i == 0, i == last));
                // SAFETY: NSObject's plain initializer.
                let this: Retained<SelectionRect> = unsafe { msg_send![super(this), init] };
                this.into_super()
            });
            NSArray::from_retained_slice(&rects.collect::<Vec<_>>())
        }
        #[unsafe(method_id(closestPositionToPoint:))]
        fn closest(&self, at: CGPoint) -> Option<Retained<UITextPosition>> {
            self.with(None, |e| Some(Position::new(e.index_at(Point::new(at.x, at.y))).into_super()))
        }
        #[unsafe(method_id(closestPositionToPoint:withinRange:))]
        fn closest_within(&self, at: CGPoint, range: &UITextRange) -> Option<Retained<UITextPosition>> {
            let r = bytes(range);
            self.with(None, |e| Some(Position::new(e.index_at(Point::new(at.x, at.y)).clamp(r.start, r.end)).into_super()))
        }
        #[unsafe(method_id(characterRangeAtPoint:))]
        fn character_range(&self, at: CGPoint) -> Option<Retained<UITextRange>> {
            self.with(None, |e| {
                let (i, text) = (e.index_at(Point::new(at.x, at.y)), e.text());
                let end = text[i..].chars().next().map_or(i, |c| i + c.len_utf8());
                Some(TextRange::over(i..end))
            })
        }
        #[unsafe(method_id(textInputView))]
        fn text_input_view(&self) -> Retained<UIView> {
            self.retain().into_super()
        }

        // The caret follows a finger that slides over the space bar.
        #[unsafe(method(beginFloatingCursorAtPoint:))]
        fn begin_floating_cursor(&self, _: CGPoint) {}
        #[unsafe(method(updateFloatingCursorAtPoint:))]
        fn update_floating_cursor(&self, at: CGPoint) {
            self.change(|e| {
                let i = e.index_at(Point::new(at.x, at.y));
                e.select(i..i);
            });
        }
        #[unsafe(method(endFloatingCursor))]
        fn end_floating_cursor(&self) {}
    }

    unsafe impl UIEditMenuInteractionDelegate for InputView {
        #[unsafe(method(editMenuInteraction:targetRectForConfiguration:))]
        fn menu_target(&self, _: &UIEditMenuInteraction, _: &UIEditMenuConfiguration) -> CGRect {
            // Clear of the handles.
            let at = self.ivars().shown.borrow().as_ref().map(|m| m.at);
            cg(at.unwrap_or_default().inflate(0.0, 14.0))
        }
        #[unsafe(method(editMenuInteraction:willDismissMenuForConfiguration:animator:))]
        fn menu_will_dismiss(&self, _: &UIEditMenuInteraction, configuration: &UIEditMenuConfiguration, _: &AnyObject) {
            // Not when another menu has taken its place.
            let gone = self.ivars().shown.borrow_mut().take_if(|m| std::ptr::eq(&*m.configuration, configuration));
            if gone.is_some() {
                self.with((), Editor::close_menu);
            }
        }
    }
);

/// The system's name for what a field is for.
fn content_type(content: TextContentType) -> &'static UITextContentType {
    // SAFETY: constants of UIKit.
    unsafe {
        match content {
            TextContentType::Name => UITextContentTypeName,
            TextContentType::GivenName => UITextContentTypeGivenName,
            TextContentType::FamilyName => UITextContentTypeFamilyName,
            TextContentType::Nickname => UITextContentTypeNickname,
            TextContentType::OrganizationName => UITextContentTypeOrganizationName,
            TextContentType::JobTitle => UITextContentTypeJobTitle,
            TextContentType::EmailAddress => UITextContentTypeEmailAddress,
            TextContentType::TelephoneNumber => UITextContentTypeTelephoneNumber,
            TextContentType::Url => UITextContentTypeURL,
            TextContentType::FullStreetAddress => UITextContentTypeFullStreetAddress,
            TextContentType::AddressCity => UITextContentTypeAddressCity,
            TextContentType::AddressState => UITextContentTypeAddressState,
            TextContentType::PostalCode => UITextContentTypePostalCode,
            TextContentType::CountryName => UITextContentTypeCountryName,
            TextContentType::CreditCardNumber => UITextContentTypeCreditCardNumber,
            TextContentType::Username => UITextContentTypeUsername,
            TextContentType::Password => UITextContentTypePassword,
            TextContentType::NewPassword => UITextContentTypeNewPassword,
            TextContentType::OneTimeCode => UITextContentTypeOneTimeCode,
        }
    }
}

/// The command behind an action of the standard edit menu.
fn command(action: Sel) -> Option<EditCommand> {
    let all = [
        (sel!(cut:), EditCommand::Cut),
        (sel!(copy:), EditCommand::Copy),
        (sel!(paste:), EditCommand::Paste),
        (sel!(select:), EditCommand::Select),
        (sel!(selectAll:), EditCommand::SelectAll),
    ];
    all.iter().find(|c| c.0 == action).map(|c| c.1)
}

impl InputView {
    /// Not inside winit's view, which also accepts keys: the system would hand
    /// it the keyboard that this view gives up.
    fn attached_to(parent: &UIView) -> Retained<Self> {
        let this = Self::alloc(main_thread()).set_ivars(Ivars::default());
        // SAFETY: called on the main thread with a live view, which the new
        // one covers so that both have the same coordinates.
        let this: Retained<Self> = unsafe {
            let this: Retained<Self> = msg_send![super(this), initWithFrame: parent.bounds()];
            this.setUserInteractionEnabled(false);
            this.setAutoresizingMask(UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight);
            parent.addSubview(&this);
            this
        };
        let menu = UIEditMenuInteraction::initWithDelegate(UIEditMenuInteraction::alloc(this.mtm()), Some(ProtocolObject::from_ref(&*this)));
        this.addInteraction(ProtocolObject::from_ref(&*menu));
        let _ = this.ivars().menu.set(menu);
        this
    }

    /// Asks the field in use, or gives `otherwise` when there is none.
    fn with<R>(&self, otherwise: R, f: impl FnOnce(&Editor) -> R) -> R {
        let field = self.ivars().field.borrow().clone();
        field.map_or(otherwise, |e| f(&e))
    }
    /// Makes a change that the keyboard asked for and so knows about.
    fn change(&self, f: impl FnOnce(&Editor)) {
        self.with((), |e| {
            crate::guard(|| f(e));
            self.ivars().known.replace(Known::of(e));
        });
    }
    /// Makes a change that the keyboard has to be told about.
    fn perform(&self, command: EditCommand) {
        self.with((), |e| {
            e.perform(command);
            self.report(e);
        });
    }
    /// Asks the element for the field.
    fn ask<R>(&self, otherwise: R, f: impl FnOnce(&AccessibilityNode) -> R) -> R {
        let id = self.ivars().element.get().filter(|_| self.ivars().field.borrow().is_some());
        match id {
            Some(id) => access::ask(id, otherwise, |_, n| f(n)),
            None => otherwise,
        }
    }
    fn input_traits(&self) -> InputTraits {
        self.with(InputTraits::default(), Editor::traits)
    }

    /// The position `offset` UTF-16 units from `at`, if there is one.
    fn offset_by(&self, at: usize, offset: isize) -> Option<usize> {
        let text = self.with(String::new(), |e| e.text());
        let to = units(part(&text, 0..at)).checked_add_signed(offset)?;
        (to <= units(&text)).then(|| from_units(&text, to))
    }
    fn lines_away(&self, from: usize, up: bool, lines: isize) -> usize {
        self.with(from, |e| {
            (0..lines).fold(from, |at, _| {
                let caret = e.caret(at);
                let y = if up { caret.y0 - caret.height() / 2.0 } else { caret.y1 + caret.height() / 2.0 };
                e.index_at(Point::new(caret.center().x, y))
            })
        })
    }

    fn delegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
        self.ivars().delegate.borrow().as_ref()?.load()
    }
    fn tell(&self, what: Sel) {
        if let Some(delegate) = self.delegate() {
            // SAFETY: one of the delegate's four methods, which take the input.
            unsafe {
                let delegate: &AnyObject = (*delegate).as_ref();
                let _: *mut AnyObject = msg_send![delegate, performSelector: what, withObject: self];
            }
        }
    }
    /// Tells the keyboard what has changed without it.
    fn report(&self, e: &Editor) {
        let now = Known::of(e);
        let known = self.ivars().known.borrow().clone();
        if known == now {
            return;
        }
        let text = known.text != now.text;
        // The keyboard reads the new state when told that it has changed.
        self.ivars().known.replace(now);
        if text {
            self.tell(sel!(textWillChange:));
        }
        self.tell(sel!(selectionWillChange:));
        self.tell(sel!(selectionDidChange:));
        if text {
            self.tell(sel!(textDidChange:));
        }
    }

    fn follow(&self, field: Option<Rc<Editor>>) {
        let ivars = self.ivars();
        let before = ivars.field.borrow().clone();
        let Some(field) = field else {
            if before.is_some() {
                self.show_menu(None);
                ivars.leaving.set(true);
                self.resignFirstResponder();
                ivars.leaving.set(false);
                ivars.field.take();
                ivars.element.set(None);
                ivars.traits.set(None);
            }
            return;
        };
        let same = before.as_ref().is_some_and(|b| Rc::ptr_eq(b, &field));
        let traits = Some(field.traits());
        if before.is_none() {
            ivars.known.replace(Known::of(&field));
            ivars.field.replace(Some(field.clone()));
            ivars.traits.set(traits);
            self.becomeFirstResponder();
        } else {
            if !same {
                self.show_menu(None);
                ivars.field.replace(Some(field.clone()));
            }
            self.report(&field);
            // The keyboard stays, with other keys.
            if ivars.traits.replace(traits) != traits || !same {
                self.reloadInputViews();
            }
        }
        self.show_menu(field.menu());
    }

    fn show_menu(&self, at: Option<Rect>) {
        let ivars = self.ivars();
        let Some(menu) = ivars.menu.get() else { return };
        let Some(at) = at else {
            // Taken first: the menu says that it is going away.
            if ivars.shown.take().is_some() {
                menu.dismissMenu();
            }
            return;
        };
        let selection = self.with(0..0, Editor::selection);
        if let Some(shown) = ivars.shown.borrow_mut().as_mut().filter(|m| m.selection == selection) {
            if shown.at == at {
                return;
            }
            shown.at = at;
        } else {
            let point = CGPoint::new(at.center().x, at.y0);
            // SAFETY: without an identifier there is nothing to get wrong.
            let configuration = unsafe { UIEditMenuConfiguration::configurationWithIdentifier_sourcePoint(None, point, self.mtm()) };
            ivars.shown.replace(Some(ShownMenu { configuration: configuration.clone(), at, selection }));
            menu.presentEditMenuWithConfiguration(&configuration);
            return;
        }
        menu.updateVisibleMenuPositionAnimated(true);
    }
}
