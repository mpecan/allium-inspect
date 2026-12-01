//! The units of a `Duration`, in one table.
//!
//! Allium spells a duration `24.hours`, singular or plural, and lists
//! `.months` and `.years` among the units without saying how long either is.
//! So a unit is one of two kinds: fixed time, counted in milliseconds, or
//! calendar months — a year is twelve — whose length in days depends on
//! which months they are. This module says which kind and how many; it does
//! not decide what a month is. The simulator keeps the two apart, and
//! `inspect_sim::calendar` says how they meet (issue #41).
//!
//! The table was written twice, once for a config default and once for a
//! literal in a rule, and the two had drifted: the second de-pluralised `ms`
//! into `m` and did not know it.

/// Milliseconds in one `unit`, singular or plural; `None` for a unit with no
/// fixed length or none at all.
#[must_use]
pub fn millis(unit: &str) -> Option<i64> {
    match singular(unit) {
        "millisecond" | "ms" => Some(1),
        "second" | "sec" => Some(1_000),
        "minute" | "min" => Some(60_000),
        "hour" | "hr" => Some(3_600_000),
        "day" => Some(86_400_000),
        "week" => Some(604_800_000),
        _ => None,
    }
}

/// Calendar months in one `unit`, singular or plural: a month is one and a
/// year twelve. How many days either is depends on which, and is not decided
/// here: see `inspect_sim::calendar`.
#[must_use]
pub fn months(unit: &str) -> Option<i64> {
    match singular(unit) {
        "month" => Some(1),
        "year" => Some(12),
        _ => None,
    }
}

/// One `s` off, not every trailing `s`: `ms` is a unit in its own right, and
/// de-pluralising it leaves `m`, which is nothing.
fn singular(unit: &str) -> &str {
    if unit == "ms" { unit } else { unit.strip_suffix('s').unwrap_or(unit) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_reads_the_same_singular_or_plural() {
        assert_eq!(millis("day"), Some(86_400_000));
        assert_eq!(millis("days"), Some(86_400_000));
        assert_eq!(millis("weeks"), Some(604_800_000));
        assert_eq!(millis("seconds"), Some(1_000));
        assert_eq!(millis("sec"), Some(1_000));
        assert_eq!(millis("minutes"), Some(60_000));
        assert_eq!(millis("min"), Some(60_000));
        assert_eq!(millis("hours"), Some(3_600_000));
        assert_eq!(millis("hr"), Some(3_600_000));
    }

    #[test]
    fn milliseconds_are_not_de_pluralised_into_nothing() {
        assert_eq!(millis("ms"), Some(1));
        assert_eq!(millis("milliseconds"), Some(1));
    }

    #[test]
    fn a_calendar_unit_is_months_and_has_no_fixed_length() {
        for (unit, count) in [("month", 1), ("months", 1), ("year", 12), ("years", 12)] {
            assert_eq!(millis(unit), None, "{unit}");
            assert_eq!(months(unit), Some(count), "{unit}");
        }
        assert_eq!(months("days"), None);
        assert_eq!(months("fortnights"), None);
    }
}
