//! The world a journey says exists, and reading values back out of it.
//!
//! `given` is precise on purpose. There is no `a group with two members`
//! shorthand, because a shorthand invents a shape the specification never
//! stated — and putting facts in the spec's mouth is the one thing this tool
//! does not do anywhere else. The setup will sometimes be longer than the
//! journey, and that is the cost of the journey meaning something.
//!
//! One world, many instances. Two people of the same kind with different
//! preconditions is the ordinary case rather than the interesting one, and it
//! is a precondition on an instance rather than a second world — which is what
//! the spec itself models, with sets like `OutboxEntry.awaiting` naming the
//! devices that do not have it yet.

use inspect_model::{NodeKind, SpecGraph};
use inspect_sim::{
    Value,
    eval::{Env, Evaluation, Unresolved, field_of, unset_field},
    value::{EntityId, Instance},
};

use crate::{
    Outcome,
    config::{self, Unwritten},
    journey::{Cast, Given, Journey, Path, Shared, Term},
    run::{CastMember, Origin, Started, Stipulation, Walker},
    words,
};

/// A file's world, once laid out, and the instance each of its names was given.
#[derive(Debug, Clone)]
pub(crate) struct Laid {
    shared: Shared,
    named: Vec<(Cast, EntityId, Origin)>,
    /// The fields and instances it wrote, by line, as `place` says them.
    started: Vec<(usize, String)>,
}

/// Every name a file's world binds, cast first, as `place` binds them.
fn world_names(shared: &Shared) -> impl Iterator<Item = (Cast, Origin)> + '_ {
    let cast = shared.cast.iter().map(|member| (member.clone(), Origin::Cast));
    let given = shared.given.iter().filter_map(|given| match given {
        Given::Instance { name, type_expr, line, .. } => Some((
            Cast { name: name.clone(), type_expr: type_expr.clone(), line: *line },
            Origin::Given,
        )),
        _ => None,
    });
    cast.chain(given)
}

