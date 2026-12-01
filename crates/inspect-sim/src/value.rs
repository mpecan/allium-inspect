//! What an expression evaluates to.
//!
//! Deliberately close to what an Allium spec talks about rather than to what a
//! machine offers. A `Duration` is not an integer here, a `Timestamp` is not a
//! `Duration`, and an enum member is not a string — because the spec draws those
//! distinctions and a simulator that flattens them would happily compare a state
//! name to a field name and report `true`.
//!
//! [`Value::Unknown`] is the same idea as `Truth::Unknown` one level down: a
//! value the simulator has no way to determine. It is not null. `null` is
//! something the spec can assert about — `attachment_size = null` is a real
//! precondition with a real answer — whereas `Unknown` means the simulator does
//! not know what is there, and every comparison involving it is undecided.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{calendar::Duration, eval::Unresolved, truth::Truth};

/// The identity of one entity instance in a world.
///
/// Human-readable on purpose: `Message#1` is what appears in the trace, in the
/// world editor and in a shared link, and an opaque id would make all three
/// harder to read for no gain.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct EntityId(pub String);

impl EntityId {
    /// The `n`th instance of `entity`.
    #[must_use]
    pub fn new(entity: &str, ordinal: u64) -> Self {
        Self(format!("{entity}#{ordinal}"))
    }

    /// The entity type this instance is of.
    #[must_use]
    pub fn entity(&self) -> &str {
        self.0.split_once('#').map_or(self.0.as_str(), |(entity, _)| entity)
    }

    /// The id as a string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for EntityId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A value in a simulated world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub enum Value {
    /// Absent, and known to be absent. Distinct from [`Value::Unknown`].
    Null,
    Bool(bool),
    // `number`, not the `bigint` ts-rs would infer from `i64`. What actually
    // crosses the wire is a JSON number, which JavaScript parses as a double —
    // declaring it `bigint` would describe a value nothing ever sends and make
    // every arithmetic use of it a type error. Milliseconds stay exact well past
    // any timescale a specification talks about.
    Int(#[ts(type = "number")] i64),
    /// A decimal. Compared with a tolerance; see [`Value::compare`].
    Float(f64),
    Str(String),
    /// A member of an enumeration, or a state of a status field.
    Enum(String),
    /// Calendar months and fixed time, kept apart: see [`Duration`]. A
    /// duration is not an integer: `21.days` and `21` are different things
    /// and comparing them is a spec error worth surfacing.
    Duration(Duration),
    /// Milliseconds since 1970-01-01T00:00Z, on the calendar the `calendar`
    /// module describes. `now` is a number the user advances from `0`, never
    /// a reading of the system clock.
    Timestamp(#[ts(type = "number")] i64),
    /// A reference to another instance.
    Ref(EntityId),
    /// An ordered collection. Ordered so a trace is reproducible; the language's
    /// sets are unordered and nothing here depends on the order being meaningful.
    Set(Vec<Value>),
    /// The simulator has no way to determine this.
    Unknown,
}

impl Value {
    /// A value the simulator could not determine.
    #[must_use]
    pub fn is_unknown(&self) -> bool {
        matches!(self, Value::Unknown)
    }

    /// Unknown, or a set holding something unknown at any depth.
    ///
    /// `{x.f}` with `f` unset is not the set of one known thing, and two of
    /// them are not equal because both say `Unknown` inside.
    #[must_use]
    pub fn holds_unknown(&self) -> bool {
        match self {
            Value::Unknown => true,
            Value::Set(items) => items.iter().any(Value::holds_unknown),
            _ => false,
        }
    }

    /// The value as a truth, for a bare expression used as a condition.
    ///
    /// Only a boolean is a condition. A non-empty string is not "truthy" here —
    /// Allium has no such coercion, and inventing one would let
    /// `requires: body` pass for a reason the language does not have.
    #[must_use]
    pub fn truth(&self) -> Truth {
        match self {
            Value::Bool(value) => Truth::from_bool(*value),
            _ => Truth::Unknown,
        }
    }

    /// The value as a spec would write it.
    ///
    /// For saying in a report what a comparison was actually given. A duration
    /// comes back in a unit rather than in milliseconds, because `3.weeks` is
    /// legible and `1814400000` is not.
    ///
    /// It is the largest unit that divides exactly, which is *not* necessarily
    /// the one that was written: `21.days` and `3.weeks` are the same number of
    /// milliseconds and nothing here can tell them apart. Anywhere the author's
    /// own spelling matters — a journey quoting its own `after` clause back —
    /// the text is kept beside the value rather than recovered from it.
    #[must_use]
    pub fn render(&self) -> String {
        match self {
            Value::Null => "null".to_owned(),
            Value::Bool(value) => value.to_string(),
            Value::Int(value) => value.to_string(),
            Value::Float(value) => value.to_string(),
            Value::Str(value) => format!("\"{value}\""),
            Value::Enum(value) => value.clone(),
            Value::Duration(length) => length.render(),
            Value::Timestamp(millis) => format!("t+{millis}"),
            Value::Ref(id) => id.as_str().to_owned(),
            Value::Set(items) => {
                let inside: Vec<String> = items.iter().map(Value::render).collect();
                format!("{{{}}}", inside.join(", "))
            }
            Value::Unknown => "unknown".to_owned(),
        }
    }

    /// This value's kind with its article: `an integer`, `a duration`.
    ///
    /// The messages read as sentences to a person, and "a unknown cannot be
    /// ordered against a integer" is the sort of thing that makes a reader
    /// distrust everything else on the panel.
    #[must_use]
    pub fn described(&self) -> String {
        let kind = self.kind();
        let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
        format!("{article} {kind}")
    }

    /// The name of this value's kind, for messages.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Int(_) => "integer",
            Value::Float(_) => "decimal",
            Value::Str(_) => "string",
            Value::Enum(_) => "state",
            Value::Duration(_) => "duration",
            Value::Timestamp(_) => "timestamp",
            Value::Ref(_) => "reference",
            Value::Set(_) => "collection",
            Value::Unknown => "unknown",
        }
    }

