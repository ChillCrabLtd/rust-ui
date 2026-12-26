//! Text whose parts look different, and the Markdown it can be written in.

use crate::style::{Color, Font, FontDesign, FontWeight, FontWidth};
use crate::views::Fill;
use std::ops::{Bound, Range, RangeBounds};
use std::rc::Rc;

/// How a line under or through text is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinePattern {
    #[default]
    Solid,
    Dot,
    Dash,
    DashDot,
    DashDotDot,
}
impl LinePattern {
    pub const SOLID: Self = Self::Solid;
    pub const DOT: Self = Self::Dot;
    pub const DASH: Self = Self::Dash;
    pub const DASH_DOT: Self = Self::DashDot;
    pub const DASH_DOT_DOT: Self = Self::DashDotDot;
    /// Lengths that are drawn and left out in turn, for a line this thick.
    pub(crate) fn lengths(self, thickness: f64) -> Vec<f64> {
        let lengths: &[f64] = match self {
            Self::Solid => &[],
            Self::Dot => &[3.0, 3.0],
            Self::Dash => &[10.0, 5.0],
            Self::DashDot => &[10.0, 3.0, 3.0, 3.0],
            Self::DashDotDot => &[10.0, 3.0, 3.0, 3.0, 3.0, 3.0],
        };
        lengths.iter().map(|l| l * thickness).collect()
    }
}
/// A line under or through text. Without a colour it has that of the text.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineStyle {
    /// Solid, dotted or dashed.
    pub pattern: LinePattern,
    /// That of the text if there is none.
    pub color: Option<Color>,
}
/// A line under or through text: `LineStyle(pattern: .dot, color: .red)`.
#[allow(non_snake_case)]
pub fn LineStyle(pattern: LinePattern, color: impl Into<Option<Color>>) -> LineStyle {
    LineStyle { pattern, color: color.into() }
}
impl LineStyle {
    pub const SINGLE: Self = LineStyle { pattern: LinePattern::Solid, color: None };
}

/// How a part of a text looks and where it leads. What is `None` is as the view
/// says that shows the text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttributeContainer {
    /// The font.
    pub font: Option<Font>,
    /// How bold it is.
    pub font_weight: Option<FontWeight>,
    /// Whether it is slanted.
    pub italic: Option<bool>,
    /// Such as with serifs.
    pub font_design: Option<FontDesign>,
    /// Narrow or wide letters.
    pub font_width: Option<FontWidth>,
    /// Whether all digits are as wide.
    pub monospaced_digit: Option<bool>,
    /// The colour of the text.
    pub foreground_color: Option<Color>,
    /// A gradient across the text, which goes before the colour.
    pub foreground_gradient: Option<Rc<Fill>>,
    /// The colour behind the text.
    pub background_color: Option<Color>,
    /// `Some(None)` takes away the line of the view around it.
    pub underline_style: Option<Option<LineStyle>>,
    /// A line through the text. `Some(None)` is no line, whatever is around it.
    pub strikethrough_style: Option<Option<LineStyle>>,
    /// Space added after every character.
    pub kerning: Option<f64>,
    /// The same, and keeps letters apart that would be joined, such as f and i.
    pub tracking: Option<f64>,
    /// How far it is raised, in points.
    pub baseline_offset: Option<f64>,
    /// Opened with the `OpenUrlAction` of the environment.
    pub link: Option<Rc<str>>,
}
impl AttributeContainer {
    /// Without any attributes.
    pub fn new() -> Self {
        Self::default()
    }
    /// Fills in what these attributes leave open.
    pub(crate) fn or(self, outer: &AttributeContainer) -> Self {
        AttributeContainer {
            font: self.font.or(outer.font),
            font_weight: self.font_weight.or(outer.font_weight),
            italic: self.italic.or(outer.italic),
            font_design: self.font_design.or(outer.font_design),
            font_width: self.font_width.or(outer.font_width),
            monospaced_digit: self.monospaced_digit.or(outer.monospaced_digit),
            foreground_color: self.foreground_color.or(outer.foreground_color),
            // One of the two is what this part asked for.
            foreground_gradient: self.foreground_gradient.or_else(|| outer.foreground_gradient.clone().filter(|_| self.foreground_color.is_none())),
            background_color: self.background_color.or(outer.background_color),
            underline_style: self.underline_style.or(outer.underline_style),
            strikethrough_style: self.strikethrough_style.or(outer.strikethrough_style),
            kerning: self.kerning.or(outer.kerning),
            tracking: self.tracking.or(outer.tracking),
            baseline_offset: self.baseline_offset.or(outer.baseline_offset),
            link: self.link.or_else(|| outer.link.clone()),
        }
    }
    /// The font of this part, where the view has `base`.
    pub(crate) fn font_over(&self, base: Font) -> Font {
        let mut font = self.font.unwrap_or(base);
        font.weight = self.font_weight.unwrap_or(font.weight);
        font.italic = self.italic.unwrap_or(font.italic);
        font.design = self.font_design.unwrap_or(font.design);
        font.width = self.font_width.unwrap_or(font.width);
        font.monospaced_digit |= self.monospaced_digit == Some(true);
        font
    }
}

