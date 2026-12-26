//! Text input: fields, and the handles, loupe and menu of the one in use.

use super::glass::lens;
use super::scroll::{ScrollEl, ScrollState};
use super::shapes::{smooth_rect, solid};
use super::*;
use crate::accessibility::{AccessCx, AccessibilityTraits};
use crate::animation::Animation;
use crate::editing::{EditCommand, Editor, HeldEnd, InputTraits, Placement, Setup, has_system_menu};
use crate::element::*;
use crate::format::{FormatStyle, FormattedValue};
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::scene::DrawOp;
use crate::state::Binding;
use crate::style::*;
use crate::text::{Paragraph, ShapedSpan, TextLayout};
use crate::view::{View, component};
use std::cell::Cell;
use std::rc::Rc;

pub use crate::editing::{KeyboardType, SubmitLabel, TextContentType, TextInputAutocapitalization};

/// How a text field is framed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextFieldStyle {
    /// Nothing around the text.
    #[default]
    Plain,
    RoundedBorder,
}
impl TextFieldStyle {
    pub const AUTOMATIC: Self = Self::Plain;
    pub const PLAIN: Self = Self::Plain;
    pub const ROUNDED_BORDER: Self = Self::RoundedBorder;
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// One line that moves sideways.
    Line,
    /// Grows with its text, then scrolls.
    Growing,
    /// As large as it can be.
    Page,
}

/// Editable text: one line, or several with `.axis(Axis::Vertical)`.
#[derive(Clone)]
pub struct TextField {
    placeholder: LocalizedStringResource,
    /// What VoiceOver calls the field, if that is not the placeholder.
    title: Option<LocalizedStringResource>,
    text: Binding<String>,
    secure: bool,
    kind: Kind,
    on_focus: Option<Rc<dyn Fn()>>,
    /// Taller than its text, so that it is easier to hit.
    height: Option<f64>,
}
/// In `ui!`: `TextField("Name", text: $name)`, or with `value:` and `format:` for numbers
/// and dates.
#[allow(non_snake_case)]
pub fn TextField(placeholder: impl Into<LocalizedStringResource>, text: impl Into<Binding<String>>) -> TextField {
    TextField { placeholder: placeholder.into(), title: None, text: text.into(), secure: false, kind: Kind::Line, on_focus: None, height: None }
}
/// A text field that hides what is typed.
#[allow(non_snake_case)]
pub fn SecureField(placeholder: impl Into<LocalizedStringResource>, text: impl Into<Binding<String>>) -> TextField {
    TextField { secure: true, ..TextField(placeholder, text) }
}
/// Long text, which scrolls inside the space it is given.
#[allow(non_snake_case)]
pub fn TextEditor(text: impl Into<Binding<String>>) -> TextField {
    TextField { kind: Kind::Page, ..TextField(String::new(), text) }
}
impl TextField {
    /// Shown while the field is empty, where the title is only for VoiceOver:
    /// `TextField("Name", text: $name, prompt: "Ada")` in `ui!`.
    pub fn prompt(mut self, prompt: impl Into<LocalizedStringResource>) -> Self {
        let title = std::mem::replace(&mut self.placeholder, prompt.into());
        self.title = Some(title);
        self
    }
    /// A vertical field grows with its text, up to `.line_limit(..)`.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.kind = if axis == Axis::Vertical { Kind::Growing } else { Kind::Line };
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
}

/// A field for a number, an amount of money, a percentage or a date. In `ui!`:
/// `TextField("Price", value: $price, format: .currency(code: "EUR"))`.
///
/// The value changes with every key as long as it can be read. The text is put
/// in order when the field loses focus.
#[derive(Clone)]
pub struct FormattedField<T: 'static> {
    placeholder: LocalizedStringResource,
    prompt: Option<LocalizedStringResource>,
    value: Binding<T>,
    style: FormatStyle,
}
/// See [`struct@FormattedField`].
#[allow(non_snake_case)]
pub fn FormattedField<T: FormattedValue>(
    placeholder: impl Into<LocalizedStringResource>,
    value: impl Into<Binding<T>>,
    style: FormatStyle,
) -> FormattedField<T> {
    FormattedField { placeholder: placeholder.into(), prompt: None, value: value.into(), style }
}
impl<T> FormattedField<T> {
    /// Shown while the field is empty, where the title is only for VoiceOver.
    pub fn prompt(mut self, prompt: impl Into<LocalizedStringResource>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }
}
component!([T: FormattedValue] FormattedField<T>, |this, cx| {
    // What was typed since the field got focus.
    let typed = cx.state(None::<String>);
    let focused = cx.scope("focus", |cx| cx.state(false));
    let FormattedField { value, style, placeholder, prompt } = this;
    let locale = cx.env.locale.clone();
    let write = {
        let (value, style, locale) = (value.clone(), style.clone(), locale.clone());
        move || value.get().input().map(|v| style.format(v, &locale)).unwrap_or_default()
    };
    let read = move |text: &str| {
        let empty = text.trim().is_empty().then(T::empty).flatten();
        if let Some(v) = empty.or_else(|| style.parse(text, &locale).and_then(T::output)) {
            value.set(v);
        }
    };
    let (read, shown) = (Rc::new(read), write.clone());
    let change = read.clone();
    let text = Binding::new(
        move || typed.get().unwrap_or_else(&shown),
        move |text: String| {
            change(&text);
            typed.set(Some(text));
        },
    );
    let field = TextField(placeholder, text);
    let field = match prompt {
        Some(prompt) => field.prompt(prompt),
        None => field,
    };
    let field = field.focused(focused).on_change(focused.get(), move |_, now| {
        if !now && typed.get().is_some() {
            typed.set(None);
            // A price of 9.505 is one of 9.50 now, as that is what it says.
            read(&write());
        }
    });
    field.build(cx);
});

