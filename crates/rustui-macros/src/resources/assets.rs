//! Asset catalogs: colours and images with their variants.

use super::*;
use proc_macro2::Literal;

/// A place in a set: which appearance it is for, and what fills it.
struct Slot<'a> {
    appearance: Appearance,
    content: &'a Value,
}
#[derive(Clone, Copy, PartialEq)]
enum Appearance {
    Any,
    Light,
    Dark,
}

impl Output<'_> {
    /// Reads a catalog or a folder in it.
    pub(super) fn read_assets(&mut self, folder: &Path) {
        for path in self.entries(folder) {
            let result = match extension(&path) {
                _ if file_name(&path) == "Contents.json" => self.check_group(&path),
                "colorset" => self.color_set(&path),
                "imageset" => self.image_set(&path),
                "appiconset" => Err("app icons are not read from the asset catalog yet; move this set out of it".into()),
                "" if path.is_dir() => {
                    self.read_assets(&path);
                    Ok(())
                }
                _ => Err("only colour sets and image sets are supported".into()),
            };
            if let Err(e) = result {
                self.error(&path, e);
            }
        }
    }

    fn check_group(&mut self, contents: &Path) -> Result<()> {
        if self.json(contents)?["properties"]["provides-namespace"] == true {
            return Err("namespaces are not supported; turn off Provides Namespace for this folder".into());
        }
        Ok(())
    }

    fn color_set(&mut self, set: &Path) -> Result<()> {
        let json = self.json(&set.join("Contents.json"))?;
        known(&json, &["info", "colors"])?;
        let mut light = None;
        let mut dark = None;
        let mut any = None;
        for slot in slots(&json["colors"], &["color"])? {
            let Some(color) = slot.content.get("color") else { continue };
            let place = match slot.appearance {
                Appearance::Any => &mut any,
                Appearance::Light => &mut light,
                Appearance::Dark => &mut dark,
            };
            if place.replace(components(color)?).is_some() {
                return Err("two colours are for the same appearance".into());
            }
        }
        let light = light.or(any).ok_or("this has no colour for Any Appearance")?;
        let dark = dark.or(any).unwrap_or(light);
        let [light, dark] = [light, dark].map(|[r, g, b, a]| {
            let [r, g, b] = [r, g, b].map(|v| Literal::f32_suffixed(v as f32));
            let a = Literal::f64_suffixed(a);
            quote!(::rustui::style::Color::rgb(#r, #g, #b).opacity(#a))
        });
        let (name, origin) = (snake_case(short_name(set, "color"))?, self.origin(set));
        let (constant, doc) = (constant(&name), format!("The colour in `{origin}`."));
        let code = quote! {
            #[doc = #doc]
            const #constant: ::rustui::style::Color = ::rustui::style::Color::light_dark(#light, #dark);
        };
        insert(&mut self.colors, name, Item { origin, code })
    }

    fn image_set(&mut self, set: &Path) -> Result<()> {
        let json = self.json(&set.join("Contents.json"))?;
        known(&json, &["info", "images", "properties"])?;
        if let Some(properties) = json["properties"].as_object() {
            let mut unsupported = properties.iter().filter(|(k, v)| match k.as_str() {
                "template-rendering-intent" => *v != "original",
                // How Xcode stores the image, not how it looks.
                "compression-type" | "preserves-vector-representation" => false,
                _ => true,
            });
            if let Some((k, v)) = unsupported.next() {
                return Err(format!("the image property `{k}: {v}` is not supported"));
            }
        }
        let mut variants = Vec::new();
        for slot in slots(&json["images"], &["filename", "scale"])? {
            let Some(file) = slot.content["filename"].as_str() else { continue };
            let scale = match slot.content["scale"].as_str() {
                None | Some("1x") => 1u8,
                Some("2x") => 2,
                Some("3x") => 3,
                Some(other) => return Err(format!("the scale {other} is not supported")),
            };
            let path = set.join(file);
            check_image(&path).map_err(|e| format!("{file}: {e}"))?;
            if variants.iter().any(|(a, s, _)| (*a, *s) == (slot.appearance, scale)) {
                return Err(format!("{file} is for the same appearance and scale as another image"));
            }
            variants.push((slot.appearance, scale, utf8(&path)?));
        }
        // An explicit version for light appearance replaces the one for any.
        let light = if variants.iter().any(|v| v.0 == Appearance::Light) { Appearance::Light } else { Appearance::Any };
        if !variants.iter().any(|v| v.0 == light) {
            return Err("this has no image for Any Appearance".into());
        }
        let has_dark = variants.iter().any(|v| v.0 == Appearance::Dark);
        let dark = if has_dark { Appearance::Dark } else { Appearance::Any };
        // Without a dark version, `ImageResource` uses the light one.
        let dark = (has_dark || light == Appearance::Light && variants.iter().any(|v| v.0 == Appearance::Any)).then_some(dark);
        let variants = [(false, Some(light)), (true, dark)].into_iter().flat_map(|(is_dark, from)| {
            variants
                .iter()
                .filter(move |v| Some(v.0) == from)
                .map(move |(_, scale, path)| quote!(::rustui::resource::ImageVariant { dark: #is_dark, scale: #scale, data: ::core::include_bytes!(#path) }))
        });
        let (name, origin) = (snake_case(short_name(set, "image"))?, self.origin(set));
        let (constant, doc) = (constant(&name), format!("The image in `{origin}`."));
        let code = quote! {
            #[doc = #doc]
            const #constant: ::rustui::resource::ImageResource = ::rustui::resource::ImageResource::generated(#name, &[#(#variants),*]);
        };
        insert(&mut self.images, name, Item { origin, code })
    }

    fn origin(&self, path: &Path) -> String {
        path.strip_prefix(self.root).unwrap_or(path).display().to_string()
    }
}

/// The name of a set. Like Xcode, leaves out a final "Color" or "Image", which
/// the type already says.
fn short_name<'a>(set: &'a Path, kind: &str) -> &'a str {
    let name = set.file_stem().and_then(|n| n.to_str()).unwrap_or_default();
    let split = name.len().saturating_sub(kind.len());
    match name.split_at_checked(split) {
        Some((rest, end)) if !rest.is_empty() && end.eq_ignore_ascii_case(kind) => rest,
        _ => name,
    }
}

fn known(object: &Value, keys: &[&str]) -> Result<()> {
    let unknown = object.as_object().and_then(|o| o.keys().find(|k| !keys.contains(&k.as_str())));
    unknown.map_or(Ok(()), |k| Err(format!("`{k}` is not supported")))
}

/// The entries of a set that apply to phones and tablets.
fn slots<'a>(list: &'a Value, content: &[&str]) -> Result<Vec<Slot<'a>>> {
    let mut out = Vec::new();
    for entry in list.as_array().ok_or("this has no variants")? {
        let object = entry.as_object().ok_or("a variant has to be an object")?;
        match object.get("idiom").and_then(Value::as_str) {
            Some("universal") => {}
            Some("iphone" | "ipad") => return Err("separate versions for iPhone and iPad are not supported; use Universal".into()),
            // For computers, watches and so on, where these apps do not run.
            _ => continue,
        }
        if let Some(k) = object.keys().find(|k| !["idiom", "appearances"].contains(&k.as_str()) && !content.contains(&k.as_str())) {
            return Err(format!("variants by `{k}` are not supported"));
        }
        let mut appearance = Appearance::Any;
        for a in object.get("appearances").and_then(Value::as_array).into_iter().flatten() {
            appearance = match (a["appearance"].as_str(), a["value"].as_str()) {
                (Some("luminosity"), Some("light")) => Appearance::Light,
                (Some("luminosity"), Some("dark")) => Appearance::Dark,
                (kind, value) => return Err(format!("the appearance `{} {}` is not supported", kind.unwrap_or("?"), value.unwrap_or("?"))),
            };
        }
        out.push(Slot { appearance, content: entry });
    }
    Ok(out)
}

