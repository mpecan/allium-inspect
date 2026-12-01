//! The operators: comparison, the connectives, and arithmetic.
//!
//! Three things happen here that are worth naming, because each is a place
//! where the obvious implementation gives a confidently wrong answer.
//!
//! **A comparison decides what a bare name meant.** In `copy.status =
//! available`, `available` parses as a plain identifier, indistinguishable from
//! a rule parameter that was never supplied. Reading it as a state whenever it
//! is unbound would turn a missing argument into a satisfied precondition;
//! reading it as unknown always would make every status check undecided. The
//! other side of the comparison says which was meant, so the decision is made
//! here and nowhere else.
//!
//! **Ordering across kinds has no answer rather than a negative one.** A string
//! is not less than a duration and it is not greater than one either; the
//! question is malformed, and answering it either way would report a
//! precondition as settled that the spec never posed.
//!
//! **`??` is an `if` with the condition written for you.** `a ?? b` is `a`
//! when `a` is set, `b` when it is null — and undecided when whether it is
//! null is what nobody knows. Taking `b` there would be reading an unknown as
//! null, which is the guess stipulation 1 forbids.
//!
//! **Arithmetic keeps units.** A timestamp plus a duration is a timestamp; two
//! timestamps subtract to a duration; a duration plus an integer is nothing at
//! all. Collapsing them to integers would let `due_at + 21` typecheck its way
//! to an answer that means nothing. Months stay months: a timestamp moved by
//! `13.months` is moved on the calendar, exactly (see `calendar`).
//!
//! **A convention is stated, never silent.** Two lengths no date anchors —
//! `1.month` against `31.days` — are compared at 30 days to a month, and
//! every answer that depended on it records an assumption beside it.
//!
//! Each operator is one of allium's own closed enums, so none of the three
//! functions below has a "that is not an operator I know" branch any more. One
//! of those branches was unreachable: a comparison could never carry `Implies`,
//! because the language puts it on a connective. Reading the operator out of a
//! string is what made it look possible.

use std::ops::Not;

use allium_parser::ast::{BinaryOp, ComparisonOp, Expr, LogicalOp};

use super::{
    Env, Evaluation, Unresolved,
    ast::{bare_name, span_of, truth_value},
    eval,
};
use crate::{
    calendar::{self, CONVENTION, Duration},
    truth::Truth,
    value::Value,
};

/// `left <op> right`.
///
/// Where the identifier-versus-state judgement is made. When one side is a
/// state and the other is a bare name nothing is bound to, the name is read as
/// a state — which is what `copy.status = available` means. When neither side
/// says so, an unbound name stays undecided, so a missing rule argument is
/// reported rather than quietly satisfied.
pub fn compare(
    left_node: &Expr,
    operator: ComparisonOp,
    right_node: &Expr,
    env: &Env<'_>,
) -> Evaluation {
    let mut left = eval(left_node, env);
    let mut right = eval(right_node, env);

    // Only a name that could mean nothing else: an unset field, an undecided
    // computed one, a parameter nobody passed or a name bound to something
    // undecided is a value nobody knows, and a comparison with an unknown side
    // is unknown. Read as the state it spells, `stale: agg != status` with
    // `agg` undecided came out `true` (issue #21).
    if matches!(left.value, Value::Enum(_))
        && right.value.is_unknown()
        && let Some(state) = bare_name(right_node)
        && env.could_be_a_state(state)
    {
        right = Evaluation::known(Value::Enum(state.to_owned()));
    } else if matches!(right.value, Value::Enum(_))
        && left.value.is_unknown()
        && let Some(state) = bare_name(left_node)
        && env.could_be_a_state(state)
    {
        left = Evaluation::known(Value::Enum(state.to_owned()));
    }

    let mut unresolved = left.unresolved;
    unresolved.extend(right.unresolved);

    // `now - closed_at >= config.keep` is `closed_at + config.keep <= now`:
    // the difference is counted from a date, so it is weighed on the
    // calendar, exactly, and the two spellings fall on the same day.
    let anchored = on_the_calendar(left_node, &right.value, env)
        .or_else(|| on_the_calendar(right_node, &left.value, env).map(std::cmp::Ordering::reverse));

    // Two lengths no date anchors are decided at 30 days to a month, and the
    // comparison says so: see `calendar::order`.
    let mut relied = false;
    let truth = match (operator, anchored) {
        (_, Some(ordering)) => Truth::from_bool(holds(operator, ordering)),
        (ComparisonOp::Eq | ComparisonOp::NotEq, None) => {
            let (equal, convention) = left.value.equals_noting(&right.value);
            relied = convention;
            if operator == ComparisonOp::Eq { equal } else { equal.not() }
        }
        (ordering_op, None) => match left.value.compare_noting(&right.value) {
            (Some(ordering), convention) => {
                relied = convention;
                Truth::from_bool(holds(ordering_op, ordering))
            }
            (None, _) => {
                unresolved.push(unorderable(&left.value, &right.value, left_node, right_node, env));
                Truth::Unknown
            }
        },
    };
    if relied {
        env.assume(CONVENTION, between(left_node, right_node));
    }

    Evaluation { value: truth_value(truth), unresolved }
}

