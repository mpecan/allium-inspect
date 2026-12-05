//! What the specification says about a journey, before anything is run.
//!
//! This pass needs no world and no simulator. It asks only whether the spec
//! declares the things the journey names — and because journeys are written
//! *first*, the answer is usually the most useful output the tool has: these
//! are the surfaces, operations and exposures the specification still owes.
//!
//! So a name a *step* demands and the spec does not have is not an error. It
//! is [`Verdict::Unspecified`], which is a requirement nobody has met yet.
//!
//! What the journey file gets wrong is [`Verdict::Miswritten`]: an actor
//! nobody cast, a `uses:` or `after:` naming no journey or going round in a
//! circle, a refused hand-over — and a cast member or `given` instance of a
//! type the spec does not declare, because a cast presumes a kind of thing
//! where a step demands one, so as written the journey cannot be set up.
//!
//! Two things this deliberately does not do. It does not reject a cast type
//! that differs from the surface's own actor — a surface facing a
//! `membership/Member` and an act taking an `identity/Identity` is either a
//! small inconsistency or a person being both, and a checker that picks is the
//! same failure as a simulator that guesses. And it does not check values,
//! which is the runner's job and needs a world — with one exception that needs
//! none: a bare word, which the walk would read as a state, is checked against
//! the states the spec declares (`crate::words`, `crate::states`).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

use inspect_model::{
    NodeKind, SpecGraph,
    graph::{NodeDetail, SurfaceDetail},
};

use crate::{
    journey::{Cast, Clause, Given, Journey, Step},
    words::{self, Written},
};

/// What the spec had to say about one line of a journey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub line: usize,
    pub verdict: Verdict,
    pub message: String,
}

/// How a line came out — statically, or once it was walked.
///
/// The three a simulator gives, and the two a journey needs and a simulation
/// does not. `Unspecified` is a requirement nobody has met yet, which is the
/// ordinary state of a journey written before the spec it demands; `Unexposed`
/// is a system that does the right thing and tells nobody. And one about the
/// journey rather than the spec: `Miswritten`, a fault in the journey file,
/// which is not the spec's backlog and must not be counted as it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub enum Verdict {
    /// The spec declares everything this line names, and it held.
    Specified,
    /// Something could not be evaluated, and the detail says what.
    ///
    /// Never a polite way of saying it held. A `cannot see` that could not be
    /// evaluated lands here rather than passing, because a privacy claim that
    /// comes back green because nothing checked it is the worst answer
    /// available.
    Undecided,
    /// The spec forbids it: a precondition is definitely false.
    Refused,
    /// The spec does not have what this names. A requirement, not a mistake.
    Unspecified,
    /// The journey file is written wrong: no change to the spec would make
    /// this line hold, or the journey cannot be set up as written. A name
    /// nobody in the journey is, a `uses:` line naming no journey or handing
    /// over a name its journey never binds, a cast member of a kind the spec
    /// has never declared. Fixed in the `.journey` file, so kept out of the
    /// spec's backlog — which is what `Unspecified` counts.
    Miswritten,
    /// The act exists; nothing lets this actor see the result.
    Unexposed,
    /// Worth a person's attention, and not a reason to stop.
    Remark,
}

/// Check `journey` against `graph`, in the order it was written.
///
/// `program` is read for one question only: which states a rule compares a
/// parameter against, so a word an act passes that no enumeration declares is
/// reported where a rule would have to match it — and nowhere else.
#[must_use]
pub fn check(
    journey: &Journey,
    everything: &[Journey],
    graph: &SpecGraph,
    program: &inspect_model::Program,
) -> Vec<Note> {
    let mut notes = crate::grounds::notes(journey, everything);
    let mut known = Names::new(journey, everything);

    // A cast presumes a kind of thing the spec has, and a step demands what
    // the spec does: a cast member of a kind it has never declared is a
    // journey nobody can set up, so the fix is the cast line, not the spec.
    for member in &journey.cast {
        if let Some(note) = missing_type(member, graph, Verdict::Miswritten) {
            notes.push(note);
        }
    }
    // A `given` instance is a cast member declared inline, so it is checked as
    // one. Registering its name without checking its type let
    // `given: ghost: Phantom { … }` walk away reporting every step held, which
    // is the same fault the cast had and one line further down.
    for given in &journey.given {
        let Given::Instance { name, type_expr, line, .. } = given else { continue };
        let member = Cast { name: name.clone(), type_expr: type_expr.clone(), line: *line };
        if let Some(note) = missing_type(&member, graph, Verdict::Miswritten) {
            notes.push(note);
        }
    }
    // Every value `given` writes, the file's world's included: the walk lays
    // both out, and a misspelt state in the world is the worst place for one
    // to hide. The world's lines with the names the walk has bound when it
    // lays them out, which is before the journey's own cast: read with the
    // journey's names, a world line naming somebody only the journey casts
    // was accepted here and then quietly not written by the walk.
    let world = journey.inherits.as_ref().map(|shared| shared.given.as_slice()).unwrap_or_default();
    let laid_first = Names::world(journey, everything);
    for given in world {
        words::given(given, &laid_first, graph, &mut notes);
    }
    for given in &journey.given {
        words::given(given, &known, graph, &mut notes);
    }
    for step in &journey.steps {
        check_step(step, graph, program, &mut known, &mut notes);
    }
    notes
}

