//! What a spec asks of a *set* rather than of one value.
//!
//! `exists`, `where`, `for … in` and `in` share one problem: the thing being
//! ranged over may not be a collection at all, and when it is not the answer is
//! undecided rather than empty. They are together because that is the decision
//! they have in common, and out of the dispatcher because the dispatcher should
//! read as a table of what the language has.
//!
//! Each of these used to begin by looking for its own operands under two or
//! three possible key names — `collection` or `source`, `value` or `left` —
//! because the JSON gave no way to know which the parser used. Typed, the
//! operands are fields and the guessing is gone with them.

use std::ops::Not;

use allium_parser::ast::{BinaryOp, Expr, ForBinding, JoinField};

use super::{
    Env, Evaluation, Unresolved, ast::truth_value, bare_name, eval, lambdas, span_of, unresolved_at,
};
use crate::{truth::Truth, value::Value};

/// `exists X` and `not exists X`.
pub(super) fn existence(operand: &Expr, env: &Env<'_>, negated: bool) -> Evaluation {
    let evaluated = eval(operand, env);
    let mut unresolved = evaluated.unresolved;
    let present = match &evaluated.value {
        // One member held is a member, whatever else was left out. None held,
        // from a collection that may have left some out, is not an absence.
        Value::Set(items) => {
            let (answer, omitted) = lambdas::undecided_by_omission(
                Truth::from_bool(!items.is_empty()),
                Truth::False,
                (!unresolved.is_empty()).then_some(operand),
                "exists",
                env,
            );
            unresolved.extend(omitted);
            answer
        }
        Value::Null => Truth::False,
        Value::Unknown => Truth::Unknown,
        // Gone in the state the rule whose `ensures` asks leaves.
        Value::Ref(id) if env.instance(id).is_err() => Truth::False,
        _ => Truth::True,
    };
    let truth = if negated { present.not() } else { present };
    Evaluation { value: truth_value(truth), unresolved }
}

/// What one field of a join lookup is being matched against.
///
/// The two are not interchangeable, and the difference is the whole of why a
/// bare name is kept as one. `Receipt{message: m, reporter: r, kind: read}` is
/// how a spec asks whether a read receipt is already recorded, and `read` is a
/// state of the field it sits beside — not a binding, not a typo, and nothing
/// in this expression says which. Reading it as an unbound name made every
/// such lookup undecided, and `MarkRead` with it.
///
/// So the decision is deferred to the candidate: a name is read as a state
/// only against a field that *holds* one, which is the rule `compare` already
/// applies to `status = applied`. Against anything else it stays undecided,
/// because there it really is a name nothing bound.
enum Wanted<'a> {
    Settled(Value),
    Named(&'a str),
}

impl Wanted<'_> {
    /// Whether a candidate's field is what was asked for.
    fn against(&self, held: &Value) -> Truth {
        match self {
            Wanted::Settled(value) => Truth::from_bool(held == value),
            Wanted::Named(name) => match held {
                Value::Enum(state) => Truth::from_bool(state == name),
                _ => Truth::Unknown,
            },
        }
    }
}

