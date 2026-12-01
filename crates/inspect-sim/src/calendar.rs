//! Lengths of time, and the calendar a timestamp is read on.
//!
//! A `Duration` is two numbers, not one: whole **months**, and fixed time in
//! **milliseconds**. `13.months` is not some number of days — from 31 January
//! it lands on the last day of February a year on, from 1 March on 1 April —
//! so it is kept as months until a date says which ones. `1.year` is
//! `12.months`, exactly, and `2.weeks` is milliseconds, exactly.
//!
//! **The calendar.** A [`crate::Value::Timestamp`] is milliseconds since
//! 1970-01-01T00:00Z, on the proleptic Gregorian calendar, in UTC, with no
//! time zones and no leap seconds. A world starts at `now = 0`, so its clock
//! starts on 1 January 1970. Moving a timestamp by months ([`shift`]) is done
//! on that calendar: the month changes, the day is kept unless the new month
//! is shorter, in which case it is the new month's last, and the time of day
//! is kept. Nothing about that is assumed, so nothing is noted.
//!
//! **The convention.** Two lengths with no date to anchor them — `1.month`
//! against `30.days` — have no answer on any calendar. They are compared at
//! 30 days to a month and 360 to a year, and every comparison whose answer
//! *depends* on that says so with [`CONVENTION`]: see [`order`]. One that does
//! not depend on it — `2.months` against `1.month`, `1.month + 1.day` against
//! nothing — is exact and says nothing.
//!
//! The civil-date arithmetic is Howard Hinnant's, in integers, so it needs no
//! dependency and reads no clock.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Milliseconds in a day.
pub const DAY: i64 = 86_400_000;

/// What a comparison relied on when months met fixed time with no date to
/// anchor them. One fixed sentence, so the same comparison says the same
/// thing every time.
pub const CONVENTION: &str = "taken at 30 days to a month and 360 to a year: a length in months \
                              has no fixed number of days, and this comparison counted it from \
                              no date";

/// A length of time: whole calendar months, and fixed time beside them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Duration {
    /// Calendar months; a year is twelve.
    // `number`, not `bigint`: see `Value::Int`.
    #[ts(type = "number")]
    pub months: i64,
    /// Fixed time, in milliseconds.
    #[ts(type = "number")]
    pub millis: i64,
}

/// Why written text is not a duration this simulator reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// No `.` between an amount and a unit.
    NotADuration,
    /// The part before the `.` is not a whole number.
    NoAmount,
    /// The unit, which is not one of time.
    Unit(String),
    /// The amount times the unit does not fit.
    TooLong,
}

impl Duration {
    /// Fixed time: `millis` milliseconds and no months.
    #[must_use]
    pub const fn of_millis(millis: i64) -> Self {
        Self { months: 0, millis }
    }

    /// Calendar months and no fixed time.
    #[must_use]
    pub const fn of_months(months: i64) -> Self {
        Self { months, millis: 0 }
    }

    /// `21.days`, `13.months`, `1_000.years`, singular or plural.
    ///
    /// # Errors
    ///
    /// When the text is not an amount and a unit of time, or the two do not
    /// fit: [`Unread`] says which.
    pub fn parse(written: &str) -> Result<Self, Unread> {
        let (amount, unit) = written.trim().split_once('.').ok_or(Unread::NotADuration)?;
        let amount = amount.replace('_', "").parse::<i64>().map_err(|_| Unread::NoAmount)?;
        if let Some(millis) = inspect_model::units::millis(unit) {
            return amount.checked_mul(millis).map(Self::of_millis).ok_or(Unread::TooLong);
        }
        if let Some(months) = inspect_model::units::months(unit) {
            return amount.checked_mul(months).map(Self::of_months).ok_or(Unread::TooLong);
        }
        Err(Unread::Unit(unit.to_owned()))
    }

    /// The two added, component by component: exact, and no convention.
    #[must_use]
    pub fn checked_add(self, other: Self) -> Option<Self> {
        Some(Self {
            months: self.months.checked_add(other.months)?,
            millis: self.millis.checked_add(other.millis)?,
        })
    }

    /// `other` taken from this, component by component.
    #[must_use]
    pub fn checked_sub(self, other: Self) -> Option<Self> {
        Some(Self {
            months: self.months.checked_sub(other.months)?,
            millis: self.millis.checked_sub(other.millis)?,
        })
    }

    /// The same length the other way.
    #[must_use]
    pub fn negated(self) -> Option<Self> {
        Some(Self { months: self.months.checked_neg()?, millis: self.millis.checked_neg()? })
    }