/// Every name a journey has bound so far, and where.
struct Names {
    types: BTreeMap<String, String>,
    /// Names bound only after the lines these names are read for: what the
    /// journey itself casts, for a line of the file's world.
    later: BTreeSet<String>,
    /// Names a `uses:` line kept to itself, and what to say about reading one.
    kept: BTreeMap<String, String>,
}

impl Names {
    /// The names a line of the file's world can use: the journeys this one
    /// continues from, and the world's own — not this journey's, whose cast
    /// is laid out after the world is.
    fn world(journey: &Journey, everything: &[Journey]) -> Self {
        let mut first = Self::preceding(journey, everything);
        if let Some(shared) = journey.inherits.as_ref() {
            first.cast(&shared.cast, &shared.given);
        }
        let all = Self::new(journey, everything);
        first.later = all.types.into_keys().filter(|name| !first.knows(name)).collect();
        first
    }

    fn new(journey: &Journey, everything: &[Journey]) -> Self {
        let mut names = Self::preceding(journey, everything);
        // The file's world first, so a journey's own line of the same name
        // wins — which is what an override is, and is the order the walk lays
        // them out in. Read here at all because a name the *file* cast is a
        // name this journey has, and a checker that said otherwise would
        // report every inherited actor as nobody.
        if let Some(shared) = journey.inherits.as_ref() {
            names.cast(&shared.cast, &shared.given);
        }
        names.cast(&journey.cast, &journey.given);
        names
    }

    /// Every name cast, and every instance given, in `cast` and `given`.
    fn cast(&mut self, cast: &[Cast], given: &[Given]) {
        for member in cast {
            self.types.insert(member.name.clone(), member.type_expr.clone());
        }
        for given in given {
            if let Given::Instance { name, type_expr, .. } = given {
                self.types.insert(name.clone(), type_expr.clone());
            }
        }
    }

    fn preceding(journey: &Journey, everything: &[Journey]) -> Self {
        // The journeys this one stands on. A name cast in the journey before
        // this one is a name this one has — the walk binds it, and a checker
        // that said otherwise would report every inherited actor as nobody,
        // one line before the steps. A `uses:` line hands over only what it
        // renames, and under the name it gives it.
        Self {
            types: crate::grounds::handed(journey, everything),
            later: BTreeSet::new(),
            kept: crate::grounds::kept(journey, everything),
        }
    }

    fn bind(&mut self, caught: &Cast) {
        self.types.insert(caught.name.clone(), caught.type_expr.clone());
    }

    fn knows(&self, name: &str) -> bool {
        // `config` is not cast: it is the one root every spec has.
        name == "config" || self.types.contains_key(name)
    }
}

impl words::Knows for Names {
    fn now(&self, name: &str) -> bool {
        self.knows(name)
    }

    fn later(&self, name: &str) -> bool {
        self.later.contains(name)
    }

    fn type_of(&self, name: &str) -> Option<&str> {
        self.types.get(name).map(String::as_str)
    }
}

