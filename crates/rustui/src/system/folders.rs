//! Where an app keeps its files.

use std::path::PathBuf;

/// What the user has made, like Swift's `URL.documentsDirectory`. It is backed up.
/// On computers this is the user's own folder for documents.
pub fn documents_directory() -> PathBuf {
    made(if cfg!(target_os = "android") { data().join("documents") } else { home().join("Documents") })
}
/// What the app needs and the user does not see, such as a database. It is backed
/// up.
pub fn application_support_directory() -> PathBuf {
    made(match () {
        () if cfg!(target_os = "ios") => home().join("Library/Application Support"),
        () if cfg!(target_os = "macos") => home().join("Library/Application Support").join(program()),
        () if cfg!(target_os = "android") => data(),
        () => folder("XDG_DATA_HOME", ".local/share"),
    })
}
/// What can be made or loaded again. The system deletes it when space is short.
pub fn caches_directory() -> PathBuf {
    made(match () {
        () if cfg!(target_os = "ios") => home().join("Library/Caches"),
        () if cfg!(target_os = "macos") => home().join("Library/Caches").join(program()),
        () if cfg!(target_os = "android") => cache(),
        () => folder("XDG_CACHE_HOME", ".cache"),
    })
}
/// What is needed for a moment.
pub fn temporary_directory() -> PathBuf {
    if cfg!(target_os = "android") { caches_directory() } else { made(std::env::temp_dir()) }
}

/// On iOS this is the app's own place.
fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(std::env::temp_dir)
}
fn folder(variable: &str, usual: &str) -> PathBuf {
    let base = std::env::var_os(variable).filter(|v| !v.is_empty()).map_or_else(|| home().join(usual), PathBuf::from);
    base.join(program())
}
fn program() -> String {
    let path = std::env::current_exe().unwrap_or_default();
    path.file_stem().map_or("app".into(), |n| n.to_string_lossy().into_owned())
}
/// The one that Android gives the app.
fn data() -> PathBuf {
    #[cfg(target_os = "android")]
    return crate::shell::data_directory().unwrap_or_else(std::env::temp_dir);
    #[cfg(not(target_os = "android"))]
    home()
}
/// The one that Android empties by itself.
fn cache() -> PathBuf {
    #[cfg(target_os = "android")]
    return crate::shell::cache_directory().unwrap_or_else(std::env::temp_dir);
    #[cfg(not(target_os = "android"))]
    home()
}
fn made(folder: PathBuf) -> PathBuf {
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("rustui: there is no folder {}: {e}", folder.display());
    }
    folder
}
