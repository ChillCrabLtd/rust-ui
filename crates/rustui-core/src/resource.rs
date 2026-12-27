//! Translated strings and pictures that come with the app. `resources!` turns
//! files into the constants of this module's types.

use crate::attributed::{self, AttributeContainer, AttributedString};
use crate::built_in::{BUILT_IN, SPOKEN};
use crate::format::{FormatInput, FormatStyle};
use crate::picture::Picture;
use crate::state::{AppStorage, AppStorageValue, Binding, State};
use crate::style::LayoutDirection;
use crate::views::{Image, Text};
use icu_plurals::PluralRules;
use std::cell::RefCell;
use std::fmt::Display;
use std::rc::Rc;

pub use icu_plurals::PluralCategory;
#[doc(hidden)]
pub use inventory;

/// A language with an optional script and region, such as `vi` or `en-GB`.
///
/// The one in use is in the environment: read it with
/// `#[environment] locale: Locale`, and replace it for a view and what it
/// contains with `.environment(Locale("vi"))`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Locale {
    identifier: Rc<str>,
    /// Whether the user wants hours up to 12 or up to 24, whatever is usual.
    twelve_hours: Option<bool>,
}
thread_local! {
    static CURRENT: RefCell<Option<Locale>> = const { RefCell::new(None) };
}
/// A language by its identifier: `Locale("vi")`, `Locale("en-GB")`.
#[allow(non_snake_case)]
pub fn Locale(identifier: impl AsRef<str>) -> Locale {
    Locale { identifier: identifier.as_ref().replace('_', "-").into(), twelve_hours: None }
}
impl Locale {
    /// Such as `en-GB`.
    pub fn identifier(&self) -> &str {
        &self.identifier
    }
    /// The same with hours up to 12 or up to 24, as the user has set the device.
    pub fn with_twelve_hours(self, twelve: impl Into<Option<bool>>) -> Self {
        Locale { twelve_hours: twelve.into(), ..self }
    }
    fn region(&self) -> Option<&str> {
        self.identifier.split('-').skip(1).find(|p| p.len() == 2 || p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit()))
    }
    /// The region, if it is one where English is not usually written, so that
    /// there is no English way of writing dates and numbers there.
    fn foreign_region(&self) -> Option<&str> {
        const ENGLISH: &str = "001 150 AE AG AI AS AT AU BB BE BI BM BS BW BZ CA CC CH CK CM CX CY CZ DE DG DK DM ER ES FI FJ FK FM FR GB GD GG GH GI GM GS GU GY HK HU \
            ID IE IL IM IN IO IT JE JM KE KI KN KY LC LR LS MG MH MO MP MS MT MU MV MW MY NA NF NG NL NO NR NU NZ PG PH PK PL PN PR PT PW RO RW SB SC SD SE SG SH SI \
            SK SL SS SX SZ TC TK TO TT TV TZ UG UM US VC VG VI VU WS ZA ZM ZW";
        self.region().filter(|r| parts(&self.identifier).0 == "en" && !ENGLISH.split_whitespace().any(|e| e.eq_ignore_ascii_case(r)))
    }
    /// How to write dates: as iOS does, the British way in such a region.
    pub(crate) fn for_dates(&self) -> icu_locale_core::Locale {
        let base = self.foreign_region().map(|r| format!("en-GB-u-rg-{}zzzz", r.to_ascii_lowercase()));
        let base = base.unwrap_or_else(|| self.identifier.to_string());
        let hours = match self.twelve_hours {
            Some(twelve) if !self.identifier.contains("-u-") => {
                let start = if base.contains("-u-") { "" } else { "-u" };
                let hours = if twelve { "hc-h12" } else { "hc-h23" };
                match base.split_once("-u-") {
                    Some((language, rest)) => format!("{language}-u-{hours}-{rest}"),
                    None => format!("{base}{start}-{hours}"),
                }
            }
            _ => base,
        };
        hours.parse().unwrap_or(icu_locale_core::locale!("en"))
    }
    /// How to write numbers: as everyone in such a region does.
    pub(crate) fn for_numbers(&self) -> icu_locale_core::Locale {
        let own = self.foreign_region().and_then(|r| {
            let mut id: icu_locale_core::LanguageIdentifier = format!("und-{r}").parse().ok()?;
            icu_locale::LocaleExpander::new_common().maximize(&mut id);
            Some(id.into())
        });
        own.or_else(|| self.identifier.parse().ok()).unwrap_or(icu_locale_core::locale!("en"))
    }
    /// The language the app is shown in, for text made outside of views. Views
    /// read theirs from the environment.
    pub fn current() -> Locale {
        CURRENT.with_borrow(|l| l.clone()).unwrap_or_else(|| Locale("en"))
    }
    /// Which way the language is read.
    pub fn layout_direction(&self) -> LayoutDirection {
        const FROM_THE_RIGHT: [&str; 14] = ["ar", "arc", "ckb", "dv", "fa", "he", "iw", "ks", "ps", "sd", "syr", "ug", "ur", "yi"];
        let (language, script) = parts(&self.identifier);
        let from_right = match script {
            Some(script) => ["Adlm", "Arab", "Hebr", "Nkoo", "Rohg", "Syrc", "Thaa"].contains(&script),
            None => FROM_THE_RIGHT.contains(&language),
        };
        if from_right { LayoutDirection::RightToLeft } else { LayoutDirection::LeftToRight }
    }
    pub(crate) fn make_current(&self) {
        CURRENT.set(Some(self.clone()));
    }

    /// The first of the user's languages that the app is translated into, or
    /// else the language the app is written in.
    pub(crate) fn choose(preferred: &[Locale]) -> Locale {
        let supported = |l: &&Locale| registered().any(|c| l.best_of(c.languages).is_some());
        let written_in = || {
            let own = Locale(registered().next().map_or("en", |c| c.languages[0]));
            let Some(first) = preferred.first() else { return own };
            let region = first.region().filter(|_| own.region().is_none()).map(|r| Locale(format!("{}-{r}", own.identifier)));
            region.unwrap_or(own).with_twelve_hours(first.twelve_hours)
        };
        preferred.iter().find(supported).cloned().unwrap_or_else(written_in)
    }

    /// The position of the language that suits this locale best.
    pub(crate) fn best_of(&self, languages: &[&str]) -> Option<usize> {
        let (language, script) = parts(&self.identifier);
        let score = |other: &str| match parts(other) {
            _ if other.eq_ignore_ascii_case(&self.identifier) => 3,
            (l, s) if !l.eq_ignore_ascii_case(language) || (s != script && s.is_some() && script.is_some()) => 0,
            _ if !other.split('-').skip(1).any(|part| part.len() < 4) => 2,
            _ => 1,
        };
        let best = languages.iter().map(|l| score(l)).enumerate().rev().max_by_key(|(_, score)| *score)?;
        (best.1 > 0).then_some(best.0)
    }
}
/// The language and script of an identifier. The script of Chinese follows
/// from the region when it is not given.
fn parts(identifier: &str) -> (&str, Option<&str>) {
    let mut rest = identifier.split('-');
    let language = rest.next().unwrap_or_default();
    let script = rest.clone().find(|p| p.len() == 4);
    let traditional = rest.any(|p| ["TW", "HK", "MO"].contains(&p));
    let implied = (language == "zh").then_some(if traditional { "Hant" } else { "Hans" });
    (language, script.or(implied))
}

