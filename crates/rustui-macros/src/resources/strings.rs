//! Translations: one TOML file for each language, with plurals and values.

use super::*;
use quote::format_ident;
use toml::Value;

const CATEGORIES: [(&str, &str); 6] = [("zero", "Zero"), ("one", "One"), ("two", "Two"), ("few", "Few"), ("many", "Many"), ("other", "Other")];

/// A piece of a text with values in it.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Text(String),
    Argument(usize),
    Plural(usize, Vec<(&'static str, Vec<Piece>)>),
}

/// What is known about a string from all the files together.
struct Entry {
    /// As it is written in the first file that has it.
    key: String,
    origin: String,
    /// What to call it in code, if the key is a name rather than a text.
    symbol: Option<String>,
    /// Names of the values, in the order code gives them.
    names: Vec<String>,
    /// One for each language, empty when missing.
    translations: Vec<Vec<Piece>>,
}

impl Output<'_> {
    /// Reads `strings/en.toml`, `strings/vi.toml` and so on. `source` is the
    /// language the app is written in.
    pub(super) fn read_strings(&mut self, folder: &Path, source: &str) {
        let mut files = Vec::new();
        for path in self.entries(folder) {
            let language = path.file_stem().and_then(|n| n.to_str()).unwrap_or_default().to_string();
            let is_tag = language.split('-').all(|p| (1..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()));
            if extension(&path) != "toml" || !is_tag {
                self.error(&path, "only files named after a language are read from here, such as `vi.toml` or `pt-BR.toml`");
                continue;
            }
            match self.toml(&path) {
                Ok(table) => files.push((language, path, table)),
                Err(e) => self.error(&path, e),
            }
        }
        // The language the app is written in comes first, and names the values.
        files.sort_by_key(|(language, ..)| language != source);
        let has_source = files.first().is_some_and(|f| f.0 == source);
        let mut languages: Vec<&str> = files.iter().map(|f| &f.0[..]).collect();
        if !has_source {
            languages.insert(0, source);
        }

        let mut entries: BTreeMap<String, Entry> = BTreeMap::new();
        for (i, (_, path, table)) in files.iter().enumerate() {
            let mut texts = Vec::new();
            if let Err(e) = flatten("", table, &mut texts) {
                self.error(path, e);
            }
            let origin = self.origin(path);
            for (key, value) in texts {
                let index = i + usize::from(!has_source);
                if let Err(e) = add(&mut entries, &key, value, index, languages.len(), &origin) {
                    self.error(path, format!("\"{key}\": {e}"));
                }
            }
        }

        for (lookup, entry) in &mut entries {
            if entry.translations[0].is_empty() {
                if entry.symbol.is_some() {
                    self.errors.push(format!("{}: \"{}\" also needs a text in {source}.toml, the language the app is written in", entry.origin, entry.key));
                }
                // A text is its own translation.
                let mut names = entry.names.clone();
                entry.translations[0] = format(&entry.key, &mut names, false).unwrap_or_default();
            }
            if let Err(e) = self.symbol(lookup, entry) {
                self.errors.push(format!("{}: \"{}\": {e}", entry.origin, entry.key));
            }
        }
        // Sorted by the keys that are looked up, which `BTreeMap` takes care of.
        let strings = entries.iter().map(|(lookup, entry)| {
            let translations = entry.translations.iter().map(|t| pieces(t));
            quote!((#lookup, &[#(#translations),*]))
        });
        self.catalog = Some(quote! {
            static CATALOG: ::rustui::resource::StringCatalog = ::rustui::resource::StringCatalog {
                languages: &[#(#languages),*],
                strings: &[#(#strings),*],
            };
            ::rustui::resource::inventory::submit! { ::rustui::resource::Registered(&CATALOG) }
        });
    }

    /// Adds the constant, or the function if there are values to fill in.
    fn symbol(&mut self, lookup: &str, entry: &Entry) -> Result<()> {
        let Some(name) = &entry.symbol else { return Ok(()) };
        let doc = format!("\"{}\"", preview(&entry.translations[0], &entry.names));
        let resource = quote!(::rustui::resource::LocalizedStringResource);
        let code = if entry.names.is_empty() {
            let constant = constant(name);
            quote! {
                #[doc = #doc]
                const #constant: #resource = #resource::generated(&CATALOG, #lookup, ::std::vec::Vec::new());
            }
        } else {
            // Names a method of every type, or of this one, already has.
            const TAKEN: [&str; 11] = ["clone", "eq", "fmt", "formatted", "from", "generated", "interpolated", "into", "ne", "resolve", "to_string"];
            if TAKEN.contains(&name.as_str()) || syn::parse_str::<Ident>(name).is_err() {
                return Err(format!("the name `{name}` is taken in Rust; use another key"));
            }
            let function = format_ident!("{name}");
            let parameters: Vec<Ident> = entry.names.iter().map(|n| format_ident!("{n}")).collect();
            quote! {
                #[doc = #doc]
                fn #function(#(#parameters: impl ::core::convert::Into<::rustui::resource::Argument>),*) -> #resource {
                    #resource::generated(&CATALOG, #lookup, ::std::vec![#(::core::convert::Into::into(#parameters)),*])
                }
            }
        };
        insert(&mut self.strings, name.clone(), Item { origin: format!("\"{}\"", entry.key), code })
    }
}

/// Lists the texts of a file. Tables such as `[cart]` only group names:
/// `title` in it is `cart.title`.
fn flatten<'a>(prefix: &str, table: &'a toml::Table, out: &mut Vec<(String, &'a Value)>) -> Result<()> {
    for (k, value) in table {
        let key = format!("{prefix}{k}");
        match value {
            Value::String(_) => out.push((key, value)),
            Value::Table(t) if is_text(t) => out.push((key, value)),
            Value::Table(t) if is_name(k) => flatten(&format!("{key}."), t, out)?,
            _ => return Err(format!("\"{key}\": write a text, or plural forms such as {{ one = \"…\", other = \"…\" }}")),
        }
    }
    Ok(())
}
/// Whether a table is one text with plurals, not a group of texts.
fn is_text(table: &toml::Table) -> bool {
    table.get("text").is_some_and(Value::is_str) || (!table.is_empty() && table.keys().all(|k| CATEGORIES.iter().any(|c| c.0 == k)))
}
/// Keys like `greeting` or `cart.title` can only be names, not texts.
fn is_name(key: &str) -> bool {
    key.starts_with(|c: char| c.is_ascii_lowercase()) && key.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

fn add(entries: &mut BTreeMap<String, Entry>, key: &str, value: &Value, index: usize, languages: usize, origin: &str) -> Result<()> {
    let symbol = if is_name(key) { Some(snake_case(key)?) } else { None };
    let mut names = Vec::new();
    let lookup = lookup(&format(key, &mut names, true)?, &names)?;
    let known = entries.get(&lookup);
    if symbol.is_some() {
        // The key says nothing about the values, so the first file decides.
        names = known.map(|e| e.names.clone()).unwrap_or_default();
    }
    let translation = read(value, &mut names, symbol.is_some() && known.is_none())?;
    let entry =
        entries.entry(lookup).or_insert_with(|| Entry { key: key.into(), origin: origin.into(), symbol, names, translations: vec![Vec::new(); languages] });
    if !entry.translations[index].is_empty() {
        return Err(format!("this is the same text to code as \"{}\"; remove one", entry.key));
    }
    entry.translations[index] = translation;
    Ok(())
}

/// The key as `ui!` writes it too, which does not know the names of values.
fn lookup(key: &[Piece], names: &[String]) -> Result<String> {
    let mut out = String::new();
    let mut count = 0;
    for piece in key {
        match piece {
            Piece::Text(text) if names.is_empty() => out.push_str(text),
            Piece::Text(text) => out.push_str(&text.replace('{', "{{").replace('}', "}}")),
            _ => {
                out.push_str("{}");
                count += 1;
            }
        }
    }
    if count == names.len() { Ok(out) } else { Err("give each value in a key a name of its own".into()) }
}

fn read(value: &Value, names: &mut Vec<String>, collect: bool) -> Result<Vec<Piece>> {
    let table = match value {
        Value::String(text) => return format(text, names, collect),
        Value::Table(table) => table,
        _ => return Err("this has to be a text".into()),
    };
    let Some(text) = table.get("text").and_then(Value::as_str) else {
        let forms = plural(table, names, collect)?;
        if names.is_empty() {
            return Err("a plural needs a value to count, such as {count}, in the text".into());
        }
        return Ok(vec![Piece::Plural(0, forms)]);
    };
    // `birds = { one = .. }` next to the text says how to write its {birds}.
    let mut out = format(text, names, collect)?;
    for (name, forms) in table.iter().filter(|(k, _)| *k != "text") {
        let index = names.iter().position(|n| n == name).ok_or(format!("there is no {{{name}}} in the text"))?;
        let forms = plural(forms.as_table().ok_or(format!("`{name}` needs plural forms"))?, names, false)?;
        for piece in out.iter_mut().filter(|p| **p == Piece::Argument(index)) {
            *piece = Piece::Plural(index, forms.clone());
        }
    }
    Ok(out)
}

fn plural(table: &toml::Table, names: &mut Vec<String>, collect: bool) -> Result<Vec<(&'static str, Vec<Piece>)>> {
    if let Some(k) = table.keys().find(|k| CATEGORIES.iter().all(|c| c.0 != *k)) {
        return Err(format!("`{k}` is not a plural form; use zero, one, two, few, many or other"));
    }
    // `other` has every value, so it decides their order.
    let other = table.get("other").and_then(Value::as_str).ok_or("a plural needs the form `other`")?;
    format(other, names, collect)?;
    let forms = CATEGORIES.iter().filter_map(|(name, variant)| table.get(*name).map(|text| (*variant, text)));
    forms.map(|(variant, text)| Ok((variant, format(text.as_str().ok_or("a plural form has to be a text")?, names, collect)?))).collect()
}

/// Splits a text at its values: `Hello {name}`. `{{` and `}}` are braces.
fn format(text: &str, names: &mut Vec<String>, collect: bool) -> Result<Vec<Piece>> {
    let mut out = Vec::new();
    let mut literal = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' if chars.peek() == Some(&c) => {
                chars.next();
                literal.push(c);
            }
            '}' => return Err("this has a `}` without a `{`; write `}}` for a brace".into()),
            '{' => {
                let name: String = chars.by_ref().take_while(|c| *c != '}').collect();
                if syn::parse_str::<Ident>(&name).is_err() {
                    return Err(format!("`{{{name}}}` has to be the name of a value, such as {{count}}; write `{{{{` for a brace"));
                }
                let index = match names.iter().position(|n| *n == name) {
                    Some(i) => i,
                    None if collect => {
                        names.push(name);
                        names.len() - 1
                    }
                    None if names.is_empty() => return Err(format!("there is no value {{{name}}}, because the original text has none")),
                    None => {
                        return Err(format!("there is no value {{{name}}}; use {}", names.iter().map(|n| format!("{{{n}}}")).collect::<Vec<_>>().join(" or ")));
                    }
                };
                if !literal.is_empty() {
                    out.push(Piece::Text(std::mem::take(&mut literal)));
                }
                out.push(Piece::Argument(index));
            }
            c => literal.push(c),
        }
    }
    if !literal.is_empty() {
        out.push(Piece::Text(literal));
    }
    Ok(out)
}

fn pieces(list: &[Piece]) -> TokenStream {
    let list = list.iter().map(|p| match p {
        Piece::Text(t) => quote!(::rustui::resource::Piece::Text(#t)),
        Piece::Argument(i) => quote!(::rustui::resource::Piece::Argument(#i)),
        Piece::Plural(i, forms) => {
            let forms = forms.iter().map(|(category, list)| {
                let (category, list) = (format_ident!("{category}"), pieces(list));
                quote!((::rustui::resource::PluralCategory::#category, #list))
            });
            quote!(::rustui::resource::Piece::Plural(#i, &[#(#forms),*]))
        }
    });
    quote!(&[#(#list),*])
}

/// The text for documentation, with the plural form for many.
fn preview(list: &[Piece], names: &[String]) -> String {
    let piece = |p: &Piece| match p {
        Piece::Text(t) => t.clone(),
        Piece::Argument(i) => format!("{{{}}}", names[*i]),
        Piece::Plural(_, forms) => forms.last().map(|f| preview(&f.1, names)).unwrap_or_default(),
    };
    list.iter().map(piece).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::generate;
    use super::Piece::*;
    use super::*;

    /// Reads one string from an English and a Vietnamese file.
    fn entry(key: &str, en: &str, vi: &str) -> Result<(String, Entry)> {
        let mut entries = BTreeMap::new();
        for (i, value) in [en, vi].into_iter().enumerate().filter(|v| !v.1.is_empty()) {
            let table: toml::Table = format!("v = {value}").parse().unwrap();
            add(&mut entries, key, &table["v"], i, 2, "")?;
        }
        Ok(entries.pop_first().unwrap())
    }
    fn text(t: &str) -> Piece {
        Text(t.into())
    }

    #[test]
    fn values_are_matched_by_name_and_may_change_places() {
        let (key, e) = entry("Hi {name}, {n}% done", "", r#""Xong {n}%, {name}""#).unwrap();
        assert_eq!(key, "Hi {}, {}% done");
        assert_eq!(e.translations[1], [text("Xong "), Argument(1), text("%, "), Argument(0)]);
        assert_eq!(e.symbol, None);

        let (_, e) = entry("trip", r#""{who} to {place}""#, r#""Tới {place}: {who}""#).unwrap();
        assert_eq!((e.symbol.as_deref(), &e.names[..]), (Some("trip"), &["who".to_string(), "place".into()][..]));
        assert_eq!(e.translations[1], [text("Tới "), Argument(1), text(": "), Argument(0)]);
    }

    #[test]
    fn doubled_braces_are_braces() {
        assert_eq!(entry("{{x}}", "", r#""{{y}}""#).unwrap().0, "{x}");
        let (key, e) = entry("{{{n}}}", "", r#""{n}""#).unwrap();
        assert_eq!((key.as_str(), &e.translations[1][..]), ("{{{}}}", &[Argument(0)][..]));
    }

    #[test]
    fn a_plural_counts_the_first_value_or_the_one_it_is_named_after() {
        let (_, e) = entry("{n} left", r#"{ zero = "None", other = "{n} left" }"#, "").unwrap();
        assert_eq!(e.translations, [vec![Plural(0, vec![("Zero", vec![text("None")]), ("Other", vec![Argument(0), text(" left")])])], vec![]]);
        let (_, e) = entry("{a} and {b}", r#"{ text = "{a} and {b}", b = { one = "a cat", other = "{b} cats" } }"#, "").unwrap();
        let cats = Plural(1, vec![("One", vec![text("a cat")]), ("Other", vec![Argument(1), text(" cats")])]);
        assert_eq!(e.translations[0], [Argument(0), text(" and "), cats]);
    }

    #[test]
    fn mistakes_are_explained() {
        let error = |key: &str, en: &str, vi: &str| entry(key, en, vi).err().unwrap_or_else(|| panic!("{key} is accepted"));
        assert_eq!(error("a b", "", r#""{x}""#), "there is no value {x}, because the original text has none");
        assert_eq!(error("{n} b", "", r#""{x}""#), "there is no value {x}; use {n}");
        assert_eq!(error("{n} b", r#"{ one = "{n} b" }"#, ""), "a plural needs the form `other`");
        assert_eq!(error("c d", r#"{ other = "c" }"#, ""), "a plural needs a value to count, such as {count}, in the text");
        assert_eq!(error("{n} {n}", r#""x""#, ""), "give each value in a key a name of its own");
        assert!(error("{0} b", r#""x""#, "").starts_with("`{0}` has to be the name of a value"));
    }

    #[test]
    fn files_become_names_and_one_catalog() {
        let en = r#"
            greeting = "Hello"
            guest_count = { one = "{count} guest", other = "{count} guests" }
            cartTitle = "Cart"
            from = "{x}"
            [cart]
            title = "Your cart"
        "#;
        let vi = r#"
            greeting = "Xin chào"
            "Plain English" = "Tiếng Anh"
            "{a} same" = "{a}"
            "{b} same" = "{b}"
            only_here = "Chỉ ở đây"
            count = 3
        "#;
        let (code, errors) = generate("strings", &[("strings/en.toml", en), ("strings/vi.toml", vi), ("strings/notes.txt", "")]);
        for name in ["GREETING", "CART_TITLE"] {
            assert!(code.contains(&format!("const {name} ")), "{name}");
        }
        assert!(code.contains("fn guest_count (count : impl"), "{code}");
        assert!(!code.contains("PLAIN_ENGLISH"));
        let has = |part: &str| assert!(errors.iter().any(|e| e.contains(part)), "{part}: {errors:#?}");
        has("strings/notes.txt: only files named after a language");
        has("strings/vi.toml: \"count\": write a text, or plural forms");
        has("\"from\": the name `from` is taken in Rust");
        has("this gets the same name in code as");
        let (_, errors) = generate("strings2", &[("strings/vi.toml", "\"{a} same\" = \"\"\n\"{b} same\" = \"{b}\"\nonly_here = \"x\"")]);
        assert!(errors.iter().any(|e| e.contains("also needs a text in en.toml")), "{errors:#?}");
    }
}
