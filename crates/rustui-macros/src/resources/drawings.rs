//! Icons and images from SVG files, which become paths in the program, and fonts.

use super::*;
use kurbo::{Affine, BezPath, ParamCurve, PathEl, Point, Shape};
use proc_macro2::Literal;
use usvg::{FillRule, Group, Node, Paint};

/// A path with what fills it, or the line that is drawn along it.
struct Part {
    path: BezPath,
    paint: TokenStream,
    stroke: Option<(f64, u8, u8)>,
}
/// An SVG file as code.
pub(super) fn drawing(path: &Path) -> Result<TokenStream> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let tree = usvg::Tree::from_str(&text, &usvg::Options::default(), &usvg::Resolvers::default()).map_err(|e| format!("this is not an SVG file: {e}"))?;
    let (width, height) = (f64::from(tree.size().width()), f64::from(tree.size().height()));
    let mut parts = Vec::new();
    group(tree.root(), 1.0, (width, height), &mut parts)?;
    if parts.is_empty() {
        return Err("there is nothing to draw in it; text has to be turned into outlines first".into());
    }
    let paths = parts.iter().map(|Part { path, paint, stroke }| {
        let data = path.to_svg();
        let stroke = match stroke {
            Some((width, cap, join)) => quote!(::core::option::Option::Some(::rustui::resource::VectorStroke { width: #width, cap: #cap, join: #join })),
            None => quote!(::core::option::Option::None),
        };
        quote!(::rustui::resource::VectorPath { data: #data, paint: #paint, stroke: #stroke })
    });
    Ok(quote!({
        static DRAWING: ::rustui::resource::VectorImage = ::rustui::resource::VectorImage { width: #width, height: #height, paths: &[#(#paths),*] };
        &DRAWING
    }))
}

fn group(group: &Group, opacity: f32, size: (f64, f64), out: &mut Vec<Part>) -> Result<()> {
    let opacity = opacity * group.opacity().get();
    if group.mask().is_some() || !group.filters().is_empty() {
        return Err("masks and filters are not supported; use a PNG for this image".into());
    }
    // Design tools like to put everything into a clip as large as the picture.
    let covers = |clip: &usvg::ClipPath| {
        let b = clip.root().abs_bounding_box();
        let is_box = matches!(clip.root().children(), [Node::Path(p)] if p.data().len() <= 5);
        is_box && b.is_some_and(|b| b.left() <= 0.01 && b.top() <= 0.01 && f64::from(b.right()) >= size.0 - 0.01 && f64::from(b.bottom()) >= size.1 - 0.01)
    };
    if group.clip_path().is_some_and(|c| !covers(c)) {
        return Err("clip paths are not supported; use a PNG for this image".into());
    }
    for node in group.children() {
        match node {
            Node::Group(inner) => self::group(inner, opacity, size, out)?,
            Node::Path(path) if path.is_visible() => shape(path, opacity, out)?,
            Node::Path(_) => {}
            Node::Image(_) => return Err("there is a picture inside, which is not supported".into()),
            Node::Text(_) => return Err("there is text inside; turn it into outlines first".into()),
        }
    }
    Ok(())
}
fn shape(path: &usvg::Path, opacity: f32, out: &mut Vec<Part>) -> Result<()> {
    let t = path.abs_transform();
    let place = Affine::new([t.sx, t.ky, t.kx, t.sy, t.tx, t.ty].map(f64::from));
    let grown = place.determinant().abs().sqrt();
    let mut outline = BezPath::new();
    let at = |p: usvg::tiny_skia_path::Point| Point::new(p.x.into(), p.y.into());
    for s in path.data().segments() {
        use usvg::tiny_skia_path::PathSegment as S;
        outline.push(match s {
            S::MoveTo(p) => PathEl::MoveTo(at(p)),
            S::LineTo(p) => PathEl::LineTo(at(p)),
            S::QuadTo(a, p) => PathEl::QuadTo(at(a), at(p)),
            S::CubicTo(a, b, p) => PathEl::CurveTo(at(a), at(b), at(p)),
            S::Close => PathEl::ClosePath,
        });
    }
    let fill = match path.fill() {
        None => None,
        Some(f) => {
            let area = rounded(place * outline.clone());
            let area = if f.rule() == FillRule::EvenOdd { wound(&area) } else { area };
            Some(Part { path: area, paint: paint(f.paint(), f.opacity().get() * opacity, place)?, stroke: None })
        }
    };
    let line = match path.stroke() {
        None => None,
        Some(s) => {
            let line = match s.dasharray() {
                Some(dashes) => {
                    let dashes: Vec<f64> = dashes.iter().map(|d| f64::from(*d)).collect();
                    kurbo::dash(outline.iter(), s.dashoffset().into(), &dashes).collect()
                }
                None => outline,
            };
            let cap = match s.linecap() {
                usvg::LineCap::Butt => 0,
                usvg::LineCap::Round => 1,
                usvg::LineCap::Square => 2,
            };
            let join = match s.linejoin() {
                usvg::LineJoin::Round => 1,
                usvg::LineJoin::Bevel => 2,
                _ => 0,
            };
            let stroke = Some((f64::from(s.width().get()) * grown, cap, join));
            Some(Part { path: rounded(place * line), paint: paint(s.paint(), s.opacity().get() * opacity, place)?, stroke })
        }
    };
    let line_first = path.paint_order() == usvg::PaintOrder::StrokeAndFill;
    out.extend(if line_first { [line, fill] } else { [fill, line] }.into_iter().flatten());
    Ok(())
}
/// Coordinates without the noise of single precision.
fn rounded(path: BezPath) -> BezPath {
    let near = |p: Point| Point::new((p.x * 1000.0).round() / 1000.0, (p.y * 1000.0).round() / 1000.0);
    let el = |e| match e {
        PathEl::MoveTo(p) => PathEl::MoveTo(near(p)),
        PathEl::LineTo(p) => PathEl::LineTo(near(p)),
        PathEl::QuadTo(a, p) => PathEl::QuadTo(near(a), near(p)),
        PathEl::CurveTo(a, b, p) => PathEl::CurveTo(near(a), near(b), near(p)),
        PathEl::ClosePath => PathEl::ClosePath,
    };
    path.into_iter().map(el).collect()
}
/// Turns every second outline inside another around. Holes are then holes for
/// a renderer that counts how often a path goes around a point, too.
fn wound(path: &BezPath) -> BezPath {
    let mut parts: Vec<BezPath> = Vec::new();
    for e in path.iter() {
        if matches!(e, PathEl::MoveTo(_)) {
            parts.push(BezPath::new());
        }
        parts.iter_mut().last().into_iter().for_each(|p| p.push(e));
    }
    let middle = |p: &BezPath| p.segments().next().map(|s| s.eval(0.5)).unwrap_or_default();
    let turned = parts.iter().enumerate().flat_map(|(i, p)| {
        let depth = parts.iter().enumerate().filter(|(j, other)| *j != i && other.winding(middle(p)) != 0).count();
        if (p.area() >= 0.0) == depth.is_multiple_of(2) { p.clone() } else { p.reverse_subpaths() }
    });
    turned.collect()
}
fn paint(paint: &Paint, opacity: f32, place: Affine) -> Result<TokenStream> {
    let color = |c: usvg::Color, a: f32| {
        let parts = [c.red, c.green, c.blue].map(|v| Literal::f32_suffixed(f32::from(v) / 255.0));
        let a = Literal::f32_suffixed(a);
        quote!([#(#parts,)* #a])
    };
    let stops = |g: &usvg::BaseGradient| {
        let stops = g.stops().iter().map(|s| {
            let (at, c) = (Literal::f32_suffixed(s.offset().get()), color(s.color(), s.opacity().get() * opacity));
            quote!((#at, #c))
        });
        quote!(&[#(#stops),*])
    };
    let own = |g: &usvg::BaseGradient| {
        let t = g.transform();
        place * Affine::new([t.sx, t.ky, t.kx, t.sy, t.tx, t.ty].map(f64::from))
    };
    let point = |t: Affine, x: f32, y: f32| t * Point::new(x.into(), y.into());
    Ok(match paint {
        Paint::Color(c) => {
            let c = color(*c, opacity);
            quote!(::rustui::resource::VectorPaint::Color(#c))
        }
        Paint::LinearGradient(g) => {
            let (t, stops) = (own(g), stops(g));
            let (a, b) = (point(t, g.x1(), g.y1()), point(t, g.x2(), g.y2()));
            let [ax, ay, bx, by] = [a.x, a.y, b.x, b.y];
            quote!(::rustui::resource::VectorPaint::Linear([#ax, #ay, #bx, #by], #stops))
        }
        Paint::RadialGradient(g) => {
            let (t, stops) = (own(g), stops(g));
            let (f, c, r) = (point(t, g.fx(), g.fy()), point(t, g.cx(), g.cy()), f64::from(g.r().get()) * t.determinant().abs().sqrt());
            let [fx, fy, cx, cy] = [f.x, f.y, c.x, c.y];
            quote!(::rustui::resource::VectorPaint::Radial([#fx, #fy, #cx, #cy, #r], #stops))
        }
        Paint::Pattern(_) => return Err("patterns are not supported; use a PNG for this image".into()),
    })
}

impl Output<'_> {
    /// Reads `icons/crab.svg`, which takes the size and the colour of text.
    pub(super) fn read_icons(&mut self, folder: &Path) {
        for path in self.entries(folder) {
            if path.is_dir() {
                self.read_icons(&path);
            } else if !is_notice(&path)
                && let Err(e) = self.icon(&path)
            {
                self.error(&path, e);
            }
        }
    }
    fn icon(&mut self, path: &Path) -> Result<()> {
        if extension(path) != "svg" {
            return Err("only SVG files can be icons; put pictures in `images/`".into());
        }
        self.watched.push(utf8(path)?);
        let name = snake_case(path.file_stem().and_then(|n| n.to_str()).unwrap_or_default())?;
        let (drawing, constant, origin) = (drawing(path)?, constant(&name), self.origin(path));
        let doc = format!("The icon in `{origin}`.");
        let code = quote! {
            #[doc = #doc]
            const #constant: ::rustui::resource::ImageResource = ::rustui::resource::ImageResource::icon(#name, #drawing);
        };
        insert(&mut self.images, name, Item { origin, code })
    }

    /// Reads font files, which are found by the names inside them.
    pub(super) fn read_fonts(&mut self, folder: &Path) {
        for path in self.entries(folder) {
            if path.is_dir() {
                self.read_fonts(&path);
            } else if !is_notice(&path)
                && let Err(e) = self.font(&path)
            {
                self.error(&path, e);
            }
        }
    }
    fn font(&mut self, path: &Path) -> Result<()> {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        if ![&b"\0\x01\0\0"[..], b"OTTO", b"ttcf", b"true"].iter().any(|start| data.starts_with(start)) {
            return Err("only TTF, OTF and TTC fonts are supported; web fonts have to be converted".into());
        }
        let path = utf8(path)?;
        self.fonts.push(quote!(::rustui::resource::inventory::submit! { ::rustui::resource::BundledFont(::core::include_bytes!(#path)) }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::generate;
    use super::*;

    #[test]
    fn icons_become_paths() {
        let ring = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g transform="translate(2 0)"><path fill-rule="evenodd" d="M0 0H20V20H0Z M5 5H15V15H5Z"/><path fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" d="M1 1L9 9"/></g></svg>"##;
        let (code, errors) = generate("icons", &[("icons/ring-one.svg", ring), ("icons/LICENSE.txt", "Mine"), ("icons/bad.svg", "<svg"), ("icons/x.png", "")]);
        assert_eq!(errors.len(), 2, "{errors:#?}");
        assert!(code.contains("const RING_ONE ") && code.contains("width : 2f64 , cap : 1u8"), "{code}");
        // The hole goes the other way round.
        let start = code.find("data : \"").unwrap() + 8;
        let path = BezPath::from_svg(&code[start..start + code[start..].find('"').unwrap()]).unwrap();
        assert_eq!((path.winding(Point::new(3.0, 1.0)).abs(), path.winding(Point::new(12.0, 10.0))), (1, 0));
    }

    #[test]
    fn what_a_drawing_cannot_show_is_an_error() {
        let svg = |inside: &str| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">{inside}</svg>"#);
        let clip = |w: u32| svg(&format!(r##"<clipPath id="c"><rect width="{w}" height="10"/></clipPath><g clip-path="url(#c)"><circle r="5"/></g>"##));
        let files = [("a.svg", clip(10)), ("b.svg", clip(4)), ("c.svg", svg("")), ("c.dark.svg", svg("<circle r='3'/>"))];
        let files: Vec<(String, String)> = files.into_iter().map(|(n, c)| (format!("images/{n}"), c)).collect();
        let files: Vec<(&str, &str)> = files.iter().map(|(n, c)| (&n[..], &c[..])).collect();
        let (code, errors) = generate("drawings", &files);
        assert!(code.contains("const A ") && !code.contains("const B "), "{code}");
        assert!(errors.iter().any(|e| e.contains("b.svg: clip paths")) && errors.iter().any(|e| e.contains("c.svg: there is nothing")), "{errors:#?}");
    }

    #[test]
    fn fonts_are_known_by_their_content() {
        let (code, errors) = generate("fonts", &[("fonts/Good.otf", "OTTO"), ("fonts/OFL.txt", "Open"), ("fonts/web.woff2", "wOF2")]);
        assert_eq!((code.matches("BundledFont").count(), errors.len()), (1, 1), "{errors:#?}");
    }
}