fn check_step(
    step: &Step,
    graph: &SpecGraph,
    program: &inspect_model::Program,
    known: &mut Names,
    notes: &mut Vec<Note>,
) {
    for clause in &step.clauses {
        match clause {
            Clause::Does {
                actor, trigger, arguments, surface, creating, negated, line, ..
            } => {
                check_actor(actor, *line, known, notes);
                check_act(trigger, surface, *line, graph, notes);
                check_arity(trigger, arguments.len(), *line, graph, notes);
                // An act the journey says is refused sets nothing off.
                if !negated {
                    crate::reach::check(trigger, *line, graph, program, notes);
                }
                crate::states::check(
                    &crate::states::Act { trigger, arguments, line: *line },
                    |name| known.knows(name),
                    graph,
                    program,
                    notes,
                );
                for caught in creating {
                    // An act said to make a kind the spec does not have is
                    // the step demanding it: the spec's to supply.
                    if let Some(note) = missing_type(&caught.cast, graph, Verdict::Unspecified) {
                        notes.push(note);
                    }
                    known.bind(&caught.cast);
                }
            }
            Clause::Sees { actor, subject, surface, contexts, negated, line } => {
                check_actor(actor, *line, known, notes);
                if let crate::journey::Subject::Path(path) = subject {
                    check_root(path, *line, known, notes);
                }
                // Not `check_actor`: a context is a room rather than a
                // person, and "add them to the cast" is the wrong advice for
                // one — a group is usually something `given` made.
                for context in contexts.iter().filter(|context| !known.knows(context)) {
                    notes.push(Note {
                        line: *line,
                        verdict: Verdict::Miswritten,
                        message: format!(
                            "`{context}` is nothing in this journey — name it in the cast, in \
                             `given`, or catch it with `creating`"
                        ),
                    });
                }
                check_sight(
                    &Sight {
                        seen: &subject.as_written(),
                        surface,
                        named: !contexts.is_empty(),
                        negated: *negated,
                        line: *line,
                    },
                    graph,
                    notes,
                );
            }
            Clause::Then { assertion, line } => match assertion {
                crate::journey::Assertion::Fires { rule, .. }
                    if !declares(graph, NodeKind::Rule, rule) =>
                {
                    notes.push(Note {
                        line: *line,
                        verdict: Verdict::Unspecified,
                        message: format!("no rule called `{rule}`"),
                    });
                }
                crate::journey::Assertion::Within { needle, haystack } => {
                    check_root(haystack, *line, known, notes);
                    check_collection(haystack, *line, known, graph, notes);
                    let written = Written { value: needle, into: None, line: *line };
                    words::check(written, known, graph, notes);
                }
                crate::journey::Assertion::Compare { left, right, .. } => {
                    check_root(left, *line, known, notes);
                    check_field(left, *line, known, graph, notes);
                    let written = Written { value: right, into: None, line: *line };
                    words::written(left, written, known, graph, notes);
                }
                crate::journey::Assertion::Exists { path, .. } => {
                    check_root(path, *line, known, notes);
                }
                crate::journey::Assertion::Fires { .. } => {}
            },
            // A call's arguments and answer are matched against what the spec
            // spells in that call, not against states: `can(r, code)` names a
            // word no enumeration need declare.
            Clause::Stipulate { subject: crate::journey::Subject::Path(path), value, line } => {
                let written = Written { value, into: None, line: *line };
                words::written(path, written, known, graph, notes);
            }
            Clause::Stipulate { .. } | Clause::After { .. } => {}
        }
    }
}

/// Does the construct this path starts from declare the field it ends on?
///
/// The distinction the whole tool turns on, applied one line lower down.
/// `then bobs.ended_by = ada` against a `Membership` that declares no
/// `ended_by` came back **undecided** — "bobs.ended_by is unknown", which reads
/// as *this tool could not work it out* — when the answer is that the
/// specification does not have it. That is `Unspecified`: a requirement
/// nobody has met, which for a journey written first is the ordinary state and
/// the most useful thing the tool can say.
///
/// **One hop only, deliberately.** Walking further means resolving each
/// field's type as it goes, and a field holding a *collection* has members
/// that are not fields at all — `intent.targets.count` would report `count`
/// missing from whatever `targets` holds. Reporting a spec gap that is not
/// there is the failure this function exists to fix, and doing it while
/// fixing it would be a poor trade.
fn check_field(
    path: &crate::journey::Path,
    line: usize,
    known: &Names,
    graph: &SpecGraph,
    notes: &mut Vec<Note>,
) {
    let [field] = path.segments.as_slice() else { return };
    let Some(type_expr) = known.types.get(&path.root) else { return };
    // An actor, a variant, or something this graph has no fields for. A name
    // the spec does not have at all is `missing_type`'s to report.
    let Some(words::Declared { name: bare, detail, .. }) = words::fields_of(graph, type_expr)
    else {
        return;
    };

    if detail.field(field).is_none() {
        notes.push(Note {
            line,
            verdict: Verdict::Unspecified,
            message: format!("`{bare}` has no field called `{field}`"),
        });
    }
}