    /// The length as a spec would write it: `13.months`, `1.year`, `3.weeks`,
    /// and `1.month + 1.day` when it has both — `13.months - 1.day` when the
    /// fixed time is less, rather than `+ -1.day`, which no spec writes.
    #[must_use]
    pub fn render(self) -> String {
        match (self.months, self.millis) {
            (0, millis) => render_millis(millis),
            (months, 0) => render_months(months),
            // Zero is taken by the arm above, so the sign is all that is left
            // to ask. `i64::MIN` has no positive form and keeps the `+`.
            (months, millis) => match millis.checked_neg().filter(|_| millis.is_negative()) {
                Some(less) => format!("{} - {}", render_months(months), render_millis(less)),
                None => format!("{} + {}", render_months(months), render_millis(millis)),
            },
        }
    }
}

/// Whole months as a spec writes them: in years when they divide.
fn render_months(months: i64) -> String {
    let (count, unit) = if months % 12 == 0 { (months / 12, "year") } else { (months, "month") };
    let plural = if count.abs() == 1 { "" } else { "s" };
    format!("{count}.{unit}{plural}")
}

/// Milliseconds in the largest unit that divides them exactly.
fn render_millis(millis: i64) -> String {
    const UNITS: [(i64, &str); 6] = [
        (604_800_000, "weeks"),
        (DAY, "days"),
        (3_600_000, "hours"),
        (60_000, "minutes"),
        (1_000, "seconds"),
        (1, "milliseconds"),
    ];
    for (size, name) in UNITS {
        if millis != 0 && millis % size == 0 {
            let count = millis / size;
            // `1.day` rather than `1.days`, because that is how a spec writes it.
            let unit = if count.abs() == 1 { name.trim_end_matches('s') } else { name };
            return format!("{count}.{unit}");
        }
    }
    format!("{millis}.milliseconds")
}

/// Order two lengths, and whether the answer relied on [`CONVENTION`].
///
/// Exact whenever the months and the fixed time point the same way — or one
/// of them does not differ at all — because then every month length agrees:
/// `2.months + 1.day` is longer than `1.month` whatever a month is. Only when
/// they pull apart (`1.month` against `31.days`: more months, less time) does
/// the answer turn on how long a month is, and then it is taken at 30 days,
/// and the second half of the answer says so.
///
/// The answer is always the one the convention gives; the flag says only
/// whether a different month length could have changed it.
#[must_use]
pub fn order(left: Duration, right: Duration) -> (Ordering, bool) {
    let months = i128::from(left.months) - i128::from(right.months);
    let millis = i128::from(left.millis) - i128::from(right.millis);
    if months == 0 || millis == 0 || months.signum() == millis.signum() {
        return ((months.signum() + millis.signum()).cmp(&0), false);
    }
    ((months * 30 * i128::from(DAY) + millis).cmp(&0), true)
}

/// `at` moved by `by` on the calendar: the months first, then the fixed time.
///
/// The day of the month is kept unless the month landed on is shorter, and
/// then it is that month's last: 31 January and a month is 28 February, or
/// 29 in a leap year. The time of day is kept. `None` when the answer does
/// not fit a timestamp.
#[must_use]
pub fn shift(at: i64, by: Duration) -> Option<i64> {
    let moved = if by.months == 0 {
        at
    } else {
        let day = i128::from(at.div_euclid(DAY));
        let time = at.rem_euclid(DAY);
        let (year, month, date) = civil_from_days(day);
        let counted = year * 12 + i128::from(month - 1) + i128::from(by.months);
        let (year, month) = (counted.div_euclid(12), counted.rem_euclid(12) + 1);
        let month = u32::try_from(month).ok()?;
        let date = date.min(days_in(year, month));
        let day = i64::try_from(days_from_civil(year, month, date)).ok()?;
        day.checked_mul(DAY)?.checked_add(time)?
    };
    moved.checked_add(by.millis)
}

/// The date `at` falls on, as `YYYY-MM-DD`.
#[must_use]
pub fn date(at: i64) -> String {
    let (year, month, day) = civil_from_days(i128::from(at.div_euclid(DAY)));
    format!("{year:04}-{month:02}-{day:02}")
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
#[must_use]
pub fn days_from_civil(year: i128, month: u32, day: u32) -> i128 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let month = i128::from(month);
    let of_year =
        (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i128::from(day) - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_era_days - 719_468
}

/// The proleptic Gregorian date `days` after 1970-01-01.
#[must_use]
pub fn civil_from_days(days: i128) -> (i128, u32, u32) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days - era * 146_097;
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + i128::from(month <= 2);
    // Both are in range by construction: a day of 1..=31 and a month of 1..=12.
    (year, u32::try_from(month).unwrap_or(1), u32::try_from(day).unwrap_or(1))
}

