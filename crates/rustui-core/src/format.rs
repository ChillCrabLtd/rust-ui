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
use crate::state::{Binding, State};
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
                let text = money.map(|f| f.format_fixed_decimal(&n).to_string());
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

/// What [`FormatStyle::fraction_length`] accepts.
pub trait IntoFractionLength {
    fn into_length(self) -> (u8, u8);
}
impl IntoFractionLength for i32 {
    fn into_length(self) -> (u8, u8) {
        let n = self.clamp(0, 20) as u8;
        (n, n)
    }
}
impl IntoFractionLength for RangeInclusive<i32> {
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
impl<T: Into<FormatInput> + Clone> From<Binding<T>> for FormatInput {
    fn from(value: Binding<T>) -> Self {
        value.get().into()
    }
}

/// Writes a value for wherever text goes, in the language that is used there:
/// `.accessibilityValue(price.formatted(FormatStyle::currency("EUR")))`.
pub trait Formatted: Into<FormatInput> {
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
    locale.identifier().parse().unwrap_or(icu_locale_core::locale!("en"))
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
    let prefs = DateTimeFormatterPreferences::from(&icu(locale));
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
    fn numbers_in_text_keep_what_rust_wrote() {
        let vi = |text| rewrite(text, &Locale("vi"));
        assert_eq!([vi("12345"), vi("-1234.50"), vi("0.5")], ["12.345", "-1.234,50", "0,5"]);
        assert_eq!([vi("007"), vi("0x1F"), vi("1e9"), vi("  5"), vi("NaN")], ["007", "0x1F", "1e9", "  5", "NaN"]);
    }
}