/// `Membership{group: g, member: m}` — the instance whose fields all match.
///
/// A join lookup resolves to **one instance or null**, which is what makes
/// `exists Membership{group: g, member: m}` the ordinary way a spec asks
/// whether a relationship is already recorded. Without it every such rule was
/// undecided, and in a real spec set that is most of the interesting ones.
///
/// Three-valued, and that is the whole care in here. A candidate whose field is
/// `Unknown` has not been ruled *out* — nobody looked — so a lookup that finds
/// no definite match but had an undecided candidate answers undecided rather
/// than null. Treating unknown as "does not match" would report a membership
/// absent because nothing had checked, which is exactly the failure the third
/// truth value exists to prevent.
pub(super) fn join_lookup(
    whole: &Expr,
    entity: &Expr,
    fields: &[JoinField],
    env: &Env<'_>,
) -> Evaluation {
    let Some(name) = entity_named(entity) else {
        return Evaluation::unknown("a join lookup over something unnamed", whole, env.source);
    };

    // Every field first: one unknown among them decides the whole lookup, and
    // evaluating them per candidate would repeat the work and the reasons.
    let mut unresolved = Vec::new();
    let mut deferred = Vec::new();
    let mut wanted: Vec<(&str, Wanted)> = Vec::new();
    for field in fields {
        // `Membership{group}` with no value means a binding of the same name.
        let (evaluated, written) = match &field.value {
            Some(value) => (eval(value, env), bare_name(value)),
            None => {
                (eval_ident_named(&field.field.name, field, env), Some(field.field.name.as_str()))
            }
        };
        // A bare name nothing bound is held back rather than reported: what it
        // means depends on the field it is matched against, and the candidates
        // have not been looked at yet. Its reason is held back with it, and
        // put back the moment the candidates fail to answer the question —
        // "nothing is bound to `m`" is the sentence a reader can act on, and
        // losing it to reach a state reading would be a worse answer given
        // more confidently.
        match (evaluated.value, written) {
            (Value::Unknown, Some(name)) => {
                deferred.extend(evaluated.unresolved);
                wanted.push((&field.field.name, Wanted::Named(name)));
            }
            (value, _) => {
                unresolved.extend(evaluated.unresolved);
                wanted.push((&field.field.name, Wanted::Settled(value)));
            }
        }
    }

    if wanted.iter().any(|(_, wanted)| matches!(wanted, Wanted::Settled(Value::Unknown))) {
        return Evaluation::unknown(
            format!("`{name}` cannot be looked up on a value nothing settled"),
            whole,
            env.source,
        )
        .carrying(unresolved);
    }

    let mut undecided = false;
    for instance in env.world.instances_of(name) {
        let mut matches = Truth::True;
        for (field, value) in &wanted {
            match instance.fields.get(*field) {
                Some(Value::Unknown) | None => matches = matches.and(Truth::Unknown),
                Some(held) => matches = matches.and(value.against(held)),
            }
        }
        match matches {
            Truth::True => {
                return Evaluation { value: Value::Ref(instance.id.clone()), unresolved };
            }
            Truth::Unknown => undecided = true,
            Truth::False => {}
        }
    }

    if undecided {
        unresolved.extend(deferred);
        return Evaluation::unknown(
            format!("a `{name}` might match, and one of its fields is unknown"),
            whole,
            env.source,
        )
        .carrying(unresolved);
    }

    // Nothing matched, and nothing was left open — including any name that was
    // held back. A world with no `Receipt` in it has none whatever `read`
    // meant, so the deferred reasons are dropped rather than reported against
    // an answer they had no part in.
    Evaluation { value: Value::Null, unresolved }
}

/// A qualified join lookup, which the parser hands over as a division.
///
/// `exists membership/Membership{group: g}` should be an `Exists` over a
/// `JoinLookup` whose entity is a `QualifiedName`. `allium-parser` (3.5.3 through 3.6.1) reads
/// the `/` as division instead and produces
///
/// ```text
/// BinaryOp {
///     left:  Exists(Ident "membership"),
///     op:    Div,
///     right: JoinLookup { entity: Ident "Membership", … },
/// }
/// ```
///
/// which this crate then reported, faithfully and uselessly, as "nothing is
/// bound to `membership`" — sending a reader to look for a cast member that was
/// never missing. The same qualified name in *type* position parses correctly,
/// so it is this path alone.
///
/// Recovered rather than reported, because the shape is unambiguous: dividing
/// an `exists` — a boolean — by a set is not an expression any specification
/// means, and the source text at that span says exactly what was intended.
///
/// `tests/upstream.rs` asserts the misparse still happens, so the day it is
/// fixed this becomes dead code loudly rather than quietly.
pub(super) fn misparsed_qualified_lookup<'a>(
    left: &'a Expr,
    op: BinaryOp,
    right: &'a Expr,
) -> Option<&'a Expr> {
    if op != BinaryOp::Div || !matches!(right, Expr::JoinLookup { .. }) {
        return None;
    }
    let Expr::Exists { operand, .. } = left else { return None };
    // A module name, which is lower case in every spec the language admits.
    match operand.as_ref() {
        Expr::Ident(ident) if ident.name.starts_with(char::is_lowercase) => Some(right),
        _ => None,
    }
}

/// The entity a join lookup is over: `Membership`, or `membership/Membership`.
fn entity_named(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Ident(ident) => Some(&ident.name),
        // The module is dropped, the same as everywhere else here: a world
        // holds instances by entity name, and two modules declaring one name is
        // a collision the *spec* has rather than one this can resolve.
        Expr::QualifiedName(name) => Some(&name.name),
        _ => None,
    }
}

/// `Membership{group}` — the field's value is a binding of the same name.
fn eval_ident_named(name: &str, at: &JoinField, env: &Env<'_>) -> Evaluation {
    env.bindings.get(name).map_or_else(
        || {
            Evaluation::unknown(
                super::nothing_bound(name),
                // The field carries the only span there is: the value it would
                // have had is the thing that is not written.
                &Expr::Ident(at.field.clone()),
                env.source,
            )
        },
        |bound| Evaluation::known(bound.clone()),
    )
}