/// Whether `operator` holds between two sides that order as `ordering`.
fn holds(operator: ComparisonOp, ordering: std::cmp::Ordering) -> bool {
    match operator {
        ComparisonOp::Eq => ordering.is_eq(),
        ComparisonOp::NotEq => ordering.is_ne(),
        ComparisonOp::Lt => ordering.is_lt(),
        ComparisonOp::LtEq => ordering.is_le(),
        ComparisonOp::Gt => ordering.is_gt(),
        ComparisonOp::GtEq => ordering.is_ge(),
    }
}

/// `later - earlier` weighed against `length` on the calendar, when the
/// difference is of two timestamps and the length has months: how `later`
/// orders against `earlier` moved by `length`, which is exact.
///
/// A difference of two dates is a number of milliseconds, and against
/// `13.months` that has no answer until a date says which months — and here
/// one does, the earlier of the two. Weighed by the convention instead,
/// `now - closed_at >= config.keep` fired days before `closed_at +
/// config.keep <= now` did. `None` for anything else, which is compared as
/// two lengths; a difference bound by a `let` arrives as a length alone and
/// is one of those.
fn on_the_calendar(difference: &Expr, length: &Value, env: &Env<'_>) -> Option<std::cmp::Ordering> {
    let Value::Duration(length) = length else { return None };
    let Expr::BinaryOp { left, op: BinaryOp::Sub, right, .. } = difference else { return None };
    if length.months == 0 {
        return None;
    }
    let (Value::Timestamp(later), Value::Timestamp(earlier)) =
        (eval(left, env).value, eval(right, env).value)
    else {
        return None;
    };
    Some(later.cmp(&calendar::shift(earlier, *length)?))
}

/// Why two values could not be ordered, quoting the pair.
fn unorderable(
    left: &Value,
    right: &Value,
    left_node: &Expr,
    right_node: &Expr,
    env: &Env<'_>,
) -> Unresolved {
    let span = between(left_node, right_node);
    Unresolved {
        reason: format!("{} cannot be ordered against {}", left.described(), right.described()),
        expression: span.and_then(|span| span.slice(env.source)).map(str::to_owned),
        span,
    }
}

/// The span covering both sides of an operator.
///
/// The typed tree does carry a span on the operator node itself, but the two
/// sides are what a reader needs to see and the operator's own span is not
/// passed down here. Joining the operands gives the same text without threading
/// a third argument through every call.
fn between(left: &Expr, right: &Expr) -> Option<inspect_model::Span> {
    let (start, end) = (span_of(left)?, span_of(right)?);
    Some(inspect_model::Span::new(start.start, end.end))
}

/// `and`, `or`, `implies`.
pub fn logical(
    left_node: &Expr,
    operator: LogicalOp,
    right_node: &Expr,
    env: &Env<'_>,
) -> Evaluation {
    let left = eval(left_node, env);
    let right = eval(right_node, env);
    let (left_truth, right_truth) = (left.truth(), right.truth());
    let mut unresolved = left.unresolved;
    unresolved.extend(right.unresolved);

    let truth = match operator {
        LogicalOp::And => left_truth.and(right_truth),
        LogicalOp::Or => left_truth.or(right_truth),
        LogicalOp::Implies => left_truth.implies(right_truth),
    };
    Evaluation { value: truth_value(truth), unresolved }
}