    /// A set of `items`, each member held once.
    ///
    /// `{a, b, a}` is the set `{a, b}`, and [`Value::equals`] counts members,
    /// so whatever builds a set from what a spec wrote builds it here — the
    /// seed reading a default and the evaluator reading the same words in a
    /// rule. Built two ways, `config.apps = {a, b, a}` came out false against
    /// a default written `{a, b, a}` (issue #25).
    ///
    /// Only a member *definitely* equal to an earlier one is dropped: two
    /// undecided members may or may not be the same thing, and dropping one
    /// would decide that they were.
    #[must_use]
    pub fn set_of(items: impl IntoIterator<Item = Value>) -> Value {
        let mut members: Vec<Value> = Vec::new();
        for item in items {
            if !members.iter().any(|member| member.equals(&item) == Truth::True) {
                members.push(item);
            }
        }
        Value::Set(members)
    }

    /// Whether two values are equal, in three-valued logic.
    ///
    /// Anything compared with [`Value::Unknown`] is undecided — including
    /// `Unknown = Unknown`, because two things the simulator cannot see are not
    /// thereby the same thing.
    ///
    /// Comparing values of different kinds is `false`, not undecided: the spec
    /// asked a question with a definite answer, and the answer is no. The one
    /// exception is a number against a number of the other numeric kind.
    ///
    /// Two lengths whose answer turns on how long a month is — `1.month`
    /// against `30.days` — are undecided here: this applies no convention.
    /// What answers a spec's own comparison is [`Value::equals_noting`].
    #[must_use]
    pub fn equals(&self, other: &Value) -> Truth {
        self.equality(other, &mut None)
    }

    /// [`Value::equals`], deciding two lengths no date anchors by
    /// [`crate::calendar::CONVENTION`], and whether the answer relied on it.
    #[must_use]
    pub fn equals_noting(&self, other: &Value) -> (Truth, bool) {
        let mut relied = Some(false);
        let truth = self.equality(other, &mut relied);
        (truth, relied == Some(true))
    }

    /// Order two values, as [`Value::compare`] does, deciding two lengths no
    /// date anchors by the convention, and whether the answer relied on it.
    #[must_use]
    pub fn compare_noting(&self, other: &Value) -> (Option<std::cmp::Ordering>, bool) {
        match (self, other) {
            (Value::Duration(left), Value::Duration(right)) => {
                let (ordering, relied) = crate::calendar::order(*left, *right);
                (Some(ordering), relied)
            }
            _ => (self.compare(other), false),
        }
    }

