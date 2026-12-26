//! What stands for texts and icons in views with `.redacted(reason: ..)`.

use super::shapes::solid;
use crate::element::*;
use crate::env::Env;
use crate::geometry::*;
use crate::style::{Color, Font, TextAlignment};
use crate::text::TextSystem;

/// How much of its colour a shape has.
pub(crate) const FAINT: f32 = 0.16;
/// The height of a bar and the radius of its corners, as parts of the font's size
/// and of the height.
const CAPITAL: f64 = 0.705;
const CORNER: f64 = 0.2;

/// All characters are as wide as each other, whatever they are: this many points
/// for a font of this size. As measured on iOS, whose letters are closer to each
/// other at the sizes in the middle.
fn advance(size: f64) -> f64 {
    const PARTS: [(f64, f64); 11] = [
        (11.0, 0.497),
        (12.0, 0.489),
        (13.0, 0.4846),
        (15.0, 0.473),
        (16.0, 0.469),
        (17.0, 0.4645),
        (20.0, 0.467),
        (22.0, 0.477),
        (28.0, 0.5024),
        (34.0, 0.5),
        (50.0, 0.496),
    ];
    let after = PARTS.partition_point(|p| p.0 < size);
    let part = match (after.checked_sub(1).map(|i| PARTS[i]), PARTS.get(after)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (size - a.0) / (b.0 - a.0),
        (Some(only), None) | (None, Some(&only)) => only.1,
        (None, None) => 0.5,
    };
    part * size
}

pub(crate) fn faint(color: [f32; 4]) -> [f32; 4] {
    [color[0], color[1], color[2], color[3] * FAINT]
}
/// A bar for `count` characters, whose letters stand on `baseline`.
pub(crate) fn bar(cx: &mut PaintCx, (x0, x1): (f64, f64), baseline: f64, font: Font, color: [f32; 4]) {
    let height = font.size * CAPITAL;
    let bar = Rect::new(x0, baseline - height, x1, baseline);
    cx.fill(bar.to_rounded_rect(height * CORNER).to_path(0.05), solid(faint(color)));
}
pub(crate) fn length_of(text: &str, font: Font) -> f64 {
    text.chars().count() as f64 * advance(font.size)
}

/// Bars in place of the lines of a text.
pub(crate) struct Bars {
    /// The number of characters, their font and their colour.
    pub pieces: Vec<(usize, Font, [f32; 4])>,
    pub align: TextAlignment,
    pub lines: (usize, usize),
    pub line_spacing: f64,
}
/// Pieces of bars from left to right, by the number of the piece, and how long the
/// line is.
type Line = (Vec<(usize, f64, f64)>, f64);
impl Bars {
    pub fn new(pieces: Vec<(usize, Font, Color)>, env: &Env) -> Self {
        Bars {
            pieces: pieces.into_iter().map(|(count, font, color)| (count, font, color.resolve(env.look()))).collect(),
            align: env.text_alignment.on_screen(env.direction),
            lines: (env.min_lines, env.line_limit.unwrap_or(usize::MAX).max(1)),
            line_spacing: env.text.line_spacing,
        }
    }
    /// Breaks the text where it is full, as there are no words.
    fn lines(&self, p: Proposal, cx: &mut TextSystem) -> Vec<Line> {
        let width = p.width.filter(|w| w.is_finite()).unwrap_or(f64::INFINITY);
        let most = p.height.filter(|h| h.is_finite()).map_or(usize::MAX, |h| {
            let (line, more) = self.steps(cx);
            1 + ((h - line) / more + 0.01).max(0.0) as usize
        });
        let most = most.min(self.lines.1);
        let mut lines: Vec<Line> = vec![(Vec::new(), 0.0)];
        for (i, (count, font, _)) in self.pieces.iter().enumerate() {
            let (one, mut left) = (advance(font.size), *count);
            while left > 0 {
                let number = lines.len();
                let (line, x) = lines.last_mut().expect("there is always one");
                let room = (((width - *x) / one + 0.05).max(0.0) as usize).max(usize::from(line.is_empty()));
                let fits = left.min(room);
                if fits > 0 {
                    line.push((i, *x, *x + fits as f64 * one));
                    *x += fits as f64 * one;
                }
                left -= fits;
                if left > 0 {
                    // What goes on in the next line fills this one.
                    line.iter_mut().rev().take(1).for_each(|l| l.2 = width);
                    *x = width;
                    if number >= most {
                        return lines;
                    }
                    lines.push((Vec::new(), 0.0));
                }
            }
        }
        lines
    }
    /// The height of one line, and what every other line adds to it.
    fn steps(&self, cx: &mut TextSystem) -> (f64, f64) {
        let steps = self.pieces.iter().map(|p| cx.line_steps(p.1, self.line_spacing));
        steps.fold((1.0, 1.0), |a, b| (a.0.max(b.0), a.1.max(b.1)))
    }
    /// From the top of a line.
    fn baseline(&self, cx: &mut TextSystem) -> f64 {
        self.pieces.iter().map(|p| cx.baseline(p.1)).fold(0.0, f64::max)
    }
    fn height(&self, lines: usize, cx: &mut TextSystem) -> f64 {
        let (line, more) = self.steps(cx);
        line + (lines as f64 - 1.0) * more
    }
}
impl Element for Bars {
    fn measure(&self, _: &Node, p: Proposal, cx: &mut LayoutCx) -> Size {
        let lines = self.lines(p, cx.text);
        let width = lines.iter().map(|l| l.1).fold(0.0, f64::max);
        Size::new(width, self.height(lines.len().max(self.lines.0), cx.text))
    }
    fn first_baseline(&self, _: &Node, _: Size, cx: &mut LayoutCx) -> f64 {
        self.baseline(cx.text)
    }
    fn last_baseline(&self, _: &Node, size: Size, cx: &mut LayoutCx) -> f64 {
        size.height - self.steps(cx.text).0 + self.baseline(cx.text)
    }
    fn is_text(&self) -> bool {
        true
    }
    fn rim(&self, _: &Node, _: bool) -> Rim {
        Rim::of_text(self.pieces.iter().map(|p| p.1.lines))
    }
    fn animatable(&self, out: &mut Vec<f64>) {
        out.extend(self.pieces.iter().flat_map(|p| p.2).map(f64::from));
    }
    fn paint(&self, n: &Node, cx: &mut PaintCx) {
        let colors: Vec<[f32; 4]> = cx.data.as_chunks::<4>().0.iter().map(|c| c.map(|v| v as f32)).collect();
        let lines = self.lines(Proposal::exact(n.frame.size()), cx.text);
        let (line, baseline) = (self.steps(cx.text).1, self.baseline(cx.text));
        for (row, (pieces, length)) in lines.iter().enumerate() {
            let shift = (cx.size.width - length) * self.align.share();
            for (i, x0, x1) in pieces {
                bar(cx, (shift + x0, shift + x1), row as f64 * line + baseline, self.pieces[*i].1, colors[*i]);
            }
        }
    }
    fn is_opaque(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_as_wide_as_those_of_ios() {
        for (size, ten) in [(12.0, 58.67), (17.0, 79.0), (22.0, 105.0), (28.0, 140.67), (34.0, 170.0)] {
            assert!((advance(size) * 10.0 - ten).abs() < 0.4, "{size}: {}", advance(size) * 10.0);
        }
    }
}
