//! Numbers, money, dates and times in the way a language writes them.
//!
//! ```ignore
//! Text(1234.5, format: .number)                        // 1,234.5   1.234,5
//! Text(0.256, format: .percent)                        // 25.6%     25,6%
//! Text(price, format: .currency(code: "VND"))          // ₫25,000   25.000 ₫
//! Text(now, format: .dateTime(date: .long, time: .shortened))
//! ```

use crate::date::Date;
use crate::resource::{Locale, LocalizedStringResource};
use crate::state::{AppStorage, AppStorageValue, Binding, State};
use fixed_decimal::{Decimal, SignedRoundingMode, UnsignedRoundingMode};
use icu_calendar::Iso;
use icu_calendar::types::RataDie;
use icu_datetime::fieldsets::{T, YMD, YMDE};
use icu_datetime::input::{DateTime, Time};
use icu_datetime::options::YearStyle;
use icu_datetime::{DateTimeFormatter, DateTimeFormatterPreferences};
use icu_decimal::options::{DecimalFormatterOptions, GroupingStrategy};
use icu_decimal::{DecimalFormatter, DecimalFormatterPreferences};
use icu_experimental::dimension::currency::formatter::CurrencyFormatter;
use icu_experimental::dimension::percent::formatter::PercentFormatter;
use std::ops::RangeInclusive;
use std::time::SystemTime;

/// How a value is written as text.
#[derive(Clone, Debug, PartialEq)]
pub struct FormatStyle {
    kind: Kind,
    /// The fewest and the most digits after the decimal separator.
    fraction: Option<(u8, u8)>,
    grouping: bool,
}
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Number,
    Percent,
    Currency(String),
    DateTime(DateStyle, TimeStyle),
}

/// How much of a date is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateStyle {
    Omitted,
    /// 12/25/2026
    Numeric,
    /// Dec 25, 2026
    Abbreviated,
    /// December 25, 2026
    Long,
    /// Friday, December 25, 2026
    Complete,
}
impl DateStyle {
    pub const OMITTED: Self = Self::Omitted;
    pub const NUMERIC: Self = Self::Numeric;
    pub const ABBREVIATED: Self = Self::Abbreviated;
    pub const LONG: Self = Self::Long;
    pub const COMPLETE: Self = Self::Complete;
}
/// How much of a time of day is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeStyle {
    Omitted,
    /// 5:30 PM
    Shortened,
    /// 5:30:45 PM
    Standard,
}
impl TimeStyle {
    pub const OMITTED: Self = Self::Omitted;
    pub const SHORTENED: Self = Self::Shortened;
    pub const STANDARD: Self = Self::Standard;
}

impl FormatStyle {
    pub const NUMBER: Self = Self::of(Kind::Number);
    /// A fraction as a percentage: 0.5 is 50%.
    pub const PERCENT: Self = Self::of(Kind::Percent);
    const fn of(kind: Kind) -> Self {
        FormatStyle { kind, fraction: None, grouping: true }
    }
    /// Money, with the ISO code of its currency, such as `"VND"`.
    pub fn currency(code: impl Into<String>) -> Self {
        Self::of(Kind::Currency(code.into()))
    }
    /// A moment in the time zone of the user.
    pub const fn date_time(date: DateStyle, time: TimeStyle) -> Self {
        Self::of(Kind::DateTime(date, time))
    }
    /// How many digits there are after the decimal separator: a number, or a
    /// range such as `0..=2`.
    pub fn fraction_length(mut self, digits: impl IntoFractionLength) -> Self {
        self.fraction = Some(digits.into_length());
        self
    }
    /// Whether thousands are separated, as in 12,345.
    pub const fn grouping(mut self, grouping: bool) -> Self {
        self.grouping = grouping;
        self
    }

