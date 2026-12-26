//! Read-only text.

use super::field::Selecting;
use super::image::Art;
use super::motion::{ContentTransition, NumericDirection};
use super::redacted::Bars;
use super::shapes::{Paint, solid};
use super::*;
use crate::accessibility::{AccessCx, AccessibilityTraits};
use crate::animation::Animation;
use crate::attributed::{AttributeContainer, LineStyle};
use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::resource::{Content, Locale, LocalizedStringResource, Part};
use crate::scene::DrawOp;
use crate::style::*;
use crate::text::{GlyphRun, PICTURE, Paragraph, ShapedSpan, TextLayout, TextSystem};
use crate::view::{IntoText, component, primitive};
use peniko::Brush;
use std::cell::RefCell;
use std::rc::Rc;

/// One or more lines of read-only text.
///
/// A `&str` is translated if the app has a translation for it, and can have
/// Markdown in it. A `String` is shown as it is. Differently styled pieces can be
/// joined: `Text("Hello ") + Text("world").bold()`, or put into each other:
/// `Text("Rate it {star}")`, where `star` is a `Text` or an `Image`.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pieces: Vec<(LocalizedStringResource, AttributeContainer)>,
}
/// In `ui!`: `Text("Hello, {self.name}!")`, `Text(price, format: .currency(code:
/// "EUR"))`, or `Text(.greeting)` for a text of `resources!`.
#[allow(non_snake_case)]
pub fn Text(content: impl IntoText) -> Text {
    Text { pieces: vec![(content.into_text(), AttributeContainer::default())] }
}
macro_rules! attributes {
    ($($(#[$doc:meta])* $name:ident($($arg:ident: $ty:ty)?) $field:ident = $value:expr;)*) => {$(
        $(#[$doc])*
        pub fn $name(self $(, $arg: $ty)?) -> Self {
            self.with(AttributeContainer { $field: Some($value), ..AttributeContainer::default() })
        }
    )*};
}
impl Text {
    /// Applies attributes to the pieces that do not have them yet.
    fn with(mut self, attributes: AttributeContainer) -> Self {
        for piece in &mut self.pieces {
            piece.1 = std::mem::take(&mut piece.1).or(&attributes);
        }
        self
    }
    attributes! {
        /// The font, such as `Font::TITLE`.
        font(font: Font) font = font;
        /// How bold it is.
        font_weight(weight: FontWeight) font_weight = weight;
        /// Makes it bold.
        bold() font_weight = FontWeight::BOLD;
        /// Slants it.
        italic() italic = true;
        /// With serifs, rounded, or with letters that are all as wide.
        font_design(design: FontDesign) font_design = design;
        /// Narrow or wide letters, where the system's font has them.
        font_width(width: FontWidth) font_width = width;
        /// Letters that are all as wide.
        monospaced() font_design = FontDesign::Monospaced;
        /// Digits that are all as wide, for numbers that change.
        monospaced_digit() monospaced_digit = true;
        /// A line under it.
        underline() underline_style = Some(LineStyle::SINGLE);
        /// With a pattern and a colour, or `None` for no line. In `ui!`:
        /// `.underline(pattern: .dot, color: .red)`.
        underline_style(line: impl Into<Option<LineStyle>>) underline_style = line.into();
        /// A line through it.
        strikethrough() strikethrough_style = Some(LineStyle::SINGLE);
        /// The same with a pattern and a colour, or `None` for no line.
        strikethrough_style(line: impl Into<Option<LineStyle>>) strikethrough_style = line.into();
        /// Adds space after every character.
        kerning(space: impl Into<f64>) kerning = space.into();
        /// The same, without joining letters such as f and i.
        tracking(space: impl Into<f64>) tracking = space.into();
        /// Moves the text up, or down if below zero.
        baseline_offset(offset: impl Into<f64>) baseline_offset = offset.into();
    }
    /// The colour of the text, or a gradient across it.
    pub fn foreground_style(self, style: impl Into<Fill>) -> Self {
        let none = AttributeContainer::default();
        self.with(match style.into() {
            fill if fill.is_gradient() => AttributeContainer { foreground_gradient: Some(Rc::new(fill)), ..none },
            fill => AttributeContainer { foreground_color: Some(fill.first_color().unwrap_or(Color::PRIMARY)), ..none },
        })
    }
    pub(crate) fn parts(&self, locale: &Locale) -> Vec<Part> {
        let parts = |(text, a): &(LocalizedStringResource, AttributeContainer)| {
            let own = text.parts(locale).into_iter();
            own.map(|p| Part { attributes: p.attributes.or(a), ..p }).collect::<Vec<_>>()
        };
        self.pieces.iter().flat_map(parts).collect()
    }
    /// The words alone.
    pub(crate) fn plain(&self, locale: &Locale) -> String {
        self.pieces.iter().map(|p| p.0.plain(locale)).collect()
    }
}
impl std::ops::Add for Text {
    type Output = Text;
    fn add(mut self, rhs: Text) -> Text {
        self.pieces.extend(rhs.pieces);
        self
    }
}

impl Text {
    /// The same as bars, which say nothing about what is there.
    fn bars(self, env: &Env) -> Bars {
        let piece = |Part { content, attributes }: Part| {
            let a = attributes.or(&env.text.attributes);
            let count = if let Content::Words(text) = &content { text.chars().count() } else { 1 };
            let color = a.foreground_color.or(env.foreground_color()).unwrap_or(Color::PRIMARY);
            (count, env.scaled(a.font_over(env.font)), color)
        };
        Bars::new(self.parts(&env.locale).into_iter().map(piece).collect(), env)
    }
    pub(crate) fn element(self, env: &Env) -> TextEl {
        let (mut spans, mut looks, mut label) = (Vec::new(), Vec::new(), String::new());
        let mut gradients: Vec<(Rc<Fill>, Paint)> = Vec::new();
        let around = env.foreground.as_ref().filter(|f| f.is_gradient()).map(|f| Rc::new(f.clone()));
        let mut links: Vec<TextLink> = Vec::new();
        for Part { content, attributes } in self.parts(&env.locale) {
            let outer = AttributeContainer { font_weight: env.weight, italic: env.italic.then_some(true), ..AttributeContainer::default() };
            let is_link = attributes.link.is_some() && attributes.foreground_color.is_none();
            let a = attributes.or(&outer).or(&env.text.attributes);
            let font = env.scaled(a.font_over(env.font));
            let gradient = a.foreground_gradient.clone().or_else(|| around.clone().filter(|_| a.foreground_color.is_none() && !is_link));
            let first = gradient.as_ref().and_then(|g| g.first_color());
            let color = first.or(a.foreground_color).or(is_link.then_some(env.tint)).or(env.foreground_color()).unwrap_or(Color::PRIMARY);
            // Pieces with the same one share it.
            let gradient = gradient.map(|g| match gradients.last() {
                Some((last, _)) if **last == *g => gradients.len() - 1,
                _ => {
                    let paint = Paint::new(&g, env.look());
                    gradients.push((g, paint));
                    gradients.len() - 1
                }
            });
            let spacing = a.tracking.or(a.kerning).unwrap_or(0.0);
            let mut span =
                ShapedSpan { spacing, ligatures: a.tracking.is_none(), raise: a.baseline_offset.unwrap_or(0.0), ..ShapedSpan::new(String::new(), font) };
            let mut art = None;
            match content {
                Content::Words(text) => {
                    span.text = env.text.case.map_or(text.clone(), |c| c.apply(&text, &env.locale));
                    label.push_str(&span.text);
                }
                Content::Image(image) => {
                    let own = image.art(env, font);
                    (span.text, span.picture) = (PICTURE.into(), Some((own.size, own.baseline)));
                    art = Some(own);
                }
            }
            if let Some(to) = &a.link {
                // A link can have several looks.
                match links.last_mut().filter(|l| l.to == *to && l.spans.end == spans.len()) {
                    Some(l) => {
                        l.spans.end += 1;
                        l.label.push_str(&span.text);
                    }
                    None => links.push(TextLink { to: to.clone(), spans: spans.len()..spans.len() + 1, label: span.text.clone() }),
                }
            }
            let resolved = |c: Color| c.resolve(env.look());
            looks.push(Look {
                color: resolved(color),
                gradient,
                background: a.background_color.map(resolved),
                underline: a.underline_style.flatten().map(|l| (l, l.color.map(resolved))),
                strikethrough: a.strikethrough_style.flatten().map(|l| (l, l.color.map(resolved))),
                art,
            });
            spans.push(span);
        }
        if spans.is_empty() {
            spans.push(ShapedSpan::new(String::new(), env.resolved_font()));
        }
        let paragraph = Paragraph {
            align: env.text_alignment.on_screen(env.direction),
            max_lines: env.line_limit.unwrap_or(usize::MAX).max(1),
            truncation: env.text.truncation,
            line_spacing: env.text.line_spacing,
        };
        // Digits do not roll for those who want less motion.
        let transition = match env.content_transition {
            ContentTransition::NumericText(_) if env.settings.reduce_motion => ContentTransition::Opacity,
            other => other,
        };
        TextEl {
            words: Rc::new(Wording { spans: spans.into(), transition }),
            looks,
            gradients: gradients.into_iter().map(|g| g.1).collect(),
            paragraph,
            min_lines: env.min_lines,
            minimum_scale: env.text.minimum_scale.unwrap_or(1.0).clamp(0.01, 1.0),
            label,
            links,
            open: env.open_url.clone().unwrap_or_default(),
            moves: !env.settings.reduce_motion,
            shown: RefCell::default(),
            selecting: None,
        }
    }
}
primitive!([] Text, |this, cx| {
    if cx.env.is_redacted() {
        let bars = this.bars(&cx.env);
        return cx.push(bars, vec![]);
    }
    if cx.env.text.selectable {
        return Selectable(this).build(cx);
    }
    let el = this.element(&cx.env);
    cx.push(el, vec![]);
});
/// Text that is built again when a part of it is selected.
#[derive(Clone)]
struct Selectable(Text);
component!([] Selectable, |this, cx| {
    let mut el = this.0.element(&cx.env);
    if !el.label.is_empty() {
        el.selecting = Some(super::field::selecting(cx, &el.words.spans, el.paragraph));
    }
    cx.push(el, vec![]);
});

/// What a text says.
#[derive(PartialEq)]
pub(crate) struct Wording {
    spans: Rc<[ShapedSpan]>,
    transition: ContentTransition,
}
/// A text that has just taken the place of another one.
pub(crate) struct Change {
    old: Rc<Wording>,
    since: f64,
    animation: Animation,
}
impl Change {
    /// `None` if the new text is to be there at once.
    pub fn new(old: &Rc<Wording>, new: &Rc<Wording>, animation: Animation) -> Option<Self> {
        let changed = !Rc::ptr_eq(old, new) && old.spans != new.spans && new.transition != ContentTransition::Identity;
        changed.then(|| Change { old: old.clone(), since: now(), animation })
    }
    /// Until it is over.
    pub fn goes_on(&self) -> bool {
        // Digits take their own time.
        now() - self.since < self.animation.seeming_duration().max(3.0) + 1.0
    }
}
/// How long after the one before it a digit starts to roll, and how it does.
const DIGIT_DELAY: f64 = 0.1;
const DIGIT: Animation = Animation::spring(0.4, 0.68);
/// A letter: its run and its place in it.
type Letter<'a> = (&'a Rc<GlyphRun>, usize);
/// The letters of a text on one line, if each is a glyph of its own.
fn letters<'a>(text: &str, layout: &'a TextLayout) -> Option<Vec<(char, Letter<'a>)>> {
    let glyphs: Vec<Letter> = layout.runs.iter().flat_map(|r| (0..r.glyphs.len()).map(move |i| (r, i))).collect();
    let chars: Vec<char> = text.chars().collect();
    let level = layout.runs.windows(2).all(|r| r[0].baseline.1 == r[1].baseline.1);
    (glyphs.len() == chars.len() && level).then(|| chars.into_iter().zip(glyphs).collect())
}

