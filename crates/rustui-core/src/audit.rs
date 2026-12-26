//! Finds what makes a screen hard to use for some, in ordinary tests:
//!
//! ```ignore
//! let mut host = Snapshot::default().host(App);
//! let issues = host.accessibility_audit();
//! assert!(issues.is_empty(), "{issues:#?}");
//! ```

use crate::accessibility::{AccessibilityNode, AccessibilitySettings, AccessibilityTraits};
use crate::element::now;
use crate::geometry::*;
use crate::host::Host;
use crate::scene::{DrawOp, Effect, GlassLayer, GlassTone};
use peniko::{Brush, GradientKind};
use std::fmt;

/// What an audit looks for, with the names of XCTest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessibilityAuditType {
    /// VoiceOver has nothing to say about something that can be used.
    SufficientElementDescription,
    /// Text is too close to the colour behind it.
    Contrast,
    /// Something is too small to hit.
    HitRegion,
}

/// Something an audit found.
#[derive(Clone, PartialEq)]
pub struct AccessibilityIssue {
    /// What was looked at.
    pub audit_type: AccessibilityAuditType,
    /// The label of the element or, without one, its identifier.
    pub element: String,
    /// Where it is in the window.
    pub frame: Rect,
    /// What is wrong with it.
    pub description: String,
}
impl fmt::Debug for AccessibilityIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let r = self.frame;
        write!(f, "{:?}: {:?} at ({:.0}, {:.0}), {:.0} × {:.0}: {}", self.audit_type, self.element, r.x0, r.y0, r.width(), r.height(), self.description)
    }
}

/// Apple's guidelines ask for 44 points, and for 28 at the very least. The
/// controls of iOS are between the two.
const SMALLEST_TARGET: f64 = 28.0;
/// The contrast that WCAG and Apple ask for, and for text from 18 points on.
const CONTRAST: f32 = 4.5;
const CONTRAST_OF_LARGE_TEXT: f32 = 3.0;

impl Host {
    /// Checks what is on screen. Go through the screens of an app and look at
    /// each of them.
    ///
    /// As Apple does, it accepts text whose contrast is only high enough once
    /// the user has asked for more in Settings. Text over pictures is not
    /// checked, and neither is what cannot be used at the moment, nor a tab bar,
    /// whose colours are those of iOS.
    pub fn accessibility_audit(&mut self) -> Vec<AccessibilityIssue> {
        let settings = self.accessibility_settings();
        let usual = self.pale_text(settings);
        let stronger = self.pale_text(AccessibilitySettings { increase_contrast: true, ..settings });
        self.set_accessibility_settings(settings);
        self.frame(now());

        let tree = self.accessibility();
        let mut issues = Vec::new();
        for n in tree.elements() {
            let used = n.is_activatable() || n.is_adjustable() || n.field.is_some();
            let mut report = |audit_type, description: String| {
                let element = if n.label.is_empty() { &n.identifier } else { &n.label }.clone();
                issues.push(AccessibilityIssue { audit_type, element, frame: n.frame, description });
            };
            // A value can say it all, such as "Page 1 of 3", but a number does not.
            let speaks = |text: &str| text.chars().any(char::is_alphabetic);
            if n.label.trim().is_empty() && (n.value.is_empty() || used && n.field.is_none() && !speaks(&n.value) || n.field.is_some()) {
                report(AccessibilityAuditType::SufficientElementDescription, "it has no label".into());
            }
            let (w, h) = (n.frame.width(), n.frame.height());
            // Text to type in is as high as its line, with the row around it.
            if used && n.field.is_none() && !n.traits.contains(AccessibilityTraits::IS_DISABLED) && w.min(h) < SMALLEST_TARGET - 0.01 {
                report(AccessibilityAuditType::HitRegion, format!("fingers need {SMALLEST_TARGET} points, and better 44"));
            }
        }
        issues.extend(stronger.into_iter().filter(|i| usual.iter().any(|s| s.frame == i.frame)));
        issues
    }