/// Is the collection an `in` reads from one the spec declares?
///
/// A capitalised name the journey never bound reads as "every instance of that
/// entity" — `Loans` is every loan. A capitalised name of an entity that does
/// not exist reads as an *empty* set, and `ada in Dragons` then comes back
/// **refused**: the specification saying no to a question about something it
/// has never heard of. A typo blaming the spec is the same failure as a
/// simulator guessing, one level up.
fn check_collection(
    haystack: &crate::journey::Path,
    line: usize,
    known: &Names,
    graph: &SpecGraph,
    notes: &mut Vec<Note>,
) {
    // Only a bare, unbound, capitalised root is read as a collection; anything
    // else is a path through the world and is the walk's business, not this
    // function's.
    if !haystack.segments.is_empty() || known.knows(&haystack.root) {
        return;
    }
    if !haystack.root.chars().next().is_some_and(char::is_uppercase) {
        return;
    }
    let entity = singular(&haystack.root);
    if declares(graph, NodeKind::Entity, &entity)
        || declares(graph, NodeKind::Entity, &haystack.root)
    {
        return;
    }
    notes.push(Note {
        line,
        verdict: Verdict::Unspecified,
        message: format!(
            "no entity called `{entity}`, so `{}` is nothing to be one of",
            haystack.root
        ),
    });
}

/// `Loans` -> `Loan`, `Copies` -> `Copy`. The same reading the world uses.
fn singular(name: &str) -> String {
    if let Some(stem) = name.strip_suffix("ies") {
        return format!("{stem}y");
    }
    name.strip_suffix('s').filter(|stem| !stem.is_empty()).unwrap_or(name).to_owned()
}

/// Is the actor somebody this journey has?
///
/// Miswritten when not: a name the journey never bound is the journey's to
/// fix, and no spec could make the line hold.
fn check_actor(actor: &str, line: usize, known: &Names, notes: &mut Vec<Note>) {
    if !known.knows(actor) {
        notes.push(Note {
            line,
            verdict: Verdict::Miswritten,
            message: known.kept.get(actor).cloned().unwrap_or_else(|| {
                format!("`{actor}` is nobody in this journey — add them to the cast")
            }),
        });
    }
}

/// Does a path read through somebody this journey has?
///
/// Miswritten when not, as for an actor: `then bob.open_loan_count = 0` with
/// nobody called `bob` came back undecided — this tool could not tell — when
/// no spec could ever make the line hold. Only a path that goes somewhere: a
/// bare name is a collection (`Loans`) or a state (`active`), and `config` is
/// the one root nobody casts.
fn check_root(path: &crate::journey::Path, line: usize, known: &Names, notes: &mut Vec<Note>) {
    if path.segments.is_empty() || crate::config::is_config(path) || known.knows(&path.root) {
        return;
    }
    notes.push(Note {
        line,
        verdict: Verdict::Miswritten,
        message: known.kept.get(&path.root).cloned().unwrap_or_else(|| {
            format!(
                "`{}` is nobody in this journey — add them to the cast, or catch them with \
                 `creating`",
                path.root
            )
        }),
    });
}

