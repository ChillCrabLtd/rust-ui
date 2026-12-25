//! Text input.

use super::text::TextEl;
use crate::element::*;
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::state::{Binding, Scope, request_repaint};
use crate::style::*;
use crate::text::ShapedSpan;
use crate::view::component;
use std::cell::Cell;
use std::rc::Rc;

/// A single line of editable text.
#[derive(Clone)]
pub struct TextField {
    placeholder: LocalizedStringResource,
    text: Binding<String>,
    secure: bool,
    bordered: bool,
    on_submit: Option<Rc<dyn Fn()>>,
    on_focus: Option<Rc<dyn Fn()>>,
    /// Taller than its text, so that it is easier to hit.
    height: Option<f64>,
}
#[allow(non_snake_case)]
pub fn TextField(placeholder: impl Into<LocalizedStringResource>, text: impl Into<Binding<String>>) -> TextField {
    TextField { placeholder: placeholder.into(), text: text.into(), secure: false, bordered: false, on_submit: None, on_focus: None, height: None }
}
/// A text field that hides what is typed.
#[allow(non_snake_case)]
pub fn SecureField(placeholder: impl Into<LocalizedStringResource>, text: impl Into<Binding<String>>) -> TextField {
    TextField { secure: true, ..TextField(placeholder, text) }
}
impl TextField {
    /// Draws the rounded iOS border.
    pub fn rounded_border(mut self) -> Self {
        self.bordered = true;
        self
    }
    pub(crate) fn height(mut self, height: f64) -> Self {
        self.height = Some(height);
        self
    }
    /// Runs when a tap puts the caret in the field.
    pub(crate) fn on_focus(mut self, action: impl Fn() + 'static) -> Self {
        self.on_focus = Some(Rc::new(action));
        self
    }
    /// Runs when return is pressed.
    pub fn on_submit(mut self, action: impl Fn() + 'static) -> Self {
        self.on_submit = Some(Rc::new(action));
        self
    }
}

#[derive(Default)]
struct Editor {
    /// Byte index into the text.
    caret: Cell<usize>,
    /// When the caret last moved; it stays solid for a moment after that.
    touched: Cell<f64>,
    /// How far the text is scrolled to keep the caret visible.
    scroll: Cell<f64>,
}
impl Editor {
    /// The caret, corrected if the text changed underneath it.
    fn caret_in(&self, text: &str) -> usize {
        let mut i = self.caret.get().min(text.len());
        while !text.is_char_boundary(i) {
            i -= 1;
        }
        i
    }
    fn apply(&self, event: TextEvent, value: &Binding<String>) {
        let mut text = value.get();
        let at = self.caret_in(&text);
        let previous = || text[..at].chars().next_back().map_or(at, |c| at - c.len_utf8());
        let next = || text[at..].chars().next().map_or(at, |c| at + c.len_utf8());
        self.touched.set(now());
        let caret = match event {
            TextEvent::Insert(s) => {
                let s: String = s.chars().filter(|c| !c.is_control()).collect();
                text.insert_str(at, &s);
                value.set(text);
                at + s.len()
            }
            TextEvent::Backspace => {
                let from = previous();
                text.replace_range(from..at, "");
                value.set(text);
                from
            }
            TextEvent::Delete => {
                let to = next();
                text.replace_range(at..to, "");
                value.set(text);
                at
            }
            TextEvent::Left => previous(),
            TextEvent::Right => next(),
            TextEvent::Home => 0,
            TextEvent::End => text.len(),
            TextEvent::Submit => at,
        };
        self.caret.set(caret);
        request_repaint();
    }
}

component!([] TextField, |this, cx| {
    let editor = cx.local(Editor::default);
    let id = cx.id;
    let (e, value, submit) = (editor.clone(), this.text.clone(), this.on_submit);
    cx.store.text_handlers.insert(
        id,
        Rc::new(move |event| {
            if event == TextEvent::Submit {
                if let Some(submit) = &submit {
                    submit();
                }
                set_focus(None);
            } else {
                e.apply(event, &value);
            }
        }),
    );
    let env = cx.env.clone();
    let text = this.text.get();
    let shown = if this.secure { "•".repeat(text.chars().count()) } else { text.clone() };
    let color = if env.disabled { Color::TERTIARY } else { env.foreground.unwrap_or(Color::PRIMARY) };
    let kid = if shown.is_empty() {
        TextEl::plain(this.placeholder.resolve(&env.locale), env.resolved_font(), Color::TERTIARY.resolve(env.scheme))
    } else {
        TextEl::plain(shown.clone(), env.resolved_font(), color.resolve(env.scheme))
    };
    let kid = Node::new(id.child("text"), kid, vec![]);
    let field = FieldEl {
        scope: cx.store.scope(id),
        editor,
        font: env.resolved_font(),
        text,
        shown,
        secure: this.secure,
        on_focus: this.on_focus,
        height: this.height,
        focused: focus() == Some(cx.store.scope(id)),
        tint: env.tint.resolve(env.scheme),
        border: this.bordered.then(|| (Color::SEPARATOR.resolve(env.scheme), Color::SYSTEM_BACKGROUND.resolve(env.scheme))),
    };
    cx.push(field, vec![kid]);
});