component!([] TextField, |this, cx| {
    let (env, id) = (cx.env.clone(), cx.id);
    let font = env.resolved_font();
    let scope = cx.store.scope(id);
    let align = env.text_alignment.on_screen(env.direction);
    let setup = Setup {
        scope,
        value: this.text,
        font,
        align,
        line_spacing: env.text.line_spacing,
        traits: InputTraits { secure: this.secure, multiline: this.kind != Kind::Line, ..env.input },
        submit: env.submit.clone(),
        links: env.focus_links.clone(),
    };
    let scroll = cx.local(ScrollState::default);
    let own = cx.local(|| Cell::new(None::<Rc<Editor>>));
    let editor = match own.take() {
        Some(e) => {
            e.set_up(setup);
            e
        }
        None => Rc::new(Editor::new(setup)),
    };
    own.set(Some(editor.clone()));
    if env.disabled {
        editor.resign();
        cx.store.fields.remove(&id);
    } else {
        cx.store.fields.insert(id, editor.clone());
        let late = editor.sync_focus();
        cx.store.callbacks.extend(late);
    }
    let focused = focus() == Some(scope);
    let colors = Colors::new(&env);
    let color = if env.disabled { Color::TERTIARY } else { env.foreground_color().unwrap_or(Color::PRIMARY) };
    let text = TextArea {
        editor: editor.clone(),
        text: editor.text(),
        focused,
        placeholder: ShapedSpan::new(this.placeholder.plain(&env.locale), font),
        color: color.resolve(env.look()),
        // Searches are on glass.
        faint: if this.height.is_some() { super::presentation::ON_GLASS } else { Color::TERTIARY }.resolve(env.look()),
        colors,
        align,
        wraps: this.kind != Kind::Line,
        redacted: env.is_redacted(),
    };
    let text = Node::new(id.child("text"), text, vec![]);
    let inside = match this.kind {
        Kind::Line => text,
        _ => Node::new(id.child("scroll"), ScrollEl::for_text(scroll, env.scheme), vec![text]),
    };
    // Building can go on during layout, when text cannot be measured here.
    let line = if font.lines.height > 0.0 { Some(font.lines.height.ceil()) } else { None };
    let bordered = env.text_field_style == TextFieldStyle::RoundedBorder;
    // In an alert it is as large as a button, and the first one is ready for typing.
    let in_dialog = matches!(env.rows, crate::env::Rows::Dialog(_)) && this.kind == Kind::Line;
    if in_dialog && !cx.local(|| Cell::new(false)).replace(true) {
        cx.store.callbacks.push(Rc::new(move || {
            if focus().is_none() {
                set_focus(Some(scope));
            }
        }));
    }
    let inset = match this.height {
        _ if in_dialog => (15.0, (48.0 - line.unwrap_or(font.size * 1.2)) / 2.0),
        Some(h) => (0.0, (h - line.unwrap_or(font.size * 1.2)) / 2.0),
        None if this.kind == Kind::Page => (5.0, 8.0),
        None if bordered && this.kind == Kind::Growing => (7.0, 3.5),
        None if bordered => (7.0, 5.5),
        None => (0.0, 0.0),
    };
    let el = FieldEl {
        editor: editor.clone(),
        label: this.title.unwrap_or(this.placeholder).plain(&env.locale),
        kind: this.kind,
        inset,
        font,
        spacing: env.text.line_spacing,
        lines: (env.min_lines, env.line_limit),
        disabled: env.disabled,
        on_focus: this.on_focus,
        // Forms have their own behind it.
        back: (this.kind == Kind::Page && !env.in_list && !env.scroll_background_hidden).then(|| Color::SYSTEM_BACKGROUND.resolve(env.look())),
        pill: in_dialog.then(|| super::popups::dialog_fill().resolve(env.look())),
        border: bordered.then(|| (Color::PRIMARY.opacity(0.2).resolve(env.look()), Color::SYSTEM_BACKGROUND.resolve(env.look()))),
    };
    cx.push(el, vec![inside]);
    if focused {
        let tools = tools(cx, editor, colors);
        cx.store.overlays.push(tools);
    }
});