/// `left ?? right`: the left side unless it is null.
///
/// The right side is evaluated only when it is reached, the same as the branch
/// of an `if` nobody took — a name it leaves unbound is no reason for anything
/// when the left was set.
pub fn coalesce(left_node: &Expr, right_node: &Expr, env: &Env<'_>) -> Evaluation {
    let left = eval(left_node, env);
    match left.value {
        Value::Null => {
            let right = eval(right_node, env);
            let mut unresolved = left.unresolved;
            unresolved.extend(right.unresolved);
            // The answer is the right side, so when that is undecided in
            // silence the operator says so, as it does for the left.
            if right.value.is_unknown() && unresolved.is_empty() {
                unresolved.push(super::unresolved_at(
                    "the right side of `??` was never settled",
                    right_node,
                    env.source,
                ));
            }
            Evaluation { value: right.value, unresolved }
        }
        // Whether it is null is the question, so neither side is the answer.
        // A name bound to something undecided arrives saying nothing, and the
        // operator says it rather than leave an unknown with no reason.
        Value::Unknown if left.unresolved.is_empty() => Evaluation::unknown(
            "the left side of `??` was never settled, so whether it is null is not known",
            left_node,
            env.source,
        ),
        _ => left,
    }
}

/// `+`, `-`, `*`, `/` over numbers, durations and timestamps, and `+`
/// between strings.
pub fn arithmetic(
    left_node: &Expr,
    operator: BinaryOp,
    right_node: &Expr,
    env: &Env<'_>,
) -> Evaluation {
    let left = eval(left_node, env);
    let right = eval(right_node, env);
    let mut unresolved = left.unresolved;
    unresolved.extend(right.unresolved);

    // Checked throughout. These are numbers a person typed into a world, so
    // running off the end of an `i64` is ordinary input rather than a bug in a
    // spec — and `just run` is a debug build, where the unchecked form aborts
    // the whole process instead of reporting anything. `literals.rs` and
    // `seed.rs` already went through `checked_mul`; this was the one cluster
    // left doing it raw.
    let computed = match (&left.value, operator, &right.value) {
        // A timestamp plus a duration is a timestamp; the units are the point.
        // Months on the calendar, exactly: a date anchors them.
        (Value::Timestamp(at), BinaryOp::Add, Value::Duration(by)) => {
            calendar::shift(*at, *by).map(Value::Timestamp).ok_or(Fault::Overflow)
        }
        (Value::Timestamp(at), BinaryOp::Sub, Value::Duration(by)) => by
            .negated()
            .and_then(|back| calendar::shift(*at, back))
            .map(Value::Timestamp)
            .ok_or(Fault::Overflow),
        (Value::Timestamp(later), BinaryOp::Sub, Value::Timestamp(earlier)) => later
            .checked_sub(*earlier)
            .map(|millis| Value::Duration(Duration::of_millis(millis)))
            .ok_or(Fault::Overflow),
        // Months and fixed time kept apart, so exact, with no convention.
        (Value::Duration(left), BinaryOp::Add, Value::Duration(right)) => {
            left.checked_add(*right).map(Value::Duration).ok_or(Fault::Overflow)
        }
        (Value::Duration(left), BinaryOp::Sub, Value::Duration(right)) => {
            left.checked_sub(*right).map(Value::Duration).ok_or(Fault::Overflow)
        }
        // `hub.filed_on_by + member`: a set with one more in it, or one fewer.
        // A set on the right is every one of its elements, which is union and
        // difference. In the order they were added, and never twice, so the
        // same steps give the same set whatever else is in the world.
        (Value::Set(items), BinaryOp::Add | BinaryOp::Sub, other) if !other.is_unknown() => {
            let (members, unsure, relied) = combined(items, operator, other);
            if relied {
                env.assume(CONVENTION, between(left_node, right_node));
            }
            if let Some(member) = unsure {
                let span = between(left_node, right_node);
                unresolved.push(Unresolved {
                    reason: format!(
                        "whether {member} is among what `-` takes away could not be decided, so \
                         it was kept"
                    ),
                    expression: span.and_then(|span| span.slice(env.source)).map(str::to_owned),
                    span,
                });
            }
            Ok(Value::Set(members))
        }
        // `box.title + " " + extra`: concatenation, and only between two
        // strings. A number is not spelled into one, because which spelling
        // is a choice the spec did not make.
        (Value::Str(left), BinaryOp::Add, Value::Str(right)) => {
            Ok(Value::Str(format!("{left}{right}")))
        }
        (Value::Int(_), BinaryOp::Div, Value::Int(0)) => Err(Fault::DividedByZero),
        (Value::Int(left), _, Value::Int(right)) => {
            let checked = match operator {
                BinaryOp::Add => left.checked_add(*right),
                BinaryOp::Sub => left.checked_sub(*right),
                BinaryOp::Mul => left.checked_mul(*right),
                BinaryOp::Div => left.checked_div(*right),
            };
            checked.map(Value::Int).ok_or(Fault::Overflow)
        }
        _ => Err(Fault::Undefined),
    };

    let value = match computed {
        Ok(value) => value,
        Err(fault) => {
            // An operand that was already undecided has said why. Adding a
            // second reason on top of it would blame the operator for a gap
            // somewhere underneath it.
            //
            // Unless it said nothing: a name bound to something undecided
            // arrives with no reason, and staying quiet then left an unknown
            // with none at all.
            if left.value.is_unknown() || right.value.is_unknown() {
                if unresolved.is_empty() {
                    let span = between(left_node, right_node);
                    unresolved.push(Unresolved {
                        reason: format!("`{}` was given a side nothing settled", name_of(operator)),
                        expression: span.and_then(|span| span.slice(env.source)).map(str::to_owned),
                        span,
                    });
                }
            } else {
                let span = between(left_node, right_node);
                let reason = match fault {
                    Fault::Undefined => format!(
                        "`{}` is not defined between {} and {}",
                        name_of(operator),
                        left.value.described(),
                        right.value.described()
                    ),
                    Fault::Overflow => format!(
                        "`{}` between {} and {} runs past what a whole number holds here",
                        name_of(operator),
                        left.value.described(),
                        right.value.described()
                    ),
                    Fault::DividedByZero => "divided by zero".to_owned(),
                };
                unresolved.push(Unresolved {
                    reason,
                    expression: span.and_then(|span| span.slice(env.source)).map(str::to_owned),
                    span,
                });
            }
            Value::Unknown
        }
    };
    Evaluation { value, unresolved }
}

