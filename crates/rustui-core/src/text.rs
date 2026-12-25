//! Shaping and line layout. Inter is bundled so text measures and looks the
//! same on every platform; the system's fonts are only a fallback for scripts
//! and emoji Inter does not cover.

use crate::geometry::{Point, Rect, Size, Vec2};
use crate::style::{Font, TextAlignment};
use parley::fontique::Blob;
use parley::style::{FontFamily, FontFamilyName, FontStyle, LineHeight};
use parley::{FontContext, FontData, Layout, LayoutContext, PositionedLayoutItem, StyleProperty};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

static INTER: &[u8] = include_bytes!("../assets/Inter.ttf");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub id: u32,
    pub x: f32,
    pub y: f32,
}

/// Glyphs that share a font and a span, positioned relative to the text origin.
#[derive(Clone)]
pub struct GlyphRun {
    pub font: FontData,
    pub size: f32,
    pub coords: Vec<i16>,
    /// Degrees of synthetic slant.
    pub skew: f32,
    pub glyphs: Vec<Glyph>,
    /// Index of the source span, used to look up its colour.
    pub span: usize,
    /// `(x, y, width)` of the baseline segment, for decorations.
    pub baseline: (f64, f64, f64),
}

pub struct TextLayout {
    pub size: Size,
    pub runs: Vec<Rc<GlyphRun>>,
    pub first_baseline: f64,
    layout: Layout<usize>,
    lines: Vec<Line>,
}

struct Line {
    bottom: f64,
    /// How far alignment moves the line to the right.
    shift: f64,
    /// Its bytes, up to the last place where a caret still appears on it.
    range: Range<usize>,
}

impl TextLayout {
    /// Where the caret before the byte at `index` stands: a line without width.
    pub(crate) fn caret(&self, index: usize) -> Rect {
        let c = parley::Cursor::from_byte_index(&self.layout, index, parley::Affinity::Downstream);
        let g = c.geometry(&self.layout, 0.0);
        let x = g.x0 + self.shift_at(g.y0);
        Rect::new(x, g.y0, x, g.y1)
    }
    /// The byte index nearest to a point.
    pub(crate) fn index_at(&self, p: Point) -> usize {
        let y = p.y.clamp(0.0, (self.size.height - 1.0).max(0.0));
        parley::Cursor::from_point(&self.layout, (p.x - self.shift_at(y)) as f32, y as f32).index()
    }
    /// The areas that a range of bytes covers, one or more for each line.
    pub(crate) fn areas(&self, range: Range<usize>) -> Vec<Rect> {
        let cursor = |i| parley::Cursor::from_byte_index(&self.layout, i, parley::Affinity::Downstream);
        let areas = parley::Selection::new(cursor(range.start), cursor(range.end)).geometry(&self.layout);
        areas.into_iter().map(|(r, line)| Rect::new(r.x0, r.y0, r.x1, r.y1) + Vec2::new(self.lines.get(line).map_or(0.0, |l| l.shift), 0.0)).collect()
    }
    /// The bytes on the line that shows the caret for `index`. The end may be
    /// inside a character.
    pub(crate) fn line_around(&self, index: usize) -> Range<usize> {
        self.line_at(self.caret(index).center().y).map_or(0..0, |l| l.range.clone())
    }
    fn line_at(&self, y: f64) -> Option<&Line> {
        self.lines.iter().find(|l| y < l.bottom).or(self.lines.last())
    }
    fn shift_at(&self, y: f64) -> f64 {
        self.line_at(y + 0.5).map_or(0.0, |l| l.shift)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ShapedSpan {
    pub text: String,
    pub font: Font,
}

#[derive(Clone, PartialEq)]
struct Key {
    spans: Vec<ShapedSpan>,
    width: Option<f64>,
    max_lines: usize,
    align: TextAlignment,
}
impl Eq for Key {}
impl Hash for Key {
    fn hash<H: Hasher>(&self, h: &mut H) {
        for s in &self.spans {
            s.text.hash(h);
            s.font.size.to_bits().hash(h);
            s.font.weight.hash(h);
        }
        self.width.map(f64::to_bits).hash(h);
        self.max_lines.hash(h);
    }
}

pub struct TextSystem {
    fonts: FontContext,
    cx: LayoutContext<usize>,
    cache: HashMap<Key, Rc<TextLayout>>,
}

impl Default for TextSystem {
    fn default() -> Self {
        let mut fonts = FontContext::new();
        fonts.collection.register_fonts(Blob::new(Arc::new(INTER)), None);
        if cfg!(target_os = "ios") {
            // The system's font for Chinese has outlines only the system can
            // draw. These have many of its characters, though not all.
            let names = ["Hiragino Sans", "Hiragino Maru Gothic ProN", "Hiragino Maru Gothic Pro", "Hiragino Mincho ProN"];
            let families: Vec<_> = names.iter().filter_map(|n| fonts.collection.family_id(n)).collect();
            fonts.collection.set_fallbacks(parley::fontique::Script::from_bytes(*b"Hani"), families.into_iter());
        }
        TextSystem { fonts, cx: LayoutContext::new(), cache: HashMap::new() }
    }
}

impl TextSystem {
    /// Adds a font file; its families become available by name.
    pub fn register_font(&mut self, data: Vec<u8>) {
        self.fonts.collection.register_fonts(Blob::new(Arc::new(data)), None);
        self.cache.clear();
    }

    pub(crate) fn layout(&mut self, spans: &[ShapedSpan], width: Option<f64>, max_lines: usize, align: TextAlignment) -> Rc<TextLayout> {
        let width = width.filter(|w| w.is_finite());
        let key = Key { spans: spans.to_vec(), width, max_lines, align };
        if let Some(hit) = self.cache.get(&key) {
            return hit.clone();
        }
        if self.cache.len() > 4096 {
            self.cache.clear();
        }
        let result = Rc::new(self.shape(spans, width, max_lines, align));
        self.cache.insert(key, result.clone());
        result
    }

    /// The largest number of lines that fit `height`, at least one.
    pub(crate) fn lines_fitting(spans: &[ShapedSpan], height: f64) -> usize {
        let line = spans.iter().map(|s| s.font.line_height).fold(1.0, f64::max);
        ((height / line + 0.01).floor() as usize).max(1)
    }

    fn shape(&mut self, spans: &[ShapedSpan], width: Option<f64>, max_lines: usize, align: TextAlignment) -> TextLayout {
        let mut layout = self.break_lines(spans, width);
        if layout.len() > max_lines {
            layout = self.truncate(spans, width, max_lines);
        }
        finish(layout, width, align)
    }

    fn break_lines(&mut self, spans: &[ShapedSpan], width: Option<f64>) -> Layout<usize> {
        let text: String = spans.iter().map(|s| s.text.as_str()).collect();
        let mut b = self.cx.ranged_builder(&mut self.fonts, &text, 1.0, false);
        b.push_default(StyleProperty::FontFamily(FontFamily::Single(FontFamilyName::named("Inter"))));
        b.push_default(StyleProperty::OverflowWrap(parley::OverflowWrap::Anywhere));
        let mut start = 0;
        for (i, s) in spans.iter().enumerate() {
            let range = start..start + s.text.len();
            start = range.end;
            let push = |b: &mut parley::RangedBuilder<'_, usize>, p| {
                if spans.len() == 1 { b.push_default(p) } else { b.push(p, range.clone()) }
            };
            push(&mut b, StyleProperty::Brush(i));
            push(&mut b, StyleProperty::FontSize(s.font.size as f32));
            push(&mut b, StyleProperty::LineHeight(LineHeight::Absolute(s.font.line_height as f32)));
            push(&mut b, StyleProperty::FontWeight(parley::FontWeight::new(s.font.weight.0 as f32)));
            if s.font.italic {
                push(&mut b, StyleProperty::FontStyle(FontStyle::Italic));
            }
            if s.font.monospaced_digit {
                push(&mut b, StyleProperty::FontFeatures(parley::FontFeatures::Source("\"tnum\" 1".into())));
            }
        }
        let mut layout = b.build(&text);
        layout.break_all_lines(width.map(|w| w as f32 + 0.05));
        layout
    }

    /// Finds the longest prefix that still fits with an ellipsis.
    fn truncate(&mut self, spans: &[ShapedSpan], width: Option<f64>, max_lines: usize) -> Layout<usize> {
        let total: usize = spans.iter().map(|s| s.text.len()).sum();
        let prefix = |end: usize| {
            let mut out = Vec::new();
            let mut start = 0;
            for s in spans {
                let mut cut = end.saturating_sub(start).min(s.text.len());
                while !s.text.is_char_boundary(cut) {
                    cut -= 1;
                }
                out.push(ShapedSpan { text: s.text[..cut].to_string(), font: s.font });
                start += s.text.len();
                if end <= start {
                    break;
                }
            }
            if let Some(last) = out.last_mut() {
                last.text.truncate(last.text.trim_end().len());
                last.text.push('…');
            }
            out
        };
        let (mut lo, mut hi) = (0, total);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if self.break_lines(&prefix(mid), width).len() <= max_lines { lo = mid } else { hi = mid }
        }
        self.break_lines(&prefix(lo), width)
    }
}

