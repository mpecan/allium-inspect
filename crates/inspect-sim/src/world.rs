//! The state a simulation runs against.
//!
//! A [`World`] is every entity instance the user has made, the configuration in
//! force, and what time it is. It is a plain value: a step takes one and returns
//! a new one, nothing is mutated in place, and the browser holds the current one
//! and posts it back with each event. That is what makes the server stateless
//! and a session shareable as a URL.
//!
//! Two properties are load-bearing and neither is negotiable.
//!
//! *Determinism.* Ordered maps throughout and a monotonic counter for ids, so
//! the same world and the same event always produce a byte-identical result.
//! Without it a trace cannot be snapshot-tested, a shared link shows something
//! different to the person who receives it, and mutation testing has no signal.
//!
//! *The clock is a field.* `now` is a number the user advances, never a reading
//! of the system clock. A temporal rule — `due_at <= now` — is then something
//! you can step *to* rather than something you have to wait for, and a
//! simulation that ran yesterday reproduces exactly today.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::value::{EntityId, Instance, Value};

/// Something that happens: a trigger, with the arguments it carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Event {
    /// The trigger's name, as the spec spells it.
    pub trigger: String,
    /// Where the trigger is declared, or, for an emission, the module whose
    /// trigger it is: the emitting rule's for a bare `Published(…)`, and the
    /// module imported `as admin` for `admin/FailureReported(…)`
    /// ([`inspect_model::listening::emitted_from`]).
    ///
    /// A label for a firing nobody emitted: an act wakes every rule waiting on
    /// its name, because which module's trigger a person meant is not
    /// something to guess. For an emission it is also a filter, read by
    /// [`inspect_model::listening::hears`]: a rule hears its own module, the
    /// modules it `use`s and the modules that `use` it — or, written `when:
    /// chains/Published(…)`, only the module that names — and not an unrelated
    /// module's trigger of the same name.
    pub module: String,
    /// Whether a rule's `ensures` emitted this, rather than somebody firing it.
    #[serde(default)]
    pub emitted: bool,
    /// Argument bindings, by parameter name.
    pub arguments: BTreeMap<String, Value>,
    /// Arguments passed by position, in order.
    ///
    /// Bound by each rule that wakes to the names *its own* `when` clause
    /// gives them, in order. A trigger is declared by nothing but the rules
    /// that listen for it, and two of them may call one argument `thing` and
    /// `doc`: named once, here, for whichever listener was found first, the
    /// argument reached that one and every other ran against nothing.
    #[serde(default)]
    pub positional: Vec<Value>,
}

impl Event {
    /// A trigger with no arguments.
    #[must_use]
    pub fn new(trigger: impl Into<String>, module: impl Into<String>) -> Self {
        Self {
            trigger: trigger.into(),
            module: module.into(),
            arguments: BTreeMap::new(),
            positional: Vec::new(),
            emitted: false,
        }
    }

    /// The same event, as an emission from its module.
    #[must_use]
    pub fn as_emitted(mut self) -> Self {
        self.emitted = true;
        self
    }

    /// The same event with `value` passed as its next positional argument.
    #[must_use]
    pub fn passing(mut self, value: Value) -> Self {
        self.positional.push(value);
        self
    }

    /// The same event with `name` bound to `value`.
    #[must_use]
    pub fn with(mut self, name: impl Into<String>, value: Value) -> Self {
        self.arguments.insert(name.into(), value);
        self
    }

    /// The value bound to `name`.
    #[must_use]
    pub fn argument(&self, name: &str) -> Option<&Value> {
        self.arguments.get(name)
    }
}

/// What somebody said a call comes back as.
///
/// Matched on argument *values* rather than on the text: a rule writes
/// `may_invite(group, issuer)` where a journey writes `may_invite(chat, ines)`,
/// and those are the same call about the same two things.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Answer {
    pub call: String,
    pub arguments: Vec<Value>,
    pub value: Value,
}

