//! String catalogs: translations, plurals and placeholders.

use super::*;
use quote::format_ident;
use serde_json::Map;

const CATEGORIES: [(&str, &str); 6] = [("zero", "Zero"), ("one", "One"), ("two", "Two"), ("few", "Few"), ("many", "Many"), ("other", "Other")];

/// A piece of a text with placeholders.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Text(String),
    Argument(usize),
    Plural(usize, Vec<(&'static str, Vec<Piece>)>),
}

/// The values a text is given, in order.
#[derive(Clone, Debug, Default, PartialEq)]
struct Arguments {
    list: Vec<Argument>,
}
#[derive(Clone, Debug, PartialEq)]
struct Argument {
    name: Option<String>,
    is_number: bool,
}

impl Output<'_> {
    pub(super) fn read_strings(&mut self, path: &Path) -> Result<()> {
        let json = self.json(path)?;
        if !json["version"].as_str().is_some_and(|v| v.starts_with("1.")) {
            return Err("only version 1 of the string catalog format is supported".into());
        }
        let source = json["sourceLanguage"].as_str().ok_or("`sourceLanguage` is missing")?;
        let strings = json["strings"].as_object().ok_or("`strings` is missing")?;
        let localizations = strings.values().filter_map(|s| s["localizations"].as_object());
        let mut languages: Vec<&str> = localizations.flat_map(Map::keys).map(String::as_str).filter(|l| *l != source).collect();
        languages.sort_unstable();
        languages.dedup();
        languages.insert(0, source);

        let mut entries: BTreeMap<String, (&str, TokenStream)> = BTreeMap::new();
        for (key, entry) in strings {
            match read_entry(key, entry, &languages) {
                Err(e) => self.error(path, format!("\"{key}\": {e}")),
                Ok(read) => {
                    if let Some(name) = read.symbol
                        && let Err(e) = self.symbol(key, &read.key, name, &read.arguments, &read.translations[0])
                    {
                        self.error(path, format!("\"{key}\": {e}"));
                    }
                    let translations = read.translations.iter().map(|t| pieces(t));
                    let (lookup, code) = (read.key, quote!(&[#(#translations),*]));
                    let code = quote!((#lookup, #code));
                    if let Some((other, _)) = entries.insert(lookup, (key, code)) {
                        self.error(path, format!("\"{key}\" and \"{other}\" cannot be told apart, because code does not know the kind of a value; remove one"));
                    }
                }
            }
        }
        // Sorted by the keys that are looked up, which `BTreeMap` takes care of.
        let entries = entries.into_values().map(|e| e.1);
        self.catalog = Some(quote! {
            static CATALOG: ::rustui::resource::StringCatalog = ::rustui::resource::StringCatalog {
                languages: &[#(#languages),*],
                strings: &[#(#entries),*],
            };
            ::rustui::resource::inventory::submit! { ::rustui::resource::Registered(&CATALOG) }
        });
        Ok(())
    }

    /// Adds the constant, or the function if there are values to fill in.
    fn symbol(&mut self, key: &str, lookup: &str, name: String, arguments: &Arguments, source: &[Piece]) -> Result<()> {
        let doc = format!("\"{}\"", preview(source, arguments));
        let resource = quote!(::rustui::resource::LocalizedStringResource);
        let code = if arguments.list.is_empty() {
            let constant = constant(&name);
            quote! {
                #[doc = #doc]
                const #constant: #resource = #resource::generated(&CATALOG, #lookup, ::std::vec::Vec::new());
            }
        } else {
            // Names a method of every type, or of this one, already has.
            const TAKEN: [&str; 8] = ["clone", "eq", "from", "generated", "interpolated", "into", "ne", "resolve"];
            if TAKEN.contains(&name.as_str()) || syn::parse_str::<Ident>(&name).is_err() {
                return Err(format!("the name `{name}` is taken in Rust; use another key"));
            }
            let function = format_ident!("{name}");
            let parameters = arguments.list.iter().enumerate().map(|(i, a)| {
                let name = a.name.as_deref().filter(|n| syn::parse_str::<Ident>(n).is_ok());
                name.map_or_else(|| format_ident!("value{}", i + 1), |n| format_ident!("{n}"))
            });
            let parameters: Vec<Ident> = parameters.collect();
            quote! {
                #[doc = #doc]
                fn #function(#(#parameters: impl ::core::fmt::Display),*) -> #resource {
                    #resource::generated(&CATALOG, #lookup, ::std::vec![#(::std::string::ToString::to_string(&#parameters)),*])
                }
            }
        };
        insert(&mut self.strings, name, Item { origin: format!("\"{key}\""), code })
    }
}

struct Entry {
    /// The key with every placeholder written `%@`, as `ui!` writes them too.
    key: String,
    /// What to call it in code, if it should have a name.
    symbol: Option<String>,
    arguments: Arguments,
    /// One for each language, empty when missing.
    translations: Vec<Vec<Piece>>,
}

fn read_entry(key: &str, entry: &Value, languages: &[&str]) -> Result<Entry> {
    let mut arguments = Arguments::default();
    let from_key = format(key, &mut arguments, Mode::Collect)?;
    let in_key = !arguments.list.is_empty();
    let mut lookup = String::new();
    let mut next = 0;
    for piece in &from_key {
        match piece {
            Piece::Text(text) if in_key => lookup.push_str(&text.replace('%', "%%")),
            Piece::Text(_) => lookup.push_str(key),
            Piece::Argument(i) if *i == next => {
                lookup.push_str("%@");
                next += 1;
            }
            _ => return Err("the placeholders in a key have to be in order".into()),
        }
    }

    let empty = Map::new();
    let localizations = entry["localizations"].as_object().unwrap_or(&empty);
    let mut translations = vec![Vec::new(); languages.len()];
    // The first language decides what the arguments are when the key does not.
    for (i, language) in languages.iter().enumerate() {
        let Some(localization) = localizations.get(*language) else { continue };
        let mode = if i > 0 || in_key { Mode::Match } else { Mode::Collect };
        translations[i] = read_localization(localization, &mut arguments, mode).map_err(|e| format!("in {language}: {e}"))?;
    }
    if translations[0].is_empty() {
        translations[0] = from_key.clone();
    }

    // Xcode names the strings a person has added by hand. Keys like `greeting`
    // or `cart.title` can only be names, so they need no such mark.
    let is_name = key.starts_with(|c: char| c.is_ascii_lowercase()) && key.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    let named = is_name || entry["extractionState"] == "manual";
    let words: String = from_key.iter().map(|p| if let Piece::Text(t) = p { t.as_str() } else { " " }).collect();
    let symbol = if named { Some(snake_case(&words)?) } else { None };
    Ok(Entry { key: lookup, symbol, arguments, translations })
}

fn read_localization(json: &Value, arguments: &mut Arguments, mode: Mode) -> Result<Vec<Piece>> {
    let object = json.as_object().ok_or("this has to be an object")?;
    if let Some(k) = object.keys().find(|k| !["stringUnit", "variations", "substitutions"].contains(&k.as_str())) {
        return Err(format!("`{k}` is not supported"));
    }
    if let Some(variations) = object.get("variations") {
        let forms = plural_forms(variations)?;
        let forms = forms.into_iter().map(|(category, text)| Ok((category, format(text, arguments, mode)?))).collect::<Result<Vec<_>>>()?;
        // Like Xcode, counts by the first number.
        let number = arguments.list.iter().position(|a| a.is_number).ok_or("a plural needs a number, such as %lld, in the text")?;
        return Ok(vec![Piece::Plural(number, forms)]);
    }
    let text = unit(json)?;
    let Some(substitutions) = object.get("substitutions").and_then(Value::as_object) else { return format(text, arguments, mode) };
    // `%#@name@` stands for a plural that is written separately.
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("%#@") {
        out.extend(format(&rest[..at], arguments, mode)?);
        let (name, after) = rest[at + 3..].split_once('@').ok_or("`%#@` needs a name and another `@`")?;
        let substitution = substitutions.get(name).ok_or(format!("there is no substitution named `{name}`"))?;
        let number = substitution["argNum"].as_u64().filter(|n| *n > 0).ok_or(format!("the substitution `{name}` needs an `argNum`"))? as usize - 1;
        arguments.add(number, None, true, mode)?;
        let forms = plural_forms(&substitution["variations"])?.into_iter().map(|(category, text)| {
            let mut pieces = Vec::new();
            for (i, part) in text.split("%arg").enumerate() {
                if i > 0 {
                    pieces.push(Piece::Argument(number));
                }
                pieces.extend(format(part, arguments, mode)?);
            }
            Ok((category, pieces))
        });
        out.push(Piece::Plural(number, forms.collect::<Result<_>>()?));
        rest = after;
    }
    out.extend(format(rest, arguments, mode)?);
    Ok(out)
}

fn plural_forms(variations: &Value) -> Result<Vec<(&'static str, &str)>> {
    let object = variations.as_object().ok_or("`variations` is missing")?;
    if let Some(k) = object.keys().find(|k| *k != "plural") {
        return Err(format!("variations by {k} are not supported"));
    }
    let plural = object.get("plural").and_then(Value::as_object).ok_or("the plural has no forms")?;
    if let Some(k) = plural.keys().find(|k| CATEGORIES.iter().all(|c| c.0 != *k)) {
        return Err(format!("`{k}` is not a plural category"));
    }
    if !plural.contains_key("other") {
        return Err("a plural needs the form `other`".into());
    }
    CATEGORIES.iter().filter_map(|(name, variant)| plural.get(*name).map(|form| Ok((*variant, unit(form)?)))).collect()
}

fn unit(json: &Value) -> Result<&str> {
    json["stringUnit"]["value"].as_str().ok_or("only a plain text is supported here".into())
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// New arguments are fine.
    Collect,
    /// Arguments have to exist already.
    Match,
}

impl Arguments {
    fn add(&mut self, index: usize, name: Option<&str>, is_number: bool, mode: Mode) -> Result<()> {
        if mode == Mode::Match && index >= self.list.len() {
            return Err(format!("this uses {} values, but there are only {}", index + 1, self.list.len()));
        }
        if index > 32 {
            return Err("this uses too many values".into());
        }
        while self.list.len() <= index {
            self.list.push(Argument { name: None, is_number: false });
        }
        let argument = &mut self.list[index];
        argument.is_number |= is_number;
        argument.name = argument.name.take().or(name.map(String::from));
        Ok(())
    }
}

/// Splits a text at its placeholders: `%@`, `%lld`, `%1$@`, `%(name)@`.
fn format(text: &str, arguments: &mut Arguments, mode: Mode) -> Result<Vec<Piece>> {
    let mut out = Vec::new();
    let mut literal = String::new();
    let mut rest = text;
    let mut next = 0;
    while let Some(at) = rest.find('%') {
        literal.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with("%%") {
            literal.push_str("%%");
            rest = &rest[2..];
            continue;
        }
        let Some((spec, length)) = placeholder(&rest[1..])? else {
            literal.push('%');
            rest = &rest[1..];
            continue;
        };
        rest = &rest[1 + length..];
        let named = spec.name.and_then(|n| arguments.list.iter().position(|a| a.name.as_deref() == Some(n)));
        if spec.name.is_some() && named.is_none() && mode == Mode::Match {
            return Err(format!("there is no value named `{}`", spec.name.unwrap_or_default()));
        }
        let index = match (spec.position, named) {
            (Some(position), _) => position,
            (_, Some(named)) => named,
            _ if spec.name.is_some() => arguments.list.len(),
            _ => next,
        };
        next += 1;
        arguments.add(index, spec.name, spec.is_number, mode)?;
        if !literal.is_empty() {
            out.push(Piece::Text(std::mem::take(&mut literal)));
        }
        out.push(Piece::Argument(index));
    }
    literal.push_str(rest);
    // Only texts with values have `%%` for a percent sign.
    if !arguments.list.is_empty() {
        literal = literal.replace("%%", "%");
        for piece in &mut out {
            if let Piece::Text(t) = piece {
                *t = t.replace("%%", "%");
            }
        }
    }
    if !literal.is_empty() {
        out.push(Piece::Text(literal));
    }
    Ok(out)
}

struct Placeholder<'a> {
    position: Option<usize>,
    name: Option<&'a str>,
    is_number: bool,
}

/// Reads what follows a `%`, and returns its length. A `%` that starts no
/// placeholder, as in "50% off", is just a percent sign.
fn placeholder(text: &str) -> Result<Option<(Placeholder<'_>, usize)>> {
    let mut rest = text;
    let mut out = Placeholder { position: None, name: None, is_number: false };
    if let Some((name, after)) = rest.strip_prefix('(').and_then(|r| r.split_once(')')) {
        (out.name, rest) = (Some(name), after);
    }
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if let Some(after) = rest[digits..].strip_prefix('$') {
        let position: usize = rest[..digits].parse().map_err(|_| "a placeholder's position has to be a number")?;
        (out.position, rest) = (Some(position.checked_sub(1).ok_or("positions of placeholders start at 1")?), after);
    }
    let plain = rest.trim_start_matches(|c: char| c.is_ascii_digit() || "+-#.'*".contains(c));
    let conversion = plain.trim_start_matches(['l', 'h', 'q', 'z', 't', 'j']);
    let Some(kind) = conversion.chars().next() else { return Ok(None) };
    match kind {
        '@' => {}
        'd' | 'i' | 'u' | 'f' => out.is_number = true,
        'x' | 'X' | 'o' | 'e' | 'E' | 'g' | 'G' | 'a' | 'A' | 'c' | 'C' | 's' | 'S' | 'p' if out.name.is_some() || out.position.is_some() => {
            return Err(format!("the placeholder %{kind} is not supported; use %@ and format the value in code"));
        }
        _ => return Ok(None),
    }
    if plain.len() != rest.len() {
        let format = &text[..text.len() - conversion.len() + 1];
        return Err(format!("%{format} is not supported; use %@ and format the value in code, as in \"{{price:.2}}\""));
    }
    Ok(Some((out, text.len() - conversion.len() + 1)))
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
fn preview(list: &[Piece], arguments: &Arguments) -> String {
    let piece = |p: &Piece| match p {
        Piece::Text(t) => t.clone(),
        Piece::Argument(i) => format!("{{{}}}", arguments.list[*i].name.clone().unwrap_or(format!("value{}", i + 1))),
        Piece::Plural(_, forms) => forms.last().map(|f| preview(&f.1, arguments)).unwrap_or_default(),
    };
    list.iter().map(piece).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::generate;
    use super::Piece::*;
    use super::*;
    use serde_json::json;

    fn unit(value: &str) -> Value {
        json!({ "stringUnit": { "state": "translated", "value": value } })
    }
    fn plural(forms: &[(&str, &str)]) -> Value {
        let forms: Map<_, _> = forms.iter().map(|(k, v)| (k.to_string(), unit(v))).collect();
        json!({ "variations": { "plural": forms } })
    }
    fn entry(key: &str, en: Value, vi: Value) -> Result<Entry> {
        read_entry(key, &json!({ "localizations": { "en": en, "vi": vi } }), &["en", "vi"])
    }
    fn text(t: &str) -> Piece {
        Text(t.into())
    }

    #[test]
    fn placeholders_become_arguments() {
        let e = entry("Hi %@, %lld%% done", unit("Hi %@, %lld%% done"), unit("Xong %2$lld%%, %1$@")).unwrap();
        assert_eq!(e.key, "Hi %@, %@%% done");
        assert_eq!(e.translations[0], [text("Hi "), Argument(0), text(", "), Argument(1), text("% done")]);
        assert_eq!(e.translations[1], [text("Xong "), Argument(1), text("%, "), Argument(0)]);
        assert_eq!(e.symbol, None);

        let e = entry("trip", unit("%(who)@ to %(place)@"), unit("Tới %(place)@: %(who)@")).unwrap();
        assert_eq!(e.symbol.as_deref(), Some("trip"));
        assert_eq!(e.translations[1], [text("Tới "), Argument(1), text(": "), Argument(0)]);
    }

    #[test]
    fn percent_signs_that_start_no_placeholder_are_text() {
        let e = entry("100% sure", unit("100% sure"), unit("Chắc 100%")).unwrap();
        assert_eq!((e.key.as_str(), &e.translations[1][..]), ("100% sure", &[text("Chắc 100%")][..]));
    }

    #[test]
    fn a_doubled_percent_sign_starts_no_placeholder() {
        let e = entry("%lld%%d", unit("%lld%%d"), unit("%%%lld")).unwrap();
        assert_eq!(e.translations, [vec![Argument(0), text("%d")], vec![text("%"), Argument(0)]]);
    }

    #[test]
    fn plurals_count_the_first_number() {
        let e = entry("%@ has %lld", plural(&[("one", "%1$@ has an item"), ("other", "%1$@ has %2$lld items")]), Value::Null);
        // A missing translation is not an error, but `null` is no translation.
        assert!(e.is_err());
        let e = read_entry(
            "%@ has %lld",
            &json!({ "localizations": { "en": plural(&[("one", "%1$@ has an item"), ("other", "%1$@ has %2$lld items")]) } }),
            &["en", "vi"],
        )
        .unwrap();
        let one = vec![Argument(0), text(" has an item")];
        let other = vec![Argument(0), text(" has "), Argument(1), text(" items")];
        assert_eq!(e.translations, [vec![Plural(1, vec![("One", one), ("Other", other)])], vec![]]);
    }

    #[test]
    fn substitutions_are_plurals_inside_a_text() {
        let mut en = unit("%#@birds@ and %#@cats@");
        for (i, name) in ["birds", "cats"].iter().enumerate() {
            en["substitutions"][name] = plural(&[("other", &format!("%arg {name}"))]);
            en["substitutions"][name]["argNum"] = json!(i + 1);
            en["substitutions"][name]["formatSpecifier"] = json!("lld");
        }
        let e = entry("%lld and %lld", en, unit("%1$lld chim, %2$lld mèo")).unwrap();
        let animals = |i: usize, name: &str| Plural(i, vec![("Other", vec![Argument(i), text(name)])]);
        assert_eq!(e.translations[0], [animals(0, " birds"), text(" and "), animals(1, " cats")]);
    }

    #[test]
    fn unsupported_or_broken_strings_are_errors() {
        let error = |key: &str, en: Value, vi: Value| entry(key, en, vi).err().unwrap_or_else(|| panic!("{key} is accepted"));
        assert_eq!(error("a", unit("a"), unit("%@")), "in vi: this uses 1 values, but there are only 0");
        assert_eq!(error("%lld b", plural(&[("one", "%lld b")]), unit("b")), "in en: a plural needs the form `other`");
        assert_eq!(error("%@ c", plural(&[("other", "%@ c")]), unit("c")), "in en: a plural needs a number, such as %lld, in the text");
        let device = json!({ "variations": { "device": { "ipad": unit("d") } } });
        assert_eq!(error("d", device, unit("d")), "in en: variations by device are not supported");
        let price = error("price", unit("%.2f €"), unit("e"));
        assert_eq!(price, "in en: %.2f is not supported; use %@ and format the value in code, as in \"{price:.2}\"");
    }

    #[test]
    fn names_are_for_symbolic_keys_and_strings_added_by_hand() {
        let strings = json!({ "sourceLanguage": "en", "version": "1.1", "strings": {
            "greeting": {}, "cart.title": {}, "Hello there": { "extractionState": "manual" }, "Plain English": {},
            "guest_count": { "localizations": { "en": plural(&[("one", "%(count)lld guest"), ("other", "%(count)lld guests")]) } },
            "%@ same": {}, "%lld same": {}, "from": { "localizations": { "en": unit("%@") } }, "cartTitle": {},
        }});
        let (code, errors) = generate("strings", &[("Localizable.xcstrings", &strings.to_string())]);
        for name in ["GREETING", "CART_TITLE", "HELLO_THERE"] {
            assert!(code.contains(&format!("const {name} ")), "{name}");
        }
        assert!(code.contains("fn guest_count (count : impl"), "{code}");
        assert!(!code.contains("PLAIN_ENGLISH"));
        let expected = [
            "\"%lld same\" and \"%@ same\" cannot be told apart, because code does not know the kind of a value; remove one",
            "\"cartTitle\": this gets the same name in code as \"cart.title\": `cart_title`; rename one of them",
            "\"from\": the name `from` is taken in Rust; use another key",
        ];
        assert_eq!(errors, expected.map(|e| format!("resources/Localizable.xcstrings: {e}")));
    }
}