/// How many days `month` has in `year`.
fn days_in(year: i128, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    /// Milliseconds at midnight on a date.
    fn on(year: i128, month: u32, day: u32) -> i64 {
        i64::try_from(days_from_civil(year, month, day)).unwrap() * DAY
    }

    fn days(n: i64) -> Duration {
        Duration::of_millis(n * DAY)
    }

    #[test]
    fn the_calendar_starts_on_the_first_of_january_1970() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(1969, 12, 31), -1);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(2024, 2, 29), 19_782);
        for day in [-800_000, -1, 0, 1, 11_017, 19_782, 2_932_896] {
            let (y, m, d) = civil_from_days(day);
            assert_eq!(days_from_civil(y, m, d), day, "{day}");
        }
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(-1), "1969-12-31");
        assert_eq!(date(on(2024, 2, 29) + 5), "2024-02-29");
    }

    #[test]
    fn a_month_from_the_end_of_one_is_the_end_of_the_next() {
        let month = Duration::of_months(1);
        assert_eq!(shift(on(2025, 1, 31), month), Some(on(2025, 2, 28)));
        assert_eq!(shift(on(2024, 1, 31), month), Some(on(2024, 2, 29)));
        assert_eq!(shift(on(2025, 3, 31), Duration::of_months(-1)), Some(on(2025, 2, 28)));
        assert_eq!(shift(on(1970, 1, 15), month), Some(on(1970, 2, 15)));
        assert_eq!(shift(on(1969, 12, 31), month), Some(on(1970, 1, 31)));
        assert_eq!(shift(on(1960, 3, 31), Duration::of_months(-13)), Some(on(1959, 2, 28)));
    }

    #[test]
    fn a_year_from_the_twenty_ninth_of_february() {
        let year = Duration::of_months(12);
        assert_eq!(shift(on(2024, 2, 29), year), Some(on(2025, 2, 28)));
        assert_eq!(shift(on(2024, 2, 29), Duration::of_months(48)), Some(on(2028, 2, 29)));
        assert_eq!(shift(on(1972, 2, 29), year), Some(on(1973, 2, 28)));
    }

    #[test]
    fn a_century_is_a_leap_year_only_every_four_hundred_years() {
        let month = Duration::of_months(1);
        assert_eq!(shift(on(2000, 1, 31), month), Some(on(2000, 2, 29)));
        assert_eq!(shift(on(1900, 1, 31), month), Some(on(1900, 2, 28)));
        assert_eq!(shift(on(2100, 1, 31), month), Some(on(2100, 2, 28)));
        for (year, month) in [(1900, 2), (2000, 2), (2100, 2), (2024, 2), (2025, 4), (2025, 12)] {
            let next = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
            let counted = days_from_civil(next.0, next.1, 1) - days_from_civil(year, month, 1);
            assert_eq!(i128::from(days_in(year, month)), counted, "{year}-{month}");
        }
    }

    #[test]
    fn the_time_of_day_is_kept_and_months_move_first() {
        let noon = on(2025, 1, 31) + DAY / 2;
        assert_eq!(shift(noon, Duration::of_months(1)), Some(on(2025, 2, 28) + DAY / 2));
        // Months first: 31 Jan + 1 month is 28 Feb, and a day on is 1 Mar.
        // Days first would have been 1 Feb, then 1 Mar — the same — so the
        // telling case is 30 Jan: 28 Feb then 1 Mar, against 31 Jan then 28 Feb.
        let mixed = Duration { months: 1, millis: DAY };
        assert_eq!(shift(on(2025, 1, 30), mixed), Some(on(2025, 3, 1)));
        assert_eq!(shift(5, days(1)), Some(5 + DAY));
    }

    #[test]
    fn a_shift_that_does_not_fit_is_none() {
        assert_eq!(shift(i64::MAX, Duration::of_millis(1)), None);
        assert_eq!(shift(0, Duration::of_months(i64::MAX)), None);
    }

    #[test]
    fn lengths_order_exactly_unless_months_and_time_pull_apart() {
        use Ordering::{Equal, Greater, Less};
        let month = Duration::of_months(1);
        let year = Duration::of_months(12);
        assert_eq!(order(Duration::of_months(12), year), (Equal, false));
        assert_eq!(order(month, days(30)), (Equal, true));
        assert_eq!(order(month, days(31)), (Less, true));
        assert_eq!(order(month, days(29)), (Greater, true));
        assert_eq!(order(year, days(365)), (Less, true));
        assert_eq!(
            order(Duration { months: 1, millis: DAY }, Duration::default()),
            (Greater, false)
        );
        assert_eq!(
            order(Duration { months: 2, millis: 5 }, Duration { months: 1, millis: 5 }),
            (Greater, false)
        );
        assert_eq!(order(Duration { months: 2, millis: 9 }, month), (Greater, false));
        assert_eq!(order(days(1), days(2)), (Less, false));
        assert_eq!(order(Duration::of_months(-1), Duration::default()), (Less, false));
    }

    #[test]
    fn a_duration_reads_and_writes_the_way_a_spec_does() {
        assert_eq!(Duration::parse("13.months"), Ok(Duration::of_months(13)));
        assert_eq!(Duration::parse("1.year"), Ok(Duration::of_months(12)));
        assert_eq!(Duration::parse("2.years"), Ok(Duration::of_months(24)));
        assert_eq!(Duration::parse("9223372036854775807.years"), Err(Unread::TooLong));
        assert_eq!(Duration::parse(" 1_000.ms "), Ok(Duration::of_millis(1_000)));
        assert_eq!(Duration::parse("3.weeks"), Ok(days(21)));
        assert_eq!(Duration::parse("days"), Err(Unread::NotADuration));
        assert_eq!(Duration::parse("x.days"), Err(Unread::NoAmount));
        assert_eq!(Duration::parse("3.fortnights"), Err(Unread::Unit("fortnights".to_owned())));
        assert_eq!(Duration::parse("9223372036854775807.weeks"), Err(Unread::TooLong));

        assert_eq!(Duration::of_months(13).render(), "13.months");
        assert_eq!(Duration::of_months(12).render(), "1.year");
        assert_eq!(Duration::of_months(24).render(), "2.years");
        assert_eq!(Duration::of_months(1).render(), "1.month");
        assert_eq!(days(1).render(), "1.day");
        assert_eq!(Duration { months: 1, millis: DAY }.render(), "1.month + 1.day");
        assert_eq!(Duration::default().render(), "0.milliseconds");
        // Less fixed time is taken away, and one month back is still one.
        assert_eq!(Duration { months: 13, millis: -DAY }.render(), "13.months - 1.day");
        assert_eq!(Duration { months: -1, millis: -DAY }.render(), "-1.month - 1.day");
        assert_eq!(Duration::of_months(-1).render(), "-1.month");
        assert_eq!(Duration::of_months(-12).render(), "-1.year");
        assert_eq!(days(-1).render(), "-1.day");
    }

    #[test]
    fn arithmetic_on_lengths_is_component_by_component() {
        let sum = Duration::of_months(1).checked_add(days(1));
        assert_eq!(sum, Some(Duration { months: 1, millis: DAY }));
        assert_eq!(sum.and_then(|it| it.checked_sub(days(1))), Some(Duration::of_months(1)));
        assert_eq!(
            Duration { months: 1, millis: -2 }.negated(),
            Some(Duration { months: -1, millis: 2 })
        );
        assert_eq!(Duration::of_months(i64::MIN).negated(), None);
        assert_eq!(Duration::of_millis(i64::MAX).checked_add(Duration::of_millis(1)), None);
        assert_eq!(Duration::of_months(i64::MIN).checked_sub(Duration::of_months(1)), None);
    }

    #[test]
    fn every_day_of_a_whole_era_reads_back_as_itself() {
        // The century corrections in civil_from_days only matter near the end
        // of February in a century year, which no single-date test reaches by
        // accident. One whole 400-year era, every day, both directions, and the
        // dates on each side of the three kinds of century boundary by name.
        let start = days_from_civil(1600, 3, 1);
        let mut previous = civil_from_days(start - 1);
        for day in start..start + 146_097 {
            let (y, m, d) = civil_from_days(day);
            assert!((1..=12).contains(&m) && d >= 1 && d <= days_in(y, m), "{day}: {y}-{m}-{d}");
            assert_eq!(days_from_civil(y, m, d), day, "{y}-{m}-{d}");
            assert!((y, m, d) > previous, "{day} does not follow {previous:?}");
            previous = (y, m, d);
        }
        for (y, m, d) in [
            (1900, 2, 28),
            (1900, 3, 1),
            (2000, 2, 29),
            (2000, 3, 1),
            (2100, 2, 28),
            (2100, 3, 1),
            (2400, 2, 29),
            (1999, 12, 31),
        ] {
            assert_eq!(civil_from_days(days_from_civil(y, m, d)), (y, m, d));
        }
    }
}