/// Every instance, the configuration, and the time.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct World {
    /// Instances by id, ordered so the world serialises identically twice.
    pub entities: BTreeMap<EntityId, Instance>,
    /// Configuration in force, keyed `module.parameter`.
    pub config: BTreeMap<String, Value>,
    /// What a journey answered on the specification's behalf.
    ///
    /// A specification names functions it never defines — `may_invite(group,
    /// issuer)`, whose policy has not been decided — and no simulator can work
    /// one out. Somebody has to say, and what they said is state: it belongs
    /// beside the config, which is the other thing here that came from outside
    /// the world rather than from anything that happened in it.
    #[serde(default)]
    pub answers: Vec<Answer>,
    /// The current time, in milliseconds. Advanced only by the user.
    ///
    /// `number` on the wire; see the note on [`Value::Int`].
    #[ts(type = "number")]
    pub now: i64,
    /// The next ordinal for each entity type, so ids never repeat.
    ///
    /// Carried in the world rather than derived from what exists, so that
    /// removing an instance does not make the next creation reuse its id — two
    /// different things in one trace must never share a name.
    #[ts(type = "Record<string, number>")]
    pub next_ordinal: BTreeMap<String, u64>,
}

impl World {
    /// An empty world at time zero.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The instance with `id`.
    #[must_use]
    pub fn instance(&self, id: &EntityId) -> Option<&Instance> {
        self.entities.get(id)
    }

    /// Every instance of `entity`, in id order.
    pub fn instances_of<'a>(&'a self, entity: &'a str) -> impl Iterator<Item = &'a Instance> {
        self.entities.values().filter(move |instance| instance.entity == entity)
    }

    /// How many instances of `entity` exist.
    #[must_use]
    pub fn count_of(&self, entity: &str) -> usize {
        self.instances_of(entity).count()
    }

    /// Add `instance`, returning its id.
    pub fn insert(&mut self, instance: Instance) -> EntityId {
        let id = instance.id.clone();
        self.entities.insert(id.clone(), instance);
        id
    }

    /// Create an instance of `entity` with a fresh id.
    pub fn create(&mut self, entity: &str, module: &str) -> EntityId {
        let ordinal = self.next_ordinal.entry(entity.to_owned()).or_insert(1);
        let id = EntityId::new(entity, *ordinal);
        *ordinal += 1;
        self.insert(Instance::new(id.clone(), entity, module));
        id
    }

    /// Remove the instance with `id`, if it is there.
    pub fn remove(&mut self, id: &EntityId) -> Option<Instance> {
        self.entities.remove(id)
    }

    /// Set a field on an instance, if it exists.
    ///
    /// Returns the value that was there, so a trace can say what changed rather
    /// than only what it is now.
    pub fn set_field(&mut self, id: &EntityId, field: &str, value: Value) -> Option<Value> {
        let instance = self.entities.get_mut(id)?;
        let previous = instance.field(field);
        instance.set(field, value);
        Some(previous)
    }

    /// [`Self::set_field`], remembering `why` when `value` is undecided, so
    /// reading the field back can say what the write could not settle.
    pub fn set_field_explained(
        &mut self,
        id: &EntityId,
        field: &str,
        value: Value,
        why: Vec<crate::eval::Unresolved>,
    ) -> Option<Value> {
        let instance = self.entities.get_mut(id)?;
        let previous = instance.field(field);
        instance.set_explained(field, value, why);
        Some(previous)
    }

    /// What somebody said this call comes back as, if anybody said.
    ///
    /// An argument nothing settled matches nothing: a stipulation about a value
    /// nobody knows is not about anything, and matching it would answer a
    /// question nobody actually asked.
    #[must_use]
    pub fn answer(&self, call: &str, arguments: &[Value]) -> Option<&Value> {
        if arguments.iter().any(Value::holds_unknown) {
            return None;
        }
        self.answers
            .iter()
            .find(|answer| answer.call == call && same_arguments(&answer.arguments, arguments))
            .map(|answer| &answer.value)
    }

    /// What somebody said this call comes back as when a rule in `module`
    /// asks it.
    ///
    /// Tried qualified first, then bare, as [`World::config`] is: two modules
    /// may each name a black box `watchers`, and `tally/watchers(t)` is how a
    /// journey says which one it answers (issue #32). An unqualified answer
    /// answers every module's call; a qualified one only its own module's, and
    /// there it is the one in force.
    #[must_use]
    pub fn answer_in(&self, module: &str, call: &str, arguments: &[Value]) -> Option<&Value> {
        self.answer(&format!("{module}/{call}"), arguments).or_else(|| self.answer(call, arguments))
    }