fn finish(layout: Layout<usize>, width: Option<f64>, align: TextAlignment) -> TextLayout {
    let content = layout.width() as f64;
    // Rounded up so that proposing the reported width back never rewraps.
    let w = (content * 8.0).ceil() / 8.0;
    let w = width.map_or(w, |max| w.min(max.max(content)));
    let mut runs = Vec::new();
    let mut lines = Vec::with_capacity(layout.len());
    for line in layout.lines() {
        let slack = w - (line.metrics().advance - line.metrics().hanging_advance) as f64;
        let shift = match align {
            TextAlignment::Leading => 0.0,
            TextAlignment::Center => slack / 2.0,
            TextAlignment::Trailing => slack,
        };
        let range = line.text_range();
        let broken = line.break_reason() != parley::BreakReason::None && !range.is_empty();
        let range = range.start..range.end - usize::from(broken);
        lines.push(Line { bottom: line.metrics().block_max_coord as f64, shift, range });
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else { continue };
            let font = run.run();
            runs.push(Rc::new(GlyphRun {
                font: font.font().clone(),
                size: font.font_size(),
                coords: font.normalized_coords().iter().map(|c| c.to_bits()).collect(),
                skew: font.synthesis().skew().unwrap_or(0.0),
                glyphs: run.positioned_glyphs().map(|g| Glyph { id: g.id, x: g.x + shift as f32, y: g.y }).collect(),
                span: run.style().brush,
                baseline: (run.offset() as f64 + shift, run.baseline() as f64, run.advance() as f64),
            }));
        }
    }
    TextLayout { size: Size::new(w, layout.height() as f64), first_baseline: layout.first_baseline().unwrap_or(0.0) as f64, runs, layout, lines }
}