/// How a span is drawn.
struct Look {
    color: [f32; 4],
    /// Its number, if it has one.
    gradient: Option<usize>,
    background: Option<[f32; 4]>,
    underline: Option<(LineStyle, Option<[f32; 4]>)>,
    strikethrough: Option<(LineStyle, Option<[f32; 4]>)>,
    art: Option<Art>,
}
/// The colour of each span, and the gradient that goes before it.
type Paints = Vec<([f32; 4], Option<Rc<Brush>>)>;
struct TextLink {
    to: Rc<str>,
    spans: std::ops::Range<usize>,
    label: String,
}

pub(crate) struct TextEl {
    words: Rc<Wording>,
    looks: Vec<Look>,
    gradients: Vec<Paint>,
    paragraph: Paragraph,
    min_lines: usize,
    minimum_scale: f64,
    /// What it says.
    label: String,
    links: Vec<TextLink>,
    open: OpenUrlAction,
    /// Whether pictures that can move do.
    moves: bool,
    /// As it was painted last, for finding links.
    shown: RefCell<Option<Rc<TextLayout>>>,
    selecting: Option<Selecting>,
}
impl TextEl {
    /// The size it takes when there is room.
    pub(crate) fn size(&self, text: &mut TextSystem) -> Size {
        self.layout(Proposal::UNSPECIFIED, text).size
    }
    pub(crate) fn paint_in(&self, size: Size, cx: &mut PaintCx) {
        let layout = self.layout(Proposal::exact(size), cx.text);
        let mut numbers = Vec::new();
        self.animatable(&mut numbers);
        self.paint_runs(&layout, &self.paints(&layout, &numbers), cx);
    }
    /// What the spans are painted with, from the numbers that can animate. A
    /// gradient goes across all of the text that has it.
    fn paints(&self, layout: &TextLayout, numbers: &[f64]) -> Paints {
        let (colors, mut rest) = numbers.split_at((4 * self.looks.len()).min(numbers.len()));
        let mut brushes = Vec::with_capacity(self.gradients.len());
        for (i, paint) in self.gradients.iter().enumerate() {
            let mine = |span: usize| self.looks.get(span).is_some_and(|l| l.gradient == Some(i));
            let words = layout.runs.iter().filter(|r| mine(r.span)).map(|r| Rect::new(r.baseline.0, r.line.0, r.baseline.0 + r.baseline.2, r.line.1));
            let area = words.chain(layout.pictures.iter().filter(|p| mine(p.0)).map(|p| p.1)).reduce(|a, b| a.union(b));
            let own;
            (own, rest) = rest.split_at(paint.count().min(rest.len()));
            brushes.push(Rc::new(paint.brush(area.unwrap_or_default(), own)));
        }
        let color = |i: usize| std::array::from_fn(|k| colors.get(4 * i + k).map_or(0.0, |v| *v as f32));
        self.looks.iter().enumerate().map(|(i, l)| (color(i), l.gradient.map(|g| brushes[g].clone()))).collect()
    }
    fn paint_runs(&self, layout: &TextLayout, paints: &Paints, cx: &mut PaintCx) {
        let look = |run: &GlyphRun| self.looks.get(run.span).zip(paints.get(run.span));
        for run in &layout.runs {
            if let Some(back) = look(run).and_then(|l| l.0.background) {
                cx.fill_rect(Rect::new(run.baseline.0, run.line.0, run.baseline.0 + run.baseline.2, run.line.1), back);
            }
        }
        if let Some(s) = &self.selecting {
            s.paint_selection(layout, cx);
        }
        for run in &layout.runs {
            let Some((look, (color, gradient))) = look(run) else { continue };
            let (x, y, w) = run.baseline;
            if let Some((line, own)) = &look.underline {
                let brush = own.map(solid).or(gradient.as_deref().cloned()).unwrap_or_else(|| solid(*color));
                paint_line(cx, (x, x + w), run.underline(), *line, run.gaps(), brush);
            }
            cx.scene.ops.push(DrawOp::Glyphs { run: run.clone(), color: *color, gradient: gradient.clone(), transform: cx.transform });
            if let Some((line, own)) = &look.strikethrough {
                let thickness = run.underline().1;
                let brush = own.map(solid).or(gradient.as_deref().cloned()).unwrap_or_else(|| solid(*color));
                paint_line(cx, (x, x + w), (y - f64::from(run.size) * 0.255 - thickness / 2.0, thickness), *line, &[], brush);
            }
        }
        for (span, rect) in &layout.pictures {
            if let Some((art, (color, gradient))) = self.looks.get(*span).and_then(|l| l.art.as_ref()).zip(paints.get(*span)) {
                art.paint(*rect, &gradient.as_deref().cloned().unwrap_or_else(|| solid(*color)), self.moves, cx);
            }
        }
    }
    /// Paints the way from the old text to this one. Returns false at its end.
    fn paint_change(&self, change: &Change, layout: &TextLayout, paints: &Paints, cx: &mut PaintCx) -> bool {
        let old = &change.old.spans;
        let elapsed = now() - change.since;
        let before = cx.text.layout(old, None, &self.paragraph);
        // Both are centred on where the text is now.
        let shift = |l: &TextLayout| (cx.size.width - l.size.width) * self.paragraph.align.share();
        let (from, to) = (shift(&before), shift(layout));
        let text = |spans: &[ShapedSpan]| spans.iter().map(|s| s.text.as_str()).collect::<String>();
        let (was, is) = (text(old), text(&self.words.spans));
        let rolls = matches!(self.words.transition, ContentTransition::NumericText(_));
        let pair = if rolls { letters(&was, &before).zip(letters(&is, layout)) } else { None };
        let Some((was, is)) = pair else {
            let (p, done) = change.animation.at(elapsed);
            if done {
                return false;
            }
            cx.animating = true;
            let p = p.clamp(0.0, 1.0);
            cx.push_opacity(1.0 - p);
            cx.with_transform(Affine::translate((from, 0.0)), |cx| self.paint_runs(&before, paints, cx));
            cx.pop();
            cx.push_opacity(p);
            self.paint_runs(layout, paints, cx);
            cx.pop();
            return true;
        };
        let start = was.iter().zip(&is).take_while(|(a, b)| a.0 == b.0).count();
        let room = was.len().min(is.len()) - start;
        let end = was.iter().rev().zip(is.iter().rev()).take(room).take_while(|(a, b)| a.0 == b.0).count();
        let (gone, new) = (&was[start..was.len() - end], &is[start..is.len() - end]);
        let height = is.first().or(was.first()).map_or(16.0, |l| f64::from(l.1.0.size));
        let up = match (change.old.transition, self.words.transition) {
            (_, ContentTransition::NumericText(NumericDirection::Down)) => 1.0,
            (ContentTransition::NumericText(NumericDirection::Value(a)), ContentTransition::NumericText(NumericDirection::Value(b))) if b < a => 1.0,
            _ => -1.0,
        };
        let mut moving = false;
        let letter = |cx: &mut PaintCx, (run, i): Letter, x: f64, y: f64, shown: f64| {
            if shown <= 0.0 {
                return;
            }
            let run = Rc::new(run.letter(i));
            let (color, gradient) = paints.get(run.span).cloned().unwrap_or_default();
            cx.push_opacity(shown.min(1.0));
            cx.blurred((1.0 - shown).max(0.0) * height * 0.11, |cx| {
                let transform = cx.transform * Affine::translate((x, y));
                cx.scene.ops.push(DrawOp::Glyphs { run, color, gradient, transform });
            });
            cx.pop();
        };
        // The letters that stay slide to where they belong.
        let (slide, _) = DIGIT.at(elapsed);
        let x = |(run, i): Letter| f64::from(run.glyphs[i].x);
        let kept = (0..start).map(|i| (was[i].1, is[i].1)).chain((0..end).map(|i| (was[was.len() - end + i].1, is[is.len() - end + i].1)));
        for (a, b) in kept.collect::<Vec<_>>() {
            letter(cx, b, (from + x(a) - to - x(b)) * (1.0 - slide), 0.0, 1.0);
        }
        // The others roll, lined up at their end.
        let count = gone.len().max(new.len());
        for i in 0..count {
            let t = elapsed - DIGIT_DELAY * i as f64;
            let (p, done) = DIGIT.at(t);
            moving |= !done;
            let old = (i + gone.len()).checked_sub(count).map(|k| gone[k]);
            let new = (i + new.len()).checked_sub(count).map(|k| new[k]);
            if let (Some(a), Some(b)) = (old, new)
                && a.0 == b.0
            {
                letter(cx, b.1, (from + x(a.1) - to - x(b.1)) * (1.0 - slide), 0.0, 1.0);
                continue;
            }
            if let Some(a) = old {
                let leaving = (t.max(0.0) / 0.2).min(1.0);
                letter(cx, a.1, from, up * height * 0.42 * p, 1.0 - leaving);
            }
            if let Some(b) = new {
                letter(cx, b.1, 0.0, -up * height * 0.42 * (1.0 - p), (t.max(0.0) / 0.22).min(1.0));
            }
        }
        cx.animating |= moving;
        moving
    }
    fn layout(&self, p: Proposal, text: &mut TextSystem) -> Rc<TextLayout> {
        let full = self.fit(&self.words.spans, p, self.paragraph.line_spacing, text);
        if self.minimum_scale >= 1.0 || !full.is_cut {
            return full;
        }
        // The largest letters that show all of the text, or else the smallest.
        let mut at = |scale: f64| {
            let spans: Vec<ShapedSpan> = self.words.spans.iter().map(|s| s.resized(scale)).collect();
            self.fit(&spans, p, self.paragraph.line_spacing * scale, text)
        };
        let (mut low, mut high) = (self.minimum_scale, 1.0);
        let mut best = at(low);
        if best.is_cut {
            return best;
        }
        while high - low > 0.01 {
            let middle = (low + high) / 2.0;
            let tried = at(middle);
            if tried.is_cut {
                high = middle;
            } else {
                (low, best) = (middle, tried);
            }
        }
        best
    }
    fn fit(&self, spans: &[ShapedSpan], p: Proposal, line_spacing: f64, text: &mut TextSystem) -> Rc<TextLayout> {
        let paragraph = Paragraph { line_spacing, ..self.paragraph };
        let ideal = text.layout(spans, p.width, &paragraph);
        let Some(height) = p.height.filter(|h| h.is_finite() && ideal.size.height > h + 0.1) else { return ideal };
        // Text would rather lose lines to an ellipsis than overflow its height.
        let fitting = text.lines_fitting(spans, height, line_spacing);
        if fitting >= paragraph.max_lines { ideal } else { text.layout(spans, p.width, &Paragraph { max_lines: fitting, ..paragraph }) }
    }
    /// The areas of a link, one for each line it is on.
    fn areas(&self, link: &TextLink) -> Vec<Rect> {
        let shown = self.shown.borrow();
        let runs = shown.iter().flat_map(|l| &l.runs).filter(|r| link.spans.contains(&r.span));
        let mut out: Vec<Rect> = Vec::new();
        for r in runs {
            let area = Rect::new(r.baseline.0, r.line.0, r.baseline.0 + r.baseline.2, r.line.1);
            match out.last_mut().filter(|a| a.y0 == area.y0) {
                Some(a) => *a = a.union(area),
                None => out.push(area),
            }
        }
        out
    }
    fn link_at(&self, at: Point) -> Option<&TextLink> {
        self.links.iter().find(|l| self.areas(l).iter().any(|a| a.inflate(2.0, 0.0).contains(at)))
    }
}
/// A line of a pattern from `from` to `to`, except where `gaps` are.
fn paint_line(cx: &mut PaintCx, (from, to): (f64, f64), (y, thickness): (f64, f64), style: LineStyle, gaps: &[(f64, f64)], brush: Brush) {
    let mut fill = |r: Rect| match &brush {
        Brush::Solid(color) => cx.fill_rect(r, color.components),
        brush => cx.fill(r.to_path(0.1), brush.clone()),
    };
    let lengths = style.pattern.lengths(thickness);
    let mut pieces = Vec::new();
    if lengths.is_empty() {
        pieces.push((from, to));
    } else {
        let (mut x, mut i) = (from, 0);
        while x < to {
            let end = x + lengths[i % lengths.len()];
            pieces.extend(i.is_multiple_of(2).then_some((x, end.min(to))));
            (x, i) = (end, i + 1);
        }
    }
    for (a, b) in pieces {
        let mut x = a;
        for (left, right) in gaps.iter().filter(|g| g.1 > a && g.0 < b) {
            if *left > x {
                fill(Rect::new(x, y, *left, y + thickness));
            }
            x = x.max(*right);
        }
        if x < b {
            fill(Rect::new(x, y, b, y + thickness));
        }
    }
}
impl Element for TextEl {
    fn measure(&self, _: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let mut size = self.layout(p, cx.text).size;
        if self.min_lines > 1 {
            let steps = self.words.spans.iter().map(|s| cx.text.line_steps(s.font, self.paragraph.line_spacing));
            let (line, more) = steps.fold((0.0, 0.0), |a, b| (f64::max(a.0, b.0), f64::max(a.1, b.1)));
            size.height = size.height.max(line + more * (self.min_lines as f64 - 1.0));
        }
        size
    }
    fn first_baseline(&self, _: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        self.layout(Proposal::exact(size), cx.text).first_baseline
    }
    fn last_baseline(&self, _: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        self.layout(Proposal::exact(size), cx.text).last_baseline
    }
    fn words(&self) -> Option<&Rc<Wording>> {
        Some(&self.words)
    }
    fn is_text(&self) -> bool {
        true
    }
    fn rim(&self, _: &Node, _: bool) -> Rim {
        Rim::of_text(self.words.spans.iter().map(|s| s.font.lines))
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.looks.iter().flat_map(|s| s.color).map(f64::from));
        self.gradients.iter().for_each(|g| g.animatable(out));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        // Laid out for its final size even while its frame animates.
        let layout = self.layout(Proposal::exact(n.frame.size()), cx.text);
        let paints = self.paints(&layout, &cx.data);
        if let Some(s) = &self.selecting {
            s.follow(&layout, cx);
        }
        let changed = cx.store.text_change(n.id).is_some_and(|c| self.paint_change(c, &layout, &paints, cx));
        if !changed {
            self.paint_runs(&layout, &paints, cx);
        }
        self.shown.replace(Some(layout));
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let link = |mut e: crate::accessibility::AccessibilityNode, l: &TextLink| {
            let (open, to) = (self.open.clone(), l.to.clone());
            e.traits.insert(AccessibilityTraits::IS_LINK);
            e.identifier = l.to.to_string();
            e.activate = Some(Rc::new(move || open.call(&*to)));
            e
        };
        let mut e = cx.element(n);
        e.label.clone_from(&self.label);
        if e.label.trim().is_empty() {
            e.label = self.looks.iter().filter_map(|l| Some(l.art.as_ref()?.label.as_str())).collect::<Vec<_>>().join(" ");
        }
        if e.label.is_empty() {
            return;
        }
        // Text that is one link is that link; others follow the text they are in.
        if let [only] = &self.links[..]
            && only.spans == (0..self.words.spans.len())
        {
            return cx.push(link(e, only));
        }
        e.traits.insert(AccessibilityTraits::IS_STATIC_TEXT);
        cx.push(e);
        for (i, l) in self.links.iter().enumerate() {
            let areas = self.areas(l);
            let Some(area) = areas.iter().copied().reduce(|a, b| a.union(b)) else { continue };
            let mut e = cx.element_at(n.id.child(("link", i)), area);
            e.label.clone_from(&l.label);
            // The middle of a link on two lines may be beside it.
            e.point = areas.first().map(|a| cx.element_at(e.id, *a).frame.center());
            cx.push(link(e, l));
        }
    }
    fn gesture(&self, _: &Node) -> Option<Gesture> {
        if let Some(s) = &self.selecting {
            return Some(s.gesture(self.links.iter().map(|l| (self.areas(l), l.to.clone())).collect(), self.open.clone()));
        }
        if self.links.is_empty() {
            return None;
        }
        let links: Vec<_> = self.links.iter().map(|l| (self.areas(l), l.to.clone())).collect();
        let open = self.open.clone();
        Some(Gesture { tap: Some(Rc::new(move |p| open_link(&links, &open, p))), tap_count: 1, ..Gesture::default() })
    }
    fn takes_touch_at(&self, at: Point) -> bool {
        self.selecting.is_some() || self.link_at(at).is_some()
    }
    fn is_opaque(&self) -> bool {
        true
    }
}
pub(super) fn open_link(links: &[(Vec<Rect>, Rc<str>)], open: &OpenUrlAction, at: Point) {
    if let Some((_, to)) = links.iter().find(|(areas, _)| areas.iter().any(|a| a.inflate(2.0, 0.0).contains(at))) {
        open.call(&**to);
    }
}