/// Does the act pass the number of arguments the trigger declares?
///
/// Extra arguments used to be bound to invented names — `arg2`, `arg3` — that
/// no clause reads, so a journey handing an act one argument too many walked
/// away reporting every step held. The rule fired on the two it understood and
/// nothing anywhere mentioned the third.
///
/// Too few is reported for the same reason and reads differently downstream: a
/// parameter nobody bound makes every clause that names it undecided, which is
/// honest but says nothing about *why* it is unbound.
fn check_arity(trigger: &str, given: usize, line: usize, graph: &SpecGraph, notes: &mut Vec<Note>) {
    let Some(detail) = graph
        .nodes_of(NodeKind::Trigger)
        .find(|node| node.name == trigger)
        .and_then(|node| node.detail.as_trigger())
    else {
        // No such trigger is `check_act`'s to report, and saying it twice would
        // send the reader looking for two faults.
        return;
    };
    let declared = detail.parameters.len();
    // An optional parameter may be left off, which is the whole of what `?`
    // means. Counting them as required refused every ordinary call of
    // `MemberSends(group, author, body, parents, attachment_name?,
    // attachment_size?)` — six declared, four written, and nobody ever writes
    // six.
    let required = declared - detail.optional.len();
    if given >= required && given <= declared {
        return;
    }
    notes.push(Note {
        line,
        verdict: Verdict::Unspecified,
        message: format!(
            "`{trigger}` takes {}, and this gives {given}: {}",
            if required == declared {
                format!("{declared} argument{}", if declared == 1 { "" } else { "s" })
            } else {
                format!("{required} to {declared} arguments")
            },
            if detail.parameters.is_empty() {
                "it declares none".to_owned()
            } else {
                detail.parameters.join(", ")
            }
        ),
    });
}

/// Does some surface offer this act, and does *this* one?
fn check_act(trigger: &str, surface: &str, line: usize, graph: &SpecGraph, notes: &mut Vec<Note>) {
    let Some(detail) = surface_named(graph, surface) else {
        notes.push(Note {
            line,
            verdict: Verdict::Unspecified,
            message: format!("no surface called `{surface}`"),
        });
        return;
    };
    if detail.provides.iter().any(|operation| operation.trigger == trigger) {
        return;
    }

    // Offered somewhere else is a different problem from offered nowhere, and
    // the fix differs: one is the wrong surface, the other is an operation
    // nobody has specified.
    //
    // Named with its module when another surface shares its name, because
    // "`Settings` does not offer `UseLfs` — Settings does" contradicts itself
    // when it is two modules' `Settings`, and the module is the difference.
    let shared =
        |name: &str| graph.nodes_of(NodeKind::Surface).filter(|it| it.name == name).count() > 1;
    let elsewhere: Vec<String> = graph
        .nodes_of(NodeKind::Surface)
        .filter_map(|node| Some((node, node.detail.as_surface()?)))
        .filter(|(_, other)| other.provides.iter().any(|operation| operation.trigger == trigger))
        .map(|(node, _)| {
            if shared(&node.name) {
                format!("{}/{}", node.module, node.name)
            } else {
                node.name.clone()
            }
        })
        .collect();

    notes.push(Note {
        line,
        verdict: Verdict::Unspecified,
        message: if elsewhere.is_empty() {
            format!("no surface offers `{trigger}`")
        } else {
            format!("`{surface}` does not offer `{trigger}` — {} does", elsewhere.join(", "))
        },
    });
}

/// Does this surface expose the thing the journey says somebody can see?
///
/// A surface's `exposes` clause is text — `for m in group.messages: m.body` —
/// so the question asked here is whether the field path appears in it. That is
/// enough to answer the two cases worth answering: a value no surface mentions,
/// and a value this surface does not. Whether the clause's *filter* admits this
/// particular actor is a question about a world, and the runner asks it.
struct Sight<'a> {
    seen: &'a str,
    surface: &'a str,
    /// Whether the journey said which instance of the surface's context.
    named: bool,
    negated: bool,
    line: usize,
}

fn check_sight(sight: &Sight<'_>, graph: &SpecGraph, notes: &mut Vec<Note>) {
    let Sight { seen, surface, negated, line, .. } = *sight;
    let Some(detail) = surface_named(graph, surface) else {
        notes.push(Note {
            line,
            verdict: Verdict::Unspecified,
            message: format!("no surface called `{surface}`"),
        });
        return;
    };
    // `in <name>` names an instance of the surface's `context`, so a surface
    // that has no context has nothing for it to name. Reported here rather
    // than ignored: silently dropping it would leave a journey saying which
    // room it means and a tool answering about a different question.
    if sight.named && detail.context.is_none() {
        notes.push(Note {
            line,
            verdict: Verdict::Unspecified,
            message: format!("`{surface}` is not scoped to anything, so `in` has nothing to name"),
        });
    }

    if exposes(detail, seen) {
        return;
    }

    // Not exposing it is what `cannot see` asked for, and the strongest form of
    // it: not "no instance matched" but "this boundary does not carry it".
    notes.push(Note {
        line,
        verdict: if negated { Verdict::Specified } else { Verdict::Unexposed },
        message: if negated {
            format!("`{surface}` exposes nothing like `{seen}`, so nobody sees it there")
        } else {
            format!("`{surface}` exposes nothing like `{seen}`")
        },
    });
}

