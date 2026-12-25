//! Read-only text.

use crate::accessibility::{AccessCx, AccessibilityTraits};
use crate::element::*;
use crate::geometry::*;
use crate::resource::LocalizedStringResource;
use crate::style::*;
use crate::text::{ShapedSpan, TextLayout, TextSystem};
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

primitive!([] Text, |this, cx| {
    let env = cx.env.clone();
    let mut shaped = Vec::new();
    let mut styles = Vec::new();
    for s in this.spans {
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
    cx.push(TextEl { spans: shaped, styles, line_limit, min_lines: env.min_lines, align: env.text_alignment.on_screen(env.direction) }, vec![]);
});

struct SpanStyle {
    color: [f32; 4],
    underline: bool,
    strikethrough: bool,
}

pub(crate) struct TextEl {
    spans: Vec<ShapedSpan>,
    styles: Vec<SpanStyle>,
    line_limit: usize,
    min_lines: usize,
    align: TextAlignment,
}
impl TextEl {
    fn layout(&self, p: Proposal, text: &mut TextSystem) -> Rc<TextLayout> {
        // Text would rather lose lines to an ellipsis than overflow its height.
        let fitting = p.height.filter(|h| h.is_finite()).map_or(usize::MAX, |h| TextSystem::lines_fitting(&self.spans, h));
        let ideal = text.layout(&self.spans, p.width, self.line_limit, self.align);
        if fitting >= self.line_limit || p.height.is_none_or(|h| ideal.size.height <= h + 0.1) {
            return ideal;
        }
        text.layout(&self.spans, p.width, fitting, self.align)
    }
}
impl Element for TextEl {
    fn measure(&self, _: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let mut size = self.layout(p, cx.text).size;
        if self.min_lines > 1 {
            let line = self.spans.iter().map(|s| s.font.line_height).fold(1.0, f64::max);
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
        for run in &layout.runs {
            let color = colors.get(run.span).copied().unwrap_or_default();
            cx.scene.ops.push(crate::scene::DrawOp::Glyphs { run: run.clone(), color, transform: cx.transform });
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
    fn access(&self, n: &Node, cx: &mut AccessCx) {
        let mut e = cx.element(n);
        e.label = self.spans.iter().map(|s| s.text.as_str()).collect();
        e.traits.insert(AccessibilityTraits::IS_STATIC_TEXT);
        if !e.label.trim().is_empty() {
            cx.push(e);
        }
    }
    fn is_opaque(&self) -> bool {
        true
    }
}