    /// Every qualified call answering `call` in a module other than `module`:
    /// `b/watchers`, when a rule in `a` asks `watchers` (issue #32).
    ///
    /// About any arguments, because the question it serves is "did somebody
    /// mean this call and name the wrong module", and the reader is better
    /// told of an answer about other arguments than of nothing.
    #[must_use]
    pub fn answered_elsewhere(&self, module: &str, call: &str) -> Vec<&str> {
        let mut found: Vec<&str> = self
            .answers
            .iter()
            .filter_map(|answer| {
                let (named, bare) = crate::eval::split_module(&answer.call);
                (bare == call && named? != module).then_some(answer.call.as_str())
            })
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The configuration parameter `name`, looked up for `module`.
    ///
    /// Tried qualified first, then bare. A rule in `messaging` writing
    /// `config.max_attachment_bytes` means its own module's parameter, but a
    /// world seeded by hand may name it either way and both readings are what
    /// the user meant.
    #[must_use]
    pub fn config(&self, module: &str, name: &str) -> Value {
        self.config
            .get(&format!("{module}.{name}"))
            .or_else(|| self.config.get(name))
            .cloned()
            .unwrap_or(Value::Unknown)
    }

    /// Whether anything put a value for `name` in this world — a default the
    /// seed could read, or a write — looked up the way [`World::config`] is.
    ///
    /// The difference between a parameter nobody set and one somebody set to
    /// something undecided, which read the same and are not the same reason.
    #[must_use]
    pub fn has_config(&self, module: &str, name: &str) -> bool {
        self.config.contains_key(&format!("{module}.{name}")) || self.config.contains_key(name)
    }

    /// Why the parameter `name`, written `written`, reads as undecided — for
    /// when [`World::config`] has come back [`Value::Unknown`].
    ///
    /// One sentence for the evaluator reading it in a rule and a journey
    /// reading it in a `then`, so the two give one reason. A parameter nobody
    /// set and one somebody set to something undecided read the same and are
    /// not the same reason: the first has no default this simulator can read,
    /// and saying so of the second would be false on both counts.
    #[must_use]
    pub fn why_config_is_undecided(&self, module: &str, name: &str, written: &str) -> String {
        if self.has_config(module, name) {
            format!("`{written}` was set to a value that is itself undecided")
        } else {
            format!(
                "`{written}` has no value: the spec gives it no default this simulator can \
                 read, and nothing set it"
            )
        }
    }

    /// Say what a call comes back as, replacing anything said before about
    /// the same call with the same arguments.
    ///
    /// Replacing, because the later of two answers is the one meant: a journey
    /// that writes `allowed(b) = false` over a file's world saying `true`, or
    /// stipulates again in a later step, has changed its mind. Kept beside the
    /// first instead, the lookup found the first and the ledger listed the
    /// second — a receipt for an answer no call was given.
    pub fn tell(&mut self, answer: Answer) {
        match self.answers.iter_mut().find(|said| {
            said.call == answer.call && same_arguments(&said.arguments, &answer.arguments)
        }) {
            Some(said) => said.value = answer.value,
            None => self.answers.push(answer),
        }
    }

    /// Set a configuration parameter for `module`.
    pub fn set_config(&mut self, module: &str, name: &str, value: Value) {
        self.config.insert(format!("{module}.{name}"), value);
    }

    /// The same world with the clock at `now`.
    #[must_use]
    pub fn at(mut self, now: i64) -> Self {
        self.now = now;
        self
    }
}

/// Whether two calls' arguments are the same, as the spec compares values:
/// `f({a, b})` is `f({b, a})`, and `f(1)` is `f(1.0)`. One test for asking and
/// telling, so an answer that replaces another is one a lookup would find.
#[must_use]
pub fn same_arguments(left: &[Value], right: &[Value]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(a, b)| a.equals(b) == crate::truth::Truth::True)
}

#[cfg(test)]
mod answer_tests {
    use super::*;

    fn world() -> World {
        let mut world = World::new();
        world.answers.push(Answer {
            call: "may_invite".to_owned(),
            arguments: vec![Value::Int(1), Value::Int(2)],
            value: Value::Bool(true),
        });
        world
    }

    #[test]
    fn an_answer_is_found_by_name_and_arguments() {
        assert_eq!(
            world().answer("may_invite", &[Value::Int(1), Value::Int(2)]),
            Some(&Value::Bool(true))
        );
    }

    #[test]
    fn a_different_call_is_not_this_answer() {
        assert_eq!(world().answer("may_adopt_hub", &[Value::Int(1), Value::Int(2)]), None);
    }

    /// An answer is about the arguments it names. Saying Ada may invite says
    /// nothing about Bob, and returning it for them would be the tool inventing
    /// a policy nobody stated.
    #[test]
    fn different_arguments_are_not_this_answer() {
        assert_eq!(world().answer("may_invite", &[Value::Int(1), Value::Int(9)]), None);
        assert_eq!(world().answer("may_invite", &[Value::Int(1)]), None);
    }