/// Text in which parts have attributes, like SwiftUI's.
///
/// ```ignore
/// let mut text = AttributedString("Two cups of tea");
/// if let Some(range) = text.range_of("tea") {
///     text.update(range, |a| a.foreground_color = Some(Color::GREEN));
/// }
/// Text(text)
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttributedString {
    text: String,
    /// Where each part ends, and how it looks.
    runs: Vec<(usize, AttributeContainer)>,
}
/// Text in one piece, without attributes.
#[allow(non_snake_case)]
pub fn AttributedString(text: impl Into<String>) -> AttributedString {
    let mut out = AttributedString::default();
    out.push(&text.into(), AttributeContainer::default());
    out
}
impl AttributedString {
    /// Reads emphasis, code, strikethrough and links. As in translated text,
    /// headings and lists are left as they are written.
    pub fn markdown(source: &str) -> Self {
        parse(source)
    }
    /// The characters alone.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Adds text to the end.
    pub fn push(&mut self, text: &str, attributes: AttributeContainer) {
        self.text.push_str(text);
        match self.runs.last_mut() {
            _ if text.is_empty() => {}
            Some(last) if last.1 == attributes => last.0 = self.text.len(),
            _ => self.runs.push((self.text.len(), attributes)),
        }
    }
    /// The parts in order, with how each looks.
    pub fn runs(&self) -> impl Iterator<Item = (Range<usize>, &AttributeContainer)> {
        let starts = std::iter::once(0).chain(self.runs.iter().map(|r| r.0));
        starts.zip(&self.runs).map(|(start, (end, attributes))| (start..*end, attributes))
    }
    /// The bytes of the first place that says `part`.
    pub fn range_of(&self, part: &str) -> Option<Range<usize>> {
        self.text.find(part).map(|at| at..at + part.len())
    }
    /// Changes the attributes of a range of bytes, or of everything with `..`.
    ///
    /// # Panics
    /// If the range begins or ends inside a character.
    pub fn update(&mut self, range: impl RangeBounds<usize>, change: impl Fn(&mut AttributeContainer)) {
        let start = match range.start_bound() {
            Bound::Included(i) => *i,
            Bound::Excluded(i) => i + 1,
            Bound::Unbounded => 0,
        };
        let end = match range.end_bound() {
            Bound::Included(i) => i + 1,
            Bound::Excluded(i) => *i,
            Bound::Unbounded => self.text.len(),
        };
        let mut new = AttributedString::default();
        for (run, attributes) in self.runs() {
            let cut = |i: usize| i.clamp(run.start, run.end);
            let mut changed = attributes.clone();
            change(&mut changed);
            new.push(&self.text[run.start..cut(start)], attributes.clone());
            new.push(&self.text[cut(start)..cut(end.max(start))], changed);
            new.push(&self.text[cut(end.max(start))..run.end], attributes.clone());
        }
        *self = new;
    }
}
impl std::ops::AddAssign for AttributedString {
    fn add_assign(&mut self, other: AttributedString) {
        for (range, attributes) in other.runs() {
            self.push(&other.text[range], attributes.clone());
        }
    }
}
impl std::ops::Add for AttributedString {
    type Output = AttributedString;
    fn add(mut self, other: AttributedString) -> AttributedString {
        self += other;
        self
    }
}

