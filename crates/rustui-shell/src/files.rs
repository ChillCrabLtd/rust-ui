//! Keeps values in a file on computers, next to the settings of other apps. It
//! can be read and changed with any editor.

use rustui_core::storage::{self, KeyValueStore, StoredValue};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use toml::{Table, Value};

struct File {
    path: Option<PathBuf>,
    content: RefCell<Table>,
    /// Gets the text after each change, where the system keeps it.
    saved: fn(String),
}
impl File {
    fn read(&self) {
        let text = self.path.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
        if let Some(content) = text.and_then(|t| t.parse().ok()) {
            self.content.replace(content);
        }
    }
    fn write(&self) {
        (self.saved)(self.content.borrow().to_string());
        let Some(path) = &self.path else { return };
        let new = path.with_extension("new");
        let text = self.content.borrow().to_string();
        let folder = path.parent().map_or(Ok(()), std::fs::create_dir_all);
        if let Err(e) = folder.and_then(|()| std::fs::write(&new, text)).and_then(|()| std::fs::rename(&new, path)) {
            eprintln!("rustui: {} was not saved: {e}", path.display());
        }
    }
}
fn to_toml(value: &StoredValue) -> Value {
    match value {
        StoredValue::Bool(v) => Value::Boolean(*v),
        StoredValue::Int(v) => Value::Integer(*v),
        StoredValue::Double(v) => Value::Float(*v),
        StoredValue::String(v) => Value::String(v.clone()),
        StoredValue::Data(v) => Value::Array(v.iter().map(|b| Value::Integer((*b).into())).collect()),
        StoredValue::List(v) => Value::Array(v.iter().map(to_toml).collect()),
    }
}
fn from_toml(value: &Value) -> Option<StoredValue> {
    Some(match value {
        Value::Boolean(v) => StoredValue::Bool(*v),
        Value::Integer(v) => StoredValue::Int(*v),
        Value::Float(v) => StoredValue::Double(*v),
        Value::String(v) => StoredValue::String(v.clone()),
        Value::Array(v) => StoredValue::List(v.iter().map(from_toml).collect::<Option<_>>()?),
        _ => return None,
    })
}

/// The part of the file for the app or for its window.
struct Part {
    file: Rc<File>,
    name: &'static str,
}
impl KeyValueStore for Part {
    fn get(&self, key: &str) -> Option<StoredValue> {
        from_toml(self.file.content.borrow().get(self.name)?.get(key)?)
    }
    fn set(&self, key: &str, value: Option<&StoredValue>) {
        {
            let mut content = self.file.content.borrow_mut();
            let part = content.entry(self.name).or_insert_with(|| Value::Table(Table::new()));
            let Some(part) = part.as_table_mut() else { return };
            match value {
                None => part.remove(key),
                Some(v) => part.insert(key.into(), to_toml(v)),
            };
        }
        self.file.write();
    }
}

/// Settings in the folder of the app, and what the window looked like in the state
/// that Android saves with it.
#[cfg(target_os = "android")]
pub fn connect_android(folder: Option<PathBuf>, scene: &str, saved: fn(String)) {
    let settings = File { path: folder.map(|f| f.join("settings.toml")), content: RefCell::default(), saved: |_| {} };
    settings.read();
    storage::set_app_store(Part { file: Rc::new(settings), name: "app" });
    let scene = File { path: None, content: RefCell::new(scene.parse().unwrap_or_default()), saved };
    storage::set_scene_store(Part { file: Rc::new(scene), name: "scene" });
}

/// The folder for the settings of this app, by the name of its program.
#[cfg(not(target_os = "android"))]
fn folder() -> Option<PathBuf> {
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = match () {
        () if cfg!(target_os = "macos") => home()?.join("Library/Application Support"),
        () if cfg!(windows) => std::env::var_os("APPDATA")?.into(),
        () => std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| Some(home()?.join(".config")))?,
    };
    Some(base.join(std::env::current_exe().ok()?.file_stem()?))
}
#[cfg(not(target_os = "android"))]
pub fn connect() {
    use_file(folder().map(|f| f.join("settings.toml")));
}
#[cfg(not(target_os = "android"))]
fn use_file(path: Option<PathBuf>) {
    let file = Rc::new(File { path, content: RefCell::default(), saved: |_| {} });
    file.read();
    storage::set_app_store(Part { file: file.clone(), name: "app" });
    storage::set_scene_store(Part { file, name: "scene" });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustui_core::storage::{AppStorage, Place};

    #[test]
    fn values_are_there_again_after_a_restart() {
        let path = std::env::temp_dir().join(format!("rustui-settings-{}/settings.toml", std::process::id()));
        let run = |f: fn()| {
            let path = path.clone();
            std::thread::spawn(move || {
                use_file(Some(path));
                f();
            })
            .join()
            .unwrap();
        };
        run(|| {
            assert_eq!(AppStorage::new(Place::App, "name", String::from("Nobody")).get(), "Nobody");
            AppStorage::new(Place::App, "name", String::new()).set("Ada");
            AppStorage::new(Place::App, "data", Vec::<u8>::new()).set(vec![1, 255]);
            AppStorage::new(Place::Scene, "size", 1.0).set(2.0);
            AppStorage::new(Place::Scene, "path", Vec::<String>::new()).set(vec!["a".to_string(), "b".to_string()]);
        });
        assert!(std::fs::read_to_string(&path).unwrap().contains("name = \"Ada\""));
        run(|| {
            assert_eq!(AppStorage::new(Place::App, "name", String::new()).get(), "Ada");
            assert_eq!(AppStorage::new(Place::App, "data", Vec::<u8>::new()).get(), [1, 255]);
            assert_eq!(AppStorage::new(Place::Scene, "size", 1.0).get(), 2.0);
            assert_eq!(AppStorage::new(Place::Scene, "path", Vec::<String>::new()).get(), ["a", "b"]);
            assert_eq!(AppStorage::new(Place::App, "size", 1.0).get(), 1.0);
        });
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
