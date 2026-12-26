//! Shaping and line layout. Inter is bundled so text measures and looks the
//! same on every platform. The system's fonts are for scripts and emoji Inter
//! does not cover, and for the designs and widths it does not have.

use crate::element::{Id, IdMap};
use crate::geometry::{Point, Rect, Size, Vec2};
use crate::style::{Font, FontDesign, FontWidth, TextAlignment, TruncationMode};
use parley::fontique::{Blob, FontInfoOverride, GenericFamily};
use parley::style::{BaselineShift, FontFamily, FontFamilyName, FontFeatures, FontStyle, FontVariations, LineHeight, VerticalAlign};
use parley::{FontContext, FontData, InlineBox, Layout, LayoutContext, PositionedLayoutItem, StyleProperty};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, MetadataProvider};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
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
    /// The top and the bottom of its line.
    pub line: (f64, f64),
    gaps: OnceCell<Vec<(f64, f64)>>,
}
impl GlyphRun {
    /// The line under these glyphs: its top, and how thick it is.
    pub(crate) fn underline(&self) -> (f64, f64) {
        let size = f64::from(self.size);
        (self.baseline.1 + size * 0.12, (size / 17.0).max(1.0))
    }
    /// Where glyphs reach through that line, which makes room for them.
    pub(crate) fn gaps(&self) -> &[(f64, f64)] {
        self.gaps.get_or_init(|| self.find_gaps().unwrap_or_default())
    }
    /// One of the glyphs by itself.
    pub(crate) fn letter(&self, index: usize) -> GlyphRun {
        GlyphRun { glyphs: vec![self.glyphs[index]], gaps: OnceCell::new(), ..self.clone() }
    }
    fn find_gaps(&self) -> Option<Vec<(f64, f64)>> {
        let font = FontRef::from_index(self.font.data.data(), self.font.index).ok()?;
        let coords: Vec<_> = self.coords.iter().map(|c| skrifa::raw::types::F2Dot14::from_bits(*c)).collect();
        let (outlines, coords) = (font.outline_glyphs(), skrifa::instance::LocationRef::new(&coords));
        let (top, thickness) = self.underline();
        let mut gaps = Vec::new();
        for g in &self.glyphs {
            let Some(outline) = outlines.get(skrifa::GlyphId::new(g.id)) else { continue };
            let from = top - f64::from(g.y);
            // Outlines count from the bottom.
            let mut band = Band { rows: (-from - thickness, -from), found: None, start: (0.0, 0.0), at: (0.0, 0.0) };
            let settings = skrifa::outline::DrawSettings::unhinted(skrifa::instance::Size::new(self.size), coords);
            if outline.draw(settings, &mut band).is_ok()
                && let Some((a, b)) = band.found
            {
                let x = f64::from(g.x);
                gaps.push((x + a - thickness, x + b + thickness));
            }
        }
        Some(gaps)
    }
}
/// Finds how far an outline reaches to both sides between two heights.
struct Band {
    rows: (f64, f64),
    found: Option<(f64, f64)>,
    start: (f64, f64),
    at: (f64, f64),
}
impl Band {
    fn line(&mut self, to: (f64, f64)) {
        let from = std::mem::replace(&mut self.at, to);
        let (low, high) = if from.1 < to.1 { (from, to) } else { (to, from) };
        if high.1 <= self.rows.0 || low.1 >= self.rows.1 {
            return;
        }
        let x = |y: f64| if high.1 - low.1 < 1e-6 { low.0 } else { low.0 + (high.0 - low.0) * (y - low.1) / (high.1 - low.1) };
        let (a, b) = (x(low.1.max(self.rows.0)), x(high.1.min(self.rows.1)));
        let (left, right) = self.found.unwrap_or((f64::INFINITY, f64::NEG_INFINITY));
        self.found = Some((left.min(a).min(b), right.max(a).max(b)));
    }
    fn curve(&mut self, at: impl Fn(f64) -> (f64, f64)) {
        (1..=8).for_each(|i| self.line(at(f64::from(i) / 8.0)));
    }
}
impl skrifa::outline::OutlinePen for Band {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = (x.into(), y.into());
        self.start = self.at;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.line((x.into(), y.into()));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (a, b, c) = (self.at, (f64::from(cx), f64::from(cy)), (f64::from(x), f64::from(y)));
        let mix = |t: f64, a: f64, b: f64, c: f64| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * b + t * t * c;
        self.curve(|t| (mix(t, a.0, b.0, c.0), mix(t, a.1, b.1, c.1)));
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let (p, a, b, q) = (self.at, (f64::from(ax), f64::from(ay)), (f64::from(bx), f64::from(by)), (f64::from(x), f64::from(y)));
        let mix = |t: f64, p: f64, a: f64, b: f64, q: f64| {
            let s = 1.0 - t;
            s * s * s * p + 3.0 * s * s * t * a + 3.0 * s * t * t * b + t * t * t * q
        };
        self.curve(|t| (mix(t, p.0, a.0, b.0, q.0), mix(t, p.1, a.1, b.1, q.1)));
    }
    fn close(&mut self) {
        self.line(self.start);
    }
}