struct FieldEl {
    scope: Scope,
    editor: Rc<Editor>,
    font: Font,
    text: String,
    /// What is drawn: the text, or bullets.
    shown: String,
    secure: bool,
    on_focus: Option<Rc<dyn Fn()>>,
    height: Option<f64>,
    focused: bool,
    tint: [f32; 4],
    border: Option<([f32; 4], [f32; 4])>,
}
impl FieldEl {
    fn inset(&self) -> (f64, f64) {
        match self.height {
            Some(h) => (0.0, (h - self.font.line_height) / 2.0),
            None if self.border.is_some() => (8.0, 6.0),
            None => (0.0, 0.0),
        }
    }
    fn spans(&self) -> [ShapedSpan; 1] {
        [ShapedSpan { text: self.shown.clone(), font: self.font }]
    }
    /// Converts a byte index of the text to one of what is shown.
    fn shown_index(&self, i: usize) -> usize {
        if self.secure { self.text[..i].chars().count() * '•'.len_utf8() } else { i }
    }
}
impl Element for FieldEl {
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        let width = p.width.unwrap_or(200.0);
        Size::new(width, self.font.line_height + 2.0 * self.inset().1)
    }
    fn place(&self, n: &mut Node, _: Size, _: Proposal, cx: &mut LayoutCx) {
        let (x, y) = self.inset();
        n.children[0].place(Point::new(x, y), Proposal::UNSPECIFIED, cx);
    }
    fn first_baseline(&self, n: &Node, _: Size, cx: &mut LayoutCx) -> f64 {
        let s = n.children[0].measure(Proposal::UNSPECIFIED, cx);
        self.inset().1 + n.children[0].first_baseline(s, cx)
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (inset, top) = self.inset();
        let bounds = cx.bounds();
        if let Some((line, back)) = self.border {
            let path = smooth_rect_path(bounds.inset(-super::stacks::HAIRLINE / 2.0));
            cx.fill(path.clone(), super::shapes::solid(back));
            cx.stroke(path, 0.5, super::shapes::solid(line));
        }
        let room = bounds.width() - 2.0 * inset - 2.0;
        let caret = self.focused.then(|| {
            if self.shown.is_empty() {
                return 0.0;
            }
            let layout = cx.text.layout(&self.spans(), None, 1, TextAlignment::Leading);
            layout.caret(self.shown_index(self.editor.caret_in(&self.text))).0
        });
        let scroll = match caret {
            Some(x) => self.editor.scroll.get().clamp((x - room).max(0.0), x.max(0.0)),
            None => 0.0,
        };
        self.editor.scroll.set(scroll);
        cx.push_clip(Rect::new(inset - 1.0, 0.0, bounds.width() - inset + 1.0, bounds.height()).to_path(0.1));
        cx.with_transform(Affine::translate((-scroll, 0.0)), |cx| {
            n.paint_children(cx);
            if let Some(x) = caret {
                let phase = (now() - self.editor.touched.get()) % 1.0;
                if phase < 0.55 {
                    cx.fill_rect(Rect::new(inset + x - 1.0, top, inset + x + 1.0, top + self.font.line_height), self.tint);
                }
                let left = if phase < 0.55 { 0.55 - phase } else { 1.0 - phase };
                cx.wake_at(now() + left + 0.001);
            }
        });
        cx.pop();
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        let (scope, editor, spans) = (self.scope, self.editor.clone(), self.spans());
        let (secure, len) = (self.secure, self.text.len());
        let (inset, on_focus) = (self.inset().0, self.on_focus.clone());
        Some(Gesture {
            tap: Some(Rc::new(move |p| {
                let x = p.x - inset + editor.scroll.get();
                let mut text = crate::host::measuring_text();
                let at = text.layout(&spans, None, 1, TextAlignment::Leading).index_at(x, 1.0);
                // Bullets have no fixed relation to bytes; go to the end.
                editor.caret.set(if secure { len } else { at });
                editor.touched.set(now());
                set_focus(Some(scope));
                if let Some(f) = &on_focus {
                    f();
                }
                scope.refresh();
            })),
            tap_count: 1,
            keeps_focus: true,
            ..Gesture::default()
        })
    }
}
fn smooth_rect_path(r: Rect) -> BezPath {
    super::shapes::smooth_rect(r, [6.0; 4])
}
