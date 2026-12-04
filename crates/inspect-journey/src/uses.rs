//! `uses: SignsUp with user as ines`: reading one line of it.
//!
//! And walking it. What the checker reads into one is in `grounds.rs`. The
//! words are refused early where they cannot mean anything: a line that read
//! two ways would be walked one of them silently.

use std::collections::BTreeMap;

use inspect_sim::value::EntityId;

use crate::{
    check,
    journey::{Cast, Journey, Rename, Use},
    parse::{ParseError, fail},
    run::{CastMember, Ground, Handed, Origin, Started, Walked, Walker},
};

/// The shape a reader is pointed at when a line is not it.
const SHAPE: &str = "`uses: Journey with name as other`";

/// `after: Earlier`, as the first use and the one that keeps every name.
///
/// `after` is also a clause — `after 1.hour` — and the two are told apart the
/// way every block key is: a colon, and a place above the steps rather than
/// under one. Worth knowing about rather than renaming around, because `after`
/// is the word for both.
pub(crate) fn after(rest: &str, line: usize, journey: &mut Journey) -> Result<(), ParseError> {
    let named = rest.trim();
    if named.is_empty() {
        return fail(line, "a journey follows one named journey, and this names none");
    }
    if journey.after().is_some() {
        return fail(line, "a journey continues from one journey, and this is the second");
    }
    // First wherever it is written, because it is walked first: what reads
    // the list reads it in the order it runs.
    journey.uses.insert(0, Use { journey: named.to_owned(), renames: None, line });
    Ok(())
}

/// Everything after `uses:` on one line.
pub(crate) fn read(rest: &str, line: usize) -> Result<Use, ParseError> {
    let rest = rest.trim();
    let (journey, handed) = match rest.split_once(char::is_whitespace) {
        Some((journey, handed)) => (journey, Some(handed.trim())),
        None => (rest, None),
    };
    if journey.is_empty() {
        return fail(line, "a journey uses one named journey, and this names none");
    }
    if !is_name(journey) {
        return fail(line, format!("`{journey}` is not a journey's name: expected {SHAPE}"));
    }
    let renames = match handed {
        None => Vec::new(),
        Some(handed) => {
            let Some(pairs) = handed
                .strip_prefix("with")
                .filter(|pairs| pairs.is_empty() || pairs.starts_with(char::is_whitespace))
            else {
                return fail(line, format!("expected {SHAPE}, found `uses: {rest}`"));
            };
            renames(pairs, line)?
        }
    };
    Ok(Use { journey: journey.to_owned(), renames: Some(renames), line })
}

/// `user as ines, account as theirs`.
fn renames(pairs: &str, line: usize) -> Result<Vec<Rename>, ParseError> {
    let mut renames: Vec<Rename> = Vec::new();
    for pair in pairs.split(',') {
        let words: Vec<&str> = pair.split_whitespace().collect();
        let [from, "as", to] = words.as_slice() else {
            if words.is_empty() && pairs.trim().is_empty() {
                return fail(line, "`with` names nothing to hand over");
            }
            if words.is_empty() {
                return fail(line, "an empty pair between commas: expected `name as other`");
            }
            return fail(
                line,
                format!("expected `{} as other` after `with`, found `{}`", words[0], pair.trim()),
            );
        };
        // A name a path can read, so it is not handed over to be unreadable.
        for name in [from, to] {
            if !is_name(name) {
                return fail(line, format!("`{name}` is not a name a journey can bind"));
            }
        }
        // `config` is the one root every spec has, and is never somebody.
        if *to == "config" {
            return fail(line, "`config` is the spec's, and cannot name somebody handed over");
        }
        // Either would make the line say two things: one name arriving under
        // two, or two names arriving under one, and whichever won the walk
        // would be decided by the order of a list nobody reads that way.
        if renames.iter().any(|rename| rename.from == *from) {
            return fail(line, format!("`{from}` is handed over twice on one line"));
        }
        if renames.iter().any(|rename| rename.to == *to) {
            return fail(line, format!("`{to}` is given twice on one line"));
        }
        renames.push(Rename { from: (*from).to_owned(), to: (*to).to_owned() });
    }
    Ok(renames)
}