// Markdown

/// Whether text could mean more than it says.
pub(crate) fn may_be_markdown(text: &str) -> bool {
    text.contains(['\\', '*', '_', '~', '`', '[', '<', '&', '@']) || text.contains("://") || text.contains("www.")
}

struct Node {
    kind: Kind,
    attributes: AttributeContainer,
}
enum Kind {
    Text(String),
    /// Characters that may start or end emphasis: which, how many there are and
    /// were, and whether they can start and end it.
    Mark(char, usize, usize, bool, bool),
    /// Where a link may start.
    Bracket {
        image: bool,
    },
}
impl Node {
    fn text(text: impl Into<String>) -> Self {
        Node { kind: Kind::Text(text.into()), attributes: AttributeContainer::default() }
    }
}

/// The rules of CommonMark for what is inside a paragraph.
fn parse(source: &str) -> AttributedString {
    let mut nodes: Vec<Node> = Vec::new();
    let mut plain = String::new();
    let mut at = 0;
    let mut before = None;
    while let Some(c) = source[at..].chars().next() {
        let rest = &source[at..];
        let mut node = None;
        let mut length = c.len_utf8();
        match c {
            '\\' if rest[1..].starts_with(|c: char| c.is_ascii_punctuation()) => {
                plain.push_str(&rest[1..2]);
                length = 2;
            }
            '&' => match entity(rest) {
                Some((meant, l)) => {
                    plain.push(meant);
                    length = l;
                }
                None => plain.push(c),
            },
            '`' => {
                let count = rest.chars().take_while(|c| *c == '`').count();
                length = count;
                match closing_code(&rest[count..], count) {
                    Some(end) => {
                        let code = rest[count..count + end].replace('\n', " ");
                        let padded = code.len() > 2 && code.starts_with(' ') && code.ends_with(' ') && !code.trim().is_empty();
                        let mut code = Node::text(if padded { &code[1..code.len() - 1] } else { &code });
                        code.attributes.font_design = Some(FontDesign::Monospaced);
                        node = Some(code);
                        length = 2 * count + end;
                    }
                    None => plain.push_str(&rest[..count]),
                }
            }
            '*' | '_' | '~' => {
                let count = rest.chars().take_while(|n| *n == c).count();
                length = count;
                let after = rest[count..].chars().next();
                let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
                let mark = |c: Option<char>| c.is_some_and(|c| c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace() && !is_value(c)));
                let left = !space(after) && (!mark(after) || space(before) || mark(before));
                let right = !space(before) && (!mark(before) || space(after) || mark(after));
                let (open, close) = if c == '_' { (left && (!right || mark(before)), right && (!left || mark(after))) } else { (left, right) };
                node = Some(Node { kind: Kind::Mark(c, count, count, open, close), attributes: AttributeContainer::default() });
            }
            '!' if rest[1..].starts_with('[') => {
                node = Some(Node { kind: Kind::Bracket { image: true }, attributes: AttributeContainer::default() });
                length = 2;
            }
            '[' => node = Some(Node { kind: Kind::Bracket { image: false }, attributes: AttributeContainer::default() }),
            ']' => {
                nodes.extend((!plain.is_empty()).then(|| Node::text(std::mem::take(&mut plain))));
                let open = nodes.iter().rposition(|n| matches!(n.kind, Kind::Bracket { .. }));
                match open.zip(destination(&rest[1..])) {
                    Some((open, (address, l))) => {
                        emphasize(&mut nodes, open + 1);
                        if matches!(nodes[open].kind, Kind::Bracket { image: false }) {
                            nodes[open + 1..].iter_mut().for_each(|n| n.attributes.link = Some(address.as_str().into()));
                        }
                        nodes.remove(open);
                        length = 1 + l;
                    }
                    None => plain.push(c),
                }
            }
            _ => match address(rest, before) {
                Some((shown, to, l)) => {
                    let mut link = Node::text(shown);
                    link.attributes.link = Some(to.as_str().into());
                    node = Some(link);
                    length = l;
                }
                None => plain.push(c),
            },
        }
        if let Some(node) = node {
            nodes.extend((!plain.is_empty()).then(|| Node::text(std::mem::take(&mut plain))));
            nodes.push(node);
        }
        before = rest[..length].chars().next_back();
        at += length;
    }
    nodes.push(Node::text(plain));
    emphasize(&mut nodes, 0);
    let mut out = AttributedString::default();
    for n in nodes {
        match n.kind {
            Kind::Text(text) => out.push(&text, n.attributes),
            Kind::Mark(c, count, ..) => out.push(&c.to_string().repeat(count), n.attributes),
            Kind::Bracket { image } => out.push(if image { "![" } else { "[" }, n.attributes),
        }
    }
    out
}

