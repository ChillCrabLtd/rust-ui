//! Dates and times of day, and how languages write them.

use crate::resource::Locale;
use icu_calendar::week::WeekInformation;
use icu_calendar::{Date as IcuDate, Gregorian};
use icu_datetime::fieldsets::{E, M, MD, MDE, T, YM, YMD};
use icu_datetime::input::{DateTime, Time};
use icu_datetime::{DateTimeFormatterPreferences, FixedCalendarDateTimeFormatter as Formatter};
use std::time::SystemTime;

/// A day in the Gregorian calendar and a time on it, as a clock on the wall
/// shows them: it knows nothing of time zones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
}
/// Midnight at the start of a day. A month or day that does not exist becomes
/// the nearest one that does.
#[allow(non_snake_case)]
pub fn Date(year: i32, month: u8, day: u8) -> Date {
    let month = month.clamp(1, 12);
    Date { year, month, day: day.clamp(1, days_in(year, month)), hour: 0, minute: 0, second: 0 }
}
impl Date {
    /// The current time where the user is.
    pub fn now() -> Self {
        SystemTime::now().into()
    }
    /// The same day at another time.
    pub fn at(self, hour: u8, minute: u8) -> Self {
        Date { hour: hour.min(23), minute: minute.min(59), second: 0, ..self }
    }
    /// Such as 2026.
    pub fn year(&self) -> i32 {
        self.year
    }
    /// From 1 to 12.
    pub fn month(&self) -> u8 {
        self.month
    }
    /// From 1 to 31.
    pub fn day(&self) -> u8 {
        self.day
    }
    /// From 0 to 23.
    pub fn hour(&self) -> u8 {
        self.hour
    }
    /// From 0 to 59.
    pub fn minute(&self) -> u8 {
        self.minute
    }
    /// From 0 to 59.
    pub fn second(&self) -> u8 {
        self.second
    }
    /// The same time some days later, or earlier for a negative number.
    pub fn adding_days(self, days: i64) -> Self {
        let there = Self::from_days(self.days() + days);
        Date { hour: self.hour, minute: self.minute, second: self.second, ..there }
    }
    /// The same day some months later. The 31st becomes the last day of a shorter month.
    pub fn adding_months(self, months: i64) -> Self {
        let all = i64::from(self.year) * 12 + i64::from(self.month) - 1 + months;
        self.on(all.div_euclid(12) as i32, all.rem_euclid(12) as u8 + 1, self.day)
    }
    /// Whether both are on the same day, whatever the time.
    pub fn is_same_day(&self, other: &Date) -> bool {
        self.days() == other.days()
    }