/// `items + other` or `items - other`, for a set on the left — and, for
/// `-`, the first member it kept without knowing whether it should have.
///
/// Compared as the spec compares values, as [`Value::set_of`] does: `{x} + y`
/// with both undecided is not one member, and `s - {x}` with `x` undecided
/// takes away nothing it cannot show is `x` — it keeps the member and says so.
///
/// Two lengths no date anchors are weighed by the convention, and the third
/// half of the answer says whether any was.
fn combined(
    items: &[Value],
    operator: BinaryOp,
    other: &Value,
) -> (Vec<Value>, Option<String>, bool) {
    let others: &[Value] = match other {
        Value::Set(more) => more,
        one => std::slice::from_ref(one),
    };
    let relied = std::cell::Cell::new(false);
    let equals = |a: &Value, b: &Value| {
        let (truth, convention) = a.equals_noting(b);
        relied.set(relied.get() || convention);
        truth
    };
    if operator == BinaryOp::Add {
        let mut out = items.to_vec();
        for value in others {
            if !out.iter().any(|member| equals(member, value) == Truth::True) {
                out.push(value.clone());
            }
        }
        (out, None, relied.get())
    } else {
        let mut unsure = None;
        let kept = items
            .iter()
            .filter(|item| match Truth::any(others.iter().map(|other| equals(item, other))) {
                Truth::True => false,
                Truth::False => true,
                Truth::Unknown => {
                    unsure.get_or_insert_with(|| item.render());
                    true
                }
            })
            .cloned()
            .collect();
        (kept, unsure, relied.get())
    }
}

/// Why an arithmetic operator produced nothing.
///
/// Three different answers a reader can act on. Collapsing them into one
/// unknown would tell somebody whose world overflowed that `+` is not defined
/// between two whole numbers, which is both wrong and unfixable.
enum Fault {
    /// The operator means nothing between these two kinds of value.
    Undefined,
    /// It means something, and the answer does not fit.
    Overflow,
    DividedByZero,
}

/// An arithmetic operator as the spec spells it.
fn name_of(operator: BinaryOp) -> &'static str {
    match operator {
        BinaryOp::Add => "+",
        BinaryOp::Sub => "-",
        BinaryOp::Mul => "*",
        BinaryOp::Div => "/",
    }
}