/// Pairs up the marks from `first` on, and applies them to what is between.
fn emphasize(nodes: &mut [Node], first: usize) {
    let mut i = first;
    while i < nodes.len() {
        let Kind::Mark(c, count, were, opens, true) = nodes[i].kind else {
            i += 1;
            continue;
        };
        let fits = |n: &Node| match n.kind {
            Kind::Mark(d, left, all, true, closes) if d == c && left > 0 => {
                // `*a**b*` is one emphasis, not two.
                let odd = (closes || opens) && (all + were) % 3 == 0 && (all % 3 != 0 || were % 3 != 0);
                if c == '~' { left == count && left <= 2 } else { !odd }
            }
            _ => false,
        };
        let open = (first..i).rev().find(|j| fits(&nodes[*j]));
        let (Some(open), true) = (open, count > 0) else {
            i += 1;
            continue;
        };
        let Kind::Mark(_, before, ..) = nodes[open].kind else { return };
        let used = before.min(count).min(2);
        for n in &mut nodes[open + 1..i] {
            match (c, used) {
                ('~', _) => n.attributes.strikethrough_style = Some(Some(LineStyle::SINGLE)),
                (_, 2) => n.attributes.font_weight = Some(FontWeight::BOLD),
                _ => n.attributes.italic = Some(true),
            }
            // Marks in between that found no partner stay as they are written.
            if let Kind::Mark(_, _, _, open, close) = &mut n.kind {
                (*open, *close) = (false, false);
            }
        }
        for k in [open, i] {
            if let Kind::Mark(_, count, ..) = &mut nodes[k].kind {
                *count -= used;
            }
        }
    }
}