    /// From seconds since the start of 1970, in the zone it is shown in.
    pub(crate) fn from_seconds(seconds: i64) -> Self {
        let of_day = seconds.rem_euclid(86_400);
        Date { hour: (of_day / 3600) as u8, minute: (of_day / 60 % 60) as u8, second: (of_day % 60) as u8, ..Self::from_days(seconds.div_euclid(86_400)) }
    }
    /// Another day at the same time.
    pub(crate) fn on(self, year: i32, month: u8, day: u8) -> Self {
        Date { hour: self.hour, minute: self.minute, second: self.second, ..Date(year, month, day) }
    }
    /// Days since 1 January 1970.
    pub(crate) fn days(&self) -> i64 {
        // Years start in March here, so that leap days come last.
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let m = (i64::from(self.month) + 9) % 12;
        let (era, of_era) = (y.div_euclid(400), y.rem_euclid(400));
        let of_year = (153 * m + 2) / 5 + i64::from(self.day) - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
    }
    pub(crate) fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let m = (5 * of_year + 2) / 153;
        let month = if m < 10 { m + 3 } else { m - 9 };
        Date((year + era * 400 + i64::from(month <= 2)) as i32, month as u8, (of_year - (153 * m + 2) / 5 + 1) as u8)
    }
    /// The opposite of [`Date::from_seconds`].
    pub(crate) fn seconds(&self) -> i64 {
        self.days() * 86_400 + i64::from(self.hour) * 3600 + i64::from(self.minute) * 60 + i64::from(self.second)
    }
    /// 0 is Monday.
    pub(crate) fn weekday(&self) -> i64 {
        (self.days() + 3).rem_euclid(7)
    }

    /// The date as the language writes it, such as "Nov 15, 2023".
    pub fn formatted_date(&self, locale: &Locale) -> String {
        self.with(locale, YMD::medium())
    }
    /// The time as the language writes it, such as "5:13 AM".
    pub fn formatted_time(&self, locale: &Locale) -> String {
        self.with(locale, T::hm())
    }
    pub(crate) fn month_and_year(&self, locale: &Locale) -> String {
        self.with(locale, YM::long())
    }
    pub(crate) fn month_name(&self, locale: &Locale) -> String {
        self.with(locale, M::long())
    }
    /// Such as "Mar".
    pub(crate) fn short_month(&self, locale: &Locale) -> String {
        self.with(locale, M::medium())
    }
    /// Such as "Mar 1".
    pub(crate) fn month_and_day(&self, locale: &Locale) -> String {
        self.with(locale, MD::medium())
    }
    pub(crate) fn weekday_name(&self, locale: &Locale) -> String {
        self.with(locale, E::short())
    }
    pub(crate) fn short_day(&self, locale: &Locale) -> String {
        self.with(locale, MDE::medium())
    }
    /// Such as "Sunday, March 1".
    pub(crate) fn spoken_day(&self, locale: &Locale) -> String {
        self.with(locale, MDE::long())
    }
    fn with(&self, locale: &Locale, fields: impl Fields) -> String {
        fields.write(self.icu(), preferences(locale)).unwrap_or_default()
    }
    fn icu(&self) -> Option<DateTime<Gregorian>> {
        let date = IcuDate::try_new_gregorian(self.year, self.month, self.day).ok()?;
        Some(DateTime { date, time: Time::try_new(self.hour, self.minute, self.second, 0).ok()? })
    }
}
/// The time where the user is.
impl From<SystemTime> for Date {
    fn from(at: SystemTime) -> Self {
        let since = match at.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(after) => after.as_secs() as i64,
            Err(before) => -(before.duration().as_secs() as i64),
        };
        Self::from_seconds(since + offset_at(since))
    }
}

/// Fields of a date that ICU can write.
trait Fields: Sized {
    fn write(self, date: Option<DateTime<Gregorian>>, prefs: DateTimeFormatterPreferences) -> Option<String>;
}
macro_rules! fields {
    ($($ty:ty),*) => {$(impl Fields for $ty {
        fn write(self, date: Option<DateTime<Gregorian>>, prefs: DateTimeFormatterPreferences) -> Option<String> {
            Some(Formatter::<Gregorian, _>::try_new(prefs, self).ok()?.format(&date?).to_string())
        }
    })*};
}
fields!(YMD, YM, M, MD, E, MDE, T);

fn preferences(locale: &Locale) -> DateTimeFormatterPreferences {
    locale.for_dates().into()
}

/// How a language arranges dates and times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Conventions {
    /// 0 is Monday.
    pub first_weekday: i64,
    pub twelve_hours: bool,
    /// The order of day, month and year.
    pub order: [Part; 3],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Part {
    // In the order in which dates are read.
    Day,
    Month,
    Year,
}
impl Conventions {
    pub fn of(locale: &Locale) -> Self {
        let icu = locale.for_dates();
        let first_weekday = WeekInformation::try_new((&icu).into()).map_or(0, |w| w.first_weekday as i64 - 1);
        // ICU has no function for these, but a date with three different
        // numbers and a time in the evening show them.
        let probe = Date(2033, 11, 22).at(23, 0);
        let short = probe.with(locale, YMD::short());
        let mut order = [(Part::Day, "22"), (Part::Month, "11"), (Part::Year, "33")].map(|(part, text)| (short.find(text), part));
        if order.iter().all(|o| o.0.is_some()) {
            order.sort_by_key(|o| o.0);
        }
        let time = probe.formatted_time(locale);
        let twelve_hours = time.contains("11");
        Conventions { first_weekday, twelve_hours, order: order.map(|o| o.1) }
    }
    /// What stands for the first and the second half of the day.
    pub fn halves(locale: &Locale) -> [String; 2] {
        [1, 13].map(|hour| {
            let text = Date(2033, 11, 22).at(hour, 0).formatted_time(locale);
            text.chars().filter(|c| !c.is_numeric() && *c != ':').collect::<String>().trim().to_string()
        })
    }
}

