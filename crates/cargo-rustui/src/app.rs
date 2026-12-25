//! What packaging needs to know about an app, from its `Cargo.toml` and
//! `resources`.

use crate::*;
use serde_json::Value;

pub struct App {
    pub package: String,
    /// The folder of its `Cargo.toml`.
    pub dir: PathBuf,
    /// Name of the library crate, with underscores.
    pub lib: String,
    pub bin: String,
    pub title: String,
    pub identifier: String,
    pub version: String,
    /// A number that goes up with each upload to a store.
    pub build: u64,
    /// Languages the app is translated into, starting with its own.
    pub languages: Vec<String>,
    pub portrait: bool,
    pub landscape: bool,
    /// Android's names of what the app asks for.
    pub permissions: Vec<String>,
    /// Links that start with one of these and a colon open the app.
    pub url_schemes: Vec<String>,
    /// Added to the Info.plist.
    pub info_plist: serde_json::Map<String, Value>,
    pub icon: Option<PathBuf>,
    pub dark_icon: Option<PathBuf>,
    pub target_dir: PathBuf,
}
impl App {
    /// The package with this name, or the only app around.
    pub fn load(package: Option<&str>) -> Result<App> {
        let json = capture(cargo().args(["metadata", "--format-version", "1", "--no-deps"]))?;
        let metadata: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        let packages = metadata["packages"].as_array().ok_or("cargo metadata has no packages")?;
        let here = std::env::current_dir().and_then(|d| d.canonicalize()).unwrap_or_default();
        let target_dir = metadata["target_directory"].as_str().ok_or("cargo metadata has no target directory")?;
        App::from(choose(packages, package, &here)?, target_dir.into())
    }

    fn from(p: &Value, target_dir: PathBuf) -> Result<App> {
        let package = p["name"].as_str().unwrap_or_default().to_string();
        let target = |kind: &str| {
            let targets = p["targets"].as_array()?;
            let t = targets.iter().find(|t| t["kind"].as_array().is_some_and(|k| k.iter().any(|k| k == kind)))?;
            t["name"].as_str().map(String::from)
        };
        let settings = &p["metadata"]["rustui"];
        let text = |key: &str| settings[key].as_str().map(String::from);
        let list = |key: &str| -> Option<Vec<String>> { Some(settings[key].as_array()?.iter().filter_map(|v| Some(v.as_str()?.into())).collect()) };
        let orientations = list("orientations").unwrap_or(vec!["portrait".into(), "landscape".into()]);
        if let Some(other) = orientations.iter().find(|o| *o != "portrait" && *o != "landscape") {
            return Err(format!("unknown orientation {other:?}: use \"portrait\" and \"landscape\""));
        }
        let url_schemes = list("url_schemes").unwrap_or_default();
        let is_scheme = |s: &String| {
            s.starts_with(|c: char| c.is_ascii_lowercase()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c))
        };
        if let Some(other) = url_schemes.iter().find(|s| !is_scheme(s)) {
            return Err(format!("{other:?} cannot be a URL scheme: use small letters, digits, `+`, `-` and `.`, such as \"my-app\""));
        }
        let dir = folder(p);
        Ok(App {
            lib: target("cdylib").ok_or(format!("{package} needs a library with crate-type = [\"cdylib\", \"rlib\"]"))?.replace('-', "_"),
            bin: target("bin").ok_or(format!("{package} needs a src/main.rs"))?,
            title: text("title").unwrap_or(package.clone()),
            identifier: text("identifier").ok_or("set `identifier` under [package.metadata.rustui]")?,
            version: p["version"].as_str().unwrap_or("0.1.0").into(),
            build: settings["build"].as_u64().unwrap_or(1),
            languages: languages(&dir, text("language").unwrap_or("en".into())),
            portrait: orientations.iter().any(|o| o == "portrait"),
            landscape: orientations.iter().any(|o| o == "landscape"),
            permissions: list("permissions").unwrap_or_default(),
            url_schemes,
            info_plist: settings["info_plist"].as_object().cloned().unwrap_or_default(),
            icon: icon(&dir, "icon.png")?,
            dark_icon: icon(&dir, "icon.dark.png")?,
            package,
            dir,
            target_dir,
        })
    }

    pub fn artifact(&self, triple: Option<&str>, o: &Options, file: &str) -> PathBuf {
        self.target_dir.join(triple.unwrap_or_default()).join(if o.release { "release" } else { "debug" }).join(file)
    }
    /// A folder for what is made for a platform.
    pub fn output_dir(&self, platform: &str) -> Result<PathBuf> {
        let dir = self.target_dir.join("rustui").join(platform);
        create_dir(&dir)?;
        Ok(dir)
    }
}

fn folder(package: &Value) -> PathBuf {
    Path::new(package["manifest_path"].as_str().unwrap_or_default()).parent().unwrap_or(Path::new("")).to_path_buf()
}