fn check_image(path: &Path) -> Result<()> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let supported = data.starts_with(b"\x89PNG\r\n\x1a\n") || data.starts_with(b"\xFF\xD8\xFF");
    if supported { Ok(()) } else { Err("only PNG and JPEG images are supported".into()) }
}

/// Red, green, blue and opacity in sRGB, from 0 to 1.
fn components(color: &Value) -> Result<[f64; 4]> {
    if let Some(name) = color["reference"].as_str() {
        return Err(format!("the system colour `{name}` cannot be used in a colour set; write its components"));
    }
    let read = |name: &str| -> Result<f64> {
        let value = &color["components"][name];
        let text = value.as_str().ok_or(format!("the `{name}` component is missing"))?;
        // As in Xcode's editor: hexadecimal, 0 to 255, or 0.0 to 1.0.
        let number = match text.strip_prefix("0x") {
            Some(hex) => u8::from_str_radix(hex, 16).ok().map(|v| f64::from(v) / 255.0),
            None if text.contains('.') => text.parse().ok(),
            None => text.parse().ok().map(|v: f64| v / 255.0),
        };
        number.filter(|v| v.is_finite()).ok_or(format!("`{text}` is not a colour component"))
    };
    // Unlike the others, opacity is always written from 0 to 1.
    let alpha = match color["components"]["alpha"].as_str() {
        Some(a) => a.parse().ok().filter(|a| (0.0..=1.0).contains(a)).ok_or(format!("`{a}` is not an opacity from 0 to 1"))?,
        None => 1.0,
    };
    let space = color["color-space"].as_str().unwrap_or("srgb");
    let rgb = match space {
        "srgb" | "extended-srgb" => [read("red")?, read("green")?, read("blue")?],
        "display-p3" => srgb_from_p3([read("red")?, read("green")?, read("blue")?]),
        "gray-gamma-22" | "extended-gray" => [read("white")?; 3],
        other => return Err(format!("the colour space {other} is not supported; use sRGB")),
    };
    // Rounding while converting is not worth an error.
    if rgb.iter().any(|v| !(-0.002..=1.002).contains(v)) {
        let [r, g, b] = rgb.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        return Err(format!("this {space} colour is outside sRGB, which is all that can be shown so far; the closest is #{r:02X}{g:02X}{b:02X}"));
    }
    let [r, g, b] = rgb.map(|v| v.clamp(0.0, 1.0));
    Ok([r, g, b, alpha])
}

