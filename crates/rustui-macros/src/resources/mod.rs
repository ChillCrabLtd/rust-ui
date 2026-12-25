//! Reads an app's resource folder and writes the constants that name what is
//! in it. Problems do not stop the rest from being generated, so that one bad
//! file does not make every other name unknown as well.

mod assets;
mod drawings;
mod strings;

use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub fn expand(input: TokenStream) -> syn::Result<TokenStream> {
    let folder = if input.is_empty() { "resources".into() } else { syn::parse2::<syn::LitStr>(input)?.value() };
    let root = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from).unwrap_or_default();
    let mut out = Output::new(&root);
    out.read_folder(&root.join(&folder), &folder);
    Ok(out.finish())
}

/// What has been generated so far.
struct Output<'a> {
    root: &'a Path,
    /// Constants of `Color`, `ImageResource` and `LocalizedStringResource`, by name.
    colors: BTreeMap<String, Item>,
    images: BTreeMap<String, Item>,
    strings: BTreeMap<String, Item>,
    catalog: Option<TokenStream>,
    fonts: Vec<TokenStream>,
    /// Files whose changes must cause a new build.
    watched: Vec<String>,
    errors: Vec<String>,
}
struct Item {
    /// Where it comes from, for messages.
    origin: String,
    code: TokenStream,
}

type Result<T> = std::result::Result<T, String>;

impl<'a> Output<'a> {
    fn new(root: &'a Path) -> Self {
        let (colors, images, strings) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        Output { root, colors, images, strings, catalog: None, fonts: Vec::new(), watched: Vec::new(), errors: Vec::new() }
    }

    fn read_folder(&mut self, folder: &Path, name: &str) {
        if !folder.is_dir() {
            return self.error(
                folder,
                format!(
                    "there is no `{name}` folder next to Cargo.toml; create it, and put `colors.toml`, `images/`, `icons/`, `fonts/` or `strings/en.toml` in it"
                ),
            );
        }
        for path in self.entries(folder) {
            match file_name(&path) {
                "colors.toml" => {
                    if let Err(e) = self.read_colors(&path) {
                        self.error(&path, e);
                    }
                }
                "images" if path.is_dir() => self.read_images(&path),
                "icons" if path.is_dir() => self.read_icons(&path),
                "fonts" if path.is_dir() => self.read_fonts(&path),
                "strings" if path.is_dir() => {
                    let source = self.source_language();
                    self.read_strings(&path, &source);
                }
                // For the package, not for code.
                "icon.png" | "icon.dark.png" => {}
                _ => self.error(
                    &path,
                    "only `colors.toml`, `images/`, `icons/`, `fonts/`, `strings/`, `icon.png` and `icon.dark.png` are read from this folder; keep other files elsewhere and load them with `include_bytes!`",
                ),
            }
        }
    }

    /// The language the app is written in: `language` under
    /// `[package.metadata.rustui]`, or else English.
    fn source_language(&self) -> String {
        let manifest = std::fs::read_to_string(self.root.join("Cargo.toml")).ok().and_then(|t| t.parse::<toml::Table>().ok());
        let language = manifest.as_ref().and_then(|m| m.get("package")?.get("metadata")?.get("rustui")?.get("language")?.as_str());
        language.unwrap_or("en").into()
    }

    /// The files in a folder in a fixed order, without hidden ones.
    fn entries(&mut self, folder: &Path) -> Vec<PathBuf> {
        let read = std::fs::read_dir(folder).and_then(|d| d.map(|e| Ok(e?.path())).collect::<std::io::Result<Vec<_>>>());
        let mut paths = read.unwrap_or_else(|e| {
            self.error(folder, e);
            Vec::new()
        });
        paths.retain(|p| !file_name(p).starts_with('.'));
        paths.sort();
        paths
    }