    /// Text that does not stand out enough with these settings.
    fn pale_text(&mut self, settings: AccessibilitySettings) -> Vec<AccessibilityIssue> {
        self.set_accessibility_settings(settings);
        let window = Rect::from_origin_size(Point::ZERO, self.window);
        let ops = flat(&self.frame(now()).0.ops);
        let tree = self.accessibility();
        let elements = tree.elements();
        let mut bars = Vec::new();
        tree.walk(&mut |n| bars.extend(n.traits.contains(AccessibilityTraits::IS_TAB_BAR).then_some(n.frame)));
        let mut out: Vec<(f32, AccessibilityIssue)> = Vec::new();
        for (i, op) in ops.iter().enumerate() {
            let DrawOp::Glyphs { run, color, transform, .. } = op else { continue };
            let (x, y, width) = run.baseline;
            let line = transform.transform_rect_bbox(Rect::new(x, y - f64::from(run.size) * 0.7, x + width, y));
            let element = owner(&elements, line.center());
            if element.is_some_and(|e| e.traits.contains(AccessibilityTraits::IS_DISABLED)) || bars.iter().any(|b| b.contains(line.center())) {
                continue;
            }
            // Of a wheel only the row in the middle counts.
            if element.is_some_and(|e| e.is_adjustable() && (line.center().y - e.point.unwrap_or(e.frame.center()).y).abs() > line.height()) {
                continue;
            }
            let places = [0.1, 0.5, 0.9].map(|share| Point::new(line.x0 + line.width() * share, line.center().y));
            let ratios = places.into_iter().filter(|p| window.contains(*p)).filter_map(|p| contrast(&ops, i, *color, p));
            let Some(ratio) = ratios.reduce(f32::min) else { continue };
            let needed = if run.size >= 18.0 { CONTRAST_OF_LARGE_TEXT } else { CONTRAST };
            // As exact as it is reported.
            let ratio = (ratio * 10.0).round() / 10.0;
            if ratio >= needed {
                continue;
            }
            let (name, frame) = element.map_or((String::new(), line), |e| (e.label.clone(), e.frame));
            let description = format!("its contrast is {ratio:.1} to 1, and has to be {needed}");
            let issue = AccessibilityIssue { audit_type: AccessibilityAuditType::Contrast, element: name, frame, description };
            // The worst of an element stands for the rest.
            match out.iter_mut().find(|(_, other)| other.frame == frame) {
                Some(other) if other.0 > ratio => *other = (ratio, issue),
                Some(_) => {}
                None => out.push((ratio, issue)),
            }
        }
        out.into_iter().map(|(_, issue)| issue).collect()
    }
}

/// The scene without groups that leave colours as they are.
fn flat(ops: &[DrawOp]) -> Vec<DrawOp> {
    ops.iter()
        .flat_map(|op| match op {
            DrawOp::Group { effect: Effect::Isolate | Effect::Shadow { .. }, content } => flat(content),
            op => vec![op.clone()],
        })
        .collect()
}

/// The smallest element around a point.
fn owner<'a>(elements: &[&'a AccessibilityNode], at: Point) -> Option<&'a AccessibilityNode> {
    let around = elements.iter().filter(|e| e.frame.contains(at));
    around.min_by(|a, b| a.frame.area().total_cmp(&b.frame.area())).copied()
}

/// The contrast between the text drawn by the operation at `index` and what is
/// behind it. `None` if the text does not show there, or it is not known what is behind.
fn contrast(ops: &[DrawOp], index: usize, color: [f32; 4], at: Point) -> Option<f32> {
    let mut canvas = Canvas { color: [1.0; 3], layers: vec![(true, 1.0)], known: true };
    ops[..index].iter().for_each(|op| canvas.draw(op, at));
    let (shows, opacity) = *canvas.layers.last()?;
    let alpha = color[3] * opacity;
    if !shows || !canvas.known || alpha < 0.05 || is_covered(&ops[index + 1..], at) {
        return None;
    }
    let behind = canvas.color;
    let text = mix(behind, [color[0], color[1], color[2]], alpha);
    let (a, b) = (luminance(text), luminance(behind));
    Some((a.max(b) + 0.05) / (a.min(b) + 0.05))
}
/// Whether something drawn later hides what is at a point.
fn is_covered(later: &[DrawOp], at: Point) -> bool {
    let opaque = |brush: &Brush| matches!(brush, Brush::Solid(c) if c.components[3] > 0.99);
    later.iter().any(|op| match op {
        DrawOp::Glass(layer) => glass_at(layer, at).is_some(),
        DrawOp::ScrollEdge { rect, transform, .. } => rect.contains(transform.inverse() * at),
        DrawOp::Fill { path, brush, transform } => opaque(brush) && path.contains(transform.inverse() * at),
        DrawOp::FillRect { rect, color, transform } => color[3] > 0.99 && rect.contains(transform.inverse() * at),
        _ => false,
    })
}

