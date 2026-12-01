//! Comparing what a `then` found with what it said, the way the spec compares.
//!
//! Apart from `assert` for the one thing it adds: two lengths no date anchors
//! — `then config.keep = 390.days` over a `13.months` — are weighed at 30
//! days to a month, as the simulator weighs them in a rule, and the answer
//! says it relied on that so the step can report it.

use std::ops::Not;

use inspect_sim::{Assumption, Truth, Value, calendar::CONVENTION};

use crate::{journey::Comparison, run::Walker};

impl Walker<'_> {
    /// Record that the `then` line `about` was answered by the convention,
    /// when it was: quoted as the journey wrote it, with no span, because
    /// the journey's text is not the spec's.
    pub(crate) fn assumed_if(&self, relied: bool, about: &str) {
        if relied {
            self.assumed.note(Assumption {
                convention: CONVENTION.to_owned(),
                expression: Some(about.strip_prefix("then ").unwrap_or(about).to_owned()),
                span: None,
            });
        }
    }
}

/// Compare two values the way the assertion asked, and whether the answer
/// relied on the convention.
pub(crate) fn compare(found: &Value, operator: Comparison, wanted: &Value) -> (Truth, bool) {
    match operator {
        Comparison::Equal => found.equals_noting(wanted),
        Comparison::NotEqual => {
            let (truth, relied) = found.equals_noting(wanted);
            (truth.not(), relied)
        }
        _ => match found.compare_noting(wanted) {
            (Some(ordering), relied) => (
                Truth::from_bool(match operator {
                    Comparison::Less => ordering.is_lt(),
                    Comparison::LessOrEqual => ordering.is_le(),
                    Comparison::Greater => ordering.is_gt(),
                    _ => ordering.is_ge(),
                }),
                relied,
            ),
            // Two kinds that do not order is a question with no answer rather
            // than a question answered no.
            (None, _) => (Truth::Unknown, false),
        },
    }
}

/// Whether `wanted` is among `items`, and whether that relied on the convention.
pub(crate) fn among(items: &[Value], wanted: &Value) -> (Truth, bool) {
    let mut relied = false;
    let truth = Truth::any(items.iter().map(|item| {
        let (truth, convention) = item.equals_noting(wanted);
        relied |= convention;
        truth
    }));
    (truth, relied)
}

#[cfg(test)]
mod tests {
    use inspect_sim::Duration;

    use super::*;

    const DAY: i64 = 86_400_000;

    fn months(n: i64) -> Value {
        Value::Duration(Duration::of_months(n))
    }

    fn days(n: i64) -> Value {
        Value::Duration(Duration::of_millis(n * DAY))
    }

    #[test]
    fn lengths_no_date_anchors_are_weighed_by_the_convention_and_say_so() {
        assert_eq!(compare(&months(13), Comparison::Equal, &days(390)), (Truth::True, true));
        assert_eq!(compare(&months(13), Comparison::NotEqual, &days(390)), (Truth::False, true));
        assert_eq!(compare(&months(12), Comparison::Less, &days(365)), (Truth::True, true));
        assert_eq!(compare(&months(1), Comparison::LessOrEqual, &days(29)), (Truth::False, true));
        assert_eq!(compare(&months(1), Comparison::Greater, &days(29)), (Truth::True, true));
        assert_eq!(
            compare(&months(1), Comparison::GreaterOrEqual, &days(31)),
            (Truth::False, true)
        );
    }

    #[test]
    fn an_exact_answer_says_nothing() {
        assert_eq!(compare(&months(12), Comparison::Equal, &months(12)), (Truth::True, false));
        assert_eq!(compare(&days(2), Comparison::Less, &days(3)), (Truth::True, false));
        assert_eq!(compare(&Value::Int(1), Comparison::Less, &days(3)), (Truth::Unknown, false));
    }

    #[test]
    fn membership_by_convention_says_so() {
        assert_eq!(among(&[days(1), months(1)], &days(30)), (Truth::True, true));
        assert_eq!(among(&[days(1)], &days(1)), (Truth::True, false));
    }
}