fn srgb_from_p3(p3: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = p3.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
    let linear = [1.224_940_2 * r - 0.224_940_2 * g, -0.042_056_9 * r + 1.042_056_9 * g, -0.019_637_6 * r - 0.078_636_1 * g + 1.098_273_7 * b];
    linear.map(|v: f64| {
        let encoded = if v.abs() <= 0.003_130_8 { v.abs() * 12.92 } else { 1.055 * v.abs().powf(1.0 / 2.4) - 0.055 };
        encoded.copysign(v)
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::generate;
    use super::*;
    use serde_json::json;

    fn color(space: &str, components: Value) -> Result<[u8; 4]> {
        let c = super::components(&json!({ "color-space": space, "components": components }))?;
        Ok(c.map(|v| (v * 255.0).round() as u8))
    }

    #[test]
    fn components_are_read_the_way_actool_reads_them() {
        let rgb = |r: &str, g: &str, b: &str| json!({ "red": r, "green": g, "blue": b, "alpha": "0.500" });
        assert_eq!(color("srgb", rgb("0x80", "128", "0.502")), Ok([128, 128, 128, 128]));
        assert_eq!(color("srgb", rgb("1", "255", "1.000")), Ok([1, 255, 255, 128]));
        assert_eq!(color("gray-gamma-22", json!({ "white": "0.500", "alpha": "1.000" })), Ok([128, 128, 128, 255]));
        // Greys are the same in both spaces. The brown is what CoreGraphics makes of it.
        assert_eq!(color("display-p3", rgb("0.5", "0.5", "0.5")), Ok([128, 128, 128, 128]));
        assert_eq!(color("display-p3", rgb("0.5", "0.4", "0.3")), Ok([132, 101, 73, 128]));
        assert!(color("display-p3", rgb("1.0", "0.0", "0.0")).unwrap_err().ends_with("the closest is #FF0000"));
        assert!(color("srgb", rgb("0xZZ", "0", "0")).is_err());
    }

    const PNG: &str = "\u{0}";

    #[test]
    fn unsupported_variants_are_errors_that_name_the_set() {
        let set = |entry: &str| format!(r#"{{ "colors": [{entry}] }}"#);
        let red = r#""color": { "components": { "red": "1.0", "green": "0.0", "blue": "0.0" } }"#;
        let contrast = set(&format!(r#"{{ "idiom": "universal", "appearances": [{{ "appearance": "contrast", "value": "high" }}], {red} }}"#));
        let pad = set(&format!(r#"{{ "idiom": "ipad", {red} }}"#));
        let system = set(r#"{ "idiom": "universal", "color": { "platform": "ios", "reference": "systemBlueColor" } }"#);
        let good = set(&format!(r#"{{ "idiom": "universal", {red} }}, {{ "idiom": "watch" }}"#));
        let image = r#"{ "images": [{ "idiom": "universal", "filename": "a.pdf" }], "properties": {} }"#;
        let template = r#"{ "images": [], "properties": { "template-rendering-intent": "template" } }"#;
        let (code, errors) = generate(
            "assets",
            &[
                ("A.xcassets/1.colorset/Contents.json", &contrast),
                ("A.xcassets/2.colorset/Contents.json", &pad),
                ("A.xcassets/3.colorset/Contents.json", &system),
                ("A.xcassets/4.imageset/Contents.json", image),
                ("A.xcassets/4.imageset/a.pdf", PNG),
                ("A.xcassets/5.imageset/Contents.json", template),
                ("A.xcassets/AppIcon.appiconset/Contents.json", "{}"),
                ("A.xcassets/Space/Contents.json", r#"{ "properties": { "provides-namespace": true } }"#),
                ("A.xcassets/a/BrandColor.colorset/Contents.json", &good),
                ("A.xcassets/b/brand.colorset/Contents.json", &good),
            ],
        );
        let expected = [
            "1.colorset: the appearance `contrast high` is not supported",
            "2.colorset: separate versions for iPhone and iPad are not supported; use Universal",
            "3.colorset: the system colour `systemBlueColor` cannot be used in a colour set; write its components",
            "4.imageset: a.pdf: only PNG and JPEG images are supported",
            "5.imageset: the image property `template-rendering-intent: \"template\"` is not supported",
            "AppIcon.appiconset: app icons are not read from the asset catalog yet; move this set out of it",
            "Space/Contents.json: namespaces are not supported; turn off Provides Namespace for this folder",
            "b/brand.colorset: this gets the same name in code as resources/A.xcassets/a/BrandColor.colorset: `brand`; rename one of them",
        ];
        assert_eq!(errors, expected.map(|e| format!("resources/A.xcassets/{e}")));
        assert!(code.contains("const BRAND"), "the good set is still generated");
    }
}