/// Colours of what surrounds the text being edited, as iOS 27 has them.
#[derive(Clone, Copy)]
struct Colors {
    caret: [f32; 4],
    handle: [f32; 4],
    selection: [f32; 4],
    /// Under what an input method is composing.
    underline: [f32; 4],
}
impl Colors {
    fn new(env: &crate::env::Env) -> Self {
        let c = env.tint.resolve(env.look());
        let tinted = Colors { caret: c, handle: c, selection: [c[0], c[1], c[2], c[3] * 0.2], underline: c };
        // Lists and forms have blues of their own.
        if !env.in_list || env.tint != Color::BLUE {
            return tinted;
        }
        let caret = [0.26, 0.42, 0.95, 1.0];
        match env.scheme {
            ColorScheme::Light => Colors { caret, handle: [0.08, 0.435, 0.882, 1.0], selection: [0.0, 0.33, 0.65, 0.2], ..tinted },
            ColorScheme::Dark => Colors { caret, ..tinted },
        }
    }
}

/// The frame of a field, which takes its touches.
struct FieldEl {
    editor: Rc<Editor>,
    label: String,
    kind: Kind,
    inset: (f64, f64),
    font: Font,
    /// Between lines.
    spacing: f64,
    lines: (usize, Option<usize>),
    disabled: bool,
    on_focus: Option<Rc<dyn Fn()>>,
    border: Option<([f32; 4], [f32; 4])>,
    /// What a page of text is written on.
    back: Option<[f32; 4]>,
    /// The colour behind a field in an alert.
    pill: Option<[f32; 4]>,
}
impl FieldEl {
    /// The text reaches a point further on both sides, where the caret stands
    /// before the first letter and after the last.
    fn room(&self, size: Size) -> Size {
        Size::new((size.width - 2.0 * self.inset.0 + 2.0).max(2.0), (size.height - 2.0 * self.inset.1).max(0.0))
    }
}
impl Element for FieldEl {
    fn dialog_part(&self) -> DialogPart {
        DialogPart::Field
    }
    fn measure(&self, n: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let width = p.width.unwrap_or(200.0);
        let around = 2.0 * self.inset.1;
        let (line, more) = cx.text.line_steps(self.font, self.spacing);
        // Text on several lines has the space between lines above it too.
        let lines = |n: usize| n as f64 * more;
        let above = more - line;
        let tall = |cx: &mut LayoutCx| n.children[0].measure(Proposal::new(self.room(Size::new(width, 0.0)).width, None), cx).height;
        let height = match self.kind {
            Kind::Line => line.ceil() + around,
            Kind::Growing => {
                let most = self.lines.1.map_or(f64::INFINITY, |n| lines(n.max(1)));
                (tall(cx) + above).max(lines(self.lines.0)).min(most) + around
            }
            Kind::Page => p.height.unwrap_or_else(|| tall(cx) + around),
        };
        Size::new(width, height)
    }
    fn place(&self, n: &mut Node, size: Size, _: Proposal, cx: &mut LayoutCx) {
        let (line, more) = cx.text.line_steps(self.font, self.spacing);
        let above = if self.kind == Kind::Growing { more - line } else { 0.0 };
        let room = self.room(size);
        n.children[0].place(Point::new(self.inset.0 - 1.0, self.inset.1 + above), Proposal::exact(Size::new(room.width, (room.height - above).max(0.0))), cx);
    }
    fn first_baseline(&self, n: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        let (line, more) = cx.text.line_steps(self.font, self.spacing);
        let above = if self.kind == Kind::Growing { more - line } else { 0.0 };
        self.inset.1 + above + n.children[0].first_baseline(self.room(size), cx)
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        if let Some(back) = self.back.filter(|_| self.border.is_none()) {
            cx.fill_rect(cx.bounds(), back);
        }
        if let Some(pill) = self.pill {
            cx.fill(super::shapes::capsule(cx.bounds()), solid(pill));
        }
        if let Some((line, back)) = self.border {
            let path = smooth_rect(cx.bounds().inset(-super::stacks::HAIRLINE / 2.0), [5.0; 4]);
            cx.fill(path.clone(), solid(back));
            cx.stroke(path, super::stacks::HAIRLINE, solid(line));
        }
        self.editor.frame.set(cx.transform);
        n.paint_children(cx);
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut e = cx.element(n);
        e.label.clone_from(&self.label);
        e.value = self.editor.shown(&self.editor.text());
        e.field = Some(self.editor.clone());
        if self.disabled {
            e.traits.insert(AccessibilityTraits::IS_DISABLED);
        } else {
            let (editor, on_focus) = (self.editor.clone(), self.on_focus.clone());
            e.activate = Some(Rc::new(move || {
                editor.focus();
                on_focus.iter().for_each(|f| f());
            }));
        }
        cx.push(e);
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        if self.disabled {
            return None;
        }
        let (tapped, on_focus) = (self.editor.clone(), self.on_focus.clone());
        let (held, released) = (self.editor.clone(), self.editor.clone());
        let drag = Drag {
            axis: None,
            min_distance: 0.0,
            leading_edge: None,
            accepts: None,
            in_window: false,
            changed: Rc::new(move |v| held.hold(held.frame.get() * v.location, None)),
            ended: Rc::new(move |_| released.let_go()),
        };
        Some(Gesture {
            tap: Some(Rc::new(move |p| {
                tapped.tap(tapped.frame.get() * p);
                if let Some(f) = &on_focus {
                    f();
                }
            })),
            tap_count: 1,
            hold: Some((0.5, drag)),
            ..Gesture::default()
        })
    }
}