/// Text to be shown in the language of the environment.
///
/// Every place that shows text accepts one of these, or what converts to one:
///
/// - `LocalizedStringResource::GREETING`, a name generated by `resources!`
/// - a `&str`, which is looked up in the app's translations and shown as it
///   is when it is not there
/// - a `String`, which is shown as it is. Use this for the user's own data.
/// - an [`struct@AttributedString`], or an [`struct@Image`] among the words
///
/// The first two can have Markdown in them: `"**Bold** and [a link](https://..)"`.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalizedStringResource {
    source: Source,
    /// Values for the placeholders.
    arguments: Vec<Argument>,
}
/// A value in a text. Numbers are written the way the language does.
#[derive(Clone, Debug, PartialEq)]
pub enum Argument {
    Text(String),
    /// As Rust writes it, which plurals depend on.
    Number(String),
    /// Text that depends on the language itself, such as a price.
    Resource(Box<LocalizedStringResource>),
    /// Text with a look of its own, or a picture.
    Styled(Box<Text>),
}
impl Argument {
    fn write(&self, locale: &Locale) -> String {
        match self {
            Argument::Text(text) => text.clone(),
            Argument::Number(text) => crate::format::rewrite(text, locale),
            Argument::Resource(text) => text.resolve(locale),
            Argument::Styled(text) => text.plain(locale),
        }
    }
    fn number(&self) -> &str {
        if let Argument::Text(text) | Argument::Number(text) = self { text.trim() } else { "" }
    }
}
impl From<String> for Argument {
    fn from(text: String) -> Self {
        Argument::Text(text)
    }
}
impl From<&str> for Argument {
    fn from(text: &str) -> Self {
        Argument::Text(text.into())
    }
}
impl From<LocalizedStringResource> for Argument {
    fn from(text: LocalizedStringResource) -> Self {
        Argument::Resource(Box::new(text))
    }
}
impl From<Text> for Argument {
    fn from(text: Text) -> Self {
        Argument::Styled(Box::new(text))
    }
}
impl From<Image> for Argument {
    fn from(image: Image) -> Self {
        Text(image).into()
    }
}
impl From<AttributedString> for Argument {
    fn from(text: AttributedString) -> Self {
        Text(text).into()
    }
}
/// Finds out what is between the braces of a literal. Rust picks the first of
/// the traits below that fits, as each needs one reference less.
#[doc(hidden)]
pub struct Interpolated<'a, T>(pub &'a T);
#[doc(hidden)]
pub trait ResourceArgument {
    fn argument(&self, text: String) -> Argument;
}
macro_rules! resource_arguments {
    ($($ty:ty),*) => {$(
        impl ResourceArgument for &&Interpolated<'_, $ty> {
            fn argument(&self, _: String) -> Argument {
                self.0.clone().into()
            }
        }
    )*};
}
resource_arguments!(LocalizedStringResource, Text, Image, AttributedString);
/// For `format!`, which a literal goes through on its way to becoming text.
macro_rules! shown_as {
    ($($ty:ty: |$this:ident| $text:expr),*) => {$(
        impl Display for $ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                let $this = self;
                f.write_str(&$text)
            }
        }
    )*};
}
shown_as!(Text: |t| t.plain(&Locale::current()), Image: |_i| "", AttributedString: |t| t.text());
#[doc(hidden)]
pub trait NumberArgument {
    fn argument(&self, text: String) -> Argument;
}
impl<T: Number> NumberArgument for &Interpolated<'_, T> {
    fn argument(&self, text: String) -> Argument {
        Argument::Number(text)
    }
}
#[doc(hidden)]
pub trait TextArgument {
    fn argument(&self, text: String) -> Argument;
}
impl<T> TextArgument for Interpolated<'_, T> {
    fn argument(&self, text: String) -> Argument {
        Argument::Text(text)
    }
}
#[doc(hidden)]
pub trait Number: Display {}
macro_rules! numbers {
    ($($ty:ty),*) => {$(
        impl Number for $ty {}
        impl From<$ty> for Argument {
            fn from(value: $ty) -> Self {
                Argument::Number(value.to_string())
            }
        }
    )*};
}
numbers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64);
impl<T: Number> Number for &T {}
impl<T: Number + 'static> Number for State<T> {}
impl<T: Number + 'static> Number for Binding<T> {}
impl<T: Number + AppStorageValue> Number for AppStorage<T> {}
impl<T: Into<Argument> + Clone + 'static> From<State<T>> for Argument {
    fn from(value: State<T>) -> Self {
        value.get().into()
    }
}
impl<T: Into<Argument> + AppStorageValue> From<AppStorage<T>> for Argument {
    fn from(value: AppStorage<T>) -> Self {
        value.get().into()
    }
}
impl<T: Into<Argument> + Clone + 'static> From<Binding<T>> for Argument {
    fn from(value: Binding<T>) -> Self {
        value.get().into()
    }
}
#[derive(Clone, Debug, PartialEq)]
enum Source {
    Verbatim(String),
    Key(String),
    Entry(&'static StringCatalog, &'static str),
    Value(FormatInput, FormatStyle),
    Attributed(AttributedString),
    Image(Box<Image>),
}
/// A part of a text, as [`Text`] shows it.
pub(crate) struct Part {
    pub content: Content,
    pub attributes: AttributeContainer,
}
pub(crate) enum Content {
    Words(String),
    Image(Image),
}
/// A template with its values filled in, or with places for them.
struct Filled<'a> {
    text: String,
    values: Option<Vec<&'a Argument>>,
}
impl<'a> Filled<'a> {
    fn value(&mut self, value: Option<&'a Argument>, locale: &Locale) {
        match (&mut self.values, value) {
            (_, None) => {}
            (Some(values), Some(value)) => {
                self.text.extend(attributed::placeholder(values.len()));
                values.push(value);
            }
            (None, Some(value)) => self.text.push_str(&value.write(locale)),
        }
    }
}
/// Text for a field or a variable, where `ui!` cannot tell that a literal with
/// values in it is to be translated: `LocalizedStringResource("Row {i}")`.
#[allow(non_snake_case)]
pub fn LocalizedStringResource(text: impl Into<LocalizedStringResource>) -> LocalizedStringResource {
    text.into()
}
impl LocalizedStringResource {
    #[doc(hidden)]
    pub const fn generated(catalog: &'static StringCatalog, key: &'static str, arguments: Vec<Argument>) -> Self {
        LocalizedStringResource { source: Source::Entry(catalog, key), arguments }
    }
    /// A key with `{}` for every argument, as `ui!` makes from `"Hello {name}"`.
    #[doc(hidden)]
    pub fn interpolated(key: &str, arguments: Vec<Argument>) -> Self {
        LocalizedStringResource { source: Source::Key(key.into()), arguments }
    }
    /// A number, an amount of money or a moment, written the way the language
    /// does. In `ui!`: `Text(price, format: .currency(code: "EUR"))`.
    pub fn formatted(value: impl Into<FormatInput>, style: FormatStyle) -> Self {
        LocalizedStringResource { source: Source::Value(value.into(), style), arguments: Vec::new() }
    }