    /// Writes the value in a language.
    pub fn format(&self, value: impl Into<FormatInput>, locale: &Locale) -> String {
        match (&self.kind, value.into().0) {
            (Kind::DateTime(date, time), Input::Moment(at)) => moment(at, *date, *time, locale).unwrap_or_default(),
            (_, Input::Moment(at)) => moment(at, DateStyle::Abbreviated, TimeStyle::Shortened, locale).unwrap_or_default(),
            (_, Input::Number(n)) => self.number(n, locale),
        }
    }
    fn number(&self, value: f64, locale: &Locale) -> String {
        // The shortest decimal that is this number.
        let Ok(mut n) = format!("{value}").parse::<Decimal>() else { return value.to_string() };
        if self.kind == Kind::Percent {
            n.multiply_pow10(2);
            n.absolute.trim_start();
        }
        // Each currency has its own, which ICU knows.
        let (least, most) = self.fraction.unwrap_or((0, 6));
        n.round_with_mode(-i16::from(most), SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfEven));
        n.absolute.trim_end();
        n.absolute.pad_end(-i16::from(least));
        let icu = icu(locale);
        let Some(plain) = decimal(&icu, self.grouping) else { return n.to_string() };
        let formatted = match &self.kind {
            Kind::Percent => PercentFormatter::try_new_with_decimal_formatter((&icu).into(), plain, Default::default()).ok().map(|f| f.format(&n).to_string()),
            Kind::Currency(code) => {
                let money = code.parse().ok().and_then(|c| CurrencyFormatter::try_new_symbol((&icu).into(), c, Default::default()).ok());
                let text = money.map(|f| {
                    if self.fraction.is_none() {
                        // ICU would round halves up, and Foundation to even digits.
                        let places = f.format_fixed_decimal(&1.into()).to_string().chars().filter(|c| c.is_numeric()).count() as i16 - 1;
                        n.round_with_mode(-places, SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfEven));
                    }
                    f.format_fixed_decimal(&n).to_string()
                });
                // Its digits, unless others are asked for.
                let own = |t: String| {
                    let is_digit = |c: char| c.is_numeric();
                    let (Some(from), Some(to)) = (t.find(is_digit), t.rfind(is_digit)) else { return t };
                    let end = to + t[to..].chars().next().map_or(0, char::len_utf8);
                    let mut size = n.clone();
                    size.sign = fixed_decimal::Sign::None;
                    format!("{}{}{}", &t[..from], plain.format(&size), &t[end..])
                };
                text.map(|t| if self.fraction.is_some() || !self.grouping { own(t) } else { t })
            }
            _ => Some(plain.format(&n).to_string()),
        };
        formatted.unwrap_or_else(|| n.to_string())
    }
}

// Reading