/// `collection where condition`, and `Entity with predicate`.
pub(super) fn filtered(source: &Expr, condition: &Expr, env: &Env<'_>) -> Evaluation {
    let base = eval(source, env);
    let Value::Set(items) = &base.value else {
        return Evaluation::unknown(
            format!("{} cannot be filtered", base.value.described()),
            source,
            env.source,
        )
        .carrying(base.unresolved);
    };

    let mut unresolved = base.unresolved.clone();
    let mut kept = Vec::new();
    for item in items {
        // The element's fields are in scope bare, so `where status = active`
        // reads them without naming it. See `element_scope` for what `this`
        // means in here, which is not the element when something outside
        // already holds it.
        let scope = element_scope(env, item);
        let verdict = eval(condition, &scope);
        let holds = verdict.truth();
        // Only a definite yes keeps an element. An undecided predicate leaves
        // the element out *and* leaves a note saying so, rather than silently
        // widening or narrowing the result.
        //
        // And only an undecided one leaves a note. A collection's notes are
        // read downstream as "may be missing members" — by a loop over it, by
        // `all` and `any` — so a note from a member that *was* decided says
        // something false: `a or b` with `a` true is decided in, and still
        // carries "has no `b` set" from the side nobody needed (issue #23).
        match holds {
            Truth::True => kept.push(item.clone()),
            Truth::False => {}
            Truth::Unknown => unresolved.extend(verdict.unresolved),
        }
    }
    Evaluation { value: Value::Set(kept), unresolved }
}

/// A singular relationship's matches, as the one entity or `null`.
///
/// `allowance: Allowance with plan = this` is at most one allowance, and the
/// language says so by the name (see `inspect_model::cardinality`). Left as
/// the set `with` produces, `high in allowance.levels` read membership in a
/// set of sets and came back `false` — a refusal of a correct spec, not an
/// undecided step (issue #39).
///
/// Several matches is the spec in error, and a candidate the filter could not
/// decide on may be the one that matched, so neither is answered.
pub(super) fn at_most_one(field: &str, read: Evaluation, at: &Expr, env: &Env<'_>) -> Evaluation {
    let Value::Set(items) = &read.value else { return read };
    match items.as_slice() {
        [one] => Evaluation { value: one.clone(), unresolved: read.unresolved },
        [] if read.unresolved.is_empty() => Evaluation::known(Value::Null),
        [] => Evaluation::unknown(
            format!(
                "`{field}` holds at most one, and a candidate it could not decide on may be it"
            ),
            at,
            env.source,
        )
        .carrying(read.unresolved),
        several => Evaluation::unknown(
            format!(
                "`{field}` is singular, so it holds at most one, and {} match it: the \
                 specification is in error",
                several.len()
            ),
            at,
            env.source,
        )
        .carrying(read.unresolved),
    }
}

/// `for x in Collection: condition` — universal quantification.
///
/// This is what every invariant in a real spec is made of. Read as *all*
/// elements satisfy the body, so an empty collection is vacuously true: a spec
/// with no loans does not violate a rule about loans.
///
/// The same node appears in an `ensures` clause, where it means iteration
/// rather than a claim. Which it is depends on the context, not the syntax:
/// `apply` handles the postcondition case and this one handles the assertion.
pub(super) fn quantified(
    binding: &ForBinding,
    collection: &Expr,
    filter: Option<&Expr>,
    body: &Expr,
    env: &Env<'_>,
) -> Evaluation {
    // The one-variable form is every quantifier a real spec writes. A
    // destructured binding ranges over the same elements; naming it after its
    // first part keeps the body's references working rather than binding
    // nothing at all.
    let name = match binding {
        ForBinding::Single(ident) => ident.name.clone(),
        ForBinding::Destructured(parts, _) => {
            parts.first().map_or_else(|| "it".to_owned(), |ident| ident.name.clone())
        }
    };

    let over = eval(collection, env);
    // Reasons on the collection may mean members left out of it; an undecided
    // filter certainly does. Either way agreement among the rest settles
    // nothing — see `lambdas::undecided_by_omission`.
    let mut incomplete = !over.unresolved.is_empty();
    let mut unresolved = over.unresolved;
    let Value::Set(items) = over.value else {
        unresolved.push(Unresolved {
            reason: format!(
                "`{name}` ranges over {}, which has no elements",
                over.value.described()
            ),
            expression: span_of(collection)
                .and_then(|span| span.slice(env.source))
                .map(str::to_owned),
            span: span_of(collection),
        });
        return Evaluation { value: Value::Unknown, unresolved };
    };

    let mut verdicts = Vec::new();
    for item in &items {
        let mut scope = element_scope(env, item);
        scope.set(name.clone(), item.clone());

        // `for l in Loans where status = open:` narrows what is claimed about.
        if let Some(filter) = filter {
            let keep = eval(filter, &scope);
            let holds = keep.truth();
            unresolved.extend(keep.unresolved);
            if holds == Truth::Unknown {
                incomplete = true;
            }
            if holds != Truth::True {
                continue;
            }
        }

        let held = eval(body, &scope);
        let verdict = held.truth();
        unresolved.extend(held.unresolved);
        verdicts.push(verdict);
    }

    let (answer, omitted) = lambdas::undecided_by_omission(
        Truth::all(verdicts),
        Truth::True,
        incomplete.then_some(collection),
        &format!("for {name} in"),
        env,
    );
    unresolved.extend(omitted);
    Evaluation { value: truth_value(answer), unresolved }
}