/// The colour of one point as a scene is drawn.
struct Canvas {
    color: [f32; 3],
    /// Whether each clip shows the point, and the opacity so far.
    layers: Vec<(bool, f32)>,
    /// False over a picture.
    known: bool,
}
impl Canvas {
    fn draw(&mut self, op: &DrawOp, at: Point) {
        let (shows, opacity) = self.layers.last().copied().unwrap_or((true, 1.0));
        match op {
            DrawOp::PushClip { path, transform } => return self.layers.push((shows && path.contains(transform.inverse() * at), opacity)),
            DrawOp::PushOpacity(o) => return self.layers.push((shows, opacity * o)),
            DrawOp::Pop => {
                self.layers.pop();
                return;
            }
            _ if !shows => return,
            _ => {}
        }
        let mut paint = |c: [f32; 4]| {
            self.color = mix(self.color, [c[0], c[1], c[2]], c[3] * opacity);
            self.known |= c[3] * opacity > 0.99;
        };
        match op {
            DrawOp::FillRect { rect, color, transform } if rect.contains(transform.inverse() * at) => paint(*color),
            DrawOp::Fill { path, brush, transform } if path.contains(transform.inverse() * at) => paint(brush_at(brush, transform.inverse() * at)),
            DrawOp::ScrollEdge { rect, color, transform, .. } if rect.contains(transform.inverse() * at) => paint(*color),
            DrawOp::Image { rect, transform, .. } if rect.contains(transform.inverse() * at) => self.known = false,
            DrawOp::Glass(layer) => {
                if let Some(tint) = glass_at(layer, at) {
                    self.color = mix(self.color, through_glass(self.color, layer.tone, tint), opacity);
                }
            }
            DrawOp::Material { path, material, transform } if path.contains(transform.inverse() * at) => {
                self.color = mix(self.color, material.over(self.color), opacity);
            }
            DrawOp::Group { content, .. } => {
                // What effects make of colours is not known.
                let mut inside = Canvas { color: self.color, layers: vec![(true, 1.0)], known: true };
                content.iter().for_each(|op| inside.draw(op, at));
                self.known &= inside.known && inside.color == self.color;
            }
            _ => {}
        }
    }
}