fn choose<'a>(packages: &'a [Value], name: Option<&str>, here: &Path) -> Result<&'a Value> {
    if let Some(name) = name {
        return packages.iter().find(|p| p["name"] == name).ok_or(format!("no package named {name}"));
    }
    let apps: Vec<&Value> = packages.iter().filter(|p| p["metadata"]["rustui"]["identifier"].is_string()).collect();
    if let Some(app) = apps.iter().find(|p| folder(p).canonicalize().is_ok_and(|d| here.starts_with(d))) {
        return Ok(app);
    }
    match &apps[..] {
        [] => Err("there is no app here. An app has an `identifier` under [package.metadata.rustui]; cargo rustui new creates one".into()),
        [app] => Ok(app),
        several => {
            let names: Vec<&str> = several.iter().filter_map(|p| p["name"].as_str()).collect();
            Err(format!("choose an app with --package: {}", names.join(", ")))
        }
    }
}

/// The languages an app is translated into, after the one it is written in.
/// The system needs them to offer a language setting.
fn languages(dir: &Path, source: String) -> Vec<String> {
    let files = std::fs::read_dir(dir.join("resources/strings")).into_iter().flatten().flatten();
    let names = files.filter_map(|f| f.file_name().to_str()?.strip_suffix(".toml").map(String::from));
    let others: std::collections::BTreeSet<String> = names.filter(|l| *l != source && !l.starts_with('.')).collect();
    std::iter::once(source).chain(others).collect()
}

fn icon(dir: &Path, name: &str) -> Result<Option<PathBuf>> {
    let path = dir.join("resources").join(name);
    let Ok(bytes) = std::fs::read(&path) else { return Ok(None) };
    match png_size(&bytes) {
        Some((1024, 1024)) => Ok(Some(path)),
        Some((w, h)) => Err(format!("{} is {w} × {h} pixels; an icon has to be 1024 × 1024", path.display())),
        None => Err(format!("{} is not a PNG image", path.display())),
    }
}
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let header = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n")?.get(8..16)?;
    let (w, h) = header.split_at(4);
    Some((u32::from_be_bytes(w.try_into().ok()?), u32::from_be_bytes(h.try_into().ok()?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn package(name: &str, settings: Value) -> Value {
        json!({
            "name": name, "version": "1.2.0", "manifest_path": format!("/apps/{name}/Cargo.toml"), "metadata": { "rustui": settings },
            "targets": [{ "kind": ["cdylib", "rlib"], "name": name }, { "kind": ["bin"], "name": name }],
        })
    }

    #[test]
    fn the_only_app_is_found_without_its_name() {
        let library = package("library", Value::Null);
        let notes = package("notes", json!({ "identifier": "com.example.notes" }));
        let chat = package("chat", json!({ "identifier": "com.example.chat" }));
        let nowhere = Path::new("/");
        assert_eq!(choose(&[library.clone(), notes.clone()], None, nowhere).unwrap()["name"], "notes");
        assert!(choose(std::slice::from_ref(&library), None, nowhere).unwrap_err().contains("cargo rustui new"));
        assert!(choose(&[notes.clone(), chat.clone()], None, nowhere).unwrap_err().ends_with("notes, chat"));
        assert_eq!(choose(&[notes, chat], Some("chat"), nowhere).unwrap()["name"], "chat");
    }

    #[test]
    fn settings_have_defaults() {
        let app = App::from(&package("my-app", json!({ "identifier": "com.example.app" })), "/target".into()).unwrap();
        assert_eq!((app.lib.as_str(), app.title.as_str(), app.build), ("my_app", "my-app", 1));
        assert!(app.portrait && app.landscape && app.icon.is_none());
        let fixed = json!({ "identifier": "com.example.app", "orientations": ["portrait"], "build": 7 });
        let app = App::from(&package("app", fixed), "/target".into()).unwrap();
        assert!(app.portrait && !app.landscape && app.build == 7);
        let links = |s: &str| App::from(&package("app", json!({ "identifier": "com.example.app", "url_schemes": [s] })), "/target".into());
        assert_eq!(links("my-app").unwrap().url_schemes, ["my-app"]);
        assert!(links("my-app://").is_err() && links("MyApp").is_err());
        let wrong = json!({ "identifier": "com.example.app", "orientations": ["sideways"] });
        assert!(App::from(&package("app", wrong), "/target".into()).is_err());
    }

    #[test]
    fn the_size_of_an_icon_is_read() {
        let bytes = [b"\x89PNG\r\n\x1a\n".as_slice(), b"\0\0\0\x0dIHDR", &1024u32.to_be_bytes(), &512u32.to_be_bytes(), &[8, 6]].concat();
        assert_eq!(png_size(&bytes), Some((1024, 512)));
        assert_eq!(png_size(b"GIF89a"), None);
    }
}