impl FormatStyle {
    /// Reads a value that is written in this style, or nearly so: like Foundation,
    /// it does without grouping, signs of percent and currency, and what follows
    /// the value. `None` if there is no value.
    pub fn parse(&self, text: &str, locale: &Locale) -> Option<FormatInput> {
        match &self.kind {
            Kind::DateTime(date, time) => read_moment(text, *date, *time, locale).map(FormatInput::from),
            Kind::Number => read_number(text, false, locale).map(FormatInput::from),
            Kind::Percent => read_number(text, true, locale).map(|n| FormatInput::from(n / 100.0)),
            Kind::Currency(_) => read_number(text, true, locale).map(FormatInput::from),
        }
    }
}
/// `any_start` skips what comes before the digits, such as "US$".
fn read_number(text: &str, any_start: bool, locale: &Locale) -> Option<f64> {
    let plain = decimal(&icu(locale), true)?;
    let write = |n: &str| n.parse::<Decimal>().ok().map(|n| plain.format(&n).to_string());
    let probe = write("1111111.1")?;
    let mut signs = probe.chars().filter(|c| !c.is_numeric());
    let (group, point) = (signs.next()?, signs.next_back()?);
    let digits: Vec<char> = (0..10).filter_map(|d| write(&d.to_string())?.chars().next()).collect();
    let digit = |c: char| c.to_digit(10).or_else(|| digits.iter().position(|d| *d == c).map(|d| d as u32));
    let mut out = String::new();
    let mut chars = text.trim().chars().peekable();
    // Languages use several kinds of space, and people type the common one.
    let is_group = |c: char| c == group || (group.is_whitespace() && c.is_whitespace()) || (group == '’' && c == '\'');
    while let Some(&c) = chars.peek() {
        match c {
            _ if digit(c).is_some() => {
                out.extend(digit(c).and_then(|d| char::from_digit(d, 10)));
            }
            c if c == point && !out.contains('.') && (!out.is_empty() || chars.clone().nth(1).is_some_and(|c| digit(c).is_some())) => out.push('.'),
            '-' | '−' | '\u{200e}' | '\u{200f}' if out.is_empty() || out == "-" => out.extend("-−".contains(c).then_some('-')),
            _ if out.trim_start_matches('-').is_empty() => {
                if !any_start && !c.is_whitespace() {
                    return None;
                }
            }
            // Only between three digits and the next ones.
            c if is_group(c) && !out.contains('.') && chars.clone().skip(1).take(2).filter(|c| digit(*c).is_some()).count() == 2 => {}
            _ => break,
        }
        chars.next();
    }
    out.trim_end_matches('.').parse().ok()
}
fn read_moment(text: &str, date: DateStyle, time: TimeStyle, locale: &Locale) -> Option<Date> {
    use crate::date::{Conventions, Part};
    let conventions = Conventions::of(locale);
    let text = text.to_lowercase();
    // Numbers, and the words between them.
    let mut numbers: Vec<(usize, i32)> = Vec::new();
    let mut words: Vec<(usize, &str)> = Vec::new();
    for (at, piece) in text.split(|c: char| !c.is_alphanumeric()).map(|p| (p.as_ptr() as usize - text.as_ptr() as usize, p)) {
        let mut rest = (at, piece);
        while let Some(first) = rest.1.chars().next() {
            let end = rest.1.find(|c: char| c.is_numeric() != first.is_numeric()).unwrap_or(rest.1.len());
            let part = &rest.1[..end];
            match part.parse() {
                Ok(n) => numbers.push((rest.0, n)),
                Err(_) => words.push((rest.0, part)),
            }
            rest = (rest.0 + end, &rest.1[end..]);
        }
    }
    // The time is what has a colon in it, or else the last numbers.
    let clock = if time == TimeStyle::Omitted {
        Vec::new()
    } else {
        let after_colon = |n: &(usize, i32)| text[..n.0].ends_with(':');
        let start = match numbers.iter().position(after_colon) {
            Some(i) => i.checked_sub(1)?,
            None if date == DateStyle::Omitted => 0,
            None => return None,
        };
        let count = 1 + numbers[start + 1..].iter().take_while(|n| after_colon(n)).count();
        numbers.drain(start..start + count).map(|n| n.1).collect()
    };
    let mut at = Date::now().at(0, 0);
    if date != DateStyle::Omitted {
        // A month can be a word.
        let long = |m: u8| crate::date::Date(2033, m, 1).month_name(locale).to_lowercase();
        let short = |m: u8| FormatStyle::date_time(DateStyle::Abbreviated, TimeStyle::Omitted).format(crate::date::Date(2033, m, 1), locale).to_lowercase();
        let is_month = |m: u8, w: &str| {
            w.chars().count() > 2 && (long(m).split_whitespace().any(|l| l == w) || short(m).split(|c: char| !c.is_alphanumeric()).any(|s| s == w))
        };
        let named: Vec<u8> =
            words.iter().filter_map(|w| Some((1..=12).filter(|m| is_month(*m, w.1)).collect::<Vec<_>>()).filter(|m| m.len() == 1)).flatten().collect();
        let mut found = [None; 3];
        let mut left = numbers.iter().map(|n| n.1);
        for part in conventions.order {
            found[part as usize] = match (part, named.first()) {
                (Part::Month, Some(m)) => Some(i32::from(*m)),
                _ => left.next(),
            };
        }
        let [Some(day), Some(month), Some(year)] = found else { return None };
        // A year is known by its size, wherever it is.
        let (day, year) = if day > 31 { (year, day) } else { (day, year) };
        let year = if year < 100 { year + 2000 } else { year };
        if !(1..=12).contains(&month) || !(1..=i32::from(crate::date::days_in(year, month as u8))).contains(&day) {
            return None;
        }
        at = crate::date::Date(year, month as u8, day as u8);
    }
    if let Some(&hour) = clock.first() {
        let [_, afternoon] = Conventions::halves(locale).map(|h| h.to_lowercase());
        let late = conventions.twelve_hours && !afternoon.is_empty() && text.contains(&afternoon);
        let hour = if conventions.twelve_hours && hour <= 12 { hour % 12 + if late { 12 } else { 0 } } else { hour };
        let minute = clock.get(1).copied().unwrap_or(0);
        if !(0..24).contains(&hour) || !(0..60).contains(&minute) {
            return None;
        }
        at = at.at(hour as u8, minute as u8);
    }
    Some(at)
}