    /// The text in the given language, as it is written there: Markdown is only
    /// read by the views that show it.
    pub fn resolve(&self, locale: &Locale) -> String {
        match &self.source {
            Source::Verbatim(text) => text.clone(),
            Source::Value(value, style) => style.format(*value, locale),
            Source::Attributed(text) => text.text().to_string(),
            Source::Image(_) => String::new(),
            Source::Key(_) | Source::Entry(..) => self.fill(locale, None).text,
        }
    }
    /// The parts of the text with how they look.
    pub(crate) fn parts(&self, locale: &Locale) -> Vec<Part> {
        let words = |text: String, attributes| Part { content: Content::Words(text), attributes };
        let parsed = match &self.source {
            Source::Attributed(text) => return text.runs().map(|(range, a)| words(text.text()[range].into(), a.clone())).collect(),
            Source::Image(image) => return vec![Part { content: Content::Image((**image).clone()), attributes: AttributeContainer::default() }],
            Source::Verbatim(_) | Source::Value(..) => return vec![words(self.resolve(locale), AttributeContainer::default())],
            Source::Key(_) | Source::Entry(..) => self.fill(locale, Some(Vec::new())),
        };
        let Filled { text, values: Some(values) } = parsed else { return Vec::new() };
        let styled = values.iter().any(|v| matches!(v, Argument::Styled(_)));
        let value = |i: Option<usize>| i.and_then(|i| values.get(i).copied());
        let fill = |text: &str| {
            let mut out = String::new();
            for (before, i) in attributed::split_values(text) {
                out.push_str(before);
                out.push_str(&value(i).map(|v| v.write(locale)).unwrap_or_default());
            }
            out
        };
        if !attributed::may_be_markdown(&text) && !styled {
            return vec![words(fill(&text), AttributeContainer::default())];
        }
        let marked = AttributedString::markdown(&text);
        let mut parts = Vec::new();
        for (range, attributes) in marked.runs() {
            let mut attributes = attributes.clone();
            attributes.link = attributes.link.map(|l| fill(&l).into());
            let mut plain = String::new();
            for (before, i) in attributed::split_values(&marked.text()[range]) {
                plain.push_str(before);
                match value(i) {
                    Some(Argument::Styled(text)) => {
                        parts.push(words(std::mem::take(&mut plain), attributes.clone()));
                        parts.extend(text.parts(locale).into_iter().map(|p| Part { attributes: p.attributes.or(&attributes), ..p }));
                    }
                    Some(v) => plain.push_str(&v.write(locale)),
                    None => {}
                }
            }
            parts.push(words(plain, attributes));
        }
        parts.retain(|p| !matches!(&p.content, Content::Words(text) if text.is_empty()));
        parts
    }
    /// The text without the marks of Markdown.
    pub(crate) fn plain(&self, locale: &Locale) -> String {
        let words = |p: Part| if let Content::Words(text) = p.content { text } else { String::new() };
        self.parts(locale).into_iter().map(words).collect()
    }