pub struct TextLayout {
    pub size: Size,
    pub runs: Vec<Rc<GlyphRun>>,
    /// Pictures among the words, by their span.
    pub(crate) pictures: Vec<(usize, Rect)>,
    pub first_baseline: f64,
    pub last_baseline: f64,
    layout: Layout<usize>,
    lines: Vec<Line>,
    /// How much higher everything is here than in `layout`, which has half of the
    /// space between lines above the first one too.
    raised: f64,
    /// Whether some of the text was left out.
    pub(crate) is_cut: bool,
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
        let (y0, y1) = (g.y0 - self.raised, g.y1 - self.raised);
        let x = g.x0 + self.shift_at(y0);
        Rect::new(x, y0, x, y1)
    }
    /// The byte index nearest to a point.
    pub(crate) fn index_at(&self, p: Point) -> usize {
        let y = p.y.clamp(0.0, (self.size.height - 1.0).max(0.0));
        parley::Cursor::from_point(&self.layout, (p.x - self.shift_at(y)) as f32, (y + self.raised) as f32).index()
    }
    /// The areas that a range of bytes covers, one or more for each line.
    pub(crate) fn areas(&self, range: Range<usize>) -> Vec<Rect> {
        let cursor = |i| parley::Cursor::from_byte_index(&self.layout, i, parley::Affinity::Downstream);
        let areas = parley::Selection::new(cursor(range.start), cursor(range.end)).geometry(&self.layout);
        let place = |(r, line): (_, usize)| {
            let r: parley::BoundingBox = r;
            Rect::new(r.x0, r.y0, r.x1, r.y1) + Vec2::new(self.lines.get(line).map_or(0.0, |l| l.shift), -self.raised)
        };
        areas.into_iter().map(place).collect()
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

/// A piece of text in one font, or a picture among the words.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ShapedSpan {
    pub text: String,
    pub font: Font,
    /// Added after every character.
    pub spacing: f64,
    /// Whether letters may be joined, such as f and i.
    pub ligatures: bool,
    /// How far it is above the baseline.
    pub raise: f64,
    /// The size of a picture, and how far its baseline is from its top. The text
    /// is then [`PICTURE`].
    pub picture: Option<(Size, f64)>,
}
pub(crate) const PICTURE: &str = "\u{FFFC}";
impl ShapedSpan {
    pub fn new(text: String, font: Font) -> Self {
        ShapedSpan { text, font, spacing: 0.0, ligatures: true, raise: 0.0, picture: None }
    }
    /// The same drawn larger or smaller.
    pub fn resized(&self, factor: f64) -> Self {
        ShapedSpan {
            text: self.text.clone(),
            font: self.font.resized(factor),
            spacing: self.spacing * factor,
            ligatures: self.ligatures,
            raise: self.raise * factor,
            picture: self.picture.map(|(size, baseline)| (size * factor, baseline * factor)),
        }
    }
}
/// How a text is laid out, apart from its pieces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Paragraph {
    pub align: TextAlignment,
    pub max_lines: usize,
    pub truncation: TruncationMode,
    /// Added between lines.
    pub line_spacing: f64,
}
impl Paragraph {
    pub fn new(max_lines: usize, align: TextAlignment) -> Self {
        Paragraph { align, max_lines, truncation: TruncationMode::Tail, line_spacing: 0.0 }
    }
}