impl Walker<'_> {
    /// Build the world the journey says exists.
    ///
    /// The file's world first, when the journey takes one, then the journey's
    /// own on top — so a line the journey writes about something the world
    /// already set wins, which is what an override is. Every inherited line is
    /// recorded on the way through, with whether the journey went on to change
    /// it, because a step holding on account of a line elsewhere in the file
    /// is passing invisibly until the report says otherwise.
    ///
    /// A world an earlier journey in the chain already laid out is not laid
    /// out again. The journey this one continues from started from it and then
    /// changed it — a second `r` was cast over the first, and a switch it turned
    /// on was turned back off underneath a ledger still saying it was on. Its
    /// lines are still listed, because this journey still stands on them.
    ///
    /// Returns the `given` lines that wrote something and are not listed as
    /// stipulations — what a journey standing on this one is told it started
    /// from: its file's world's that it did not write over, then its own.
    pub(crate) fn lay_out(&mut self, journey: &Journey) -> Vec<Started> {
        if let Some(shared) = &journey.inherits {
            self.inherited = ledger(shared, journey, self.spec);
            match self.worlds.iter().find(|laid| laid.shared == *shared) {
                // Laid out by a journey this one uses, under names private to
                // that use: the world's people are the file's, not the use's,
                // so they are named here too — the same instances, never a
                // second `ada`. A name this journey already has is left alone,
                // which is every name when `after:` laid the world out.
                Some(laid) => {
                    for (who, id, origin) in laid.named.clone() {
                        if !self.bound.contains_key(&who.name) {
                            self.bind(&who, Some(id), origin);
                        }
                    }
                }
                None => {
                    let started = self.place(&shared.cast, &shared.given, Told::FromTheFile);
                    let named = world_names(shared)
                        .filter_map(|(who, origin)| {
                            let id = self.bound.get(&who.name)?.clone();
                            Some((who, id, origin))
                        })
                        .collect();
                    self.worlds.push(Laid { shared: shared.clone(), named, started });
                }
            }
        }
        let own = self.place(&journey.cast, &journey.given, Told::Here);
        // Whatever was handed in and not cast is not this journey's to keep.
        self.handing.clear();
        // A world line refused as it was laid out put nothing in force, and
        // a ledger line for it would be a receipt for nothing.
        let refused = &self.refused_in_the_world;
        self.inherited.retain(|line| !refused.contains(&line.line));
        let laid = journey
            .inherits
            .as_ref()
            .and_then(|shared| self.worlds.iter().find(|laid| laid.shared == *shared));
        let ledger = &self.inherited;
        let written_over = |at: usize| ledger.iter().any(|line| line.line == at && line.overridden);
        let file =
            laid.into_iter().flat_map(|laid| &laid.started).filter(|(at, _)| !written_over(*at));
        file.map(|(_, said)| Started { said: said.clone(), through: None, from_the_file: true })
            .chain(own.into_iter().map(|(_, said)| Started {
                said,
                through: None,
                from_the_file: false,
            }))
            .collect()
    }

    /// Lay out one set of names and one set of facts, in that order, and
    /// say which fields and instances it wrote, as written.
    fn place(&mut self, cast: &[Cast], given: &[Given], told: Told) -> Vec<(usize, String)> {
        // Cast first, so `given` can assign to any of them. A cast member is an
        // instance of its type: two people of one kind is the ordinary case.
        for member in cast {
            // Handed in by the `uses:` line walking this journey: the instance
            // it already is, not a second one of the same name.
            let handed = if told == Told::Here { self.handing.remove(&member.name) } else { None };
            let id = handed.unwrap_or_else(|| self.create(&member.type_expr));
            self.bind(member, Some(id), Origin::Cast);
        }
        // Every instance is made and named before any field is written, so a
        // field may name an instance given on a later line. The checker reads
        // the names a journey gives in any order; a walk that did not would
        // refuse `copy: c2` written above `c2: Copy {…}` as a word no state
        // spells, and leave the field unset with no note on the line saying
        // why.
        let made: Vec<Option<EntityId>> = given
            .iter()
            .map(|given| {
                let Given::Instance { name, type_expr, line, .. } = given else { return None };
                let id = self.create(type_expr);
                // A given instance is a cast member declared inline, so it
                // goes through the same door under the same shape.
                let who = Cast { name: name.clone(), type_expr: type_expr.clone(), line: *line };
                self.bind(&who, Some(id.clone()), Origin::Given);
                Some(id)
            })
            .collect();
        let mut started = Vec::new();
        for (given, made) in given.iter().zip(made) {
            match given {
                Given::Instance { name, type_expr, fields, line } => {
                    let Some(id) = made else { continue };
                    // Listed with what was written into it: a field refused
                    // here is not a value it started with.
                    let mut written = Vec::new();
                    for (field, value) in fields {
                        let declared =
                            words::field_at(self.spec, type_expr, std::slice::from_ref(field));
                        if let Some(why) = self.rejects(value, declared) {
                            self.unwritten(*line, format!("given {name}: {type_expr}"), why);
                            continue;
                        }
                        written.push(format!("{field}: {}", value.as_written()));
                        let value = self.value_of(value);
                        self.world.set_field(&id, field, value);
                    }
                    started.push((
                        *line,
                        if written.is_empty() {
                            format!("{name}: {type_expr}")
                        } else {
                            format!("{name}: {type_expr} {{ {} }}", written.join(", "))
                        },
                    ));
                }
                Given::Assign { path, value: term, line } => {
                    if !config::is_config(path) {
                        let declared = self.declared_type(&path.root).and_then(|type_expr| {
                            words::field_at(self.spec, type_expr, &path.segments)
                        });
                        if let Some(why) = self.rejects(term, declared) {
                            let said =
                                format!("given {} = {}", path.as_written(), term.as_written());
                            self.unwritten(*line, said, why);
                            continue;
                        }
                    }
                    let value = self.value_of(term);
                    // A `given` that wrote nothing is the same fault as a
                    // stipulation that wrote nothing, one step earlier: the
                    // journey believes it set the world up and every assertion
                    // after it is answered against a world nobody arranged.
                    //
                    // Said as written, the way the file's world says its own
                    // lines: `7.days` rather than the `1.week` it evaluates to.
                    let said = format!("{} = {}", path.as_written(), term.as_written());
                    match self.assign(path, value) {
                        Err(Unwritten { verdict, reason }) => self.notes.push(Outcome {
                            line: *line,
                            verdict,
                            about: format!("given {}", path.as_written()),
                            detail: Some(reason),
                        }),
                        // A field set in `given` is the starting position. A
                        // parameter set there is a world the *spec* does not
                        // describe — its defaults say otherwise — so it is a
                        // stipulation, listed like one. Once: a line from the
                        // file's world is already listed `from the file`, and
                        // listing it again `through` an earlier journey would
                        // credit that journey with a line it never wrote.
                        Ok(()) if config::is_config(path) && told == Told::Here => {
                            let over = self.said_before(&path.as_written());
                            self.tell(said, over);
                        }
                        Ok(()) if config::is_config(path) => {}
                        Ok(()) => started.push((*line, said)),
                    }
                }
                // Answered once every field is written, below.
                Given::Answer { .. } => {}
            }
        }
        // Last, so an argument may read a field any line above or below set:
        // `allowed(note.author)` names whoever `note: Note { author: ada }`
        // made the author, wherever in `given` that line was written.
        for given in given {
            if let Given::Answer { answer, line } = given {
                self.answer_from_the_start(answer, *line, told == Told::Here);
            }
        }
        started
    }

    /// List something the journey was told, in the name of whoever told it.
    ///
    /// Once: a journey used twice tells the same thing twice in the same
    /// name, and a ledger listing it twice is a ledger nobody can key.
    pub(crate) fn tell(&mut self, said: String, over: Option<String>) {
        let told = Stipulation { said, through: self.standing_on.clone(), over };
        if told.through.is_some() && self.stipulated.contains(&told) {
            return;
        }
        self.stipulated.push(told);
    }

    /// The journey this one stands on that set `key` before, when it is not
    /// the one setting it now: the later is what holds, and the ledger says
    /// whom it overrode.
    pub(crate) fn said_before(&self, key: &str) -> Option<String> {
        self.stipulated
            .iter()
            .rev()
            .find(|told| told.said.split_once(" = ").is_some_and(|(said, _)| said == key))
            .and_then(|told| told.through.clone())
            .filter(|earlier| Some(earlier) != self.standing_on.as_ref())
    }

    /// An instance of `type_expr`, in the module that declares it — the one
    /// it names, when it names one.
    pub(crate) fn create(&mut self, type_expr: &str) -> EntityId {
        let (module, bare) = inspect_sim::eval::split_module(type_expr);
        let module = module.map_or_else(|| declaring_module(self.spec, bare), str::to_owned);
        self.world.create(bare, &module)
    }

    /// Record a name the journey bound, and what it bound it to.
    ///
    /// One place, because the report is only useful if it lists *everybody* —
    /// a cast member, a given instance and a thing a step caught are all people
    /// as far as a reader is concerned, and one of the three going unlisted is
    /// the kind of gap nobody notices until they are looking for it.
    pub(crate) fn bind(&mut self, who: &Cast, id: Option<EntityId>, origin: Origin) {
        if let Some(id) = &id {
            self.bound.insert(who.name.clone(), id.clone());
            self.gone.remove(&who.name);
        }
        self.cast.push(CastMember {
            name: who.name.clone(),
            type_expr: who.type_expr.clone(),
            entity: id.map(|id| id.as_str().to_owned()),
            origin,
            line: who.line,
        });
    }

    /// Why `name` names no instance, when it is a `creating` line that caught
    /// nothing: the cause of every read through it, which an unknown with no
    /// reason would leave looking like a bug.
    ///
    /// Only a `creating` line is ever listed with nothing behind it — a cast
    /// member and a given instance are made as they are named — so a listed
    /// name with no instance is one, and asking its origin as well would be a
    /// second test of the same fact.
    fn caught_nothing(&self, name: &str) -> Option<String> {
        let member = self.cast.iter().rev().find(|member| member.name == name)?;
        member.entity.is_none().then(|| match self.gone.get(name) {
            Some(gone) => format!("{gone}, on line {}", member.line),
            None => format!("`{name}` caught nothing, on line {}", member.line),
        })
    }

    /// The type `name` was bound under, as the journey wrote it.
    ///
    /// Written, not read off the instance: `y/Item` names the `Item` of `y`,
    /// and an id says only `Item` — when two modules each declare one, the
    /// first in the graph is not necessarily the one meant. The checker reads
    /// the same words, so the two agree about which field a line writes.
    fn declared_type(&self, name: &str) -> Option<&str> {
        self.cast
            .iter()
            .rev()
            .find(|member| member.name == name)
            .map(|member| member.type_expr.as_str())
    }

    /// Why `term` is a word the checker reports for `field`, and so is left
    /// unwritten — see [`words::rejected`].
    fn rejects(&self, term: &Term, field: Option<words::Field<'_>>) -> Option<String> {
        words::rejected(term, field, &|name| self.bound.contains_key(name), self.spec)
    }

    /// Say that a `given` line was not written, and why.
    ///
    /// Kept apart from the walk's other notes, because the checker usually
    /// said the same about the line already and the walk adds only what it
    /// did not (`crate::run::walk`). Not for a journey this one stands on:
    /// that one's lines are its own walk's to report.
    fn unwritten(&mut self, line: usize, about: String, why: String) {
        if self.standing_on.is_none() {
            self.unwritten.push(Outcome {
                line,
                verdict: crate::check::Verdict::Unspecified,
                about,
                detail: Some(why),
            });
        }
    }

    /// Write a value the journey asserted, or say why nothing was written.
    ///
    /// Every way of failing is a reason rather than a silent return, because
    /// the stipulation ledger this feeds is the guardrail the whole design
    /// leans on: an agent can make any journey pass, but it cannot make one
    /// pass *invisibly*. A write that quietly did nothing and then listed
    /// itself anyway shows the reader a change to the world that never
    /// happened, which is worse than showing them nothing.
    pub(crate) fn assign(&mut self, path: &Path, value: Value) -> Result<(), Unwritten> {
        // `config` is the one root every spec has, and is never somebody cast.
        if config::is_config(path) {
            let parameter = config::resolve(self.spec, path)?;
            config::admits(&parameter, &value)?;
            self.world.set_config(&parameter.module, &parameter.name, value);
            return Ok(());
        }
        let Some(id) = self.bound.get(&path.root).cloned() else {
            return Err(Unwritten::undecided(format!(
                "`{}` is not a name this journey bound",
                path.root
            )));
        };
        let Some((field, through)) = path.segments.split_last() else {
            return Err(Unwritten::undecided(format!(
                "`{}` names no field to set",
                path.as_written()
            )));
        };
        // Follow everything before the last segment, so `loan.window.due_at`
        // writes `due_at` on the window. Taking the *first* segment instead
        // wrote `window` on the loan — a field the journey never named, with
        // the ledger printing the path in full underneath it.
        let mut current = id;
        for segment in through {
            match self.world.instance(&current).map(|instance| instance.field(segment)) {
                Some(Value::Ref(id)) => current = id,
                _ => {
                    return Err(Unwritten::undecided(format!(
                        "`{}` cannot be followed: `{segment}` is not set to something with fields",
                        path.as_written()
                    )));
                }
            }
        }
        // `set_field` answers `None` only when there is no such instance — a
        // field that was simply unset still answers `Some(Unknown)`. So this is
        // the one place a write can fail after the path itself resolved, and it
        // covers a reference left pointing at something gone without needing a
        // second existence check inside the loop above.
        if self.world.set_field(&current, field, value).is_none() {
            return Err(Unwritten::undecided(format!(
                "`{}` points at something that is no longer in the world",
                path.as_written()
            )));
        }
        Ok(())
    }

    /// Why a configuration path an assertion reads names no one parameter,
    /// if one of them does not.
    pub(crate) fn unreadable_config(
        &self,
        assertion: &crate::journey::Assertion,
    ) -> Option<Unwritten> {
        use crate::journey::Assertion;
        fn term(term: &Term) -> Option<&Path> {
            match term {
                Term::Path(path) => Some(path),
                _ => None,
            }
        }
        let paths: Vec<&Path> = match assertion {
            Assertion::Compare { left, right, .. } => {
                std::iter::once(left).chain(term(right)).collect()
            }
            Assertion::Within { needle, haystack } => {
                term(needle).into_iter().chain([haystack]).collect()
            }
            Assertion::Exists { path, .. } => vec![path],
            Assertion::Fires { .. } => Vec::new(),
        };
        paths
            .into_iter()
            .filter(|path| config::is_config(path))
            .find_map(|path| config::resolve(self.spec, path).err())
    }

    /// A term as a value in this world.
    pub(crate) fn value_of(&self, term: &Term) -> Value {
        match term {
            Term::Literal(value) => value.clone(),
            // Built as the spec's own sets are, so `{a, b, a}` in a `then`
            // is the `{a, b}` the same words make in a rule or a default.
            Term::Set(items) => Value::set_of(items.iter().map(|item| self.value_of(item))),
            Term::Path(path) => self.read(path),
            // Resolved against the world's clock at the moment it is read, so
            // `now + 1.day` in a `given` means a day after the world started
            // and the same words in a `stipulate` after `after 3.days` mean a
            // day after *that*. Both are what the line says where it is.
            // On the calendar: `now + 1.month` from 31 January is the end
            // of February. Past the end of the calendar is nothing it holds.
            Term::Clock { offset, .. } => inspect_sim::calendar::shift(self.world.now, *offset)
                .map_or(Value::Unknown, Value::Timestamp),
        }
    }

    /// Walk a path through the world.
    ///
    /// Following `Ref`s from one instance to the next, with `count` answered
    /// from whatever it lands on. A path that runs out is `Unknown` rather than
    /// an error, which is the same answer the simulator gives and for the same
    /// reason.
    pub(crate) fn read(&self, path: &Path) -> Value {
        self.read_explained(path).0
    }

    /// [`Self::read`], and when a field it computed came back undecided, the
    /// simulator's first reason why.
    ///
    /// "`r.ne` is unknown" alone is the shape stipulation 1 calls
    /// indistinguishable from a bug; "`r` has no `other` set" is something a
    /// reader can act on (issue #21). Said about the journey's own names, by
    /// [`Self::said_of_the_cast`].
    pub(crate) fn read_explained(&self, path: &Path) -> (Value, Option<String>) {
        // Resolved the way a write is, so `then config.limit = 5` reads the
        // parameter `config.limit = 5` wrote. Matching on the end of a key
        // instead read `config.limit` off whichever of `loan_limit` and
        // `limit` came first.
        if config::is_config(path) {
            let Ok(parameter) = config::resolve(self.spec, path) else {
                return (Value::Unknown, None);
            };
            let value = self.world.config(&parameter.module, &parameter.name);
            // The evaluator's own words for the same read, so a `then` about a
            // parameter and a rule guarded by it give one reason (issue #25).
            let why = value.is_unknown().then(|| {
                self.world.why_config_is_undecided(
                    &parameter.module,
                    &parameter.name,
                    &path.as_written(),
                )
            });
            return (value, why);
        }
        let Some(id) = self.bound.get(&path.root) else {
            if !path.segments.is_empty() {
                // Never a bare unknown: a name nothing bound says so.
                let why = self
                    .caught_nothing(&path.root)
                    .or_else(|| self.kept.get(&path.root).cloned())
                    .unwrap_or_else(|| {
                        format!("`{}` names nothing this journey has bound", path.root)
                    });
                return (Value::Unknown, Some(why));
            }
            // Capitalised and unbound is a collection, which is the rule the
            // evaluator already follows: `Loans` is every loan in the world.
            // It is how a journey says "and it is one of them" without having
            // cast every instance by hand.
            if let Some(entity) = collection(&path.root) {
                let every = self
                    .world
                    .instances_of(&entity)
                    .map(|instance| Value::Ref(instance.id.clone()))
                    .collect();
                return (Value::Set(every), None);
            }
            // Otherwise a state the spec declares: `available`, `open`,
            // `active`. A name that is neither reaches a comparison and comes
            // back false, which is the same answer as comparing against the
            // wrong state and is what the detail line is for.
            return (Value::Enum(path.root.clone()), None);
        };
        let mut current = Value::Ref(id.clone());
        for segment in &path.segments {
            if segment == "count" {
                let count = current.count().map_or(Value::Unknown, |n| {
                    i64::try_from(n).map_or(Value::Unknown, Value::Int)
                });
                return (count, None);
            }
            let Value::Ref(id) = &current else { return (Value::Unknown, None) };
            let Some(instance) = self.world.instance(id) else { return (Value::Unknown, None) };
            let read = self.field(instance, segment);
            if read.value.is_unknown() {
                // A field nobody set and nothing computes is the one read that
                // comes back with no note of its own: a stored unknown always
                // says what its write could not settle, and a computed one
                // says why (stipulation 1, asserted over the evaluator). A
                // rule reading it says which field, and so does this.
                let note = read.unresolved.first().cloned().unwrap_or_else(|| Unresolved {
                    reason: unset_field(id, segment),
                    expression: None,
                    span: None,
                });
                return (Value::Unknown, Some(self.said_of_the_cast(&note)));
            }
            current = read.value;
        }
        (current, None)
    }

    /// One field of one instance, computed if the spec computes it.
    ///
    /// Through the evaluator rather than off the instance, so a journey
    /// asserting `then ada.is_at_limit = true` gets the same answer the rule
    /// guarded by `not member.is_at_limit` got. Reading it straight off the
    /// world left the two disagreeing about one field of one instance in one
    /// step — the rule deciding and the assertion above it saying unknown,
    /// which reads as a bug in whichever the reader trusts less.
    fn field(&self, instance: &Instance, name: &str) -> Evaluation {
        let source = self.sources.get(&instance.module).map_or("", String::as_str);
        let env = Env::new(&self.world, &instance.module, source)
            .deriving(self.program.derivations())
            .quoting(self.sources)
            .noting(&self.assumed);
        field_of(instance, name, &env)
    }
}