/// A word a journey can bind or name: letters, digits and `_`, not starting
/// with a digit.
fn is_name(word: &str) -> bool {
    word.chars().next().is_some_and(|first| first.is_alphabetic() || first == '_')
        && word.chars().all(|it| it.is_alphanumeric() || it == '_')
}

/// The names a walk can read, set aside while a `uses:` line walks its
/// journey in a scope of its own.
struct Scope {
    bound: BTreeMap<String, EntityId>,
    cast: Vec<CastMember>,
    gone: BTreeMap<String, String>,
}

impl Walker<'_> {
    /// Walk a journey this one stands on, and stay in the world it left.
    ///
    /// Its steps are *run* and not reported: a reader looking at this journey
    /// asked about this journey, and pasting another one's steps above it would
    /// bury the one they came for. What comes back instead is the fact that
    /// decides whether any of this means anything — the verdict of the ground
    /// it is standing on.
    ///
    /// `after:` walks it among this journey's own names, so every name it binds
    /// is one this journey has. A `uses:` line walks it among names of its own,
    /// and hands back only the ones it renames — which is what lets one
    /// journey be used twice without the second `user` landing on the first.
    ///
    /// Recursive, because a life is longer than two mornings, and guarded
    /// because a chain that comes back to where it started would otherwise run
    /// until the stack gave out. A cycle is reported and not followed: the
    /// journeys in it are real and their steps are still worth walking, and
    /// only the loop is refused. One guard for both keys, so a circle through
    /// an `after:` and a `uses:` is still a circle.
    pub(crate) fn walk_use(&mut self, used: &Use, everything: &[Journey], chain: &mut Vec<String>) {
        let named = &used.journey;
        // On the line that named it, `after:` as much as `uses:`: a fault in
        // either is the author's to go to, and the line is where it was written.
        // Miswritten, both: a journey nobody wrote and a circle are the
        // journey files', and no spec could make either hold.
        let (about, circle) = match used.renames {
            None => (format!("after {named}"), "continue from each other"),
            Some(_) => (format!("uses {named}"), "stand on each other"),
        };
        let line = used.line;
        // A line of the journey being walked is the checker's to say, and it
        // does — `check` reads no walk — so saying it here as well would be
        // one fault counted twice. Deeper down the line is another journey's,
        // and said here so the journey standing on it is told why.
        let own_line = chain.len() == 1;
        if chain.iter().any(|earlier| earlier == named) {
            chain.push(named.clone());
            if !own_line {
                self.notes.push(crate::Outcome {
                    line,
                    verdict: check::Verdict::Miswritten,
                    about,
                    detail: Some(format!(
                        "these journeys {circle} in a circle: {}",
                        chain.join(" → ")
                    )),
                });
            }
            chain.pop();
            return;
        }
        let Some(earlier) = everything.iter().find(|candidate| candidate.name == *named) else {
            if !own_line {
                self.notes.push(crate::Outcome {
                    line,
                    verdict: check::Verdict::Miswritten,
                    about,
                    detail: Some(format!("no journey called `{named}` was read")),
                });
            }
            return;
        };

        chain.push(named.clone());
        // What it says outside its steps, counted against it below.
        let mark = self.notes.len();
        // A use's file world is its own to list: this journey's ledger is laid
        // out by its own `lay_out`, or there is none.
        let ledger = used.renames.as_ref().map(|_| std::mem::take(&mut self.inherited));
        // Whatever it says it was told is said in its name from here on, so a
        // reader can tell what this journey was told from what it walked in on
        // — through the use that walked it, when a use's journey uses another:
        // `Wrap → Inner (as u)`, rather than a name this journey never wrote.
        let label = match (&used.renames, &self.standing_on) {
            (Some(_), Some(outer)) => format!("{outer} → {}", used.as_said()),
            _ => used.as_said(),
        };
        let mut was = None;
        if used.renames.is_some() {
            was = Some(self.standing_on.replace(label.clone()));
        }
        let (outside, handing) = match &used.renames {
            Some(renames) => {
                let (outside, handing) = self.enter(renames, earlier);
                (Some(outside), handing)
            }
            None => (None, BTreeMap::new()),
        };
        // Its own ground is its own: what this journey stands on is the
        // journey it named, whose verdict already answers for everything below.
        let mine = std::mem::take(&mut self.ground);
        let kept = std::mem::take(&mut self.kept);
        for before in &earlier.uses {
            self.walk_use(before, everything, chain);
        }
        let mut below = std::mem::replace(&mut self.ground, mine);
        chain.pop();

        // `after:` names itself only once its own ground has run, as it always
        // has: a chain's stipulations are the nearest journey's.
        let was = match was {
            Some(was) => was,
            None => self.standing_on.replace(label),
        };
        // Handed in now rather than on the way in: laying out its own ground
        // above would have taken them.
        self.handing = handing;
        let mut own = self.lay_out(earlier);
        // The file's world, when the journey being walked takes the same one,
        // is already in its own ledger, `from the file`: not said twice.
        let top = everything.iter().find(|journey| Some(&journey.name) == chain.first());
        if top.is_some_and(|top| top.inherits.is_some() && top.inherits == earlier.inherits) {
            own.retain(|line| !line.from_the_file);
        }
        let checked = check::check(earlier, everything, self.spec, self.program);
        let steps: Vec<Walked> =
            earlier.steps.iter().map(|step| self.walk_step(step, &checked)).collect();
        self.standing_on = was;
        self.kept = kept;

        let handed = match (&used.renames, outside) {
            (Some(renames), Some(outside)) => self.leave(renames, outside, used.line),
            _ => Vec::new(),
        };
        if let Some(ledger) = ledger {
            self.inherited = ledger;
        }
        // What it said outside its steps counts against it. Once: a journey
        // used twice says the same thing twice, and a report listing it twice
        // says nothing more — and cannot be keyed by what it says.
        let said: Vec<crate::Outcome> = self.notes.split_off(mark);
        let notes: Vec<check::Verdict> = said.iter().map(|note| note.verdict).collect();
        // Only the journey being walked is at the bottom of the chain: what
        // reaches it from here was said on another journey's lines.
        let carried = chain.len() == 1;
        for note in said {
            if used.renames.is_none() || !self.notes.contains(&note) {
                if carried {
                    self.carried.push(note.clone());
                }
                self.notes.push(note);
            }
        }
        let held = steps.iter().filter(|step| step.verdict().holds()).count();
        // A journey whose own ground did not hold did not hold either, however
        // its steps came out — and nor did one whose lines outside its steps
        // were refused: a cast the spec cannot supply, or a `uses:` line handing
        // over a name its journey never binds. Walked alone it would say so;
        // standing under another, that is the only place it can.
        let off_the_steps = crate::run::notes_outside_steps(earlier, &checked);
        // The journey that wrote the lines under it is this one: its notes are
        // the only ones that can say why one of them was refused.
        refused_on(&mut below, &off_the_steps);
        // Its own lines as they are; what was said below it, and on lines of
        // journeys below it, as seen from on top — a journey standing on one
        // written wrong is not itself written wrong. The walk's own notes on
        // its lines (a journey nobody wrote, a circle) are the checker's too,
        // so they reach it through `off_the_steps` whatever is done to `notes`.
        let verdict = crate::run::worst(
            steps
                .iter()
                .map(Walked::verdict)
                .chain(below.iter().map(|ground| crate::run::beneath(ground.verdict)))
                .chain(off_the_steps.iter().map(|note| note.verdict))
                .chain(notes.into_iter().map(crate::run::beneath)),
        );
        self.ground.push(Ground {
            journey: named.clone(),
            title: crate::title::readable(named),
            verdict,
            held,
            of: steps.len(),
            line: used.line,
            kept: used.renames.is_none(),
            handed,
            asked: used
                .renames
                .iter()
                .flatten()
                .map(|rename| Handed { from: rename.from.clone(), to: rename.to.clone() })
                .collect(),
            // Said by whoever walks the journey that wrote the line: only it
            // has that line's notes.
            refused: Vec::new(),
            given: started(&below, own),
            under: below,
        });
    }

    /// Set this journey's names aside for a use, and hand in the ones it
    /// renames to somebody this journey already has.
    ///
    /// Only into its own `cast`: a name it makes in a step, or gets from its
    /// own ground, is made by it whatever is handed in — the checker refuses
    /// that line, and the walk makes its own as the journey says.
    fn enter(
        &mut self,
        renames: &[Rename],
        earlier: &Journey,
    ) -> (Scope, BTreeMap<String, EntityId>) {
        let outside = Scope {
            bound: std::mem::take(&mut self.bound),
            cast: std::mem::take(&mut self.cast),
            gone: std::mem::take(&mut self.gone),
        };
        // Only somebody of the cast member's type: the checker refuses any
        // other, and a copy handed in as a member would have a member's
        // fields written onto it.
        let handing = renames
            .iter()
            .filter_map(|rename| {
                let member = earlier.cast.iter().find(|member| member.name == rename.from)?;
                let id = outside.bound.get(&rename.to)?;
                let instance = self.world.instance(id)?;
                crate::grounds::same_type(&instance.entity, &member.type_expr)
                    .then(|| (rename.from.clone(), id.clone()))
            })
            .collect();
        (outside, handing)
    }

    /// Put this journey's names back, with what the use handed over added
    /// under the names it was handed over as.
    fn leave(&mut self, renames: &[Rename], outside: Scope, line: usize) -> Vec<Handed> {
        let inside_bound = std::mem::replace(&mut self.bound, outside.bound);
        let inside_cast = std::mem::replace(&mut self.cast, outside.cast);
        let inside_gone = std::mem::replace(&mut self.gone, outside.gone);
        let mut handed = Vec::new();
        for rename in renames {
            // Not a name it binds: the checker says so, and there is nothing
            // to hand over.
            let Some(member) = inside_cast.iter().rev().find(|member| member.name == rename.from)
            else {
                continue;
            };
            let id = inside_bound.get(&rename.from);
            handed.push(Handed { from: rename.from.clone(), to: rename.to.clone() });
            // Handed in and back out: already this journey's, under this name.
            if id.is_some() && self.bound.get(&rename.to) == id {
                continue;
            }
            let who = Cast { name: rename.to.clone(), type_expr: member.type_expr.clone(), line };
            self.bind(&who, id.cloned(), Origin::Used);
            // A name that caught nothing is still listed, and says why.
            if let Some(why) = inside_gone.get(&rename.from) {
                self.gone.insert(rename.to.clone(), why.clone());
            }
        }
        handed
    }
}