/// The text itself, with its caret and selection.
struct TextArea {
    editor: Rc<Editor>,
    text: String,
    focused: bool,
    placeholder: ShapedSpan,
    color: [f32; 4],
    faint: [f32; 4],
    colors: Colors,
    align: TextAlignment,
    wraps: bool,
    redacted: bool,
}
impl TextArea {
    fn wrap(&self, width: f64) -> Option<f64> {
        self.wraps.then_some((width - 2.0).max(1.0))
    }
    fn placeholder(&self, width: f64, cx: &mut crate::text::TextSystem) -> Rc<crate::text::TextLayout> {
        let lines = if self.wraps { usize::MAX } else { 1 };
        cx.layout(std::slice::from_ref(&self.placeholder), Some((width - 2.0).max(1.0)), &Paragraph::new(lines, self.align))
    }
}
impl Element for TextArea {
    fn measure(&self, _: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let width = p.width.unwrap_or(200.0);
        let line = cx.text.line_height(self.placeholder.font);
        if !self.wraps {
            return Size::new(width, line);
        }
        let text = &self.text;
        let empty = if text.is_empty() { self.placeholder(width, cx.text).size.height } else { 0.0 };
        let height = self.editor.layout(text, self.wrap(width), cx.text).size.height;
        Size::new(width, height.max(empty).max(line))
    }
    fn first_baseline(&self, _: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        self.placeholder(size.width, cx.text).first_baseline
    }
    fn paint(&self, _: &Node, cx: &mut PaintCx) {
        let e = &self.editor;
        let text = &self.text;
        if self.redacted {
            let (font, shown) = (self.placeholder.font, if text.is_empty() { &self.placeholder.text } else { text });
            let (length, baseline) = (super::redacted::length_of(shown, font).min(cx.size.width - 2.0), cx.text.baseline(font));
            return super::redacted::bar(cx, (1.0, 1.0 + length), baseline, font, self.color);
        }
        let (size, room) = (cx.size, cx.size.width - 2.0);
        let layout = e.layout(text, self.wrap(size.width), cx.text);
        let caret = layout.caret(e.to_shown(text, e.caret_in(text)));
        // One line is placed, or scrolled, by hand.
        let slack = if self.wraps { 0.0 } else { room - layout.size.width };
        let mut x = match self.align {
            _ if slack < 0.0 => 0.0,
            TextAlignment::Leading => 0.0,
            TextAlignment::Center => slack / 2.0,
            TextAlignment::Trailing => slack,
        };
        if slack < 0.0 && self.focused {
            x = -(-e.scroll.get()).clamp(caret.x0 - room, caret.x0).clamp(0.0, -slack);
        }
        e.scroll.set(x);
        let to_window = cx.transform * Affine::translate((x + 1.0, 0.0));
        let visible = cx.clip.intersect(cx.transform.transform_rect_bbox(cx.bounds()));
        e.placement.set(Placement { to_window, wrap: self.wrap(size.width), visible });

        cx.push_clip(Rect::new(0.0, -2.0, size.width, size.height + 2.0).to_path(0.1));
        cx.with_transform(Affine::translate((x + 1.0, 0.0)), |cx| {
            let glyphs = |cx: &mut PaintCx, l: &crate::text::TextLayout, color: [f32; 4]| {
                cx.scene.ops.extend(l.runs.iter().map(|run| DrawOp::Glyphs { run: run.clone(), color, gradient: None, transform: cx.transform }));
            };
            if text.is_empty() {
                let placeholder = self.placeholder(size.width, cx.text);
                let after = if self.wraps { 0.0 } else { self.align.share() * (room - placeholder.size.width) - x };
                cx.with_transform(Affine::translate((after, 0.0)), |cx| glyphs(cx, &placeholder, self.faint));
            } else if !self.focused && slack < 0.0 && !e.traits().secure {
                let span = ShapedSpan::new(e.shown(text), self.placeholder.font);
                let short = cx.text.layout(&[span], Some(room), &Paragraph::new(1, TextAlignment::Leading));
                glyphs(cx, &short, self.color);
            } else {
                if self.focused {
                    paint_areas(e, self.colors, text, &layout, cx);
                }
                cx.with_transform(Affine::translate(e.bullet_shift()), |cx| glyphs(cx, &layout, self.color));
            }
            if self.focused {
                self.paint_caret(text, caret, cx);
            }
        });
        cx.pop();
    }
    fn is_opaque(&self) -> bool {
        true
    }
}
/// The selection, and what an input method is composing.
fn paint_areas(e: &Editor, colors: Colors, text: &str, layout: &crate::text::TextLayout, cx: &mut PaintCx) {
    let shown = |r: std::ops::Range<usize>| e.to_shown(text, r.start)..e.to_shown(text, r.end);
    let mut areas = layout.areas(shown(e.selection_in(text)));
    // As tall as the caret, without covering anything twice.
    let (top, bottom) = areas.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), r| (a.min(r.y0), b.max(r.y1)));
    for r in &mut areas {
        r.y0 -= if r.y0 == top { 1.0 } else { 0.0 };
        r.y1 += if r.y1 == bottom { 1.0 } else { 0.0 };
    }
    // Lines that go on are covered to their end.
    if let (Some(width), Some(last)) = (e.placement.get().wrap, areas.last().copied()) {
        areas.iter_mut().filter(|r| r.y0 < last.y0).for_each(|r| r.x1 = r.x1.max(width));
    }
    let to_window = cx.transform;
    let place = |r: Rect| to_window.transform_rect_bbox(r);
    let line = |x: f64, r: &Rect| place(Rect::new(x - 1.0, r.y0, x + 1.0, r.y1));
    let all = areas.iter().copied().reduce(|a, b| a.union(b)).unwrap_or_default();
    let ends = areas.first().zip(areas.last()).map(|(a, b)| (line(a.x0, a), line(b.x1, b), place(all)));
    // An input method moves its selection by itself.
    e.selected.set(ends.filter(|_| e.marked_in(text).is_none()));
    areas.iter().for_each(|r| cx.fill_rect(*r, colors.selection));
    for r in e.marked_in(text).map(|m| layout.areas(shown(m))).unwrap_or_default() {
        let line = Rect::new(r.x0, r.y1 - 2.8, r.x1, r.y1 - 0.8);
        cx.fill(line.to_rounded_rect(1.0).to_path(0.05), solid(colors.underline));
    }
}
impl TextArea {
    fn paint_caret(&self, text: &str, caret: Rect, cx: &mut PaintCx) {
        let e = &self.editor;
        let caret = Rect::new(caret.x0 - 1.0, caret.y0 - 1.0, caret.x0 + 1.0, caret.y1 + 1.0);
        let in_window = cx.transform.transform_rect_bbox(caret);
        e.caret_shown.set(in_window);
        // Brings it into view, also when the keyboard has made that smaller.
        let viewport: f64 = cx.scrollers.iter().map(super::scroll::Scroller::viewport).sum();
        if e.viewport.replace(viewport) != viewport || e.reveal.get() {
            e.reveal.set(false);
            // The innermost can still bring it into the view of the others.
            for s in cx.scrollers.iter().rev() {
                s.show(in_window.inflate(0.0, 10.0));
            }
        }
        if !e.selection_in(text).is_empty() {
            return;
        }
        e.selected.set(None);
        let touched = e.touched.get().unwrap_or_else(|| {
            e.touched.set(Some(now()));
            now()
        });
        let phase = (now() - touched) % 1.0;
        if phase < 0.55 || e.held.get().is_some() {
            cx.fill(caret.to_rounded_rect(1.0).to_path(0.05), solid(self.colors.caret));
        }
        let left = if phase < 0.55 { 0.55 - phase } else { 1.0 - phase };
        cx.wake_at(now() + left + 0.001);
    }
}