/// Where a set of `given` lines was written, for whether a parameter it sets
/// still needs listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Told {
    /// The file's `world`, which reports its own lines as `from the file`.
    FromTheFile,
    /// The journey being laid out.
    Here,
}

/// The entity a capitalised name collects, if it is one.
///
/// `Loans` -> `Loan`, `Copies` -> `Copy`, and `Loan` -> `Loan`, because a
/// journey that writes the type name means the instances of it either way. A
/// lowercase name is a state the spec declares and is left alone.
fn collection(name: &str) -> Option<String> {
    if !name.chars().next().is_some_and(char::is_uppercase) {
        return None;
    }
    if let Some(stem) = name.strip_suffix("ies") {
        return Some(format!("{stem}y"));
    }
    Some(name.strip_suffix('s').filter(|stem| !stem.is_empty()).unwrap_or(name).to_owned())
}

/// The module that declares the type called `bare`.
///
/// The trigger exclusion is not defensive. A state-condition rule's trigger
/// *is* the entity name — `when: loan: Loan.window.due_at <= now` puts a
/// trigger node called `Loan` in the graph beside the entity called `Loan` —
/// so a search that took the first match would resolve a cast against the
/// trigger and put the instance in whichever module that trigger came from.
/// Where a rule in `module` creating `entity` puts it: its own module when
/// that declares one, otherwise the module that does.
pub(crate) fn home_of(spec: &SpecGraph, module: &str, entity: &str) -> String {
    let own = spec
        .nodes
        .iter()
        .any(|node| node.module == module && node.name == entity && node.kind == NodeKind::Entity);
    if own { module.to_owned() } else { declaring_module(spec, entity) }
}