    /// Equality, with the convention applied when `convention` is `Some`, and
    /// set to `Some(true)` there whenever an answer relied on it.
    fn equality(&self, other: &Value, convention: &mut Option<bool>) -> Truth {
        match (self, other) {
            (Value::Unknown, _) | (_, Value::Unknown) => Truth::Unknown,
            (Value::Int(left), Value::Float(right)) | (Value::Float(right), Value::Int(left)) => {
                Truth::from_bool(close(*left as f64, *right))
            }
            (Value::Float(left), Value::Float(right)) => Truth::from_bool(close(*left, *right)),
            (Value::Duration(left), Value::Duration(right)) => {
                match (crate::calendar::order(*left, *right), convention) {
                    ((ordering, false), _) => Truth::from_bool(ordering.is_eq()),
                    ((ordering, true), Some(relied)) => {
                        *relied = true;
                        Truth::from_bool(ordering.is_eq())
                    }
                    ((_, true), None) => Truth::Unknown,
                }
            }
            // A set is equal to another holding the same members in any order:
            // `{"a", "b"}` is `{"b", "a"}`. Compared by position, a journey
            // that wrote a set back in another order than the spec stored it
            // was told the spec said no. Three-valued: equal if the members
            // can be paired off by pairs that are definitely equal, unequal if
            // they cannot be even counting every undecided pair as equal, and
            // undecided between the two.
            //
            // Counting members is only an answer when every member is known.
            // `{x, y}` with both undecided may be one member twice, so its
            // size says nothing; read as two against `{a}`, it was told no,
            // and `config.apps = {a, b, a}` was refused against a default the
            // spec wrote the same way (issue #25). With an undecided member
            // anywhere the two are unequal only if some member has nothing on
            // the other side it could be.
            (Value::Set(left), Value::Set(right)) => {
                let pairs: Vec<Vec<Truth>> = left
                    .iter()
                    .map(|a| right.iter().map(|b| a.equality(b, convention)).collect())
                    .collect();
                if left.len() == right.len() && paired(&pairs, |truth| truth == Truth::True) {
                    Truth::True
                } else if self.holds_unknown() || other.holds_unknown() {
                    let stranded_left =
                        pairs.iter().any(|row| row.iter().all(|truth| *truth == Truth::False));
                    let stranded_right = (0..right.len())
                        .any(|column| pairs.iter().all(|row| row[column] == Truth::False));
                    // More members definitely distinct on one side than the
                    // other holds at all, counting a repeat once: `{x} = {a,
                    // b}` is no, whatever `x` is.
                    let outnumbered = distinct_known(left, convention) > right.len()
                        || distinct_known(right, convention) > left.len();
                    if stranded_left || stranded_right || outnumbered {
                        Truth::False
                    } else {
                        Truth::Unknown
                    }
                } else {
                    Truth::False
                }
            }
            _ => Truth::from_bool(self == other),
        }
    }

    /// Order two values, when they are of comparable kinds.
    ///
    /// `None` when they are not — comparing a string to a duration is a question
    /// with no answer rather than a question answered no, so the caller reports
    /// it as undecided. `None` too for two lengths whose order turns on how
    /// long a month is: see [`Value::compare_noting`].
    #[must_use]
    pub fn compare(&self, other: &Value) -> Option<std::cmp::Ordering> {
        use std::cmp::Ordering;
        match (self, other) {
            (Value::Int(left), Value::Int(right)) => Some(left.cmp(right)),
            (Value::Duration(left), Value::Duration(right)) => {
                let (ordering, relied) = crate::calendar::order(*left, *right);
                (!relied).then_some(ordering)
            }
            (Value::Timestamp(left), Value::Timestamp(right)) => Some(left.cmp(right)),
            (Value::Float(left), Value::Float(right)) => {
                if close(*left, *right) {
                    Some(Ordering::Equal)
                } else {
                    left.partial_cmp(right)
                }
            }
            (Value::Int(left), Value::Float(right)) => {
                let left = *left as f64;
                if close(left, *right) { Some(Ordering::Equal) } else { left.partial_cmp(right) }
            }
            (Value::Float(left), Value::Int(right)) => {
                let right = *right as f64;
                if close(*left, right) { Some(Ordering::Equal) } else { left.partial_cmp(&right) }
            }
            (Value::Str(left), Value::Str(right)) => Some(left.cmp(right)),
            _ => None,
        }
    }

    /// How many elements a collection has.
    #[must_use]
    pub fn count(&self) -> Option<usize> {
        match self {
            Value::Set(items) => Some(items.len()),
            // A null relationship is an empty collection, not an error: an
            // entity with no receipts has `receipts.count = 0`.
            Value::Null => Some(0),
            _ => None,
        }
    }
}

/// How many members of `items` are settled and definitely distinct from each
/// other: a lower bound on how many members the collection has.
fn distinct_known(items: &[Value], convention: &mut Option<bool>) -> usize {
    let mut members: Vec<&Value> = Vec::new();
    for item in items.iter().filter(|item| !item.holds_unknown()) {
        if !members.iter().any(|member| member.equality(item, convention) == Truth::True) {
            members.push(item);
        }
    }
    members.len()
}

