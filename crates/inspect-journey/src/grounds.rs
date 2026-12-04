//! What the journeys a journey stands on give it to read, before anything runs.
//!
//! `after:` hands over every name it bound; a `uses:` line only the ones it
//! renames. The checker has to read the same thing the walk does, or it
//! reports a name the walk binds as nobody — or worse, accepts one the walk
//! never binds and leaves the line to fail with no word about why.
//!
//! A journey that cannot be found, and journeys that stand on each other in a
//! circle, are said here too, on the line that named them: `allium-journey
//! check` asks the checker and nothing else, and it used to approve a line the
//! walk then refused. One chain check, and it sees both keys.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    check::{Note, Verdict},
    journey::{Clause, Given, Journey, Use},
};

/// Every name a journey's uses hand it, and the type each was bound under.
///
/// In walking order, so a later use that hands over a name an earlier one did
/// wins here as it does in the world.
pub(crate) fn handed(journey: &Journey, everything: &[Journey]) -> BTreeMap<String, String> {
    let mut seen = BTreeSet::from([journey.name.clone()]);
    let mut names = BTreeMap::new();
    for used in &journey.uses {
        names.extend(through(used, everything, &mut seen));
    }
    names
}

/// What one use hands over, under the names it hands them over as.
fn through(
    used: &Use,
    everything: &[Journey],
    seen: &mut BTreeSet<String>,
) -> BTreeMap<String, String> {
    // A circle is the walk's to report; here it only has to end.
    if !seen.insert(used.journey.clone()) {
        return BTreeMap::new();
    }
    let ended = find(everything, &used.journey).map(|earlier| ends_with(earlier, everything, seen));
    seen.remove(&used.journey);
    let Some(ended) = ended else { return BTreeMap::new() };
    match &used.renames {
        None => ended,
        Some(renames) => renames
            .iter()
            .filter_map(|rename| {
                ended.get(&rename.from).map(|type_expr| (rename.to.clone(), type_expr.clone()))
            })
            .collect(),
    }
}

/// Every name a journey has bound by its last step: what its own uses handed
/// it, its file's world, its cast, the instances its `given` describes, and
/// what its steps caught.
fn ends_with(
    journey: &Journey,
    everything: &[Journey],
    seen: &mut BTreeSet<String>,
) -> BTreeMap<String, String> {
    let mut names = BTreeMap::new();
    for used in &journey.uses {
        names.extend(through(used, everything, seen));
    }
    // Its file's world, which the walk lays out under its names before its own
    // cast, as `lay_out` does — so a later line of the same name wins.
    if let Some(shared) = &journey.inherits {
        for member in &shared.cast {
            names.insert(member.name.clone(), member.type_expr.clone());
        }
        for given in &shared.given {
            if let Given::Instance { name, type_expr, .. } = given {
                names.insert(name.clone(), type_expr.clone());
            }
        }
    }
    for member in &journey.cast {
        names.insert(member.name.clone(), member.type_expr.clone());
    }
    for given in &journey.given {
        if let Given::Instance { name, type_expr, .. } = given {
            names.insert(name.clone(), type_expr.clone());
        }
    }
    // What a step caught is a name like any other.
    for step in &journey.steps {
        for clause in &step.clauses {
            if let Clause::Does { creating, .. } = clause {
                for caught in creating {
                    names.insert(caught.cast.name.clone(), caught.cast.type_expr.clone());
                }
            }
        }
    }
    names
}