    /// A stipulation about a value nobody knows is not about anything, and
    /// matching it would answer a question nobody actually asked.
    #[test]
    fn an_argument_nothing_settled_matches_nothing() {
        assert_eq!(world().answer("may_invite", &[Value::Int(1), Value::Unknown]), None);
        assert_eq!(world().answer("may_invite", &[Value::Unknown, Value::Unknown]), None);
    }

    fn told(call: &str, value: bool) -> Answer {
        Answer { call: call.to_owned(), arguments: vec![Value::Int(1)], value: Value::Bool(value) }
    }

    /// `tally/watchers` is `tally`'s call (issue #32): asked there it answers,
    /// asked anywhere else it is another module's question and does not.
    #[test]
    fn a_qualified_answer_answers_the_module_it_names_and_no_other() {
        let mut world = World::new();
        world.tell(told("tally/watchers", true));
        assert_eq!(
            world.answer_in("tally", "watchers", &[Value::Int(1)]),
            Some(&Value::Bool(true))
        );
        assert_eq!(world.answer_in("parcels", "watchers", &[Value::Int(1)]), None);
        // About other arguments, as for an unqualified answer.
        assert_eq!(world.answer_in("tally", "watchers", &[Value::Int(2)]), None);
        assert_eq!(world.answer_in("tally", "watchers", &[Value::Unknown]), None);
    }

    /// Unqualified answers every module; qualified wins in its own.
    #[test]
    fn an_unqualified_answer_answers_every_module_but_yields_to_a_qualified_one() {
        let mut world = World::new();
        world.tell(told("watchers", false));
        assert_eq!(
            world.answer_in("parcels", "watchers", &[Value::Int(1)]),
            Some(&Value::Bool(false))
        );
        world.tell(told("parcels/watchers", true));
        assert_eq!(
            world.answer_in("parcels", "watchers", &[Value::Int(1)]),
            Some(&Value::Bool(true))
        );
        assert_eq!(
            world.answer_in("tally", "watchers", &[Value::Int(1)]),
            Some(&Value::Bool(false))
        );
        // Two answers, not one replacing the other: they are about different calls.
        assert_eq!(world.answers.len(), 2);
    }

    /// Which modules' answers a call of the same name was given, other than
    /// the one asking: what an unanswered call's reason names.
    #[test]
    fn answers_in_other_modules_are_found_by_the_bare_name() {
        let mut world = World::new();
        world.tell(told("tally/watchers", true));
        world.tell(told("parcels/watchers", true));
        world.tell(told("watchers", true));
        world.tell(told("tally/viewers", true));
        assert_eq!(world.answered_elsewhere("parcels", "watchers"), ["tally/watchers"]);
        assert_eq!(
            world.answered_elsewhere("", "watchers"),
            ["parcels/watchers", "tally/watchers"]
        );
        assert!(world.answered_elsewhere("tally", "viewers").is_empty());
    }

    /// The later of two answers about one call is the one in force, and the
    /// first is gone rather than kept beside it.
    #[test]
    fn telling_again_about_the_same_call_replaces_the_answer() {
        let mut world = world();
        world.tell(Answer {
            call: "may_invite".to_owned(),
            arguments: vec![Value::Int(1), Value::Int(2)],
            value: Value::Bool(false),
        });
        assert_eq!(
            world.answer("may_invite", &[Value::Int(1), Value::Int(2)]),
            Some(&Value::Bool(false))
        );
        assert_eq!(world.answers.len(), 1);
    }

    /// About other arguments is another answer, and both stand.
    #[test]
    fn telling_about_other_arguments_keeps_both() {
        let mut world = world();
        world.tell(Answer {
            call: "may_invite".to_owned(),
            arguments: vec![Value::Int(1), Value::Int(9)],
            value: Value::Bool(false),
        });
        assert_eq!(world.answers.len(), 2);
        assert_eq!(
            world.answer("may_invite", &[Value::Int(1), Value::Int(2)]),
            Some(&Value::Bool(true))
        );
        assert_eq!(
            world.answer("may_invite", &[Value::Int(1), Value::Int(9)]),
            Some(&Value::Bool(false))
        );
    }