fn declaring_module(spec: &SpecGraph, bare: &str) -> String {
    spec.nodes
        .iter()
        .find(|node| node.name == bare && node.kind != NodeKind::Trigger)
        .map_or_else(|| bare.to_owned(), |node| node.module.clone())
}

/// Everything the file's world laid out, and which of it this journey changed.
///
/// An override is recognised by *what a line is about* rather than by its
/// text: `ada.status = active` inherited and `ada.status = retired` written
/// here are the same fact set twice, and that is the case worth marking. A
/// name is the thing for a cast member or a `given` instance; a path is the
/// thing for an assignment.
fn ledger(
    shared: &crate::journey::Shared,
    journey: &Journey,
    spec: &SpecGraph,
) -> Vec<crate::run::Inherited> {
    let about = |given: &Given| about(given, spec);
    let mine: Vec<String> = journey
        .cast
        .iter()
        .map(|member| member.name.clone())
        .chain(journey.given.iter().filter_map(about))
        .collect();

    let entry = |said: String, line: usize, subject: &str| crate::run::Inherited {
        said,
        line,
        overridden: mine.iter().any(|theirs| theirs == subject),
    };

    let cast =
        shared.cast.iter().map(|member| entry(written_cast(member), member.line, &member.name));
    // An answer is marked as the walk replaces it, in `answer_from_the_start`:
    // its arguments are values, which the words alone do not settle.
    let given = shared.given.iter().map(|given| match about(given) {
        Some(subject) => entry(written_given(given), given.line(), &subject),
        None => crate::run::Inherited {
            said: written_given(given),
            line: given.line(),
            overridden: false,
        },
    });
    cast.chain(given).collect()
}