// Text that can only be selected

/// What a [`Text`] needs for people to select a part of it.
pub(super) struct Selecting {
    editor: Rc<Editor>,
    colors: Colors,
    text: String,
    focused: bool,
}
pub(super) fn selecting(cx: &mut BuildCx, spans: &[ShapedSpan], paragraph: Paragraph) -> Selecting {
    let (env, id) = (cx.env.clone(), cx.id);
    let scope = cx.store.scope(id);
    let text: String = spans.iter().map(|s| s.text.as_str()).collect();
    let setup = Setup {
        scope,
        value: Binding::constant(text.clone()),
        font: spans[0].font,
        align: paragraph.align,
        line_spacing: paragraph.line_spacing,
        traits: InputTraits { editable: false, multiline: true, ..InputTraits::default() },
        submit: Vec::new(),
        links: Vec::new(),
    };
    let editor = (*cx.local(|| Rc::new(Editor::new(setup.clone())))).clone();
    editor.set_up(setup);
    editor.sync_focus();
    cx.store.fields.insert(id, editor.clone());
    let (focused, colors) = (focus() == Some(scope), Colors::new(&env));
    if focused {
        let tools = tools(cx, editor.clone(), colors);
        cx.store.overlays.push(tools);
    }
    Selecting { editor, colors, text, focused }
}
impl Selecting {
    /// Remembers where the text is.
    pub fn follow(&self, layout: &Rc<TextLayout>, cx: &PaintCx) {
        let e = &self.editor;
        e.laid_out.replace(Some(layout.clone()));
        e.frame.set(cx.transform);
        let visible = cx.clip.intersect(cx.transform.transform_rect_bbox(cx.bounds()));
        e.placement.set(Placement { to_window: cx.transform, wrap: Some(cx.size.width), visible });
    }
    pub fn paint_selection(&self, layout: &TextLayout, cx: &mut PaintCx) {
        if self.focused {
            paint_areas(&self.editor, self.colors, &self.text, layout, cx);
        }
    }
    /// Holding selects a word, and a tap on a link opens it.
    pub fn gesture(&self, links: Vec<(Vec<Rect>, Rc<str>)>, open: OpenUrlAction) -> Gesture {
        let (tapped, held, released) = (self.editor.clone(), self.editor.clone(), self.editor.clone());
        let drag = Drag {
            axis: None,
            min_distance: 0.0,
            leading_edge: None,
            accepts: None,
            in_window: false,
            changed: Rc::new(move |v| held.select_words(held.frame.get() * v.start_location, held.frame.get() * v.location)),
            ended: Rc::new(move |_| released.let_go()),
        };
        let tap = move |p: Point| {
            tapped.resign();
            super::text::open_link(&links, &open, p);
        };
        Gesture { tap: Some(Rc::new(tap)), tap_count: 1, hold: Some((0.5, drag)), ..Gesture::default() }
    }
}