/// A value that a text field can edit: a number, a [`struct@Date`], or an `Option` of
/// one, which is `None` while the field is empty.
pub trait FormattedValue: Clone + 'static {
    #[doc(hidden)]
    fn input(&self) -> Option<FormatInput>;
    #[doc(hidden)]
    fn output(input: FormatInput) -> Option<Self>;
    /// What an empty field means.
    #[doc(hidden)]
    fn empty() -> Option<Self> {
        None
    }
}
macro_rules! whole_numbers {
    ($($ty:ty),*) => {$(impl FormattedValue for $ty {
        fn input(&self) -> Option<FormatInput> {
            Some((*self).into())
        }
        fn output(input: FormatInput) -> Option<Self> {
            let Input::Number(n) = input.0 else { return None };
            let n = n.trunc();
            (n >= <$ty>::MIN as f64 && n <= <$ty>::MAX as f64).then_some(n as $ty)
        }
    })*};
}
whole_numbers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);
macro_rules! floats {
    ($($ty:ty),*) => {$(impl FormattedValue for $ty {
        fn input(&self) -> Option<FormatInput> {
            Some((*self).into())
        }
        fn output(input: FormatInput) -> Option<Self> {
            if let Input::Number(n) = input.0 { Some(n as $ty) } else { None }
        }
    })*};
}
floats!(f32, f64);
impl FormattedValue for Date {
    fn input(&self) -> Option<FormatInput> {
        Some((*self).into())
    }
    fn output(input: FormatInput) -> Option<Self> {
        if let Input::Moment(at) = input.0 { Some(at) } else { None }
    }
}
impl<T: FormattedValue> FormattedValue for Option<T> {
    fn input(&self) -> Option<FormatInput> {
        self.as_ref().and_then(T::input)
    }
    fn output(input: FormatInput) -> Option<Self> {
        T::output(input).map(Some)
    }
    fn empty() -> Option<Self> {
        Some(None)
    }
}

/// What [`FormatStyle::fraction_length`] accepts.
pub trait IntoFractionLength {
    /// The least and the most digits.
    fn into_length(self) -> (u8, u8);
}
impl IntoFractionLength for i32 {
    /// The least and the most digits.
    fn into_length(self) -> (u8, u8) {
        let n = self.clamp(0, 20) as u8;
        (n, n)
    }
}
impl IntoFractionLength for RangeInclusive<i32> {
    /// The least and the most digits.
    fn into_length(self) -> (u8, u8) {
        let (from, to) = self.into_inner();
        (from.clamp(0, 20) as u8, to.clamp(from.max(0), 20) as u8)
    }
}

/// A number or a moment, for a [`FormatStyle`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormatInput(Input);
#[derive(Clone, Copy, Debug, PartialEq)]
enum Input {
    Number(f64),
    Moment(Date),
}
macro_rules! numbers {
    ($($ty:ty),*) => {$(
        impl From<$ty> for FormatInput {
            fn from(value: $ty) -> Self {
                FormatInput(Input::Number(value as f64))
            }
        }
    )*};
}
numbers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64);
impl From<Date> for FormatInput {
    fn from(value: Date) -> Self {
        FormatInput(Input::Moment(value))
    }
}
/// Written in the time zone of the user.
impl From<SystemTime> for FormatInput {
    fn from(value: SystemTime) -> Self {
        Date::from(value).into()
    }
}
impl<T: Into<FormatInput> + Clone> From<State<T>> for FormatInput {
    fn from(value: State<T>) -> Self {
        value.get().into()
    }
}
impl<T: Into<FormatInput> + AppStorageValue> From<AppStorage<T>> for FormatInput {
    fn from(value: AppStorage<T>) -> Self {
        value.get().into()
    }
}
impl<T: Into<FormatInput> + Clone> From<Binding<T>> for FormatInput {
    fn from(value: Binding<T>) -> Self {
        value.get().into()
    }
}