/// The names a journey's `uses:` lines did not hand over under that name, and
/// what to say to somebody who reads one: which use binds it, and what to do.
///
/// A name read that nothing bound is usually a typo or a missing cast member;
/// a name a use binds and did not hand over is neither, and "add them to the
/// cast" would make a second one. Three cases, each with its own way out: a
/// name the use kept (hand it over), a name it handed over as another (read
/// that one), and a name a refused hand-over was to bind (fix that line).
pub(crate) fn kept(journey: &Journey, everything: &[Journey]) -> BTreeMap<String, String> {
    let mut kept = BTreeMap::new();
    let mut seen = BTreeSet::from([journey.name.clone()]);
    for used in &journey.uses {
        let Some(renames) = &used.renames else { continue };
        let Some(earlier) = find(everything, &used.journey) else { continue };
        if !seen.insert(used.journey.clone()) {
            continue;
        }
        let ended = ends_with(earlier, everything, &mut seen);
        seen.remove(&used.journey);
        let (named, line) = (&used.journey, used.line);
        for name in ended.keys() {
            let said = match renames.iter().find(|rename| &rename.from == name) {
                None => format!(
                    "`{name}` is a name `{named}` keeps to itself, on line {line}: hand it over \
                     with `uses: {named} with {name} as {name}`"
                ),
                Some(rename) if &rename.to != name => format!(
                    "`{name}` is what `{named}` calls it; line {line} hands it over as `{to}`, so \
                     read `{to}` here",
                    to = rename.to
                ),
                Some(_) => continue,
            };
            kept.entry(name.clone()).or_insert(said);
        }
        for rename in renames.iter().filter(|rename| !ended.contains_key(&rename.from)) {
            kept.entry(rename.to.clone()).or_insert_with(|| {
                format!(
                    "`{}` was to be handed over on line {line}, which was refused: `{named}` binds \
                     no `{}`",
                    rename.to, rename.from
                )
            });
        }
    }
    kept
}

/// The way from `from` back round to `home`, through what each journey stands
/// on, when there is one: `[from, …, home]`.
///
/// Only a circle through `home` is `home`'s to be told about. One it merely
/// stands on is said by the journeys in it, on their own lines.
fn back_to(home: &str, from: &str, everything: &[Journey]) -> Option<Vec<String>> {
    fn search(
        at: &str,
        home: &str,
        everything: &[Journey],
        visited: &mut BTreeSet<String>,
        path: &mut Vec<String>,
    ) -> bool {
        path.push(at.to_owned());
        if at == home {
            return true;
        }
        if visited.insert(at.to_owned())
            && let Some(journey) = find(everything, at)
            && journey
                .uses
                .iter()
                .any(|used| search(&used.journey, home, everything, visited, path))
        {
            return true;
        }
        path.pop();
        false
    }
    let mut path = Vec::new();
    search(from, home, everything, &mut BTreeSet::new(), &mut path).then_some(path)
}

fn find<'a>(everything: &'a [Journey], name: &str) -> Option<&'a Journey> {
    everything.iter().find(|candidate| candidate.name == name)
}