/// What a line is *about*, which is what two lines have to share to collide.
///
/// A parameter by the one it resolves to, so `switches/config.x` written here
/// overrides `config.x` in the world: two spellings of one switch. Anything
/// `resolve` does not take as a parameter, a field path included, is about
/// the path as written.
///
/// Nothing, for an answer: `allowed(n.who)` is about whoever `n.who` is when
/// the world is laid out, and a journey that moves `n.who` writes the same
/// words about someone else. The walk marks the answer it actually replaced.
fn about(given: &Given, spec: &SpecGraph) -> Option<String> {
    match given {
        Given::Instance { name, .. } => Some(name.clone()),
        Given::Assign { path, .. } => Some(config::resolve(spec, path).map_or_else(
            |_| path.as_written(),
            |parameter| format!("{}/config.{}", parameter.module, parameter.name),
        )),
        Given::Answer { .. } => None,
    }
}

/// `ada: identity/Identity`
fn written_cast(member: &Cast) -> String {
    format!("{}: {}", member.name, member.type_expr)
}

/// The line as the world wrote it.
fn written_given(given: &Given) -> String {
    match given {
        Given::Instance { name, type_expr, fields, .. } => {
            let inside: Vec<String> = fields
                .iter()
                .map(|(field, value)| format!("{field}: {}", value.as_written()))
                .collect();
            format!("{name}: {type_expr} {{ {} }}", inside.join(", "))
        }
        Given::Assign { path, value, .. } => {
            format!("{} = {}", path.as_written(), value.as_written())
        }
        Given::Answer { answer, .. } => {
            format!("{} = {}", answer.as_written(), answer.value.as_written())
        }
    }
}