    fn toml(&mut self, path: &Path) -> Result<toml::Table> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        self.watched.push(utf8(path)?);
        text.parse().map_err(|e| format!("{e}"))
    }

    fn origin(&self, path: &Path) -> String {
        path.strip_prefix(self.root).unwrap_or(path).display().to_string()
    }

    fn error(&mut self, path: &Path, message: impl std::fmt::Display) {
        let path = path.strip_prefix(self.root).unwrap_or(path);
        self.errors.push(format!("{}: {message}", path.display()));
    }

    fn finish(self) -> TokenStream {
        let Output { colors, images, strings, catalog, fonts, watched, errors, .. } = self;
        let checks = colors.iter().map(|(name, item)| {
            let (name, message) = (constant(name), format!("{}: `Color::{name}` is a built-in colour; rename this one", item.origin));
            quote!(
                const _: () = ::core::assert!(::rustui::style::Color::#name.same(&<::rustui::style::Color as AppColors>::#name), #message);
            )
        });
        let checks = quote!(#(#checks)*);
        let [colors, images, strings] = [colors, images, strings].map(|items| {
            let code = items.into_values().map(|i| i.code);
            quote!(#(#code)*)
        });
        quote! {
            /// Names for the files in the app's resource folder. Bring them into
            /// scope in other modules with `use crate::app_resources::*`.
            pub mod app_resources {
                #[allow(unused_imports)]
                pub use self::generated::{AppColors as _, AppImages as _, AppStrings as _};

                // Public because rustc suggests importing the traits from here.
                #[doc(hidden)]
                #[allow(dead_code, clippy::excessive_precision)]
                pub mod generated {
                    pub trait AppColors { #colors }
                    impl AppColors for ::rustui::style::Color {}
                    pub trait AppImages { #images }
                    impl AppImages for ::rustui::resource::ImageResource {}
                    pub trait AppStrings { #strings }
                    impl AppStrings for ::rustui::resource::LocalizedStringResource {}
                    #checks
                    #catalog
                    #(#fonts)*
                    #(const _: &[u8] = ::core::include_bytes!(#watched);)*
                    #(const _: () = ::core::compile_error!(#errors);)*
                }
            }
            #[allow(unused_imports)]
            use self::app_resources::*;
        }
    }
}

fn file_name(path: &Path) -> &str {
    path.file_name().and_then(|n| n.to_str()).unwrap_or_default()
}
fn extension(path: &Path) -> &str {
    path.extension().and_then(|n| n.to_str()).unwrap_or_default()
}
/// A file that says under which licence the others are.
fn is_notice(path: &Path) -> bool {
    ["txt", "md"].contains(&extension(path))
}
fn utf8(path: &Path) -> Result<String> {
    path.to_str().map(String::from).ok_or("the path has to be valid UTF-8".into())
}

fn insert(items: &mut BTreeMap<String, Item>, name: String, item: Item) -> Result<()> {
    match items.get(&name) {
        Some(other) => Err(format!("this gets the same name in code as {}: `{name}`; rename one of them", other.origin)),
        None => {
            items.insert(name, item);
            Ok(())
        }
    }
}

/// A name for code: `brand-color`, `brandColor` and `BrandColor` are
/// all `brand_color`.
fn snake_case(name: &str) -> Result<String> {
    let mut out = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            if !out.is_empty() && !out.ends_with('_') {
                out.push('_');
            }
            continue;
        }
        if let Some(&before) = i.checked_sub(1).and_then(|i| chars.get(i)) {
            let next_is_lower = chars.get(i + 1).is_some_and(|c| c.is_lowercase());
            let starts_word = c.is_uppercase() && (before.is_lowercase() || before.is_numeric() || (before.is_uppercase() && next_is_lower));
            if (starts_word || (c.is_alphabetic() && before.is_numeric())) && !out.ends_with('_') {
                out.push('_');
            }
        }
        out.extend(c.to_lowercase());
    }
    let out = out.trim_end_matches('_');
    let out = if out.starts_with(char::is_numeric) { format!("_{out}") } else { out.into() };
    if syn::parse_str::<Ident>(&out.to_uppercase()).is_err() {
        return Err(format!("`{name}` cannot be made into a name for code; use letters and digits"));
    }
    Ok(out)
}
/// The constant for a name in snake case.
fn constant(name: &str) -> Ident {
    Ident::new(&name.to_uppercase(), Span::call_site())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Generates from files written to a folder of their own, and returns the
    /// code and the errors.
    pub fn generate(test: &str, files: &[(&str, &str)]) -> (String, Vec<String>) {
        let root = std::env::temp_dir().join(format!("rustui-resources-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("resources")).unwrap();
        for (path, content) in files {
            let path = root.join("resources").join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        let mut out = Output::new(&root);
        out.read_folder(&root.join("resources"), "resources");
        let errors = out.errors.clone();
        let code = out.finish().to_string();
        std::fs::remove_dir_all(&root).unwrap();
        (code, errors)
    }

    #[test]
    fn names_are_the_same_however_words_are_separated() {
        for (name, expected) in [
            ("accent-color", "accent_color"),
            ("icon24Bold", "icon24_bold"),
            ("My Color", "my_color"),
            ("URLTint", "url_tint"),
            ("snake_case_name", "snake_case_name"),
            ("A.dot", "a_dot"),
            ("p3in", "p3_in"),
            ("3dcolor", "_3_dcolor"),
        ] {
            assert_eq!(snake_case(name).unwrap(), expected);
        }
        assert!(snake_case("--").is_err());
    }

    #[test]
    fn files_that_would_be_ignored_are_errors() {
        let (_, errors) = generate("files", &[("logo.png", ""), ("strings.toml", ""), ("icon.png", ""), (".DS_Store", "")]);
        assert_eq!(errors.len(), 2, "{errors:#?}");
        assert!(errors[0].starts_with("resources/logo.png: only `colors.toml`, `images/`, `icons/`"), "{errors:#?}");
    }
}