/// A scope in which `item`'s own fields are visible without naming it.
///
/// `this` is bound to the element **only when nothing else already holds it**,
/// and that exception is the whole of a real reading rather than a defensive
/// one. Inside an entity, `this` means the instance:
///
/// ```text
/// entity Member {
///     loans: Loan with member = this
/// }
/// ```
///
/// means *the loans whose member is this member*. Rebinding `this` to each
/// candidate loan turns it into `member = <that same loan>`, which is false for
/// every loan there could ever be — so the relationship came back empty, the
/// count came back zero, and `is_at_limit` was confidently and quietly wrong.
///
/// Where there is no enclosing `this` — a filter inside an invariant, say —
/// the element is the only thing it could mean, and it still means that.
pub(crate) fn element_scope<'a>(env: &'a Env<'a>, item: &Value) -> Env<'a> {
    let mut scope = match env.bindings.get("this") {
        Some(enclosing) => env.scoped("this", enclosing.clone()),
        None => env.scoped("this", item.clone()),
    };
    if let Value::Ref(id) = item
        && let Some(instance) = env.world.instance(id)
    {
        if let Some(outer) = scope.element.replace(id.clone()) {
            scope.enclosing.push(outer);
        }
        // A bare name the element declares is the element's, whether or not
        // it holds a value. Inside a definition the bindings already hold
        // `this`'s stored fields bare, and one spelled like a field the
        // element computes, or stores and never set, answered for every
        // element in its place — a definite verdict about the wrong instance.
        // Unbound here, the element's own lookup answers it: computed in its
        // scope, or "has no `x` set" (issue #23).
        scope.bindings.retain(|name, _| name == "this" || !env.has(id, name));
        // A reason is only ever for a name still bound: one left beside a
        // name unbound here would be read as explaining whatever is bound
        // under it next.
        let bound = &scope.bindings;
        scope.told.retain(|name, _| bound.contains_key(name));
        scope.bind_stored(instance);
    }
    scope
}

/// `x in collection`, and `x not in collection`.
pub(super) fn membership(
    element: &Expr,
    collection: &Expr,
    env: &Env<'_>,
    negated: bool,
) -> Evaluation {
    let needle = eval(element, env);
    // `message.status in {visible, amended}` reads its declared words as
    // states through the one reading every set written out gets, so `in` puts
    // a word to the same test `=` and a `for` do: an unset field, a parameter
    // or a name bound to an undecided value is not the state it spells (see
    // `literals::set_literal`).
    let haystack = eval(collection, env);
    // Only the collection's own reasons say it may be short of members; the
    // needle's say something about the needle.
    let incomplete = !haystack.unresolved.is_empty();
    let mut unresolved = needle.unresolved;
    unresolved.extend(haystack.unresolved);

    let inside = match &haystack.value {
        // Found among the members it holds is found. Not found, among the
        // members of a collection that may have left some out, is not settled.
        Value::Set(items) => {
            let mut relied = false;
            let found = Truth::any(items.iter().map(|item| {
                let (truth, convention) = item.equals_noting(&needle.value);
                relied |= convention;
                truth
            }));
            if relied {
                let span = super::span_of(element)
                    .zip(super::span_of(collection))
                    .map(|(from, to)| inspect_model::Span::new(from.start, to.end));
                env.assume(crate::calendar::CONVENTION, span);
            }
            let (answer, omitted) = lambdas::undecided_by_omission(
                found,
                Truth::False,
                incomplete.then_some(collection),
                "in",
                env,
            );
            unresolved.extend(omitted);
            answer
        }
        // Anything else — a scalar, or a collection nobody could resolve — is a
        // membership test with no collection to test against. If the haystack
        // came back undecided it has already said why; if it came back as a
        // known scalar, nothing has, and an unknown with no reason is
        // indistinguishable from a bug. `filtered` says exactly this for the
        // same situation, a hundred lines up.
        other => {
            if unresolved.is_empty() {
                unresolved.push(unresolved_at(
                    format!("{} is not a collection to test membership of", other.described()),
                    collection,
                    env.source,
                ));
            }
            Truth::Unknown
        }
    };
    let truth = if negated { inside.not() } else { inside };
    Evaluation { value: truth_value(truth), unresolved }
}