#[cfg(test)]
mod tests {
    use inspect_model::Node;

    use super::*;

    fn spec(nodes: &[(&str, NodeKind, &str)]) -> SpecGraph {
        let mut graph = SpecGraph::new("test");
        for (module, kind, name) in nodes {
            graph.nodes.push(Node::new(module, *kind, name));
        }
        graph
    }

    #[test]
    fn a_capitalised_name_collects_its_instances_however_it_is_spelled() {
        assert_eq!(collection("Loans").as_deref(), Some("Loan"));
        assert_eq!(collection("Loan").as_deref(), Some("Loan"));
        assert_eq!(collection("Copies").as_deref(), Some("Copy"));
    }

    #[test]
    fn a_lowercase_name_is_a_state_rather_than_a_collection() {
        // `then loan.status = open` compares against the state `open`. Reading
        // it as the collection of every `ope` would answer that comparison
        // with an empty set, which is false rather than undecided — a wrong
        // answer stated confidently.
        assert_eq!(collection("open"), None);
        assert_eq!(collection("available"), None);
        assert_eq!(collection(""), None);
    }

    #[test]
    fn a_cast_lands_in_the_module_that_declares_its_type() {
        let graph =
            spec(&[("catalogue", NodeKind::Entity, "Copy"), ("lending", NodeKind::Entity, "Loan")]);
        assert_eq!(declaring_module(&graph, "Copy"), "catalogue");
        assert_eq!(declaring_module(&graph, "Loan"), "lending");
    }

    #[test]
    fn a_trigger_of_the_same_name_does_not_win() {
        // A state-condition rule's trigger is the entity's own name, so the two
        // always collide. Resolving to the trigger would file the instance in
        // whichever module the *rule* lives in, and every clause about it would
        // then read against an empty module.
        let graph = spec(&[
            ("lending", NodeKind::Trigger, "Copy"),
            ("catalogue", NodeKind::Entity, "Copy"),
        ]);
        assert_eq!(declaring_module(&graph, "Copy"), "catalogue");
    }

    #[test]
    fn a_type_the_spec_never_declares_stands_for_its_own_module() {
        // Nothing better is available, and inventing a module would file the
        // instance somewhere a later lookup would not think to look.
        assert_eq!(declaring_module(&spec(&[]), "Ghost"), "Ghost");
    }
}