    /// Arguments are compared as the spec compares values: a set in another
    /// order, or a whole number with a point, is the same argument — asked
    /// and told alike, so a replacement is one the lookup would find.
    #[test]
    fn arguments_equal_as_the_spec_compares_them_are_the_same_call() {
        let set = |names: &[&str]| {
            Value::Set(names.iter().map(|it| Value::Enum((*it).to_owned())).collect())
        };
        let mut world = World::new();
        world.tell(Answer {
            call: "reach".to_owned(),
            arguments: vec![set(&["a", "b"]), Value::Int(1)],
            value: Value::Bool(true),
        });
        assert_eq!(
            world.answer("reach", &[set(&["b", "a"]), Value::Float(1.0)]),
            Some(&Value::Bool(true))
        );
        world.tell(Answer {
            call: "reach".to_owned(),
            arguments: vec![set(&["b", "a"]), Value::Int(1)],
            value: Value::Bool(false),
        });
        assert_eq!(world.answers.len(), 1, "replaced, not kept beside");
        assert_eq!(
            world.answer("reach", &[set(&["a", "b"]), Value::Int(1)]),
            Some(&Value::Bool(false))
        );
    }

    #[test]
    fn a_world_nobody_told_anything_answers_nothing() {
        assert_eq!(World::new().answer("may_invite", &[Value::Int(1)]), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_world_is_empty_at_time_zero() {
        let world = World::new();
        assert!(world.entities.is_empty());
        assert_eq!(world.now, 0);
    }

    #[test]
    fn creating_an_instance_numbers_it_from_one() {
        let mut world = World::new();
        assert_eq!(world.create("Message", "messaging").as_str(), "Message#1");
        assert_eq!(world.create("Message", "messaging").as_str(), "Message#2");
    }

    #[test]
    fn each_entity_type_is_numbered_separately() {
        let mut world = World::new();
        world.create("Message", "messaging");
        assert_eq!(world.create("Attachment", "messaging").as_str(), "Attachment#1");
    }

    #[test]
    fn an_id_is_never_reused_after_a_removal() {
        // Two different things in one trace must never share a name, or the
        // trace stops being readable at the point they collide.
        let mut world = World::new();
        let first = world.create("Message", "messaging");
        world.remove(&first);
        assert_eq!(world.create("Message", "messaging").as_str(), "Message#2");
    }

    #[test]
    fn removing_an_instance_hands_back_what_was_there() {
        // The trace says what was removed, not just that something was, so the
        // removal has to return the instance rather than report success.
        let mut world = World::new();
        let id = world.create("Message", "messaging");
        world.set_field(&id, "body", Value::Str("hello".to_owned()));

        let removed = world.remove(&id).expect("it was there a moment ago");
        assert_eq!(removed.id, id);
        assert_eq!(removed.field("body"), Value::Str("hello".to_owned()));
        assert!(world.instance(&id).is_none());
        assert_eq!(world.count_of("Message"), 0);
    }

    #[test]
    fn removing_something_that_is_not_there_removes_nothing() {
        let mut world = World::new();
        world.create("Message", "messaging");
        assert!(world.remove(&EntityId::new("Message", 9)).is_none());
        assert_eq!(world.count_of("Message"), 1);
    }

    #[test]
    fn instances_are_found_by_id_and_by_type() {
        let mut world = World::new();
        let id = world.create("Message", "messaging");
        world.create("Attachment", "messaging");
        assert_eq!(world.instance(&id).map(|i| i.entity.as_str()), Some("Message"));
        assert_eq!(world.count_of("Message"), 1);
        assert_eq!(world.count_of("Nothing"), 0);
    }

    #[test]
    fn instances_of_a_type_come_back_in_id_order() {
        // Every enumeration a step does has to be ordered, or two identical
        // runs produce different traces.
        let mut world = World::new();
        for _ in 0..3 {
            world.create("Message", "messaging");
        }
        let ids: Vec<&str> =
            world.instances_of("Message").map(|instance| instance.id.as_str()).collect();
        assert_eq!(ids, ["Message#1", "Message#2", "Message#3"]);
    }

    #[test]
    fn setting_a_field_reports_what_was_there_before() {
        // A trace says what changed, not only what it is now.
        let mut world = World::new();
        let id = world.create("Message", "messaging");
        let first = world.set_field(&id, "status", Value::Enum("visible".to_owned()));
        assert_eq!(first, Some(Value::Unknown), "it held nothing before");

        let second = world.set_field(&id, "status", Value::Enum("tombstoned".to_owned()));
        assert_eq!(second, Some(Value::Enum("visible".to_owned())));
    }

    #[test]
    fn setting_a_field_on_something_that_is_not_there_reports_nothing() {
        let mut world = World::new();
        assert_eq!(world.set_field(&EntityId::new("Ghost", 1), "x", Value::Null), None);
    }

    #[test]
    fn config_is_found_qualified_or_bare() {
        // A rule writes `config.loan_limit` meaning its own module's; a world
        // seeded by hand may name it either way, and both are what was meant.
        let mut world = World::new();
        world.set_config("lending", "loan_limit", Value::Int(5));
        assert_eq!(world.config("lending", "loan_limit"), Value::Int(5));

        world.config.insert("bare".to_owned(), Value::Int(7));
        assert_eq!(world.config("lending", "bare"), Value::Int(7));
    }

    #[test]
    fn a_parameter_set_to_unknown_is_set_and_one_never_written_is_not() {
        let mut world = World::new();
        world.set_config("lending", "loan_limit", Value::Unknown);
        world.config.insert("bare".to_owned(), Value::Unknown);
        assert!(world.has_config("lending", "loan_limit"));
        assert!(world.has_config("lending", "bare"));
        assert!(!world.has_config("catalogue", "loan_limit"));
        assert!(!world.has_config("lending", "absent"));
    }

    #[test]
    fn a_modules_own_parameter_wins_over_a_bare_one_of_the_same_name() {
        let mut world = World::new();
        world.config.insert("loan_limit".to_owned(), Value::Int(1));
        world.set_config("lending", "loan_limit", Value::Int(5));
        assert_eq!(world.config("lending", "loan_limit"), Value::Int(5));
        assert_eq!(world.config("catalogue", "loan_limit"), Value::Int(1));
    }

    #[test]
    fn an_unset_parameter_is_unknown_rather_than_zero() {
        assert_eq!(World::new().config("m", "absent"), Value::Unknown);
    }

    #[test]
    fn the_clock_is_a_field_the_caller_sets() {
        // Never a reading of the system clock: a temporal rule is something you
        // step to, and yesterday's simulation reproduces today.
        let world = World::new().at(21 * 24 * 60 * 60 * 1000);
        assert_eq!(world.now, 1_814_400_000);
    }

    #[test]
    fn an_event_carries_its_arguments_by_name() {
        let event = Event::new("MemberBorrows", "lending")
            .with("member", Value::Ref(EntityId::new("Member", 1)))
            .with("copy", Value::Ref(EntityId::new("Copy", 3)));
        assert_eq!(event.argument("copy"), Some(&Value::Ref(EntityId::new("Copy", 3))));
        assert_eq!(event.argument("absent"), None);
        assert_eq!(event.arguments.len(), 2);
    }

    /// An event written before `positional` existed — a shared link, a saved
    /// run — still reads, as one passing nothing by position.
    #[test]
    fn an_event_without_positional_arguments_still_reads() {
        let event: Event =
            serde_json::from_str(r#"{"trigger":"T","module":"m","arguments":{}}"#).expect("reads");
        assert_eq!(event, Event::new("T", "m"));
    }

    /// The same for an emission recorded in an outcome.
    #[test]
    fn an_emission_without_positional_arguments_still_reads() {
        let effect: crate::apply::Effect =
            serde_json::from_str(r#"{"kind":"emitted","trigger":"T","module":"m","arguments":{}}"#)
                .expect("reads");
        assert_eq!(
            effect,
            crate::apply::Effect::Emitted {
                trigger: "T".to_owned(),
                module: "m".to_owned(),
                arguments: BTreeMap::new(),
                positional: Vec::new(),
            }
        );
    }

    #[test]
    fn a_world_round_trips_through_the_wire_format() {
        // The browser holds the world and posts it back with each event, so
        // this is the actual contract rather than a convenience.
        let mut world = World::new().at(500);
        let id = world.create("Message", "messaging");
        world.set_field(&id, "body", Value::Str("hello".to_owned()));
        world.set_config("messaging", "limit", Value::Int(10));

        let json = serde_json::to_string(&world).expect("serialises");
        let back: World = serde_json::from_str(&json).expect("parses");
        assert_eq!(back, world);
    }

    #[test]
    fn two_identical_worlds_serialise_identically() {
        // Ordered maps throughout, so a snapshot test and a shared link both
        // mean something.
        let build = || {
            let mut world = World::new();
            for entity in ["Zebra", "Aardvark", "Moose"] {
                let id = world.create(entity, "m");
                world.set_field(&id, "b", Value::Int(2));
                world.set_field(&id, "a", Value::Int(1));
            }
            world
        };
        assert_eq!(
            serde_json::to_string(&build()).expect("serialises"),
            serde_json::to_string(&build()).expect("serialises")
        );
    }
}