/// What is wrong with the names a journey's `uses:` lines hand over.
///
/// Each refusal is a line that would otherwise be walked one way silently: a
/// name handed over that the used journey never binds is nobody, and a name
/// two lines both claim belongs to whichever ran last.
pub(crate) fn notes(journey: &Journey, everything: &[Journey]) -> Vec<Note> {
    let mut notes = Vec::new();
    // Every name bound before the use being read, the line that bound it, and
    // whether a `uses:` line gave it — `after:` hands over every name, and a
    // journey casting one of them again is what it has always been allowed to.
    let mut named: BTreeMap<String, (usize, bool, String)> = BTreeMap::new();
    let mut seen = BTreeSet::from([journey.name.clone()]);
    for used in &journey.uses {
        let Some(earlier) = find(everything, &used.journey) else {
            notes
                .push(refused(used.line, format!("no journey called `{}` was read", used.journey)));
            continue;
        };
        if let Some(circle) = back_to(&journey.name, &used.journey, everything) {
            let how = match used.renames {
                None => "continue from each other",
                Some(_) => "stand on each other",
            };
            let path: Vec<&str> = std::iter::once(journey.name.as_str())
                .chain(circle.iter().map(String::as_str))
                .collect();
            notes.push(refused(
                used.line,
                format!("these journeys {how} in a circle: {}", path.join(" → ")),
            ));
            continue;
        }
        let Some(renames) = &used.renames else {
            for (name, type_expr) in through(used, everything, &mut seen) {
                named.insert(name, (used.line, false, type_expr));
            }
            continue;
        };
        if !seen.insert(used.journey.clone()) {
            continue;
        }
        let ended = ends_with(earlier, everything, &mut seen);
        seen.remove(&used.journey);
        for rename in renames {
            let Some(type_expr) = ended.get(&rename.from) else {
                notes.push(refused(
                    used.line,
                    format!(
                        "`{}` binds no `{}` to hand over: it binds {}",
                        used.journey,
                        rename.from,
                        listed(ended.keys())
                    ),
                ));
                continue;
            };
            let Some((first, _, already)) = named.get(&rename.to).cloned() else {
                named.insert(rename.to.clone(), (used.line, true, type_expr.clone()));
                continue;
            };
            // Already somebody: handed *in*, which only a member of the used
            // journey's own cast can be — anything else it makes or inherits
            // itself, and the name would end up meaning whichever line ran last.
            if !earlier.cast.iter().any(|member| member.name == rename.from) {
                notes.push(refused(
                    used.line,
                    format!(
                        "`{}` is already named, on line {first}, and `{}` of `{}` is not in its \
                         own `cast` — it is made or handed to it there — so it cannot be handed \
                         in: only a name in its own `cast` can be",
                        rename.to, rename.from, used.journey
                    ),
                ));
            } else if !same_type(&already, type_expr) {
                // Handed in, it *is* that instance: a copy handed in as a
                // member would have a member's fields written onto it.
                notes.push(refused(
                    used.line,
                    format!(
                        "`{}` is a `{already}`, named on line {first}, and `{}` of `{}` is a \
                         `{type_expr}`, so it cannot be handed in",
                        rename.to, rename.from, used.journey
                    ),
                ));
            }
        }
    }
    // A name a use hands over and this journey names again would be two
    // people under one name, and the walk would quietly keep the second.
    for (name, line) in own(journey) {
        if let Some(&(by, true, _)) = named.get(&name) {
            notes.push(refused(
                line,
                format!("`{name}` is already named by the journey used on line {by}"),
            ));
        }
    }
    notes
}

/// The names a journey casts and gives itself, its file's world's included,
/// and where.
fn own(journey: &Journey) -> Vec<(String, usize)> {
    let world = journey.inherits.iter().flat_map(|shared| named_in(&shared.cast, &shared.given));
    world.chain(named_in(&journey.cast, &journey.given)).collect()
}

fn named_in<'a>(
    cast: &'a [crate::journey::Cast],
    given: &'a [Given],
) -> impl Iterator<Item = (String, usize)> + 'a {
    let cast = cast.iter().map(|member| (member.name.clone(), member.line));
    let given = given.iter().filter_map(|given| match given {
        Given::Instance { name, line, .. } => Some((name.clone(), *line)),
        _ => None,
    });
    cast.chain(given)
}

/// Whether two types as written name the same entity: `catalogue/Copy` and
/// `Copy` do, because the walk makes an instance of the bare name.
pub(crate) fn same_type(one: &str, other: &str) -> bool {
    let bare = |written: &str| written.rsplit('/').next().unwrap_or(written).to_owned();
    bare(one) == bare(other)
}

/// A `uses:` line refused: the journey file's to fix, whatever the spec says.
fn refused(line: usize, message: String) -> Note {
    Note { line, verdict: Verdict::Miswritten, message }
}

fn listed<'a>(names: impl Iterator<Item = &'a String>) -> String {
    let names: Vec<String> = names.map(|name| format!("`{name}`")).collect();
    if names.is_empty() { "nothing".to_owned() } else { names.join(", ") }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::kept;

    /// A name handed over under its own name is this journey's, and no line
    /// reading it needs telling where it went: a hint stored for it would be
    /// one that says "read `user` instead of `user`".
    #[test]
    fn a_name_handed_over_as_itself_gets_no_hint() {
        let journeys = crate::parse(
            "\
journey Joins {
    cast:
        user: Member
        card: Card
}

journey Same {
    uses: Joins with user as user, card as pass
}",
        )
        .expect("parses");
        let hints = kept(&journeys[1], &journeys);
        assert!(!hints.contains_key("user"), "{hints:?}");
        assert!(hints.get("card").is_some_and(|hint| hint.contains("as `pass`")), "{hints:?}");
    }
}