/// Writes a value for wherever text goes, in the language that is used there:
/// `.accessibilityValue(price.formatted(FormatStyle::currency("EUR")))`.
pub trait Formatted: Into<FormatInput> {
    /// This value as text: `price.formatted(FormatStyle::currency("EUR"))`.
    fn formatted(self, style: FormatStyle) -> LocalizedStringResource {
        LocalizedStringResource::formatted(self, style)
    }
}
impl<T: Into<FormatInput>> Formatted for T {}

pub(crate) fn number(value: f64, locale: &Locale) -> String {
    FormatStyle::NUMBER.format(value, locale)
}
/// Without digits after the separator, as VoiceOver says them.
pub(crate) fn percent(fraction: f64, locale: &Locale) -> String {
    FormatStyle::PERCENT.fraction_length(0).format(fraction, locale)
}
/// A number that was written with Rust's formatting, as the language has it.
pub(crate) fn rewrite(text: &str, locale: &Locale) -> String {
    let digits = text.trim_start_matches(['-', '+']);
    // Leading zeros and the like are there for a reason.
    let plain = digits.chars().all(|c| c.is_ascii_digit() || c == '.') && !(digits.starts_with('0') && digits.len() > 1 && !digits.starts_with("0."));
    let number = text.parse::<Decimal>().ok().filter(|_| plain);
    let written = number.and_then(|n| Some(decimal(&icu(locale), true)?.format(&n).to_string()));
    written.unwrap_or_else(|| text.to_string())
}

fn icu(locale: &Locale) -> icu_locale_core::Locale {
    locale.for_numbers()
}
fn decimal(locale: &icu_locale_core::Locale, grouping: bool) -> Option<DecimalFormatter> {
    let mut options = DecimalFormatterOptions::default();
    options.grouping_strategy = Some(if grouping { GroupingStrategy::Auto } else { GroupingStrategy::Never });
    DecimalFormatter::try_new(DecimalFormatterPreferences::from(locale), options).ok()
}