    /// The translation of a key, with the values in it or with places for them.
    fn fill<'a>(&'a self, locale: &Locale, values: Option<Vec<&'a Argument>>) -> Filled<'a> {
        let mut out = Filled { text: String::new(), values };
        let (catalog, key) = match &self.source {
            Source::Key(key) => (None, &key[..]),
            Source::Entry(catalog, key) => (Some(*catalog), *key),
            _ => return out,
        };
        let mut found = catalog.into_iter().chain(registered()).chain([&BUILT_IN]).filter_map(|c| c.translations(key).map(|t| (c, t)));
        let mut written = None;
        let translated = found.find_map(|(catalog, translations)| {
            written.get_or_insert((catalog.languages[0], translations[0]));
            let i = locale.best_of(catalog.languages).filter(|i| !translations[*i].is_empty())?;
            Some((catalog.languages[i], translations[i]))
        });
        match translated.or(written) {
            Some((language, pieces)) => self.write(pieces, language, locale, &mut out),
            None if self.arguments.is_empty() => out.text.push_str(key),
            None => self.write_key(key, locale, &mut out),
        }
        out
    }

    fn write<'a>(&'a self, pieces: &[Piece], language: &str, locale: &Locale, out: &mut Filled<'a>) {
        for piece in pieces {
            match *piece {
                Piece::Text(text) => out.text.push_str(text),
                Piece::Argument(i) => out.value(self.arguments.get(i), locale),
                Piece::Plural(i, forms) => {
                    let form = |wanted| forms.iter().find(|(category, _)| *category == wanted);
                    let number = self.arguments.get(i).map_or("", Argument::number);
                    let zero = form(PluralCategory::Zero).filter(|_| number.parse() == Ok(0.0));
                    if let Some((_, pieces)) = zero.or_else(|| form(plural_category(number, language))).or_else(|| form(PluralCategory::Other)) {
                        self.write(pieces, language, locale, out);
                    }
                }
            }
        }
    }

    /// Fills in a key that has no translation in any language.
    fn write_key<'a>(&'a self, key: &str, locale: &Locale, out: &mut Filled<'a>) {
        let mut arguments = self.arguments.iter();
        let mut chars = key.chars().peekable();
        while let Some(c) = chars.next() {
            match (c, chars.peek()) {
                ('{', Some('}')) => {
                    chars.next();
                    out.value(arguments.next(), locale);
                }
                ('{', Some('{')) | ('}', Some('}')) => out.text.extend(chars.next()),
                _ => out.text.push(c),
            }
        }
    }
}