// Tools: what floats above the text being edited

const KNOB: f64 = 8.2;
/// Size of the loupe, how far above the text it is, and how much it magnifies.
const LOUPE: Size = Size::new(116.0, 86.0);
const LOUPE_ABOVE: f64 = 75.0;
const MAGNIFIED: f64 = 1.25;
const MENU_HEIGHT: f64 = 45.0;

fn tools(cx: &mut BuildCx, editor: Rc<Editor>, colors: Colors) -> Node {
    let id = cx.id.child("tools");
    let handle = |which: Option<HeldEnd>| {
        let grip = Node::new(id.child(("grip", which.map(|w| w as u8))), GripEl { editor: editor.clone(), which }, vec![]);
        Node::new(id.child(("handle", which.map(|w| w as u8))), HandleEl { editor: editor.clone(), which }, vec![grip])
    };
    let mut children = vec![handle(None), handle(Some(HeldEnd::Start)), handle(Some(HeldEnd::End))];
    if editor.menu_is_open() && !has_system_menu() {
        let items = menu_items(&editor, &cx.env.locale);
        let env = cx.env.detached(crate::env::Dismiss(None));
        let outer = std::mem::replace(&mut cx.env, Rc::new(env));
        let items = cx.collect("edit menu", |cx| items.build(cx));
        cx.env = outer;
        let menu = MenuEl { editor: editor.clone(), look: Look::new(Glass::REGULAR, cx.env.look()), at: Cell::default(), top: Cell::default() };
        children.push(Node::new(id.child("menu"), menu, items));
    }
    Node::new(id, ToolsEl { editor, colors }, children)
}

