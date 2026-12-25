//! Read-only text.

use super::motion::{ContentTransition, NumericDirection};
use crate::accessibility::{AccessCx, AccessibilityTraits};
use crate::animation::Animation;
use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::scene::DrawOp;
use crate::style::*;
use crate::text::{GlyphRun, ShapedSpan, TextLayout, TextSystem};
use crate::view::primitive;
use std::rc::Rc;

#[derive(Clone)]
struct Span {
    text: LocalizedStringResource,
    font: Option<Font>,
    weight: Option<FontWeight>,
    italic: bool,
    color: Option<Color>,
    underline: bool,
    strikethrough: bool,
}

/// One or more lines of read-only text.
///
/// A `&str` is translated if the app has a translation for it, and a `String` is
/// shown as it is. Differently styled pieces can be joined: `Text("Hello ") + Text("world").bold()`.
#[derive(Clone)]
pub struct Text {
    spans: Vec<Span>,
}
#[allow(non_snake_case)]
pub fn Text(content: impl Into<LocalizedStringResource>) -> Text {
    let text = content.into();
    Text { spans: vec![Span { text, font: None, weight: None, italic: false, color: None, underline: false, strikethrough: false }] }
}
impl Text {
    fn each(mut self, f: impl Fn(&mut Span)) -> Self {
        self.spans.iter_mut().for_each(f);
        self
    }
    pub fn font(self, font: Font) -> Self {
        self.each(|s| s.font = s.font.or(Some(font)))
    }
    pub fn font_weight(self, weight: FontWeight) -> Self {
        self.each(|s| s.weight = s.weight.or(Some(weight)))
    }
    pub fn bold(self) -> Self {
        self.font_weight(FontWeight::BOLD)
    }
    pub fn italic(self) -> Self {
        self.each(|s| s.italic = true)
    }
    pub fn foreground_style(self, color: Color) -> Self {
        self.each(|s| s.color = s.color.or(Some(color)))
    }
    pub fn underline(self) -> Self {
        self.each(|s| s.underline = true)
    }
    pub fn strikethrough(self) -> Self {
        self.each(|s| s.strikethrough = true)
    }
}
impl std::ops::Add for Text {
    type Output = Text;
    fn add(mut self, rhs: Text) -> Text {
        self.spans.extend(rhs.spans);
        self
    }
}

impl Text {
    pub(crate) fn element(self, env: &Env) -> TextEl {
        let mut shaped = Vec::new();
        let mut styles = Vec::new();
        for s in self.spans {
            let mut font = s.font.unwrap_or(env.font);
            if let Some(w) = s.weight.or(env.weight) {
                font.weight = w;
            }
            font.italic |= s.italic || env.italic;
            let color = s.color.or(env.foreground).unwrap_or(Color::PRIMARY);
            styles.push(SpanStyle { color: color.resolve(env.look()), underline: s.underline, strikethrough: s.strikethrough });
            shaped.push(ShapedSpan { text: s.text.resolve(&env.locale), font: env.scaled(font) });
        }
        let line_limit = env.line_limit.unwrap_or(usize::MAX).max(1);
        // Digits do not roll for those who want less motion.
        let transition = match env.content_transition {
            ContentTransition::NumericText(_) if env.settings.reduce_motion => ContentTransition::Opacity,
            other => other,
        };
        let words = Rc::new(Wording { spans: shaped, transition });
        TextEl { words, styles, line_limit, min_lines: env.min_lines, align: env.text_alignment.on_screen(env.direction) }
    }
}
primitive!([] Text, |this, cx| {
    let el = this.element(&cx.env);
    cx.push(el, vec![]);
});