fn plural_category(number: &str, language: &str) -> PluralCategory {
    let (Ok(number), Ok(locale)) = (number.parse::<fixed_decimal::Decimal>(), language.parse::<icu_locale_core::Locale>()) else {
        return PluralCategory::Other;
    };
    PluralRules::try_new_cardinal(locale.into()).map_or(PluralCategory::Other, |rules| rules.category_for(&number))
}

impl From<&str> for LocalizedStringResource {
    fn from(key: &str) -> Self {
        LocalizedStringResource { source: Source::Key(key.into()), arguments: Vec::new() }
    }
}
impl From<String> for LocalizedStringResource {
    fn from(text: String) -> Self {
        LocalizedStringResource { source: Source::Verbatim(text), arguments: Vec::new() }
    }
}
impl From<AttributedString> for LocalizedStringResource {
    fn from(text: AttributedString) -> Self {
        LocalizedStringResource { source: Source::Attributed(text), arguments: Vec::new() }
    }
}
/// A picture where text goes, as in `Text(Image(systemName: "star"))`.
impl From<Image> for LocalizedStringResource {
    fn from(image: Image) -> Self {
        LocalizedStringResource { source: Source::Image(Box::new(image)), arguments: Vec::new() }
    }
}
macro_rules! verbatim {
    ($([$($generics:tt)*] $ty:ty),* $(,)?) => {$(
        impl<$($generics)*> From<$ty> for LocalizedStringResource {
            fn from(value: $ty) -> Self {
                value.to_string().into()
            }
        }
    )*};
}
verbatim!([] &String, [] char, [T: Display] State<T>, [T: Display] Binding<T>, [T: Display + AppStorageValue] AppStorage<T>);
verbatim!([] i8, [] i16, [] i32, [] i64, [] isize, [] u8, [] u16, [] u32, [] u64, [] usize, [] f32, [] f64);
/// In the language of the app.
impl Display for LocalizedStringResource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.pad(&self.resolve(&Locale::current()))
    }
}