/// Whether every row of `pairs` can be given a column of its own whose cell
/// `admits` — a perfect matching, found by augmenting paths. The collections
/// a spec compares are a handful long, so the simple search is enough.
fn paired(pairs: &[Vec<Truth>], admits: impl Fn(Truth) -> bool) -> bool {
    fn augment(
        row: usize,
        pairs: &[Vec<Truth>],
        admits: &dyn Fn(Truth) -> bool,
        seen: &mut [bool],
        owner: &mut [Option<usize>],
    ) -> bool {
        for (column, truth) in pairs[row].iter().enumerate() {
            if !admits(*truth) || seen[column] {
                continue;
            }
            seen[column] = true;
            let free = match owner[column] {
                None => true,
                Some(other) => augment(other, pairs, admits, seen, owner),
            };
            if free {
                owner[column] = Some(row);
                return true;
            }
        }
        false
    }
    let mut owner = vec![None; pairs.len()];
    (0..pairs.len()).all(|row| {
        let mut seen = vec![false; pairs.len()];
        augment(row, pairs, &admits, &mut seen, &mut owner)
    })
}

/// Whether two decimals are equal to within a tolerance.
///
/// Spec values are written by hand — `0.1`, `99.9`, `1.5` — and exact float
/// equality would report `0.1 + 0.2 = 0.3` as false. The spec means the two to
/// be the same number, and a simulator that disagreed would be technically
/// correct and useless.
fn close(left: f64, right: f64) -> bool {
    if left == right {
        return true;
    }
    let scale = left.abs().max(right.abs()).max(1.0);
    (left - right).abs() <= f64::EPSILON * 64.0 * scale
}

/// One entity instance: its type, and what its fields hold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Instance {
    pub id: EntityId,
    /// The entity type, unqualified: `Message`.
    pub entity: String,
    /// The module that declares it.
    pub module: String,
    /// Field values, ordered so a world serialises identically twice.
    pub fields: BTreeMap<String, Value>,
    /// Why a field holds [`Value::Unknown`], for each one a rule wrote that way.
    ///
    /// The reason belongs to the write — `box.out = box.title ?? summary(box)`
    /// with nobody answering `summary` — and is needed at the read, which may
    /// be a journey's `then` a step later. Stored as a bare unknown, it read
    /// back as "`b.out` is unknown" and nothing else: the shape stipulation 1
    /// calls indistinguishable from a bug (issue #27).
    ///
    /// Left out of the wire when empty, so a world with nothing undecided in
    /// it serialises exactly as it did before this existed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<BTreeMap<String, Vec<Unresolved>>>")]
    pub why: BTreeMap<String, Vec<Unresolved>>,
}

impl Instance {
    /// An instance of `entity` from `module`, with no fields set.
    #[must_use]
    pub fn new(id: EntityId, entity: impl Into<String>, module: impl Into<String>) -> Self {
        Self {
            id,
            entity: entity.into(),
            module: module.into(),
            fields: BTreeMap::new(),
            why: BTreeMap::new(),
        }
    }

    /// The value of `field`.
    ///
    /// A field the instance does not carry is [`Value::Unknown`], not null. The
    /// spec may well require it to be set; the simulator simply has not been
    /// told what it is, and saying "null" would answer a question about the
    /// world with a fact about the simulator.
    #[must_use]
    pub fn field(&self, field: &str) -> Value {
        self.fields.get(field).cloned().unwrap_or(Value::Unknown)
    }

    /// Set `field` to `value`, forgetting why it was undecided before.
    pub fn set(&mut self, field: impl Into<String>, value: Value) {
        let field = field.into();
        self.why.remove(&field);
        self.fields.insert(field, value);
    }

    /// Set `field` to `value`, and when that is undecided — or a collection
    /// holding something undecided — remember `why`.
    ///
    /// A settled value forgets any reason, the same as [`Self::set`]: a reason
    /// kept beside a value it no longer explains would be read as explaining
    /// whatever is written there next. `{a, pick(b)}` with `pick` unanswered
    /// is not settled: its member may be `a`, so its count is not known.
    pub fn set_explained(&mut self, field: impl Into<String>, value: Value, why: Vec<Unresolved>) {
        let field = field.into();
        let undecided = value.holds_unknown() && !why.is_empty();
        self.set(field.clone(), value);
        if undecided {
            self.why.insert(field, why);
        }
    }

