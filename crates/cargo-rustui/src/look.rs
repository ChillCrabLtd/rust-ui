//! `snapshot` and `preview`: pictures and descriptions of an app, made without
//! a window.

use crate::*;

/// What to draw and where, as given on the command line.
#[derive(Clone, Default)]
pub struct Look {
    pub sizes: Vec<String>,
    pub schemes: Vec<String>,
    pub text_sizes: Vec<String>,
    pub languages: Vec<String>,
    pub scale: Option<f64>,
    pub script: Vec<String>,
    /// "text" or "json".
    pub tree: Option<String>,
    pub views: bool,
    pub out: Option<PathBuf>,
    /// Part of the names of previews.
    pub preview: Option<String>,
    pub window: bool,
}

/// Name, width and height in points, and the safe area at the top, at the
/// bottom and on both sides.
type Device = (&'static str, f64, f64, f64, f64, f64);
const DEVICES: [Device; 6] = [
    ("iphone", 402.0, 874.0, 62.0, 34.0, 0.0),
    ("iphone-max", 440.0, 956.0, 62.0, 34.0, 0.0),
    ("iphone-se", 375.0, 667.0, 20.0, 0.0, 0.0),
    ("iphone-landscape", 874.0, 402.0, 0.0, 21.0, 62.0),
    ("ipad", 820.0, 1180.0, 24.0, 20.0, 0.0),
    ("ipad-landscape", 1180.0, 820.0, 24.0, 20.0, 0.0),
];
/// With the names of SwiftUI's `DynamicTypeSize`, smallest first.
const TEXT_SIZES: [&str; 12] = [
    "xSmall",
    "small",
    "medium",
    "large",
    "xLarge",
    "xxLarge",
    "xxxLarge",
    "accessibility1",
    "accessibility2",
    "accessibility3",
    "accessibility4",
    "accessibility5",
];

impl Look {
    /// Takes an option of the command line. Returns false for others.
    pub fn take(&mut self, name: &str, value: &mut dyn FnMut() -> Result<String>) -> Result<bool> {
        let list = |s: String| s.split(',').map(|s| s.trim().to_string()).collect();
        match name {
            "--size" => self.sizes = list(value()?),
            "--scheme" => self.schemes = list(value()?),
            "--text-size" => self.text_sizes = list(value()?),
            "--language" => self.languages = list(value()?),
            "--scale" => self.scale = Some(value()?.parse().map_err(|_| "--scale needs a number".to_string())?),
            "--do" => self.script.push(value()?),
            "--script" => {
                let file = value()?;
                self.script.push(std::fs::read_to_string(&file).map_err(|e| format!("cannot read {file}: {e}"))?);
            }
            "--tree" => self.tree = Some("text".into()),
            "--tree=json" | "--json" => self.tree = Some("json".into()),
            "--views" => self.views = true,
            "--out" => self.out = Some(value()?.into()),
            "--window" => self.window = true,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The combinations of all that was asked for, one line for each.
    fn devices(&self) -> Result<Vec<String>> {
        let or = |list: &[String], default: &str| if list.is_empty() { vec![default.to_string()] } else { list.to_vec() };
        let (sizes, schemes) = (or(&self.sizes, "iphone"), or(&self.schemes, "light"));
        let (texts, languages) = (or(&self.text_sizes, "large"), or(&self.languages, "en"));
        let scale = self.scale.unwrap_or(2.0);
        if !(0.5..=4.0).contains(&scale) {
            return Err("--scale goes from 0.5 to 4".into());
        }
        let mut out = Vec::new();
        for size in &sizes {
            let own = size.split_once('x').and_then(|(w, h)| Some((w.parse::<f64>().ok()?, h.parse::<f64>().ok()?)));
            let known = DEVICES.iter().find(|d| d.0 == size).map(|d| (d.1, d.2, d.3, d.4, d.5));
            let (width, height, top, bottom, side) = known
                .or(own.filter(|(w, h)| (1.0..=4000.0).contains(w) && (1.0..=4000.0).contains(h)).map(|(w, h)| (w, h, 0.0, 0.0, 0.0)))
                .ok_or_else(|| {
                    let names: Vec<&str> = DEVICES.iter().map(|d| d.0).collect();
                    format!("unknown size {size:?}: use {} or one such as 300x200", names.join(", "))
                })?;
            for scheme in &schemes {
                if scheme != "light" && scheme != "dark" {
                    return Err(format!("unknown scheme {scheme:?}: use light, dark or light,dark"));
                }
                for text in &texts {
                    let index = TEXT_SIZES.iter().position(|t| t.eq_ignore_ascii_case(text));
                    let index = index.ok_or_else(|| format!("unknown text size {text:?}: use {}", TEXT_SIZES.join(", ")))?;
                    for language in &languages {
                        // Only what differs is worth a name.
                        let parts = [(sizes.len(), size), (schemes.len(), scheme), (texts.len(), text), (languages.len(), language)];
                        let name: Vec<&str> = parts.into_iter().filter(|(n, _)| *n > 1).map(|(_, s)| s.as_str()).collect();
                        out.push(format!("device\t{}\t{width}\t{height}\t{top}\t{bottom}\t{side}\t{scale}\t{scheme}\t{index}\t{language}", name.join(", ")));
                    }
                }
            }
        }
        Ok(out)
    }

    /// What the app reads.
    fn plan(&self, out: &Path) -> Result<String> {
        let mut plan = vec![format!("out\t{}", out.display())];
        plan.extend(self.devices()?);
        plan.extend(self.preview.iter().map(|p| format!("preview\t{p}")));
        if !self.script.is_empty() {
            plan.push(format!("script\t{}", self.script.join("\n").replace('\t', " ").replace('\\', "\\\\").replace('\n', "\\n")));
        }
        plan.extend(self.tree.iter().map(|t| format!("tree\t{t}")));
        if self.views {
            plan.push("views".into());
        }
        Ok(plan.join("\n"))
    }
}

pub fn snapshot(app: &App, o: &Options) -> Result<()> {
    draw(app, o, "snapshots")
}
/// All previews in light and dark, unless something else was asked for.
pub fn preview(app: &App, o: &Options) -> Result<()> {
    let mut o = o.clone();
    if o.look.schemes.is_empty() {
        o.look.schemes = vec!["light".into(), "dark".into()];
    }
    o.look.preview.get_or_insert_default();
    draw(app, &o, "previews")
}

fn draw(app: &App, o: &Options, folder: &str) -> Result<()> {
    let out = match &o.look.out {
        Some(out) => std::path::absolute(out).map_err(|e| e.to_string())?,
        None => app.output_dir(folder)?,
    };
    create_dir(&out)?;
    // An old picture must not be taken for a new one.
    if o.look.out.is_none() {
        for file in std::fs::read_dir(&out).into_iter().flatten().flatten() {
            let _ = std::fs::remove_file(file.path());
        }
    }
    let plan = app.output_dir("plans")?.join(folder);
    write(&plan, &o.look.plan(&out)?)?;
    let o = Options { release: false, ..o.clone() };
    check(build(app, &o, None, &["--bin", &app.bin]).arg("--quiet"))?;
    let mut c = Command::new(app.artifact(None, &o, &app.bin));
    let status = c.env("RUSTUI_HEADLESS", &plan).current_dir(&app.dir).status().map_err(|e| format!("cannot run the app: {e}"))?;
    if status.success() { Ok(()) } else { Err("not everything worked".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_multiply() {
        let mut look = Look::default();
        let mut values = ["iphone, 300x200", "light,dark", "tap \"A\\n\"\nback"].into_iter().map(String::from);
        for name in ["--size", "--scheme", "--do"] {
            assert!(look.take(name, &mut || Ok(values.next().unwrap())).unwrap());
        }
        assert!(!look.take("--other", &mut || unreachable!()).unwrap());
        let plan = look.plan(Path::new("/out")).unwrap();
        let lines: Vec<&str> = plan.lines().collect();
        assert_eq!(lines.len(), 6);
        assert_eq!(lines[1], "device\tiphone, light\t402\t874\t62\t34\t0\t2\tlight\t3\ten");
        assert_eq!(lines[4], "device\t300x200, dark\t300\t200\t0\t0\t0\t2\tdark\t3\ten");
        assert_eq!(lines[5], "script\ttap \"A\\\\n\"\\nback");
        look.sizes = vec!["watch".into()];
        assert!(look.plan(Path::new("/out")).unwrap_err().contains("iphone-se"));
    }
}