/// The translations of an app.
#[doc(hidden)]
pub struct StringCatalog {
    /// The first is the language the app is written in.
    pub languages: &'static [&'static str],
    /// Sorted by key. Each has a translation per language, empty when missing;
    /// the first never is.
    pub strings: &'static [(&'static str, &'static [&'static [Piece]])],
}
#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum Piece {
    Text(&'static str),
    Argument(usize),
    /// Depends on the number in an argument.
    Plural(usize, &'static [(PluralCategory, &'static [Piece])]),
}
impl StringCatalog {
    fn translations(&self, key: &str) -> Option<&'static [&'static [Piece]]> {
        self.strings.binary_search_by_key(&key, |s| s.0).ok().map(|i| self.strings[i].1)
    }
}
impl PartialEq for StringCatalog {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}
impl std::fmt::Debug for StringCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "StringCatalog({:?})", self.languages)
    }
}

/// Makes a catalog known to the whole program before it starts, so that plain
/// literals find it.
#[doc(hidden)]
pub struct Registered(pub &'static StringCatalog);
inventory::collect!(Registered);

fn registered() -> impl Iterator<Item = &'static StringCatalog> {
    inventory::iter::<Registered>.into_iter().map(|r| r.0)
}

/// What a control says about itself, from `SPOKEN`, with values for `{0}` and
/// `{1}`. An app can translate it like its own text.
pub(crate) fn spoken(words: &str, locale: &Locale, arguments: &[&str]) -> String {
    let own = LocalizedStringResource::interpolated(&words.replace("{0}", "{}").replace("{1}", "{}"), arguments.iter().map(|a| (*a).into()).collect());
    let Source::Key(key) = &own.source else { return String::new() };
    let in_app = registered().any(|c| c.translations(key).zip(locale.best_of(c.languages)).is_some_and(|(t, i)| !t[i].is_empty()));
    if in_app {
        return own.resolve(locale);
    }
    let found = SPOKEN.translations(words).map(|t| t[locale.best_of(SPOKEN.languages).unwrap_or(0)]);
    let text = if let Some([Piece::Text(text)]) = found { text } else { words };
    arguments.iter().enumerate().fold(text.to_string(), |text, (i, a)| text.replace(&format!("{{{i}}}"), a))
}