fn moment(at: Date, date: DateStyle, time: TimeStyle, locale: &Locale) -> Option<String> {
    /// 1 January 1970, counted from the year 1.
    const EPOCH: i64 = 719_163;
    let at = DateTime {
        date: icu_calendar::Date::from_rata_die(RataDie::new(EPOCH + at.days()), Iso),
        time: Time::try_new(at.hour(), at.minute(), at.second(), 0).ok()?,
    };
    let prefs = DateTimeFormatterPreferences::from(&locale.for_dates());
    macro_rules! write {
        ($fields:expr) => {
            DateTimeFormatter::try_new(prefs, $fields).ok()?.format(&at).to_string()
        };
    }
    let ymd = match date {
        DateStyle::Numeric => YMD::short().with_year_style(YearStyle::Full),
        DateStyle::Abbreviated => YMD::medium(),
        _ => YMD::long(),
    };
    Some(match (date, time) {
        (DateStyle::Omitted, TimeStyle::Omitted) => String::new(),
        (DateStyle::Omitted, TimeStyle::Shortened) => write!(T::hm()),
        (DateStyle::Omitted, TimeStyle::Standard) => write!(T::hms()),
        (DateStyle::Complete, TimeStyle::Omitted) => write!(YMDE::long()),
        (DateStyle::Complete, TimeStyle::Shortened) => write!(YMDE::long().with_time_hm()),
        (DateStyle::Complete, TimeStyle::Standard) => write!(YMDE::long().with_time_hms()),
        (_, TimeStyle::Omitted) => write!(ymd),
        (_, TimeStyle::Shortened) => write!(ymd.with_time_hm()),
        (_, TimeStyle::Standard) => write!(ymd.with_time_hms()),
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    /// With ordinary spaces in place of the narrow and unbreakable ones.
    fn write(style: FormatStyle, value: impl Into<FormatInput>, language: &str) -> String {
        plain(&style.format(value, &Locale(language)))
    }
    fn plain(text: &str) -> String {
        text.replace(['\u{a0}', '\u{202f}'], " ")
    }

    #[test]
    fn a_region_has_its_own_numbers() {
        // As measured on iOS, with English in Vietnam and in Germany.
        for (language, number) in [("en-VN", "12.345,6"), ("en-GB", "12,345.6"), ("en-DE", "12.345,6"), ("vi-VN", "12.345,6"), ("en-US", "12,345.6")] {
            assert_eq!(write(FormatStyle::NUMBER, 12_345.6, language), number, "{language}");
        }
        let day = Date(2023, 11, 15).at(5, 13);
        assert_eq!(plain(&moment(day, DateStyle::Numeric, TimeStyle::Shortened, &Locale("en-VN")).unwrap()), "15/11/2023, 05:13");
    }

    #[test]
    fn numbers_follow_the_language() {
        // As Foundation writes them on macOS, like the money below.
        for (language, number, percent) in
            [("en", "1,234,567.891", "25.6%"), ("vi", "1.234.567,891", "25,6%"), ("de", "1.234.567,891", "25,6 %"), ("hi", "12,34,567.891", "25.6%")]
        {
            assert_eq!(write(FormatStyle::NUMBER, 1_234_567.891, language), number);
            assert_eq!(write(FormatStyle::PERCENT, 0.256, language), percent);
        }
        assert_eq!(write(FormatStyle::NUMBER.grouping(false), 12_345, "en"), "12345");
        assert_eq!(write(FormatStyle::NUMBER.fraction_length(2), 3, "en"), "3.00");
        assert_eq!(write(FormatStyle::NUMBER.fraction_length(0..=2), 2.0 / 3.0, "vi"), "0,67");
        assert_eq!(write(FormatStyle::NUMBER, 2.0 / 3.0, "en"), "0.666667");
        assert_eq!(write(FormatStyle::NUMBER, f64::INFINITY, "en"), "inf");
    }

    #[test]
    fn money_follows_the_language_and_the_currency() {
        for (code, value, language, expected) in [
            ("USD", 1234.5, "en-US", "$1,234.50"),
            ("USD", -5.0, "en-US", "-$5.00"),
            ("USD", 9.505, "en-US", "$9.50"),
            ("JPY", 1234.5, "en-US", "¥1,234"),
            ("VND", 25_000.0, "vi", "25.000 ₫"),
            ("USD", 1234.5, "vi", "1.234,50 US$"),
            ("EUR", -5.0, "ja", "-€5.00"),
            ("EUR", 1234.5, "de", "1.234,50 €"),
        ] {
            assert_eq!(write(FormatStyle::currency(code), value, language), expected);
        }
        assert_eq!(write(FormatStyle::currency("USD").fraction_length(0), 1234.5, "en"), "$1,234");
        assert_eq!(write(FormatStyle::currency("nonsense"), 5, "en"), "5");
    }

    #[test]
    fn dates_follow_the_language() {
        // 25 December 2026, 17:05:09.
        let at = |date, time, language: &str| plain(&moment(Date::from_seconds(1_798_218_309), date, time, &Locale(language)).unwrap());
        use DateStyle::*;
        use TimeStyle::{Omitted as NoTime, Shortened, Standard};
        for (date, time, english, vietnamese) in [
            (Numeric, NoTime, "12/25/2026", "25/12/2026"),
            (Abbreviated, NoTime, "Dec 25, 2026", "25 thg 12, 2026"),
            (Complete, NoTime, "Friday, December 25, 2026", "Thứ Sáu, 25 tháng 12 2026"),
            (Omitted, Standard, "5:05:09 PM", "17:05:09"),
            (Abbreviated, Shortened, "Dec 25, 2026, 5:05 PM", "17:05 25 thg 12, 2026"),
        ] {
            assert_eq!((at(date, time, "en"), at(date, time, "vi")), (english.to_string(), vietnamese.to_string()));
        }
        assert_eq!(moment(Date::from_seconds(-1), Numeric, Standard, &Locale("en")).map(|t| plain(&t)).unwrap(), "12/31/1969, 11:59:59 PM");
        assert!(write(FormatStyle::date_time(Long, NoTime), SystemTime::now(), "en").contains(", 20"));
    }

    #[test]
    fn values_are_read_as_they_are_written() {
        let number = |style: FormatStyle, text: &str, language: &str| match style.parse(text, &Locale(language)).map(|v| v.0) {
            Some(Input::Number(n)) => Some(n),
            _ => None,
        };
        for (style, text, language, expected) in [
            (FormatStyle::NUMBER, "1,234.57", "en", Some(1234.57)),
            (FormatStyle::NUMBER, "1.234,57", "vi", Some(1234.57)),
            (FormatStyle::NUMBER, "1 234,5", "fr", Some(1234.5)),
            (FormatStyle::NUMBER, "-1234", "en", Some(-1234.0)),
            // As on iOS, what follows the number does not matter.
            (FormatStyle::NUMBER, "1234.57x", "en", Some(1234.57)),
            (FormatStyle::NUMBER, "42.7", "vi", Some(42.0)),
            (FormatStyle::NUMBER, "x12", "en", None),
            (FormatStyle::NUMBER, "", "en", None),
            (FormatStyle::NUMBER, "-", "en", None),
            (FormatStyle::PERCENT, "50", "en", Some(0.5)),
            (FormatStyle::PERCENT, "25.6%", "en", Some(0.256)),
            (FormatStyle::currency("USD"), "$1,234.50", "en-US", Some(1234.5)),
            (FormatStyle::currency("USD"), "9.505", "en", Some(9.505)),
            (FormatStyle::currency("VND"), "25.000 ₫", "vi", Some(25000.0)),
        ] {
            assert_eq!(number(style, text, language), expected, "{text} in {language}");
        }
        assert_eq!(i32::output(42.7.into()), Some(42));
        assert_eq!((u8::output(300.into()), Option::<i32>::empty()), (None, Some(None)));
    }

    #[test]
    fn dates_are_read_as_they_are_written() {
        let at = crate::date::Date(2026, 3, 25).at(17, 5);
        for language in ["en", "vi", "de", "ja", "fr", "es", "ko"] {
            let locale = Locale(language);
            for date in [DateStyle::Numeric, DateStyle::Abbreviated, DateStyle::Long] {
                for time in [TimeStyle::Omitted, TimeStyle::Shortened] {
                    let style = FormatStyle::date_time(date, time);
                    let text = style.format(at, &locale);
                    let expected = if time == TimeStyle::Omitted { at.at(0, 0) } else { at };
                    assert_eq!(style.parse(&text, &locale), Some(expected.into()), "{text:?} in {language}");
                }
            }
        }
        let numeric = FormatStyle::date_time(DateStyle::Numeric, TimeStyle::Omitted);
        assert_eq!(numeric.parse("3/25/26", &Locale("en")), Some(at.at(0, 0).into()));
        assert!(numeric.parse("13/25/2026", &Locale("en")).is_none() && numeric.parse("3/2", &Locale("en")).is_none());
    }

    #[test]
    fn numbers_in_text_keep_what_rust_wrote() {
        let vi = |text| rewrite(text, &Locale("vi"));
        assert_eq!([vi("12345"), vi("-1234.50"), vi("0.5")], ["12.345", "-1.234,50", "0,5"]);
        assert_eq!([vi("007"), vi("0x1F"), vi("1e9"), vi("  5"), vi("NaN")], ["007", "0x1F", "1e9", "  5", "NaN"]);
    }
}