    /// Why `field` holds an undecided value, when a write said.
    ///
    /// Nothing for a field that holds anything else, whatever arrived over the
    /// wire beside it.
    #[must_use]
    pub fn why(&self, field: &str) -> &[Unresolved] {
        match self.fields.get(field) {
            Some(value) if value.holds_unknown() => self.why.get(field).map_or(&[], Vec::as_slice),
            _ => &[],
        }
    }

    /// The same instance with `field` set.
    #[must_use]
    pub fn with(mut self, field: impl Into<String>, value: Value) -> Self {
        self.set(field, value);
        self
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_value_renders_the_way_a_spec_writes_it() {
        assert_eq!(Value::Enum("open".to_owned()).render(), "open");
        assert_eq!(Value::Str("Ada".to_owned()).render(), "\"Ada\"");
        assert_eq!(Value::Int(5).render(), "5");
        assert_eq!(Value::Bool(false).render(), "false");
        assert_eq!(Value::Null.render(), "null");
        assert_eq!(Value::Unknown.render(), "unknown");
    }

    #[test]
    fn a_duration_renders_in_the_largest_unit_that_divides_it() {
        assert_eq!(Value::Duration(Duration::of_millis(2 * 3_600_000)).render(), "2.hours");
        assert_eq!(Value::Duration(Duration::of_millis(30 * 86_400_000)).render(), "30.days");
        assert_eq!(Value::Duration(Duration::of_millis(1_500)).render(), "1500.milliseconds");
        assert_eq!(Value::Duration(Duration::of_millis(0)).render(), "0.milliseconds");
    }

    #[test]
    fn one_of_something_is_singular() {
        // `1.days` is not how a spec writes it.
        assert_eq!(Value::Duration(Duration::of_millis(86_400_000)).render(), "1.day");
        assert_eq!(Value::Duration(Duration::of_millis(604_800_000)).render(), "1.week");
    }

    #[test]
    fn the_unit_written_is_not_recoverable_and_this_does_not_pretend() {
        // `21.days` and `3.weeks` are the same number of milliseconds. Rendering
        // picks the larger unit and is honest about it in its doc rather than
        // guessing which one somebody typed — anywhere the spelling matters, the
        // text is kept beside the value.
        assert_eq!(Value::Duration(Duration::of_millis(21 * 86_400_000)).render(), "3.weeks");
        assert_eq!(Value::Duration(Duration::of_millis(24 * 3_600_000)).render(), "1.day");
    }

    #[test]
    fn a_set_renders_its_members() {
        let set = Value::Set(vec![Value::Enum("a".to_owned()), Value::Int(2)]);
        assert_eq!(set.render(), "{a, 2}");
    }

    use super::*;

    #[test]
    fn an_entity_id_names_its_type_and_ordinal() {
        let id = EntityId::new("Message", 1);
        assert_eq!(id.as_str(), "Message#1");
        assert_eq!(id.entity(), "Message");
        assert_eq!(id.to_string(), "Message#1");
    }

    #[test]
    fn an_entity_id_with_no_ordinal_is_all_type() {
        assert_eq!(EntityId("Seeded".to_owned()).entity(), "Seeded");
    }

    #[test]
    fn equality_is_undecided_whenever_either_side_is_unknown() {
        assert_eq!(Value::Unknown.equals(&Value::Int(1)), Truth::Unknown);
        assert_eq!(Value::Int(1).equals(&Value::Unknown), Truth::Unknown);
        // Two things the simulator cannot see are not thereby the same thing.
        assert_eq!(Value::Unknown.equals(&Value::Unknown), Truth::Unknown);
    }

    #[test]
    fn null_is_a_value_the_spec_can_ask_about() {
        // `attachment_size = null` is a real precondition with a real answer,
        // which is exactly what separates null from unknown.
        assert_eq!(Value::Null.equals(&Value::Null), Truth::True);
        assert_eq!(Value::Null.equals(&Value::Int(0)), Truth::False);
        assert_eq!(Value::Null.equals(&Value::Unknown), Truth::Unknown);
    }

    #[test]
    fn values_of_different_kinds_are_definitely_not_equal() {
        // A question with a definite answer, and the answer is no.
        assert_eq!(
            Value::Str("held".to_owned()).equals(&Value::Enum("held".to_owned())),
            Truth::False
        );
        assert_eq!(Value::Int(1).equals(&Value::Bool(true)), Truth::False);
        assert_eq!(Value::Duration(Duration::of_millis(1)).equals(&Value::Int(1)), Truth::False);
    }

    #[test]
    fn a_state_name_and_a_string_are_different_things() {
        // The distinction the whole enum kind exists for. Flattened to strings,
        // `status = "held"` and `status = held` become the same question.
        let held = Value::Enum("held".to_owned());
        assert_eq!(held.equals(&Value::Enum("held".to_owned())), Truth::True);
        assert_eq!(held.equals(&Value::Enum("absent".to_owned())), Truth::False);
    }

    #[test]
    fn the_two_numeric_kinds_compare_across() {
        assert_eq!(Value::Int(3).equals(&Value::Float(3.0)), Truth::True);
        assert_eq!(Value::Float(3.0).equals(&Value::Int(3)), Truth::True);
        assert_eq!(Value::Int(3).equals(&Value::Float(3.5)), Truth::False);
    }

    #[test]
    fn decimals_compare_with_a_tolerance() {
        // Spec numbers are written by hand and meant as numbers. Exact float
        // equality would report this pair as different.
        assert_eq!(Value::Float(0.1 + 0.2).equals(&Value::Float(0.3)), Truth::True);
        assert_eq!(Value::Float(1.0).equals(&Value::Float(1.000001)), Truth::False);
    }

    #[test]
    fn a_set_holds_each_member_once_and_every_undecided_one() {
        assert_eq!(
            Value::set_of([Value::Int(1), Value::Int(2), Value::Int(1), Value::Float(2.0)]),
            Value::Set(vec![Value::Int(1), Value::Int(2)])
        );
        // Two undecided members may be one thing or two; neither is dropped.
        assert_eq!(
            Value::set_of([Value::Unknown, Value::Unknown, Value::Int(1)]),
            Value::Set(vec![Value::Unknown, Value::Unknown, Value::Int(1)])
        );
        assert_eq!(Value::set_of([]), Value::Set(Vec::new()));
    }

    #[test]
    fn collections_compare_element_by_element() {
        let one = Value::Set(vec![Value::Int(1), Value::Int(2)]);
        assert_eq!(one.equals(&Value::Set(vec![Value::Int(1), Value::Int(2)])), Truth::True);
        assert_eq!(one.equals(&Value::Set(vec![Value::Int(1)])), Truth::False);
        assert_eq!(
            one.equals(&Value::Set(vec![Value::Int(1), Value::Unknown])),
            Truth::Unknown,
            "one undecided element leaves the whole comparison undecided"
        );
    }

    /// More members definitely distinct on one side than the other holds at
    /// all is a decided no, an undecided member or not: `{x}` cannot be two
    /// things. A repeat counts once, and an undecided member counts for none.
    #[test]
    fn a_set_too_small_to_hold_the_others_distinct_members_is_not_equal() {
        let (a, b) = (Value::Enum("a".to_owned()), Value::Enum("b".to_owned()));
        let lone = Value::Set(vec![Value::Unknown]);
        let two = Value::Set(vec![a.clone(), b.clone()]);
        assert_eq!(lone.equals(&two), Truth::False);
        assert_eq!(two.equals(&lone), Truth::False);
        let repeated = Value::Set(vec![a.clone(), a.clone()]);
        assert_eq!(lone.equals(&repeated), Truth::Unknown, "`x` may be `a`");
        let pair = Value::Set(vec![Value::Unknown, Value::Unknown]);
        assert_eq!(pair.equals(&two), Truth::Unknown);
        assert_eq!(
            pair.equals(&Value::Set(vec![a])),
            Truth::Unknown,
            "`x` and `y` may both be `a`"
        );
    }

    /// A set is the same set whatever order its members were written in.
    #[test]
    fn collections_compare_as_sets_whatever_the_order() {
        let text = |items: &[&str]| {
            Value::Set(items.iter().map(|item| Value::Str((*item).to_owned())).collect())
        };
        assert_eq!(text(&["a", "b"]).equals(&text(&["b", "a"])), Truth::True);
        assert_eq!(text(&["a", "b"]).equals(&text(&["b", "c"])), Truth::False);
        // Each member once: `{a, a}` is not `{a, b}`.
        assert_eq!(text(&["a", "a"]).equals(&text(&["a", "b"])), Truth::False);
        // An undecided member that could make them equal leaves it open, and
        // one that could not leaves it unequal.
        let open = Value::Set(vec![Value::Unknown, Value::Str("a".to_owned())]);
        assert_eq!(open.equals(&text(&["b", "a"])), Truth::Unknown);
        let closed = Value::Set(vec![Value::Unknown, Value::Str("c".to_owned())]);
        assert_eq!(closed.equals(&text(&["a", "b"])), Truth::False);
        // Sizes are not counted past an undecided member: two of them may be
        // one member written twice, and an empty side strands every member of
        // the other.
        let two_open = Value::Set(vec![Value::Unknown, Value::Unknown]);
        assert_eq!(two_open.equals(&text(&["a"])), Truth::Unknown);
        assert_eq!(text(&["a"]).equals(&two_open), Truth::Unknown);
        let three = Value::Set(vec![Value::Unknown, Value::Unknown, Value::Str("c".to_owned())]);
        assert_eq!(three.equals(&text(&["a", "b"])), Truth::False);
        assert_eq!(text(&["a", "b"]).equals(&three), Truth::False);
        assert_eq!(text(&[]).equals(&Value::Set(vec![Value::Unknown])), Truth::False);
        assert_eq!(Value::Set(vec![Value::Unknown]).equals(&text(&[])), Truth::False);
        // A pairing found only by moving an earlier choice.
        let left = Value::Set(vec![Value::Unknown, Value::Str("a".to_owned())]);
        assert_eq!(left.equals(&text(&["a", "b"])), Truth::Unknown);
    }

    #[test]
    fn ordering_works_within_a_kind() {
        use std::cmp::Ordering;
        assert_eq!(Value::Int(1).compare(&Value::Int(2)), Some(Ordering::Less));
        assert_eq!(
            Value::Duration(Duration::of_millis(5))
                .compare(&Value::Duration(Duration::of_millis(5))),
            Some(Ordering::Equal)
        );
        assert_eq!(Value::Timestamp(9).compare(&Value::Timestamp(2)), Some(Ordering::Greater));
        assert_eq!(
            Value::Str("a".to_owned()).compare(&Value::Str("b".to_owned())),
            Some(Ordering::Less)
        );
    }

    #[test]
    fn ordering_across_incomparable_kinds_has_no_answer() {
        // Not "false": the question has no answer, and the caller reports it as
        // undecided rather than as a definite no.
        assert_eq!(
            Value::Str("a".to_owned()).compare(&Value::Duration(Duration::of_millis(1))),
            None
        );
        assert_eq!(Value::Duration(Duration::of_millis(1)).compare(&Value::Timestamp(1)), None);
        assert_eq!(Value::Unknown.compare(&Value::Int(1)), None);
        assert_eq!(Value::Null.compare(&Value::Int(1)), None);
    }

    #[test]
    fn only_a_boolean_is_a_condition() {
        // Allium has no truthiness. Inventing it would let `requires: body`
        // pass for a reason the language does not have.
        assert_eq!(Value::Bool(true).truth(), Truth::True);
        assert_eq!(Value::Bool(false).truth(), Truth::False);
        assert_eq!(Value::Str("anything".to_owned()).truth(), Truth::Unknown);
        assert_eq!(Value::Int(1).truth(), Truth::Unknown);
        assert_eq!(Value::Null.truth(), Truth::Unknown);
    }

    #[test]
    fn counting_a_collection_gives_its_size() {
        assert_eq!(Value::Set(vec![Value::Int(1), Value::Int(2)]).count(), Some(2));
        assert_eq!(Value::Set(Vec::new()).count(), Some(0));
    }

    #[test]
    fn counting_an_absent_relationship_gives_zero() {
        // An entity with no receipts has `receipts.count = 0`, not an error.
        assert_eq!(Value::Null.count(), Some(0));
    }

    #[test]
    fn counting_something_that_is_not_a_collection_has_no_answer() {
        assert_eq!(Value::Int(3).count(), None);
        assert_eq!(Value::Unknown.count(), None);
    }

    #[test]
    fn every_kind_gets_the_right_article() {
        // "a unknown cannot be ordered against a integer" is the sort of thing
        // that makes a reader distrust everything else on the panel.
        assert_eq!(Value::Unknown.described(), "an unknown");
        assert_eq!(Value::Int(0).described(), "an integer");
        assert_eq!(Value::Duration(Duration::of_millis(0)).described(), "a duration");
        assert_eq!(Value::Str(String::new()).described(), "a string");
        assert_eq!(Value::Enum(String::new()).described(), "a state");
        assert_eq!(Value::Ref(EntityId::new("E", 1)).described(), "a reference");
    }

    #[test]
    fn every_kind_names_itself_for_a_message() {
        let kinds = [
            Value::Null,
            Value::Bool(true),
            Value::Int(0),
            Value::Float(0.0),
            Value::Str(String::new()),
            Value::Enum(String::new()),
            Value::Duration(Duration::of_millis(0)),
            Value::Timestamp(0),
            Value::Ref(EntityId::new("E", 1)),
            Value::Set(Vec::new()),
            Value::Unknown,
        ];
        let mut names: Vec<&str> = kinds.iter().map(Value::kind).collect();
        let total = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), total, "two kinds share a name, so a message would be ambiguous");
    }

    #[test]
    fn an_unset_field_is_unknown_rather_than_null() {
        // Saying "null" would answer a question about the world with a fact
        // about the simulator.
        let instance = Instance::new(EntityId::new("Message", 1), "Message", "messaging");
        assert_eq!(instance.field("body"), Value::Unknown);
        assert!(instance.field("body").is_unknown());
    }

    #[test]
    fn a_set_field_reads_back() {
        let instance = Instance::new(EntityId::new("Message", 1), "Message", "messaging")
            .with("body", Value::Str("hello".to_owned()))
            .with("status", Value::Enum("visible".to_owned()));
        assert_eq!(instance.field("body"), Value::Str("hello".to_owned()));
        assert_eq!(instance.field("status"), Value::Enum("visible".to_owned()));
    }

    /// Only an undecided value keeps a reason, and only a reason that says
    /// something: a settled write that carried a note about a branch it did
    /// not need, or an unknown with nothing to say, stores nothing — so the
    /// wire stays as it was (issue #27).
    #[test]
    fn only_an_undecided_value_keeps_why() {
        let note = crate::eval::Unresolved {
            reason: "nothing is bound to `x`".to_owned(),
            expression: None,
            span: None,
        };
        let mut instance = Instance::new(EntityId::new("M", 1), "M", "m");
        instance.set_explained("settled", Value::Int(1), vec![note.clone()]);
        instance.set_explained("silent", Value::Unknown, Vec::new());
        assert!(instance.why.is_empty(), "{:?}", instance.why);
        instance.set_explained("open", Value::Unknown, vec![note.clone()]);
        assert_eq!(instance.why("open"), std::slice::from_ref(&note));
    }

    /// A reason kept beside a value it no longer explains would be read as
    /// explaining whatever is written there next — another unknown included.
    #[test]
    fn rewriting_a_field_forgets_why_it_was_undecided() {
        let note = crate::eval::Unresolved {
            reason: "nothing is bound to `x`".to_owned(),
            expression: None,
            span: None,
        };
        let mut instance = Instance::new(EntityId::new("M", 1), "M", "m");
        instance.set_explained("f", Value::Unknown, vec![note.clone()]);
        instance.set_explained("f", Value::Unknown, Vec::new());
        assert!(instance.why("f").is_empty());
        assert!(!instance.why.contains_key("f"), "{:?}", instance.why);
        instance.set_explained("f", Value::Unknown, vec![note]);
        instance.set("f", Value::Unknown);
        assert!(!instance.why.contains_key("f"), "{:?}", instance.why);
    }

    /// A world comes back from the browser; a reason sent beside a settled
    /// value explains nothing and is not given.
    #[test]
    fn a_reason_beside_a_settled_value_on_the_wire_is_not_given() {
        let json = r#"{"id":"M#1","entity":"M","module":"m","fields":{"f":{"kind":"int","value":1}},
            "why":{"f":[{"reason":"stale","expression":null,"span":null}]}}"#;
        let instance: Instance = serde_json::from_str(json).expect("an instance");
        assert_eq!(instance.field("f"), Value::Int(1));
        assert!(instance.why("f").is_empty());
    }

    #[test]
    fn a_field_set_twice_keeps_the_later_value() {
        let mut instance = Instance::new(EntityId::new("M", 1), "M", "m");
        instance.set("status", Value::Enum("visible".to_owned()));
        instance.set("status", Value::Enum("tombstoned".to_owned()));
        assert_eq!(instance.field("status"), Value::Enum("tombstoned".to_owned()));
    }

    #[test]
    fn a_value_round_trips_through_the_wire_format() {
        for value in [
            Value::Null,
            Value::Bool(true),
            Value::Int(-3),
            Value::Str("hello".to_owned()),
            Value::Enum("visible".to_owned()),
            Value::Duration(Duration::of_millis(1000)),
            Value::Timestamp(42),
            Value::Ref(EntityId::new("Message", 2)),
            Value::Set(vec![Value::Int(1)]),
            Value::Unknown,
        ] {
            let json = serde_json::to_string(&value).expect("serialises");
            let back: Value = serde_json::from_str(&json).expect("parses");
            assert_eq!(back, value, "{json}");
        }
    }
}