fn menu_items(editor: &Rc<Editor>, locale: &crate::resource::Locale) -> impl View {
    let all = [EditCommand::Cut, EditCommand::Copy, EditCommand::Paste, EditCommand::Select, EditCommand::SelectAll];
    let offered: Vec<_> = all.into_iter().filter(|c| editor.can(*c)).collect();
    let items = offered.into_iter().enumerate().map(|(i, command)| {
        let editor = editor.clone();
        let title = Text(crate::editing::command_name(command, locale).to_string()).font(Font::SUBHEADLINE).line_limit(1);
        let label = title.padding((Edge::HORIZONTAL, 18.0)).frame(Frame::new().height(MENU_HEIGHT));
        let line = (i > 0).then(|| Rectangle().fill(Color::SEPARATOR).frame(Frame::new().width(1).height(20)));
        let button =
            Button(label, move || editor.perform(command)).button_style(ButtonStyle::custom(|c| c.label.opacity(if c.is_pressed { 0.4 } else { 1.0 })));
        HStack((line, button)).spacing(0.0)
    });
    HStack(items.collect::<Vec<_>>()).spacing(0.0).padding((Edge::HORIZONTAL, 2.0)).fixed_size()
}

/// Where a handle, or the caret, is in the window while it can be touched.
fn grip(e: &Editor, which: Option<HeldEnd>) -> Option<Rect> {
    let at = match (which, e.selected.get()) {
        (None, _) if !e.traits().editable => return None,
        (None, None) => e.caret_shown.get(),
        (Some(HeldEnd::Start), Some((start, ..))) => start,
        (Some(HeldEnd::End), Some((_, end, _))) => end,
        _ => return None,
    };
    e.placement.get().visible.inflate(2.0, 4.0).contains(at.center()).then_some(at)
}

/// Puts a grip on a handle, or on the caret.
struct HandleEl {
    editor: Rc<Editor>,
    which: Option<HeldEnd>,
}
impl Element for HandleEl {
    fn mirrors(&self) -> bool {
        false
    }
    fn measure(&self, _: &Node, _: Proposal, _: &mut LayoutCx) -> Size {
        Size::ZERO
    }
    fn child_transform(&self, _: &Node, _: Size, _: &[f64]) -> Affine {
        Affine::translate(grip(&self.editor, self.which).map_or(Vec2::ZERO, |r| r.center().to_vec2()))
    }
    fn child_visible(&self, _: &Node, _: usize) -> bool {
        grip(&self.editor, self.which).is_some()
    }
}

/// The area around a handle or the caret where a finger takes hold of it.
struct GripEl {
    editor: Rc<Editor>,
    which: Option<HeldEnd>,
}
impl GripEl {
    /// Handles reach further on the side of their knob.
    fn area(&self) -> Rect {
        match self.which {
            None => Rect::new(-12.0, -14.0, 12.0, 14.0),
            Some(HeldEnd::Start) => Rect::new(-22.0, -32.0, 10.0, 8.0),
            Some(HeldEnd::End) => Rect::new(-10.0, -8.0, 22.0, 32.0),
        }
    }
}
impl Element for GripEl {
    fn measure(&self, _: &Node, _: Proposal, _: &mut LayoutCx) -> Size {
        self.area().size()
    }
    fn place(&self, n: &mut Node, _: Size, _: Proposal, _: &mut LayoutCx) {
        n.frame = self.area();
    }
    fn paint(&self, _: &Node, _: &mut PaintCx) {}
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        let (e, which, corner) = (&self.editor, self.which, self.area().origin().to_vec2());
        let (tapped, touched, changed, ended) = (e.clone(), e.clone(), e.clone(), e.clone());
        // Where the text was when the finger came down.
        let start = Rc::new(Cell::new(Point::ZERO));
        let begin = start.clone();
        let drag = Drag {
            axis: None,
            min_distance: 3.0,
            leading_edge: None,
            accepts: None,
            in_window: false,
            changed: Rc::new(move |v| changed.hold(start.get() + v.translation, which)),
            ended: Rc::new(move |_| ended.let_go()),
        };
        let down = move || begin.set(grip(&touched, which).unwrap_or_default().center());
        let tap = move |p: Point| {
            if let Some(at) = grip(&tapped, which) {
                tapped.tap(at.center() + corner + p.to_vec2());
            }
        };
        Some(Gesture { tap: Some(Rc::new(tap)), tap_count: 1, touch_down: Some(Rc::new(down)), drag: Some(drag), ..Gesture::default() })
    }
}