/// The length of the code before the marks that end it.
fn closing_code(text: &str, count: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(i) = text[at..].find('`') {
        let start = at + i;
        let length = text[start..].chars().take_while(|c| *c == '`').count();
        if length == count {
            return Some(start);
        }
        at = start + length;
    }
    None
}
fn entity(text: &str) -> Option<(char, usize)> {
    let end = text.find(';').filter(|e| *e <= 9)?;
    let meant = match &text[1..end] {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        n => {
            let number = n.strip_prefix('#')?;
            let code = number.strip_prefix(['x', 'X']).map_or_else(|| number.parse().ok(), |hex| u32::from_str_radix(hex, 16).ok());
            char::from_u32(code?)?
        }
    };
    Some((meant, end + 1))
}
/// `(address "title")` after the words of a link, and its length.
fn destination(text: &str) -> Option<(String, usize)> {
    let inside = text.strip_prefix('(')?;
    let mut depth = 0;
    let end = inside.char_indices().find(|(_, c)| {
        depth += i32::from(*c == '(') - i32::from(*c == ')');
        depth < 0
    })?;
    let words = inside[..end.0].trim();
    let address = words.split_whitespace().next().unwrap_or_default();
    let title = words[address.len()..].trim();
    let quoted = title.is_empty() || (title.len() > 1 && title.starts_with(['"', '\'']) && title.ends_with(['"', '\'']));
    quoted.then(|| (address.trim_start_matches('<').trim_end_matches('>').to_string(), end.0 + 2))
}
/// An address written out in the text: what is shown, where it leads, and how
/// long it is there.
fn address(text: &str, before: Option<char>) -> Option<(String, String, usize)> {
    if let Some(inside) = text.strip_prefix('<') {
        let inside = &inside[..inside.find('>')?];
        if inside.contains(char::is_whitespace) {
            return None;
        }
        let to = match inside {
            a if a.split_once(':').is_some_and(|(s, _)| s.len() > 1 && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))) => a.to_string(),
            a if mail(a) == Some(a.len()) => format!("mailto:{a}"),
            _ => return None,
        };
        return Some((inside.into(), to, inside.len() + 2));
    }
    if before.is_some_and(|c| c.is_alphanumeric() || "/@.-+%".contains(c)) {
        return None;
    }
    let prefix = ["https://", "http://", "www."].into_iter().find(|p| text.get(..p.len()).is_some_and(|t| t.eq_ignore_ascii_case(p)));
    if let Some(prefix) = prefix {
        let mut all = &text[..text.find(|c: char| c.is_whitespace() || "<]".contains(c)).unwrap_or(text.len())];
        // What belongs to the sentence around it.
        loop {
            let unopened = all.ends_with(')') && all.matches(')').count() > all.matches('(').count();
            match all.strip_suffix(['.', ',', ':', ';', '!', '?', '"', '\'', '*', '_', '~', ']']).or(all.strip_suffix(')').filter(|_| unopened)) {
                Some(shorter) => all = shorter,
                None => break,
            }
        }
        let is_name = all.len() > prefix.len() && all[prefix.len()..].starts_with(|c: char| c.is_alphanumeric() || is_value(c));
        let to = if prefix == "www." { format!("http://{all}") } else { all.to_string() };
        return is_name.then(|| (all.into(), to, all.len()));
    }
    let length = text.starts_with(|c: char| c.is_ascii_alphanumeric()).then(|| mail(text)).flatten()?;
    Some((text[..length].into(), format!("mailto:{}", &text[..length]), length))
}
/// The length of a mail address at the start of the text.
fn mail(text: &str) -> Option<usize> {
    let name = text.find(|c: char| !(c.is_ascii_alphanumeric() || "._%+-".contains(c)))?;
    let host = text[name..].strip_prefix('@').filter(|_| name > 0)?;
    let end = host.find(|c: char| !(c.is_ascii_alphanumeric() || ".-".contains(c))).unwrap_or(host.len());
    let host = host[..end].trim_end_matches(['.', '-']);
    let (first, last) = host.rsplit_once('.')?;
    (!first.is_empty() && last.len() > 1 && last.chars().all(|c| c.is_ascii_alphabetic())).then_some(name + 1 + host.len())
}

// Values