pub(crate) fn days_in(year: i32, month: u8) -> u8 {
    match month {
        2 if year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Seconds that local time is ahead of UTC at a moment.
#[cfg(all(unix, target_pointer_width = "64"))]
fn offset_at(time: i64) -> i64 {
    /// `struct tm` of Apple's, Android's and Linux' C libraries.
    #[repr(C)]
    struct Tm {
        fields: [i32; 9],
        gmtoff: i64,
        zone: *const std::ffi::c_char,
    }
    unsafe extern "C" {
        fn localtime_r(time: *const i64, result: *mut Tm) -> *mut Tm;
    }
    let mut tm = Tm { fields: [0; 9], gmtoff: 0, zone: std::ptr::null() };
    // SAFETY: both pointers are valid for the call, and the struct has the
    // layout that these platforms give it.
    let result = unsafe { localtime_r(&time, &mut tm) };
    if result.is_null() { 0 } else { tm.gmtoff }
}
#[cfg(not(all(unix, target_pointer_width = "64")))]
fn offset_at(_: i64) -> i64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_as_the_calendar_does() {
        assert_eq!(Date(1970, 1, 1).days(), 0);
        assert_eq!((Date(2023, 11, 15).days(), Date(2023, 11, 15).weekday()), (19_676, 2));
        for days in (-800_000..800_000).step_by(97) {
            assert_eq!(Date::from_days(days).days(), days);
        }
        assert_eq!(Date(2024, 1, 31).adding_months(1), Date(2024, 2, 29));
        assert_eq!(Date(2023, 1, 15).adding_months(-1), Date(2022, 12, 15));
        assert_eq!(Date(2023, 2, 31), Date(2023, 2, 28));
    }

    #[test]
    fn languages_write_dates_their_own_way() {
        let date = Date(2023, 11, 15).at(5, 13);
        let write = |l: &str| (date.formatted_date(&Locale(l)), date.formatted_time(&Locale(l)).replace('\u{202f}', " "), date.month_and_year(&Locale(l)));
        assert_eq!(write("en"), ("Nov 15, 2023".into(), "5:13 AM".into(), "November 2023".into()));
        assert_eq!(write("en-GB"), ("15 Nov 2023".into(), "05:13".into(), "November 2023".into()));
        assert_eq!(write("vi").2, "tháng 11 năm 2023");
        // As measured on iOS, where the region is Vietnam.
        assert_eq!(write("en-VN"), ("15 Nov 2023".into(), "05:13".into(), "November 2023".into()));
        let hours = |l: &str, twelve: bool| date.at(17, 5).formatted_time(&Locale(l).with_twelve_hours(twelve)).replace('\u{202f}', " ");
        assert_eq!((hours("en", false), hours("en", true)), ("17:05".into(), "5:05 PM".into()));
        assert_eq!((hours("en-VN", true), hours("vi", true)), ("5:05 pm".into(), "5:05 CH".into()));
        assert!(Conventions::of(&Locale("vi").with_twelve_hours(true)).twelve_hours && !Conventions::of(&Locale("en-VN")).twelve_hours);
        use Part::*;
        let of = |l: &str| Conventions::of(&Locale(l));
        assert_eq!(of("en"), Conventions { first_weekday: 6, twelve_hours: true, order: [Month, Day, Year] });
        assert_eq!(of("vi"), Conventions { first_weekday: 0, twelve_hours: false, order: [Day, Month, Year] });
        assert_eq!(of("ja").order, [Year, Month, Day]);
        assert_eq!(Conventions::halves(&Locale("en")), ["AM", "PM"]);
    }
}