struct ToolsEl {
    editor: Rc<Editor>,
    colors: Colors,
}
impl ToolsEl {
    fn paint_handles(&self, cx: &mut PaintCx) {
        let e = &self.editor;
        let Some((start, end, _)) = e.selected.get() else { return };
        let visible = e.placement.get().visible.inflate(2.0, 4.0);
        for (r, y) in [(start, start.y0 - 5.5), (end, end.y1 + 5.5)] {
            if visible.contains(r.center()) {
                let knob = Rect::from_center_size((r.center().x, y), (2.0 * KNOB, 2.0 * KNOB));
                cx.shadow(knob + Vec2::new(0.0, 2.0), KNOB, 10.0, [0.0, 0.0, 0.0, 0.16]);
                cx.fill_rect(r, self.colors.handle);
                cx.fill(knob.to_rounded_rect(KNOB).to_path(0.05), solid(self.colors.handle));
            }
        }
    }
    /// A drop of glass above the finger, which magnifies what is under it.
    fn paint_loupe(&self, cx: &mut PaintCx) {
        const GROW: Animation = Animation::spring(0.25, 0.85);
        let e = &self.editor;
        let mut grown = e.loupe.get();
        let wanted = if e.held.get().is_some() { 1.0 } else { 0.0 };
        if grown.to != wanted {
            grown.retarget(wanted, GROW);
            e.loupe.set(grown);
        }
        let (p, moving) = grown.value();
        cx.animating |= moving;
        if p <= 0.01 {
            return;
        }
        let half = LOUPE.to_vec2() / 2.0;
        let on = e.caret_shown.get().center();
        // Follows the finger along the line, as far as there is text.
        let bounds = cx.bounds();
        let above = Point::new(on.x.clamp(half.x + 4.0, (bounds.width() - half.x - 4.0).max(half.x + 4.0)), (on.y - LOUPE_ABOVE).max(half.y + 4.0));
        let at = on.lerp(above, p.min(1.0));
        let seen: Vec<DrawOp> =
            cx.scene.ops.iter().filter(|op| !matches!(op, DrawOp::Glass(_) | DrawOp::Lens { .. } | DrawOp::ScrollEdge { .. })).cloned().collect();
        let zoom = Affine::translate(at.to_vec2()) * Affine::scale(MAGNIFIED * p.max(0.05)) * Affine::translate(-on.to_vec2());
        cx.push_opacity((p * 2.0).min(1.0));
        cx.with_transform(Affine::translate(at.to_vec2()) * Affine::scale(p.max(0.05)), |cx| {
            let drop = Rect::from_center_size(Point::ZERO, LOUPE);
            cx.shadow(drop + Vec2::new(0.0, 8.0), half.y, 24.0, [0.0, 0.0, 0.0, 0.07]);
            lens(cx, drop, 1.0, true, |cx| cx.scene.ops.extend(seen.iter().map(|op| op.transformed(zoom))));
        });
        cx.pop();
    }
}
impl Element for ToolsEl {
    fn mirrors(&self) -> bool {
        false
    }
    fn measure(&self, _: &Node, p: Proposal, _: &mut LayoutCx) -> Size {
        p.or_default()
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        self.paint_handles(cx);
        self.paint_loupe(cx);
        n.paint_children(cx);
    }
    fn allows_transition(&self) -> bool {
        false
    }
}

/// The edit menu where the system has none: its items on a strip of glass.
struct MenuEl {
    editor: Rc<Editor>,
    look: Look,
    at: Cell<Point>,
    /// The bottom of what is at the top of the screen.
    top: Cell<f64>,
}
impl Element for MenuEl {
    fn mirrors(&self) -> bool {
        false
    }
    fn measure(&self, _: &Node, _: Proposal, _: &mut LayoutCx) -> Size {
        Size::ZERO
    }
    fn place(&self, n: &mut Node, _: Size, _: Proposal, cx: &mut LayoutCx) {
        self.top.set(cx.safe.y0);
        n.children.iter_mut().for_each(|c| c.place(Point::ZERO, Proposal::UNSPECIFIED, cx));
    }
    fn child_transform(&self, _: &Node, _: Size, _: &[f64]) -> Affine {
        Affine::translate(self.at.get().to_vec2())
    }
    fn child_visible(&self, _: &Node, _: usize) -> bool {
        self.editor.menu().is_some()
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let (Some(text), Some(items)) = (self.editor.menu(), n.children.first()) else { return };
        let (size, window) = (items.frame.size(), cx.clip);
        // Clear of the handles on either side.
        let gap = if self.editor.selected.get().is_some() { 19.0 } else { 8.0 };
        let x = (text.center().x - size.width / 2.0).min(window.x1 - 8.0 - size.width).max(8.0);
        let above = text.y0 - gap - size.height;
        let y = if above > self.top.get() { above } else { text.y1 + gap };
        self.at.set(Point::new(x, y));
        let (shown, moving) = self.editor.menu_shown.get().value();
        cx.animating |= moving;
        cx.push_opacity(shown);
        let r = Rect::from_origin_size((x, y), size);
        cx.shadow(r + Vec2::new(0.0, 4.0), size.height / 2.0, 28.0, [0.0, 0.0, 0.0, 0.1]);
        cx.glass(self.look, r, size.height / 2.0, None);
        cx.with_transform(Affine::translate((x, y)), |cx| n.paint_children(cx));
        cx.pop();
    }
}