/// Stands for a value in a template while it is parsed, followed by a character
/// that says which. What values say is not Markdown.
const VALUE: char = '\u{FDD0}';
const FIRST: u32 = 0xE000;
fn is_value(c: char) -> bool {
    c == VALUE || (FIRST..FIRST + 0x1000).contains(&(c as u32))
}
pub(crate) fn placeholder(index: usize) -> [char; 2] {
    [VALUE, char::from_u32(FIRST + index as u32).unwrap_or(VALUE)]
}
/// Splits text at the places of values: what comes before each, and which it is.
pub(crate) fn split_values(text: &str) -> impl Iterator<Item = (&str, Option<usize>)> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let now = rest?;
        let Some((before, after)) = now.split_once(VALUE) else {
            rest = None;
            return Some((now, None));
        };
        let which = after.chars().next();
        rest = Some(&after[which.map_or(0, char::len_utf8)..]);
        Some((before, which.map(|c| (c as u32 - FIRST) as usize)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every part, with letters for how it looks.
    fn read(source: &str) -> String {
        let text = AttributedString::markdown(source);
        let part = |(range, a): (Range<usize>, &AttributeContainer)| {
            let mut how = String::new();
            how.push_str(if a.font_weight.is_some() { "b" } else { "" });
            how.push_str(if a.italic.is_some() { "i" } else { "" });
            how.push_str(if a.font_design.is_some() { "c" } else { "" });
            how.push_str(if a.strikethrough_style.is_some() { "s" } else { "" });
            how.push_str(&a.link.as_ref().map(|l| format!("→{l}")).unwrap_or_default());
            if how.is_empty() { text.text()[range].to_string() } else { format!("{{{how}|{}}}", &text.text()[range]) }
        };
        text.runs().map(part).collect()
    }

    #[test]
    fn markdown_follows_commonmark() {
        for (source, expected) in [
            ("**Bold**, *it*, ***both***, `co*d*e`, ~~gone~~", "{b|Bold}, {i|it}, {bi|both}, {c|co*d*e}, {s|gone}"),
            ("**a *b* c** __under__ _it_", "{b|a }{bi|b}{b| c} {b|under} {i|it}"),
            // As it looks in SwiftUI on iOS 27.3.
            ("# Title\n- item\n1. \\*no\\* &amp; snake_case_word 2 * 3 * 4", "# Title\n- item\n1. *no* & snake_case_word 2 * 3 * 4"),
            ("*open and **unclosed", "*open and **unclosed"),
            ("*a**b*", "{i|a**b}"),
            ("a*b*c, a_b_c", "a{i|b}c, a_b_c"),
            ("**a * b**", "{b|a * b}"),
            ("``a ` b`` and `open", "{c|a ` b} and `open"),
        ] {
            assert_eq!(read(source), expected, "{source}");
        }
    }

    #[test]
    fn links_lead_somewhere() {
        for (source, expected) in [
            ("a [link](https://a.b/c \"Title\").", "a {→https://a.b/c|link}."),
            ("[**B** x](u) [a](b(c)d)", "{b→u|B}{→u| x} {→b(c)d|a}"),
            ("[no link] [x] (y)", "[no link] [x] (y)"),
            (
                "See https://a.com/x_y_z, (http://b.com) or www.c.com!",
                "See {→https://a.com/x_y_z|https://a.com/x_y_z}, ({→http://b.com|http://b.com}) or {→http://www.c.com|www.c.com}!",
            ),
            ("me@example.com <https://b.com> <a b>", "{→mailto:me@example.com|me@example.com} {→https://b.com|https://b.com} <a b>"),
            ("[https://a.com](b) @name x@y", "{→b|https://a.com} @name x@y"),
            ("![alt](picture.png)", "alt"),
        ] {
            assert_eq!(read(source), expected, "{source}");
        }
    }

    #[test]
    fn attributes_apply_to_a_range() {
        let mut text = AttributedString("One two three");
        text.update(text.range_of("two").unwrap(), |a| a.kerning = Some(2.0));
        text.update(6.., |a| a.italic = Some(true));
        let runs: Vec<_> = text.runs().map(|(r, a)| (&text.text()[r], a.kerning, a.italic)).collect();
        assert_eq!(runs, [("One ", None, None), ("tw", Some(2.0), None), ("o", Some(2.0), Some(true)), (" three", None, Some(true))]);
        assert_eq!((AttributedString("a") + AttributedString("b")).runs().count(), 1);
    }
}