/// What a ground started from: what the journeys under it started from, each
/// marked with the way it came, and then its own `given` — the order they ran.
fn started(below: &[Ground], own: Vec<Started>) -> Vec<Started> {
    let under = below.iter().flat_map(|ground| {
        // Named as the stipulations name the same use: what the line asked
        // for, which a refused rename does not change.
        let asked: Vec<&str> = ground.asked.iter().map(|asked| asked.to.as_str()).collect();
        let label = if asked.is_empty() {
            ground.journey.clone()
        } else {
            format!("{} (as {})", ground.journey, asked.join(", "))
        };
        ground.given.iter().map(move |line| Started {
            said: line.said.clone(),
            through: Some(match &line.through {
                Some(deeper) => format!("{label} → {deeper}"),
                None => label.clone(),
            }),
            from_the_file: line.from_the_file,
        })
    });
    let mut started: Vec<Started> = Vec::new();
    // Once: a journey used twice under a ground starts from the same line
    // twice, and a file's world is laid out once however many journeys in
    // the chain take it.
    for line in under.chain(own) {
        let again = started.iter().any(|seen| {
            seen.said == line.said
                && seen.from_the_file == line.from_the_file
                && (line.from_the_file || seen.through == line.through)
        });
        if !again {
            started.push(line);
        }
    }
    started
}

/// A refusal of a `uses:` line, on the row of the use it refused.
///
/// From the journey's own notes only: a used journey's lines are in another
/// journey, and maybe another file, where the same number is a different line.
pub(crate) fn refused_on(ground: &mut [Ground], notes: &[crate::Outcome]) {
    for standing in ground {
        standing.refused = notes
            .iter()
            .filter(|note| note.line == standing.line)
            .map(|note| note.detail.clone().unwrap_or_else(|| note.about.clone()))
            .collect();
    }
}