/// Whether an `exposes` clause mentions this path.
///
/// Matched on the tail rather than the whole: a journey says `loan.status`
/// where a surface writes `Loan.status`, and a projection binds its own name
/// with `for m in group.messages: m.body`. The tail is the part both agree on.
pub(crate) fn exposes(detail: &SurfaceDetail, seen: &str) -> bool {
    // A call the surface exposes: `exposes: announces_reads(owner)`, asked
    // about as `announces_reads(ada)`. The names are what have to match — the
    // arguments are the surface's own binding on one side and whoever that is
    // on the other, which is one call about one person written two ways, and
    // comparing the text of them says no to every case there is.
    if let Some((name, _)) = seen.split_once('(') {
        let opens = format!("{name}(");
        return detail.exposes.iter().any(|clause| clause.trim_start().starts_with(&opens));
    }

    let Some((_, tail)) = seen.rsplit_once('.') else {
        return detail.exposes.iter().any(|clause| mentions(clause, seen));
    };
    let field = format!(".{tail}");
    detail.exposes.iter().any(|clause| clause.ends_with(&field) || mentions(clause, &field))
}

fn mentions(clause: &str, needle: &str) -> bool {
    clause.split_whitespace().any(|word| word == needle || word.ends_with(needle))
}

/// The node id and module of the surface called `name`.
pub(crate) fn surface_id(graph: &SpecGraph, name: &str) -> Option<(String, String)> {
    graph
        .nodes_of(NodeKind::Surface)
        .find(|node| node.name == name)
        .map(|node| (node.id.to_string(), node.module.clone()))
}

pub(crate) fn surface_named<'a>(graph: &'a SpecGraph, name: &str) -> Option<&'a SurfaceDetail> {
    graph
        .nodes_of(NodeKind::Surface)
        .find(|node| node.name == name)
        .and_then(|node| node.detail.as_surface())
}

/// Whether the spec declares a construct of this kind with this name.
fn declares(graph: &SpecGraph, kind: NodeKind, name: &str) -> bool {
    graph.nodes_of(kind).any(|node| node.name == name)
}