/// What a layout was made from.
struct Key {
    spans: Vec<ShapedSpan>,
    width: Option<f64>,
    paragraph: Paragraph,
}
fn fingerprint(spans: &[ShapedSpan], width: Option<f64>, paragraph: &Paragraph) -> Id {
    let mut h = DefaultHasher::new();
    for s in spans {
        s.text.hash(&mut h);
        s.font.size.to_bits().hash(&mut h);
        s.font.weight.hash(&mut h);
    }
    width.map(f64::to_bits).hash(&mut h);
    paragraph.max_lines.hash(&mut h);
    Id(h.finish())
}

pub struct TextSystem {
    fonts: FontContext,
    cx: LayoutContext<usize>,
    /// By fingerprint. Texts with the same one take turns.
    cache: IdMap<(Key, Rc<TextLayout>)>,
    /// Families by the full names of their fonts, which Swift code uses, with the
    /// weight and the style of the font.
    full_names: HashMap<String, (String, u16, bool)>,
    /// Whether the system's monospaced letters were looked for.
    has_mono: bool,
}
/// The system's monospaced letters, once `find_mono` has put them in order.
const MONO: &str = "RustUI Mono";

/// A font file from an app's `resources/fonts`, known before the app starts.
#[doc(hidden)]
pub struct BundledFont(pub &'static [u8]);
inventory::collect!(BundledFont);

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
        let mut system = TextSystem { fonts, cx: LayoutContext::new(), cache: IdMap::default(), full_names: HashMap::new(), has_mono: false };
        inventory::iter::<BundledFont>.into_iter().for_each(|f| system.register(Blob::new(Arc::new(f.0))));
        system
    }
}

impl TextSystem {
    /// Adds a font file; its families become available by name.
    pub fn register_font(&mut self, data: Vec<u8>) {
        self.register(Blob::new(Arc::new(data)));
        self.cache.clear();
    }
    pub(crate) fn forget(&mut self) {
        self.cache = IdMap::default();
    }
    fn register(&mut self, data: Blob<u8>) {
        for (id, fonts) in self.fonts.collection.register_fonts(data.clone(), None) {
            let Some(family) = self.fonts.collection.family_name(id).map(String::from) else { continue };
            for font in fonts {
                let Ok(file) = FontRef::from_index(data.data(), font.index()) else { continue };
                let names = [skrifa::string::StringId::POSTSCRIPT_NAME, skrifa::string::StringId::FULL_NAME];
                for name in names.into_iter().filter_map(|n| file.localized_strings(n).english_or_first()) {
                    let own = (family.clone(), font.weight().value() as u16, font.style() != FontStyle::Normal);
                    self.full_names.insert(name.to_string(), own);
                }
            }
        }
    }

    pub(crate) fn layout(&mut self, spans: &[ShapedSpan], width: Option<f64>, paragraph: &Paragraph) -> Rc<TextLayout> {
        let width = width.filter(|w| w.is_finite());
        // Asked for every text on screen and every frame, so nothing is copied.
        let id = fingerprint(spans, width, paragraph);
        if let Some((key, hit)) = self.cache.get(&id)
            && key.spans == spans
            && (key.width, &key.paragraph) == (width, paragraph)
        {
            return hit.clone();
        }
        if self.cache.len() > 4096 {
            self.cache.clear();
        }
        let result = Rc::new(self.shape(spans, width, paragraph));
        self.cache.insert(id, (Key { spans: spans.to_vec(), width, paragraph: *paragraph }, result.clone()));
        result
    }

