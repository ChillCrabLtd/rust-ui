//! Colours from `colors.toml`, and images from files named after their variant.

use super::*;
use proc_macro2::Literal;
use toml::Value;

impl Output<'_> {
    /// Reads `brand = "#FF6600"` and `brand = { light = "..", dark = ".." }`.
    /// Other tables group colours: `line` in `[chart]` is `chart_line`.
    pub(super) fn read_colors(&mut self, path: &Path) -> Result<()> {
        let table = self.toml(path)?;
        self.color_table(path, "", &table);
        Ok(())
    }

    fn color_table(&mut self, path: &Path, prefix: &str, table: &toml::Table) {
        for (k, value) in table {
            let key = format!("{prefix}{k}");
            let is_group = |t: &toml::Table| !t.contains_key("light") && !t.contains_key("dark");
            let colors = match value {
                Value::Table(t) if is_group(t) => {
                    self.color_table(path, &format!("{key}-"), t);
                    continue;
                }
                Value::String(s) => hex(s).map(|c| [c, c]),
                Value::Table(t) => pair(t),
                _ => Err("write a colour such as \"#FF6600\", or { light = \"#..\", dark = \"#..\" }".into()),
            };
            if let Err(e) = colors.and_then(|c| self.color(path, &key, c)) {
                self.error(path, format!("{key}: {e}"));
            }
        }
    }

    fn color(&mut self, path: &Path, key: &str, colors: [[u8; 4]; 2]) -> Result<()> {
        let [light, dark] = colors.map(|[r, g, b, a]| {
            let [r, g, b] = [r, g, b].map(|v| Literal::f32_suffixed(f32::from(v) / 255.0));
            let a = Literal::f64_suffixed(f64::from(a) / 255.0);
            quote!(::rustui::style::Color::rgb(#r, #g, #b).opacity(#a))
        });
        let (name, origin) = (snake_case(key)?, format!("`{key}` in {}", self.origin(path)));
        let (constant, doc) = (constant(&name), format!("The colour {origin}."));
        let code = quote! {
            #[doc = #doc]
            const #constant: ::rustui::style::Color = ::rustui::style::Color::light_dark(#light, #dark);
        };
        insert(&mut self.colors, name, Item { origin, code })
    }

    /// Reads `logo.png` with its sharper `logo@2x.png` and `logo@3x.png`, and
    /// `logo.dark.png` for dark appearance. An SVG file is sharp at every size.
    /// Folders only keep files in order.
    pub(super) fn read_images(&mut self, folder: &Path) {
        let mut images: BTreeMap<String, Vec<Variant>> = BTreeMap::new();
        self.image_files(folder, &mut images);
        for (name, variants) in images {
            let origin = variants[0].origin.clone();
            if !variants.iter().any(|v| !v.dark) {
                self.errors.push(format!("{origin}: there is only a dark version; add one without `.dark` in its name"));
                continue;
            }
            let (constant, doc) = (constant(&name), format!("The image in `{origin}`."));
            let resource = quote!(::rustui::resource::ImageResource);
            if variants.iter().any(|v| v.is_drawing) {
                let version = |dark: bool| {
                    variants
                        .iter()
                        .find(|v| v.is_drawing && v.dark == dark)
                        .map(|v| drawings::drawing(Path::new(&v.path)).map_err(|e| format!("{}: {e}", v.origin)))
                };
                let both = version(false).ok_or_else(|| format!("{origin}: a drawing and a picture cannot be versions of the same image")).flatten().and_then(
                    |light| {
                        let dark = version(true).transpose()?.unwrap_or_else(|| light.clone());
                        Ok((light, dark))
                    },
                );
                match both {
                    Err(e) => self.errors.push(e),
                    Ok((light, dark)) => {
                        self.watched.extend(variants.iter().map(|v| v.path.clone()));
                        let code = quote! {
                            #[doc = #doc]
                            const #constant: #resource = #resource::drawing(#name, #light, #dark);
                        };
                        self.images.insert(name, Item { origin, code });
                    }
                }
                continue;
            }
            let list = variants.iter().map(|Variant { dark, scale, path, .. }| {
                quote!(::rustui::resource::ImageVariant { dark: #dark, scale: #scale, data: ::core::include_bytes!(#path) })
            });
            let code = quote! {
                #[doc = #doc]
                const #constant: #resource = #resource::generated(#name, &[#(#list),*]);
            };
            self.images.insert(name, Item { origin, code });
        }
    }

    fn image_files(&mut self, folder: &Path, images: &mut BTreeMap<String, Vec<Variant>>) {
        for path in self.entries(folder) {
            if path.is_dir() {
                self.image_files(&path, images);
                continue;
            }
            if is_notice(&path) {
                continue;
            }
            let origin = self.origin(&path);
            let result = variant(&path, origin).and_then(|(name, variant)| {
                let others = images.entry(name).or_default();
                match others.iter().find(|v| (v.dark, v.scale) == (variant.dark, variant.scale)) {
                    Some(other) => Err(format!("this is the same version of the same image as {}; rename one of them", other.origin)),
                    None => {
                        others.push(variant);
                        Ok(())
                    }
                }
            });
            if let Err(e) = result {
                self.error(&path, e);
            }
        }
        images.retain(|_, v| !v.is_empty());
    }
}

struct Variant {
    dark: bool,
    scale: u8,
    path: String,
    origin: String,
    /// Made of paths, from an SVG file.
    is_drawing: bool,
}

/// Reads what a file name says: `name[.dark][@2x].png`.
fn variant(path: &Path, origin: String) -> Result<(String, Variant)> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let is_drawing = extension(path) == "svg";
    let is_webp = data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP");
    let is_picture = [&b"\x89PNG\r\n\x1a\n"[..], b"\xFF\xD8\xFF", b"GIF8"].iter().any(|start| data.starts_with(start)) || is_webp;
    if !(is_drawing || is_picture) {
        return Err("only PNG, JPEG, WebP, GIF and SVG images are supported".into());
    }
    let stem = path.file_stem().and_then(|n| n.to_str()).unwrap_or_default();
    let (rest, scale) = match stem.split_once('@') {
        None => (stem, 1),
        Some((rest, "2x")) => (rest, 2),
        Some((rest, "3x")) => (rest, 3),
        Some((_, other)) => return Err(format!("`@{other}` is not a scale; name the file like `logo@2x.png` or `logo.dark@2x.png`")),
    };
    let (name, dark) = rest.strip_suffix(".dark").map_or((rest, false), |name| (name, true));
    Ok((snake_case(name)?, Variant { dark, scale, path: utf8(path)?, origin, is_drawing }))
}

fn pair(table: &toml::Table) -> Result<[[u8; 4]; 2]> {
    if let Some(k) = table.keys().find(|k| !["light", "dark"].contains(&k.as_str())) {
        return Err(format!("`{k}` is not an appearance; use `light` and `dark`"));
    }
    let read = |k: &str| hex(table.get(k).and_then(Value::as_str).ok_or(format!("this also needs a colour for `{k}`"))?);
    Ok([read("light")?, read("dark")?])
}

/// `#RGB`, `#RRGGBB`, or `#RRGGBBAA` with opacity.
fn hex(text: &str) -> Result<[u8; 4]> {
    let error = || format!("`{text}` is not a colour; write it like #FF6600, or #FF660080 with opacity");
    let digits = text.strip_prefix('#').filter(|d| d.chars().all(|c| c.is_ascii_hexdigit())).ok_or_else(error)?;
    let digits = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => digits.to_string(),
        _ => return Err(error()),
    };
    let value = u32::from_str_radix(&format!("{digits:F<8}"), 16).map_err(|_| error())?;
    Ok(value.to_be_bytes())
}

#[cfg(test)]
mod tests {
    use super::super::tests::generate;
    use super::*;

    #[test]
    fn colours_are_written_as_in_css() {
        assert_eq!(hex("#F60"), Ok([255, 102, 0, 255]));
        assert_eq!(hex("#ff660080"), Ok([255, 102, 0, 128]));
        assert!(hex("FF6600").is_err() && hex("#FF66").is_err() && hex("#GG0000").is_err() && hex("").is_err());
    }

    #[test]
    fn colours_and_groups_get_names() {
        let toml = r##"
            brand = { light = "#FF6600", dark = "#0066FF" }
            half = { light = "#FFF" }
            wrong = { light = "#FFF", dark = "red" }
            [chart]
            line = "#123456"
        "##;
        let (code, errors) = generate("colors", &[("colors.toml", toml)]);
        assert!(code.contains("const BRAND ") && code.contains("const CHART_LINE "), "{code}");
        assert_eq!(errors.len(), 2, "{errors:#?}");
        assert_eq!(errors[0], "resources/colors.toml: half: this also needs a colour for `dark`");
        assert!(errors[1].starts_with("resources/colors.toml: wrong: `red` is not a colour"));
    }

    #[test]
    fn image_files_are_grouped_by_name() {
        const JPEG: &str = "\u{0}";
        let folder = std::env::temp_dir().join(format!("rustui-images-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("images/more")).unwrap();
        for name in ["logo.png", "logo@2x.png", "logo.dark@3x.png", "more/my-icon.jpg", "night.dark.png", "logo@4x.png", "more/logo.png"] {
            std::fs::write(folder.join("images").join(name), b"\xFF\xD8\xFF").unwrap();
        }
        std::fs::write(folder.join("images/text.png"), JPEG).unwrap();
        let mut out = Output::new(&folder);
        out.read_images(&folder.join("images"));
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(out.images.keys().collect::<Vec<_>>(), ["logo", "my_icon"]);
        assert_eq!(out.images["logo"].code.to_string().matches("ImageVariant {").count(), 3);
        let has = |part: &str| assert!(out.errors.iter().any(|e| e.contains(part)), "{part}: {:#?}", out.errors);
        has("images/logo@4x.png: `@4x` is not a scale");
        has("images/more/logo.png: this is the same version of the same image as images/logo.png");
        has("images/night.dark.png: there is only a dark version");
        has("images/text.png: only PNG, JPEG");
        assert_eq!(out.errors.len(), 4);
    }
}