/// What a text says.
#[derive(PartialEq)]
pub(crate) struct Wording {
    spans: Vec<ShapedSpan>,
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

struct SpanStyle {
    color: [f32; 4],
    underline: bool,
    strikethrough: bool,
}

pub(crate) struct TextEl {
    words: Rc<Wording>,
    styles: Vec<SpanStyle>,
    line_limit: usize,
    min_lines: usize,
    align: TextAlignment,
}
impl TextEl {
    /// The size it takes when there is room.
    pub(crate) fn size(&self, text: &mut TextSystem) -> Size {
        self.layout(Proposal::UNSPECIFIED, text).size
    }
    pub(crate) fn paint_in(&self, size: Size, cx: &mut PaintCx) {
        let layout = self.layout(Proposal::exact(size), cx.text);
        let colors: Vec<[f32; 4]> = self.styles.iter().map(|s| s.color).collect();
        self.paint_runs(&layout, &colors, cx);
    }
    fn paint_runs(&self, layout: &TextLayout, colors: &[[f32; 4]], cx: &mut PaintCx) {
        for run in &layout.runs {
            let color = colors.get(run.span).copied().unwrap_or_default();
            cx.scene.ops.push(DrawOp::Glyphs { run: run.clone(), color, transform: cx.transform });
            let style = &self.styles[run.span.min(self.styles.len() - 1)];
            let (x, y, w) = run.baseline;
            let thickness = (run.size as f64 / 16.0).max(1.0);
            if style.underline {
                cx.fill_rect(Rect::new(x, y + thickness * 1.5, x + w, y + thickness * 2.5), color);
            }
            if style.strikethrough {
                let mid = y - run.size as f64 * 0.28;
                cx.fill_rect(Rect::new(x, mid, x + w, mid + thickness), color);
            }
        }
    }
    /// Paints the way from the old text to this one. Returns false at its end.
    fn paint_change(&self, change: &Change, layout: &TextLayout, colors: &[[f32; 4]], cx: &mut PaintCx) -> bool {
        let old = &change.old.spans;
        let elapsed = now() - change.since;
        let before = cx.text.layout(old, None, self.line_limit, self.align);
        // Both are centred on where the text is now.
        let shift = |l: &TextLayout| (cx.size.width - l.size.width) * self.align.share();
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
            cx.with_transform(Affine::translate((from, 0.0)), |cx| self.paint_runs(&before, colors, cx));
            cx.pop();
            cx.push_opacity(p);
            self.paint_runs(layout, colors, cx);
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
            let run = Rc::new(GlyphRun { glyphs: vec![run.glyphs[i]], ..(**run).clone() });
            let color = colors.get(run.span).copied().unwrap_or_default();
            cx.push_opacity(shown.min(1.0));
            cx.blurred((1.0 - shown).max(0.0) * height * 0.11, |cx| {
                let transform = cx.transform * Affine::translate((x, y));
                cx.scene.ops.push(DrawOp::Glyphs { run, color, transform });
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
        // Text would rather lose lines to an ellipsis than overflow its height.
        let fitting = p.height.filter(|h| h.is_finite()).map_or(usize::MAX, |h| TextSystem::lines_fitting(&self.words.spans, h));
        let ideal = text.layout(&self.words.spans, p.width, self.line_limit, self.align);
        if fitting >= self.line_limit || p.height.is_none_or(|h| ideal.size.height <= h + 0.1) {
            return ideal;
        }
        text.layout(&self.words.spans, p.width, fitting, self.align)
    }
}
impl Element for TextEl {
    fn measure(&self, _: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let mut size = self.layout(p, cx.text).size;
        if self.min_lines > 1 {
            let line = self.words.spans.iter().map(|s| s.font.line_height).fold(1.0, f64::max);
            size.height = size.height.max(line * self.min_lines as f64);
        }
        size
    }
    fn first_baseline(&self, _: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        self.layout(Proposal::exact(size), cx.text).first_baseline
    }
    fn last_baseline(&self, _: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        let layout = self.layout(Proposal::exact(size), cx.text);
        layout.runs.last().map_or(size.height, |r| r.baseline.1)
    }
    fn words(&self) -> Option<&Rc<Wording>> {
        Some(&self.words)
    }
    fn is_text(&self) -> bool {
        true
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.styles.iter().flat_map(|s| s.color).map(f64::from));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        // Laid out for its final size even while its frame animates.
        let layout = self.layout(Proposal::exact(n.frame.size()), cx.text);
        let colors: Vec<[f32; 4]> = cx.data.as_chunks::<4>().0.iter().map(|c| c.map(|v| v as f32)).collect();
        let changed = cx.store.text_change(n.id).is_some_and(|c| self.paint_change(c, &layout, &colors, cx));
        if !changed {
            self.paint_runs(&layout, &colors, cx);
        }
    }
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut e = cx.element(n);
        e.label = self.words.spans.iter().map(|s| s.text.as_str()).collect();
        e.traits.insert(AccessibilityTraits::IS_STATIC_TEXT);
        if !e.label.trim().is_empty() {
            cx.push(e);
        }
    }
    fn is_opaque(&self) -> bool {
        true
    }
}