    /// The height of a line in this font.
    pub(crate) fn line_height(&mut self, font: Font) -> f64 {
        if font.lines.height > 0.0 {
            return font.lines.height;
        }
        self.layout(&[ShapedSpan::new("x".into(), font)], None, &Paragraph::new(1, TextAlignment::Leading)).size.height
    }
    /// How far the letters of this font stand below the top of their line.
    pub(crate) fn baseline(&mut self, font: Font) -> f64 {
        self.layout(&[ShapedSpan::new("x".into(), font)], None, &Paragraph::new(1, TextAlignment::Leading)).first_baseline
    }
    /// The height of one line, and what every other line adds to it.
    pub(crate) fn line_steps(&mut self, font: Font, spacing: f64) -> (f64, f64) {
        let height = self.line_height(font);
        (height, font.lines.pitch.max(height * f64::from(font.lines.height == 0.0)).max(height + spacing))
    }
    /// The largest number of lines that fit `height`, at least one.
    pub(crate) fn lines_fitting(&mut self, spans: &[ShapedSpan], height: f64, spacing: f64) -> usize {
        let steps = spans.iter().map(|s| self.line_steps(s.font, spacing));
        let (first, more) = steps.fold((1.0, 1.0), |a, b| (f64::max(a.0, b.0), f64::max(a.1, b.1)));
        1 + ((height - first) / more + 0.01).floor().max(0.0) as usize
    }

    fn shape(&mut self, spans: &[ShapedSpan], width: Option<f64>, p: &Paragraph) -> TextLayout {
        let all: Vec<(usize, ShapedSpan)> = spans.iter().cloned().enumerate().collect();
        let mut layout = self.break_lines(&all, width, p);
        let is_cut = layout.len() > p.max_lines;
        if is_cut {
            layout = self.truncate(spans, &layout, width, p);
        }
        finish(layout, spans, width, p, is_cut)
    }

    /// Apple's italic file does not say that it is one, only that it leans, and
    /// would be mixed up with the upright one.
    fn find_mono(&mut self) {
        if std::mem::replace(&mut self.has_mono, true) {
            return;
        }
        let fonts = &mut self.fonts.collection;
        let Some(family) = [".SF UI Mono", ".SF NS Mono"].into_iter().find_map(|n| fonts.family_by_name(n)) else { return };
        for data in family.fonts().iter().filter_map(|f| f.load(None)) {
            let leans = FontRef::new(data.data()).and_then(|f| f.post()).is_ok_and(|p| p.italic_angle().to_f64() != 0.0);
            let style = Some(if leans { FontStyle::Italic } else { FontStyle::Normal });
            fonts.register_fonts(data, Some(FontInfoOverride { family_name: Some(MONO), style, ..Default::default() }));
        }
    }