/// A picture from the app's `resources/images`, in every appearance and scale it
/// has, or an icon from `resources/icons`.
#[derive(Clone, Copy, PartialEq)]
pub struct ImageResource {
    name: &'static str,
    kind: Kind,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Bitmap(&'static [ImageVariant]),
    /// For light and for dark appearance.
    Drawing(&'static VectorImage, &'static VectorImage),
    Icon(&'static VectorImage),
}
#[doc(hidden)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ImageVariant {
    pub dark: bool,
    /// Pixels per point.
    pub scale: u8,
    pub data: &'static [u8],
}
/// What there is to draw of a resource.
pub(crate) enum Loaded {
    /// With its pixels per point.
    Picture(Rc<Picture>, f64),
    Drawing(&'static VectorImage),
    /// Takes the size and the colour of text.
    Icon(&'static VectorImage),
}
impl ImageResource {
    #[doc(hidden)]
    pub const fn generated(name: &'static str, variants: &'static [ImageVariant]) -> Self {
        ImageResource { name, kind: Kind::Bitmap(variants) }
    }
    #[doc(hidden)]
    pub const fn drawing(name: &'static str, light: &'static VectorImage, dark: &'static VectorImage) -> Self {
        ImageResource { name, kind: Kind::Drawing(light, dark) }
    }
    #[doc(hidden)]
    pub const fn icon(name: &'static str, icon: &'static VectorImage) -> Self {
        ImageResource { name, kind: Kind::Icon(icon) }
    }
    pub(crate) fn name(&self) -> &'static str {
        self.name
    }

    /// The version for an appearance and a screen.
    pub(crate) fn load(&self, dark: bool, display_scale: f64) -> Loaded {
        let variants = match self.kind {
            Kind::Bitmap(variants) => variants,
            Kind::Drawing(light, night) => return Loaded::Drawing(if dark { night } else { light }),
            Kind::Icon(icon) => return Loaded::Icon(icon),
        };
        let dark = dark && variants.iter().any(|v| v.dark);
        let candidates = || variants.iter().filter(|v| v.dark == dark);
        let sharp = candidates().filter(|v| f64::from(v.scale) >= display_scale).min_by_key(|v| v.scale);
        let variant = sharp.or_else(|| candidates().max_by_key(|v| v.scale)).expect("an image has a version for light appearance");
        let picture = Picture::bundled(variant.data).unwrap_or_else(|e| panic!("image `{}`: {e}", self.name));
        Loaded::Picture(picture, f64::from(variant.scale))
    }
}
impl std::hash::Hash for ImageResource {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.name.hash(h);
    }
}
impl std::fmt::Debug for ImageResource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImageResource({:?})", self.name)
    }
}