/// The construct a cast member's type names, if the spec has one, and
/// `verdict` when it does not — which depends on who named the type: a cast
/// presumes it, an act that catches one demands it.
fn missing_type(member: &Cast, graph: &SpecGraph, verdict: Verdict) -> Option<Note> {
    // Qualified names carry their module: `catalogue/Copy` is `Copy` over
    // there, and only there — `tally/Tag` names nothing when `tally` declares
    // no `Tag`, whoever else does.
    let (module, bare) = inspect_sim::eval::split_module(&member.type_expr);
    let found = graph.nodes.iter().any(|node| {
        node.name == bare
            && module.is_none_or(|module| module == node.module)
            && matches!(
                node.detail,
                NodeDetail::Entity(_) | NodeDetail::Actor(_) | NodeDetail::None
            )
            && matches!(node.kind, NodeKind::Entity | NodeKind::Actor | NodeKind::Variant)
    });
    if found {
        return None;
    }
    Some(Note {
        line: member.line,
        verdict,
        message: format!("no entity or actor called `{}`", member.type_expr),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface(exposes: &[&str]) -> SurfaceDetail {
        SurfaceDetail {
            actor: None,
            actor_binding: None,
            context: None,
            exposes: exposes.iter().map(|clause| (*clause).to_owned()).collect(),
            provides: Vec::new(),
            guarantees: Vec::new(),
        }
    }

    /// Two modules' `Settings`, and the act offered by the second: the
    /// message names the module, or it reads as the surface offering what it
    /// was just said not to.
    #[test]
    fn an_act_offered_by_a_surface_of_the_same_name_says_which_module() {
        let mut graph = SpecGraph::new("test");
        for (module, offered) in [("grants", "Grant"), ("switches", "UseLfs")] {
            let mut node = inspect_model::Node::new(module, NodeKind::Surface, "Settings");
            let mut detail = surface(&[]);
            detail.provides.push(inspect_model::graph::SurfaceOperation {
                trigger: offered.to_owned(),
                parameters: Vec::new(),
                when: None,
            });
            node.detail = inspect_model::graph::NodeDetail::Surface(detail);
            graph.nodes.push(node);
        }
        let mut notes = Vec::new();
        check_act("UseLfs", "Settings", 3, &graph, &mut notes);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].message, "`Settings` does not offer `UseLfs` — switches/Settings does");
    }

    /// And only then: a surface whose name nobody else has is named bare, as
    /// it always was, because a module on every name is noise to read past.
    #[test]
    fn an_act_offered_by_a_surface_whose_name_is_its_own_names_it_bare() {
        let mut graph = SpecGraph::new("test");
        for (module, name, offered) in
            [("grants", "Settings", "Grant"), ("switches", "Switchboard", "UseLfs")]
        {
            let mut node = inspect_model::Node::new(module, NodeKind::Surface, name);
            let mut detail = surface(&[]);
            detail.provides.push(inspect_model::graph::SurfaceOperation {
                trigger: offered.to_owned(),
                parameters: Vec::new(),
                when: None,
            });
            node.detail = inspect_model::graph::NodeDetail::Surface(detail);
            graph.nodes.push(node);
        }
        let mut notes = Vec::new();
        check_act("UseLfs", "Settings", 3, &graph, &mut notes);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].message, "`Settings` does not offer `UseLfs` — Switchboard does");
    }

    #[test]
    fn a_surface_that_names_the_field_exposes_it() {
        // A journey writes `loan.status` where the surface writes `Loan.status`
        // — the instance against the type. The tail is the part both agree on,
        // and matching on the whole would report every real spec as hiding
        // everything.
        let desk = surface(&["Loan.status", "Member.open_loan_count"]);
        assert!(exposes(&desk, "loan.status"));
        assert!(exposes(&desk, "ada.open_loan_count"));
    }

    #[test]
    fn a_surface_that_does_not_name_it_does_not_expose_it() {
        let desk = surface(&["Loan.status"]);
        assert!(!exposes(&desk, "copy.shelfmark"));
        assert!(!exposes(&desk, "loan.window"));
    }

    #[test]
    fn a_field_named_partway_through_a_clause_still_counts() {
        // A projection is the ordinary shape in a real spec: `for m in
        // group.messages: m.body` exposes `body`, and the clause does not end
        // there. Requiring the clause to *end* with the field would report the
        // whole projection as hiding what it plainly shows.
        let wall = surface(&["for m in group.messages: m.body where m.status = live"]);
        assert!(exposes(&wall, "message.body"));
    }

    #[test]
    fn a_field_named_only_at_the_very_end_still_counts_too() {
        // The other half of the same test. The two conditions cover different
        // clauses, and either one alone leaves a real surface misread.
        let shelf = surface(&["Loan.is_late"]);
        assert!(exposes(&shelf, "loan.is_late"));
    }

    #[test]
    fn a_bare_name_with_no_field_is_matched_whole() {
        let shelf = surface(&["Loan", "Member.name"]);
        assert!(exposes(&shelf, "Loan"));
        assert!(!exposes(&shelf, "Copy"));
    }

    #[test]
    fn mentioning_is_by_word_rather_than_by_substring() {
        // `.status` must not match `.status_history`, and `body` must not match
        // `nobody`. A substring search would report a surface as exposing a
        // field it has never heard of, which is the one direction of error this
        // check must not make: it would say the spec supports a journey it does
        // not.
        assert!(mentions("Loan.status", ".status"));
        assert!(mentions("for m in x: m.body", ".body"));
        assert!(!mentions("Loan.status_history", ".status"));
        assert!(!mentions("Loan.statuses where x", ".status"));
    }

    #[test]
    fn a_word_that_is_exactly_the_needle_counts() {
        // `ends_with` covers it too, but only by accident of the needle being
        // the whole word — and the two halves are read by different clauses.
        assert!(mentions("Loan status", "status"));
        assert!(!mentions("Loan", "status"));
        assert!(!mentions("", "status"));
    }
}