    /// The families to look for the letters of a font in, best first.
    fn families(&mut self, font: &Font) -> (Vec<FontFamilyName<'static>>, Option<(u16, bool)>) {
        let named = |names: &[&'static str]| names.iter().map(|n| FontFamilyName::named(n)).collect::<Vec<_>>();
        let mut own = None;
        let mut families = match (font.name, font.design) {
            (Some(name), _) => match self.full_names.get(name) {
                Some((family, weight, italic)) => {
                    own = Some((*weight, *italic));
                    vec![FontFamilyName::Named(family.clone().into())]
                }
                None => named(&[name]),
            },
            (None, FontDesign::Serif) => [named(&[".New York", "New York", "Noto Serif"]), vec![GenericFamily::Serif.into()]].concat(),
            (None, FontDesign::Rounded) => named(&[".SF UI Rounded", ".SF NS Rounded"]),
            (None, FontDesign::Monospaced) => {
                self.find_mono();
                [named(&[MONO, "Menlo", "Roboto Mono", "Droid Sans Mono"]), vec![GenericFamily::Monospace.into()]].concat()
            }
            (None, FontDesign::Default) if font.width != FontWidth::STANDARD => vec![GenericFamily::SystemUi.into()],
            (None, FontDesign::Default) => Vec::new(),
        };
        families.push(FontFamilyName::named("Inter"));
        (families, own)
    }

    /// Lays out spans, which keep their number when some are left out.
    fn break_lines(&mut self, spans: &[(usize, ShapedSpan)], width: Option<f64>, p: &Paragraph) -> Layout<usize> {
        let text: String = spans.iter().map(|s| s.1.text.as_str()).collect();
        let families: Vec<_> = spans.iter().map(|s| self.families(&s.1.font)).collect();
        let line = |f: &Font| match f.lines {
            // What the app adds is not added to what is there anyway.
            l if l.height > 0.0 => LineHeight::Absolute(l.pitch.max(l.height + p.line_spacing) as f32),
            _ => LineHeight::FontSizeRelative(0.0),
        };
        // Without lines of their own, custom fonts have to be asked first.
        let lines: Vec<LineHeight> = spans
            .iter()
            .map(|(_, s)| match line(&s.font) {
                LineHeight::FontSizeRelative(_) if p.line_spacing != 0.0 => LineHeight::Absolute((self.line_height(s.font) + p.line_spacing) as f32),
                LineHeight::FontSizeRelative(_) => LineHeight::MetricsRelative(1.0),
                own => own,
            })
            .collect();
        let mut b = self.cx.ranged_builder(&mut self.fonts, &text, 1.0, false);
        b.push_default(StyleProperty::FontFamily(FontFamily::Single(FontFamilyName::named("Inter"))));
        b.push_default(StyleProperty::OverflowWrap(parley::OverflowWrap::Anywhere));
        // The defaults are the least that a line takes.
        if let Some(least) = spans.iter().zip(&lines).min_by(|a, b| a.0.1.font.size.total_cmp(&b.0.1.font.size)) {
            b.push_default(StyleProperty::FontSize(least.0.1.font.size as f32));
            b.push_default(StyleProperty::LineHeight(*least.1));
        }
        let mut start = 0;
        for (((i, s), (families, own)), line) in spans.iter().zip(&families).zip(lines) {
            let range = start..start + s.text.len();
            start = range.end;
            let push = |b: &mut parley::RangedBuilder<'_, usize>, p| {
                if spans.len() == 1 { b.push_default(p) } else { b.push(p, range.clone()) }
            };
            push(&mut b, StyleProperty::Brush(*i));
            if families.len() > 1 {
                push(&mut b, StyleProperty::FontFamily(FontFamily::List(families.clone().into())));
                push(&mut b, StyleProperty::FontWidth(parley::FontWidth::from_percentage(f32::from(s.font.width.0))));
                // Letters drawn for this size, where a font has several.
                push(&mut b, StyleProperty::FontVariations(FontVariations::Source(format!("\"opsz\" {}", s.font.size).into())));
            }
            push(&mut b, StyleProperty::FontSize(s.font.size as f32));
            push(&mut b, StyleProperty::LineHeight(line));
            // A font asked for by its full name has a weight already.
            let weight = own.filter(|_| s.font.weight == crate::style::FontWeight::REGULAR).map_or(s.font.weight.0, |o| o.0);
            push(&mut b, StyleProperty::FontWeight(parley::FontWeight::new(weight as f32)));
            if s.font.italic || own.is_some_and(|o| o.1) {
                push(&mut b, StyleProperty::FontStyle(FontStyle::Italic));
            }
            let features = [(s.font.monospaced_digit, "\"tnum\" 1"), (!s.ligatures, "\"liga\" 0, \"clig\" 0")];
            let features: Vec<&str> = features.into_iter().filter(|f| f.0).map(|f| f.1).collect();
            if !features.is_empty() {
                push(&mut b, StyleProperty::FontFeatures(FontFeatures::Source(features.join(", ").into())));
            }
            if s.spacing != 0.0 {
                push(&mut b, StyleProperty::LetterSpacing(s.spacing as f32));
            }
            let up = VerticalAlign::new(Default::default(), BaselineShift::Length(s.raise as f32));
            if s.raise != 0.0 {
                b.push(StyleProperty::VerticalAlign(up), range.clone());
            }
            if let Some((size, baseline)) = s.picture {
                let (width, height, baseline) = ((size.width + s.spacing) as f32, size.height as f32, Some(baseline as f32));
                b.push_inline_box(InlineBox { id: *i as u64, index: range.start, width, height, baseline, vertical_align: up });
            }
        }
        let mut layout = b.build(&text);
        layout.break_all_lines(width.map(|w| w as f32 + 0.05));
        layout
    }