/// The tint of the piece of glass at a point, if there is one.
fn glass_at(layer: &GlassLayer, at: Point) -> Option<[f32; 4]> {
    let piece = layer.shapes.iter().find(|s| s.rect.to_rounded_rect(s.radius.min(s.rect.height() / 2.0)).contains(s.transform.inverse() * at));
    piece.map(|s| s.tint)
}
/// As measured from iOS; see docs/src/ios-27-metrics.md.
fn through_glass(c: [f32; 3], tone: GlassTone, tint: [f32; 4]) -> [f32; 3] {
    let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let glass = c.map(|v| match tone {
        GlassTone::Light => 0.52 + 0.475 * y + 0.93 * (v - y),
        GlassTone::Dark => 0.126 + y - 0.4 * y * y + (1.3 - 0.4 * y) * (v - y),
        GlassTone::Clear => 0.126 + 0.95 * y + 1.06 * (v - y),
    });
    let shade = 0.81 + 0.19 * y;
    mix(glass, [tint[0] * shade, tint[1] * shade, tint[2] * shade], tint[3]).map(|v| v.clamp(0.0, 1.0))
}
fn brush_at(brush: &Brush, at: Point) -> [f32; 4] {
    match brush {
        Brush::Solid(c) => c.components,
        Brush::Gradient(g) => {
            let GradientKind::Linear(line) = &g.kind else { return [0.0; 4] };
            let along = line.end - line.start;
            let t = ((at - line.start).dot(along) / along.hypot2().max(1e-9)).clamp(0.0, 1.0) as f32;
            let stops: Vec<(f32, [f32; 4])> = g.stops.iter().map(|s| (s.offset, s.color.components)).collect();
            let next = stops.iter().position(|s| s.0 >= t).unwrap_or(stops.len().saturating_sub(1));
            let (Some(b), Some(a)) = (stops.get(next), stops.get(next.saturating_sub(1))) else { return [0.0; 4] };
            let share = if b.0 > a.0 { ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 1.0 };
            std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * share)
        }
        Brush::Image(_) => [0.0; 4],
    }
}
fn mix(a: [f32; 3], b: [f32; 3], share: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * share)
}
/// Relative luminance, as WCAG defines it.
fn luminance(c: [f32; 3]) -> f32 {
    let linear = c.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
    0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::*;
    use crate::view::View;
    use crate::views::*;

    fn audit<V: View>(root: impl Fn() -> V + 'static) -> Vec<(AccessibilityAuditType, String)> {
        let mut h = Host::new(root);
        h.resize(Size::new(400.0, 800.0), Insets::ZERO);
        h.frame(0.0);
        h.accessibility_audit().into_iter().map(|i| (i.audit_type, i.element)).collect()
    }

    #[test]
    fn contrast_is_that_of_wcag() {
        let ratio = |a: [f32; 3], b: [f32; 3]| (luminance(a) + 0.05) / (luminance(b) + 0.05);
        assert!((ratio([1.0; 3], [0.0; 3]) - 21.0).abs() < 0.01);
        // #767676 is the lightest grey that is enough on white.
        assert!((ratio([1.0; 3], [118.0 / 255.0; 3]) - 4.54).abs() < 0.01);
    }

    #[test]
    fn it_finds_what_has_no_label() {
        use AccessibilityAuditType::SufficientElementDescription as NoLabel;
        let circle = || Circle().frame(Frame::new().width(40).height(40));
        let found = audit(move || {
            VStack((
                Button(circle(), || {}),
                Button(circle(), || {}).accessibility_label("Record"),
                Slider(crate::state::Binding::constant(0.5), 0.0..=1.0).accessibility_identifier("volume"),
                Image::from_rgba(vec![0; 4], 1, 1),
                ProgressView(0.5),
            ))
        });
        assert_eq!(found, [(NoLabel, String::new()), (NoLabel, "volume".into()), (NoLabel, String::new())]);
    }

    #[test]
    fn it_finds_small_targets() {
        let found = audit(|| {
            let small = |name: &'static str| Button(name, || {}).font(Font::system(12));
            VStack((small("Small"), small("Padded").button_style(ButtonStyle::Bordered), small("Off").disabled(true), Text("Only text").font(Font::CAPTION)))
                .tint(Color::BLACK)
        });
        assert_eq!(found, [(AccessibilityAuditType::HitRegion, "Small".into())]);
    }

    #[test]
    fn it_finds_pale_text_and_knows_what_is_behind() {
        let text = |name: &'static str, color: Color| Text(name).foreground_style(color);
        let found = audit(move || {
            VStack((
                text("Black", Color::BLACK),
                text("Pale", Color::hex(0xBBBBBB)),
                // Enough only with more contrast.
                text("Secondary", Color::SECONDARY),
                text("Large", Color::hex(0x8A8A8A)).font(Font::TITLE),
                text("On black", Color::hex(0xBBBBBB)).padding(8).background(Capsule().fill(Color::BLACK)),
                text("Faded", Color::BLACK).opacity(0.3),
                text("On a gradient", Color::WHITE).padding(8).background(LinearGradient(
                    [Color::BLACK, Color::WHITE],
                    Alignment::LEADING,
                    Alignment::TRAILING,
                )),
                text("On glass", Color::BLACK).padding(8).glass_effect(Glass::REGULAR, Capsule()),
                text("Pale on glass", Color::WHITE).padding(8).glass_effect(Glass::REGULAR, Capsule()),
                Button("Off", || {}).disabled(true).padding(8),
            ))
        });
        let names: Vec<&str> = found.iter().map(|f| &f.1[..]).collect();
        assert_eq!(names, ["Pale", "Faded", "On a gradient", "Pale on glass"]);
        assert!(found.iter().all(|f| f.0 == AccessibilityAuditType::Contrast));
    }

    #[test]
    fn it_leaves_everything_as_it_was() {
        let mut h = Host::new(|| Text("Red").foreground_style(Color::RED));
        h.resize(Size::new(400.0, 800.0), Insets::ZERO);
        let red = |h: &mut Host| h.frame(1.0).0.ops.iter().find_map(|op| if let DrawOp::Glyphs { color, .. } = op { Some(*color) } else { None });
        let before = red(&mut h);
        h.accessibility_audit();
        assert_eq!(red(&mut h), before);
    }
}