#[doc(hidden)]
pub use crate::picture::{VectorImage, VectorPaint, VectorPath, VectorStroke};
/// A font file from `resources/fonts`.
#[doc(hidden)]
pub use crate::text::BundledFont;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closest_language_is_chosen() {
        let best = |locale: &str, languages: &[&'static str]| Locale(locale).best_of(languages).map(|i| languages[i]);
        assert_eq!(best("vi-VN", &["en", "vi"]), Some("vi"));
        assert_eq!(best("en_GB", &["en", "en-GB"]), Some("en-GB"));
        assert_eq!(best("en-AU", &["en-GB", "en"]), Some("en"));
        assert_eq!(best("fr", &["en", "vi"]), None);
        assert_eq!(best("pt-PT", &["en", "pt-BR", "zh-Hant", "fr"]), Some("pt-BR"));
        assert_eq!(best("zh-HK", &["en", "zh-Hans", "zh-Hant"]), Some("zh-Hant"));
        assert_eq!(best("zh-CN", &["en", "zh-Hant", "zh-Hans"]), Some("zh-Hans"));
        assert_eq!(best("zh-Hans-SG", &["en", "zh-Hant"]), None);
    }

    #[test]
    fn plural_rules_follow_the_language() {
        use PluralCategory::*;
        for (language, number, expected) in [
            ("en", "1", One),
            ("en", "-1", One),
            ("en", "1.0", Other),
            ("en", "0", Other),
            ("fr", "0", One),
            ("ja", "1", Other),
            ("ru", "21", One),
            ("ru", "3", Few),
            ("ru", "5", Many),
            ("ar", "2", Two),
            ("pt-BR", "1", One),
            ("en", "many", Other),
        ] {
            assert_eq!(plural_category(number, language), expected, "{number} in {language}");
        }
    }

    #[test]
    fn a_picture_with_a_name_can_be_shared() {
        let file = |side: u32| -> &'static [u8] { crate::views::Image::from_rgba(vec![255; (side * side * 4) as usize], side, side).data().unwrap().leak() };
        let (small, large, dark) = (file(1), file(2), file(3));
        let variants = vec![
            ImageVariant { dark: false, scale: 1, data: small },
            ImageVariant { dark: false, scale: 2, data: large },
            ImageVariant { dark: true, scale: 3, data: dark },
        ];
        let resource = ImageResource::generated("logo", variants.leak());
        assert_eq!(crate::views::Image(resource).data().as_deref(), Some(large));
    }

    #[test]
    fn text_without_a_translation_is_shown_as_written() {
        let en = Locale("en");
        assert_eq!(LocalizedStringResource("100% {}").resolve(&en), "100% {}");
        let filled = LocalizedStringResource::interpolated("{} is {{5%}} of {}", vec!["1".into(), "20 {}".into()]);
        assert_eq!(filled.resolve(&en), "1 is {5%} of 20 {}");
    }

    #[test]
    fn the_words_of_controls_have_every_language() {
        assert!(SPOKEN.strings.iter().all(|s| s.1.len() == SPOKEN.languages.len()));
        assert!(SPOKEN.strings.is_sorted_by_key(|s| s.0));
        assert_eq!(spoken("Back", &Locale("vi-VN"), &[]), "Quay lại");
        assert_eq!(spoken("Page {0} of {1}", &Locale("de"), &["2", "5"]), "Seite 2 von 5");
        assert_eq!(spoken("Back", &Locale("eo"), &[]), "Back");
        assert_eq!(spoken("Something", &Locale("de"), &[]), "Something");
        assert_eq!(LocalizedStringResource("Back").resolve(&Locale("de")), "Back");
    }

    #[test]
    fn built_in_text_is_translated_but_data_is_not() {
        let ko = Locale("ko-KR");
        assert_eq!(LocalizedStringResource("OK").resolve(&ko), "확인");
        assert_eq!(LocalizedStringResource("OK").resolve(&Locale("vi")), "OK");
        assert_eq!(LocalizedStringResource("Edit").resolve(&Locale("vi")), "Sửa");
        assert_eq!(LocalizedStringResource::interpolated("No Results for “{}”", vec!["x".into()]).resolve(&Locale("vi")), "Không có kết quả nào cho “x”");
        assert_eq!(LocalizedStringResource("OK".to_string()).resolve(&ko), "OK");
    }
}