    /// Finds the most of the text that still fits with an ellipsis.
    fn truncate(&mut self, spans: &[ShapedSpan], full: &Layout<usize>, width: Option<f64>, p: &Paragraph) -> Layout<usize> {
        let text: String = spans.iter().map(|s| s.text.as_str()).collect();
        // The dots go in the last line; what is on those above stays.
        let kept = p.max_lines.checked_sub(2).and_then(|i| full.get(i)).map_or(0, |l| l.text_range().end);
        let boundary = |mut i: usize| {
            while !text.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        // What is left before and after the dots when `n` bytes are.
        let split = |n: usize| match p.truncation {
            TruncationMode::Tail => (boundary(n), text.len()),
            TruncationMode::Head => (kept, boundary(text.len() - n.min(text.len() - kept))),
            TruncationMode::Middle => {
                let end = text.len() - n / 2;
                (boundary((kept + n.div_ceil(2)).min(end)), boundary(end))
            }
        };
        let pieces = |n: usize| {
            let (before, after) = split(n);
            let mut out: Vec<(usize, ShapedSpan)> = Vec::new();
            let mut start = 0;
            let mut dotted = false;
            for (i, s) in spans.iter().enumerate() {
                let end = start + s.text.len();
                let part = |from: usize, to: usize| &s.text[from.clamp(start, end) - start..to.clamp(start, end) - start];
                let (head, tail) = (part(start, before), part(after, end));
                let mut own = s.clone();
                own.text = head.to_string();
                // The dots look like what they follow.
                let dots = !dotted && before <= end;
                if dots {
                    dotted = true;
                    own.text.truncate(own.text.trim_end_matches(|c: char| c.is_whitespace() && (c != '\n' || before > kept)).len());
                    if own.picture.is_some() && !own.text.is_empty() {
                        out.push((i, own.clone()));
                    }
                    if own.picture.take().is_some() {
                        own.text.clear();
                    }
                    own.text.push('…');
                    own.text.push_str(if s.picture.is_none() { tail } else { "" });
                } else {
                    own.text.push_str(tail);
                }
                if !own.text.is_empty() {
                    out.push((i, own));
                }
                if s.picture.is_some() && dots && !tail.is_empty() {
                    out.push((i, s.clone()));
                }
                start = end;
            }
            out
        };
        let (mut lo, mut hi) = (0, text.len());
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if self.break_lines(&pieces(mid), width, p).len() <= p.max_lines { lo = mid } else { hi = mid }
        }
        self.break_lines(&pieces(lo), width, p)
    }
}

/// How far above the baseline of a line its text starts, and how far below it ends,
/// if the font does not decide that itself.
fn reach(line: &parley::Line<'_, usize>, spans: &[ShapedSpan]) -> Option<(f64, f64)> {
    let on_line = line.items().map(|item| match item {
        PositionedLayoutItem::GlyphRun(run) => run.style().brush,
        PositionedLayoutItem::InlineBox(b) => b.id as usize,
    });
    let on_line: Vec<&ShapedSpan> = on_line.filter_map(|i| spans.get(i)).collect();
    let on_line = if on_line.is_empty() { spans.iter().take(1).collect() } else { on_line };
    let tallest = on_line.iter().map(|s| s.font.lines).max_by(|a, b| a.height.total_cmp(&b.height)).filter(|l| l.height > 0.0)?;
    let (mut above, mut below) = (tallest.base, tallest.height - tallest.base);
    for s in on_line {
        let (up, down) = s.picture.map_or((s.font.lines.base, s.font.lines.height - s.font.lines.base), |(size, base)| (base, size.height - base));
        above = above.max(up + s.raise);
        below = below.max(down - s.raise);
    }
    Some((above, below))
}

fn finish(layout: Layout<usize>, spans: &[ShapedSpan], width: Option<f64>, p: &Paragraph, is_cut: bool) -> TextLayout {
    let content = layout.width() as f64;
    let (first, last) = (layout.lines().next(), layout.lines().last());
    let ends = first.zip(last).and_then(|(a, b)| {
        let (above, below) = (reach(&a, spans)?.0, reach(&b, spans)?.1);
        let [a, b] = [a, b].map(|l| f64::from(l.metrics().baseline));
        Some((a - above, above + below + (b - a)))
    });
    // How much further down everything is in `layout`, and how high the text is.
    let (raised, height) = ends.unwrap_or((p.line_spacing / 2.0, layout.height() as f64 - p.line_spacing));
    // Rounded up so that proposing the reported width back never rewraps.
    let w = (content * 8.0).ceil() / 8.0;
    let w = width.map_or(w, |max| w.min(max.max(content)));
    let (mut runs, mut pictures) = (Vec::new(), Vec::new());
    let mut lines: Vec<Line> = Vec::with_capacity(layout.len());
    for line in layout.lines() {
        let slack = w - (line.metrics().advance - line.metrics().hanging_advance) as f64;
        let shift = match p.align {
            TextAlignment::Leading => 0.0,
            TextAlignment::Center => slack / 2.0,
            TextAlignment::Trailing => slack,
        };
        let range = line.text_range();
        let broken = line.break_reason() != parley::BreakReason::None && !range.is_empty();
        let range = range.start..range.end - usize::from(broken);
        let bottom = line.metrics().block_max_coord as f64 - raised;
        let edges = (lines.last().map_or(0.0, |l| l.bottom), bottom.min(height));
        lines.push(Line { bottom, shift, range });
        for item in line.items() {
            let run = match item {
                PositionedLayoutItem::GlyphRun(run) => run,
                PositionedLayoutItem::InlineBox(b) => {
                    let at = Point::new(b.x as f64 + shift, b.y as f64 - raised);
                    pictures.push((b.id as usize, Rect::from_origin_size(at, (b.width as f64, b.height as f64))));
                    continue;
                }
            };
            let font = run.run();
            runs.push(Rc::new(GlyphRun {
                font: font.font().clone(),
                size: font.font_size(),
                coords: font.normalized_coords().iter().map(|c| c.to_bits()).collect(),
                skew: font.synthesis().skew().unwrap_or(0.0),
                glyphs: run.positioned_glyphs().map(|g| Glyph { id: g.id, x: g.x + shift as f32, y: g.y - raised as f32 }).collect(),
                span: run.style().brush,
                baseline: (run.offset() as f64 + shift, run.baseline() as f64 - raised, run.advance() as f64),
                line: edges,
                gaps: OnceCell::new(),
            }));
        }
    }
    let size = Size::new(w, height);
    let (first_baseline, last_baseline) = (layout.first_baseline().unwrap_or(0.0) as f64 - raised, layout.last_baseline().unwrap_or(0.0) as f64 - raised);
    TextLayout { size, runs, pictures, first_baseline, last_baseline, layout, lines, raised, is_cut }
}
