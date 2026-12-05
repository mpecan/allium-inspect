//! What a journey is, once it has been read.
//!
//! A journey is one or more actors' paths through acts the spec permits, over a
//! world that has been said to exist, asserting both what becomes true and what
//! each person can see. It is deliberately linear: a branch is a second
//! journey, which is what keeps a journey something you can read aloud.
//!
//! Everything here carries the line it was written on. A journey is a demand
//! made of a specification, and the first thing anyone does with the answer is
//! go back to the line that made the demand.

use inspect_sim::Value;

/// The world a file lays out before any journey in it.
///
/// 39 journeys over five modules wrote 166 `given` lines between them, 58 of
/// them distinct — and 125 of the 166 were repeats of seventeen. That is not
/// verbosity. Which fields a rule reads is discoverable only by walking a
/// journey and reading its complaints, so journey 40 rediscovers what journey 4
/// already learned; and nothing notices `ada.status = active` in thirty-eight
/// files and `ada.status = retired` in the thirty-ninth.
///
/// The constraint this must not break is the one everything else rests on:
/// **every stipulation is reported, first and always.** An agent can make any
/// journey pass; it cannot make one pass invisibly. A step holding because of a
/// line in another part of the file *is* passing invisibly — so a journey that
/// takes one of these reports every line it inherited, where each came from,
/// and which of them it went on to change.
///
/// One level, and file-scoped. Inheritance between worlds, or a world reaching
/// across files, and "where did this come from" stops having a short answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Shared {
    pub cast: Vec<Cast>,
    pub given: Vec<Given>,
    pub line: usize,
}

/// One journey, as written.
#[derive(Debug, Clone, PartialEq)]
pub struct Journey {
    pub name: String,
    /// What the journey is for, in the actor's terms. Never load-bearing.
    pub goal: Vec<String>,
    pub cast: Vec<Cast>,
    /// The ways this journey should be shown. Empty means "however it is".
    pub shows: Vec<Axis>,
    pub given: Vec<Given>,
    /// The file's `world`, when this journey takes it.
    ///
    /// A copy rather than a borrow: a journey is walked alone and reported
    /// alone, and the whole point is that its report says what the world was
    /// told without anybody opening another part of the file.
    ///
    /// `None` when the file declares none, and when the journey said `world:
    /// none` — a journey about somebody who has no identity yet cannot start
    /// from a world where they have one, and belongs in the file with the
    /// others about them.
    pub inherits: Option<Shared>,
    /// The journeys this one stands on, in the order they are walked.
    ///
    /// `after: SomebodyArrivesAndReachesAFriend` is the first of them when it
    /// is written, and is the use that keeps every name: see [`Use`] for what
    /// `uses:` adds. What follows is why `after:` exists at all.
    ///
    /// Journeys do not happen in a vacuum. Somebody arrives, and *then* reads
    /// what was sent to them, and *then* takes it back — three journeys about
    /// one afternoon, and the second and third spent their `given` blocks
    /// rebuilding what the first had already established. Written down, the
    /// chain reads as a life rather than as three unrelated mornings.
    ///
    /// The named journey is walked to its end and this one starts in the world
    /// it left. Its own `cast` and `given` go on top of that, and its file's
    /// `world` is **not** laid out again — the journey it follows already
    /// started from one, and a second over the top would make a second `ada`.
    ///
    /// What makes this safe is different in kind from what makes `world` safe.
    /// A world is a list of lines and they are all reported; the end state of
    /// another journey is a world and cannot be. What can be said — and is —
    /// is that the ground under this is itself checked, and what its verdict
    /// was. A journey standing on one that does not hold cannot hold either.
    pub uses: Vec<Use>,
    pub steps: Vec<Step>,
    /// The outcome, in words.
    pub ends: Vec<String>,
    pub line: usize,
}

impl Journey {
    /// The journey this one continues from, when it says `after:`.
    #[must_use]
    pub fn after(&self) -> Option<&Use> {
        self.uses.iter().find(|used| used.renames.is_none())
    }
}

/// `uses: SignsUp with user as ines`: another journey, walked as setup, and
/// which of its names this one takes over.
///
/// `after:` makes a prefix: it runs once, and its people keep the names it gave
/// them. A journey about Ines lending Omar a book needs two people who each
/// signed up, and `after:` can say one of them. A use can be written as often
/// as it is needed, each time under new names, so the setup is a line per
/// person rather than a copy of the sign-up.
///
/// The names it does not hand over still exist as instances in the world, and
/// nothing here can name them — so a second use of the same journey makes its
/// own, and the two cannot collide. A name it hands over that this journey has
/// already bound is handed *in*: the used journey's cast member of that name
/// is that instance, and is not made again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub journey: String,
    /// What the used journey's names are called here, in the order written.
    /// `None` for `after:`, which keeps every name as it is.
    pub renames: Option<Vec<Rename>>,
    pub line: usize,
}

/// `user as ines`: the used journey's `user`, called `ines` here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rename {
    pub from: String,
    pub to: String,
}

impl Use {
    /// How a report names it: `SignsUp (as ines)`, or just `SignsUp`.
    #[must_use]
    pub fn as_said(&self) -> String {
        let named: Vec<&str> =
            self.renames.iter().flatten().map(|rename| rename.to.as_str()).collect();
        if named.is_empty() {
            self.journey.clone()
        } else {
            format!("{} (as {})", self.journey, named.join(", "))
        }
    }
}

/// One way this journey should be shown, and the answers it expects.
///
/// `theme: dark, light` — a question a picture can answer, and the answers
/// worth having. Declaring them turns evidence from something a harness
/// happens to produce into something the journey *asks for*: the panel offers
/// the control before any picture exists, and a tag outside the declaration is
/// reported rather than quietly becoming a second axis nobody meant.
///
/// A journey that declares nothing constrains nothing, and its axes are read
/// off whatever the pictures carry. Declaring one is opting in to being told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Axis {
    pub key: String,
    pub values: Vec<String>,
    pub line: usize,
}

/// One party to a journey, or something a step caught.
///
/// Instances rather than roles: two people of the same kind, with different
/// preconditions, is the ordinary case rather than the interesting one.
#[derive(Debug, Clone, PartialEq)]
pub struct Cast {
    pub name: String,
    /// The construct as written, which may be qualified: `identity/Identity`.
    pub type_expr: String,
    pub line: usize,
}

/// `where audience(issue) = {}`: a stipulated call about what an act makes.
///
/// Always a call, and always naming the caught instance among its arguments —
/// anything else could have been said with `stipulate` before the act, and
/// is refused rather than read as that.
#[derive(Debug, Clone, PartialEq)]
pub struct Where {
    pub call: String,
    pub arguments: Vec<Term>,
    pub value: Term,
}

impl Where {
    /// The call as the journey wrote it: `audience(issue)`.
    #[must_use]
    pub fn as_written(&self) -> String {
        let inside: Vec<String> = self.arguments.iter().map(Term::as_written).collect();
        format!("{}({})", self.call, inside.join(", "))
    }
}

/// `creating comment: pulls/Comment where mentions(comment) = {}`: one name
/// an act catches, and what calls answer for the instance it names.
///
/// An act may make more than one thing, so it may carry more than one of
/// these, one per `creating` line (issue #31). Each `where` belongs to the
/// line it is written under, and names that line's instance.
#[derive(Debug, Clone, PartialEq)]
pub struct Caught {
    pub cast: Cast,
    /// What a call the spec never defines answers for this instance.
    ///
    /// A `stipulate` cannot say it. Before the act the instance does not
    /// exist to be named, and after it the reaction that asked has already
    /// run and been left undecided. These are in force once the engine turn
    /// that made the instance is over: for what that creation sets off, and
    /// not for the rule that made it.
    pub answering: Vec<Where>,
}

/// The world before anything happens.
#[derive(Debug, Clone, PartialEq)]
pub enum Given {
    /// `note: messaging/Message { author: ada, body: "…" }`
    Instance { name: String, type_expr: String, fields: Vec<(String, Term)>, line: usize },
    /// `ada.status = active`
    Assign { path: Path, value: Term, line: usize },
    /// `allowed(b) = true`: what a call the specification never defines
    /// answers, from the start.
    ///
    /// The same answer a `stipulate` gives inside a step, said once for the
    /// whole journey — or, in a file's `world`, for every journey that takes
    /// it. A black box for policy is asked by every rule it guards, and
    /// repeating the answer in the first step of every journey that reaches
    /// one is the duplication `world` exists to remove.
    Answer { answer: Where, line: usize },
}

impl Given {
    #[must_use]
    pub fn line(&self) -> usize {
        match self {
            Given::Instance { line, .. }
            | Given::Assign { line, .. }
            | Given::Answer { line, .. } => *line,
        }
    }
}

/// One numbered step, and the clauses under it.
///
/// The number is required and never renumbered. `friend-mesh` refers to journey
/// steps by number from other documents, and a number that moves when somebody
/// inserts a step is a citation that quietly starts pointing elsewhere.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub number: u32,
    /// The step as a sentence in a person's terms.
    pub title: String,
    pub clauses: Vec<Clause>,
    pub line: usize,
}

/// One line under a step.
#[derive(Debug, Clone, PartialEq)]
pub enum Clause {
    /// `ada does MemberBorrows(ada, copy) on MemberShelf creating loan: Loan`
    Does {
        actor: String,
        trigger: String,
        arguments: Vec<Term>,
        surface: String,
        /// What the step caught, named by the writer rather than numbered:
        /// one per `creating` line, in the order they are written. Lines of
        /// one kind catch instances of it in the order they were made.
        creating: Vec<Caught>,
        /// `bruno cannot do MemberAsksToChat(…) on GroupMembers`.
        ///
        /// The journey asserting a refusal it *wants*. Without it a blocked
        /// act reads as `refused`, which is the correct verdict and the same
        /// shape as a step that is simply wrong — so a reader scanning a
        /// report cannot tell "this was meant to be refused" from "this is a
        /// defect", and the step where a block works looks like the step where
        /// it broke.
        ///
        /// `then <Rule> does not fire` is close and does not do it: it sits
        /// under a `does` that has already been marked refused, so the step's
        /// own verdict still reads as failure.
        negated: bool,
        line: usize,
    },
    /// `after 21.days`
    After { duration: Value, text: String, line: usize },
    /// `then loan.status = returned`
    Then { assertion: Assertion, line: usize },
    /// `ada sees loan.status on MemberShelf`, or `cannot see`.
    ///
    /// A call as well as a path, because a surface may expose one:
    /// `exposes: announces_reads(owner)` shows a person whether they announce
    /// reads, and there is no field to name for it.
    Sees {
        actor: String,
        subject: Subject,
        surface: String,
        /// Which instances of the surface's contexts they are looking at:
        /// `bruno sees proposal.decision on GroupMembers in room`, or
        /// `in ada, hold` for a surface with two.
        ///
        /// A surface scoped to a `Group` shows one group's business, and a
        /// person is usually in several. Without this the only instance the
        /// tool could resolve was the actor themselves, which is right for
        /// `context identity: Identity` and impossible for anything else — so
        /// every scoped surface came back undecided, and a `cannot see` about
        /// one came back undecided too. The remedy has to be something the
        /// *journey* says, because which room somebody has open is a fact
        /// about them and not about the specification.
        ///
        /// Several, because a surface may declare several contexts, and
        /// naming one used to be all a line could do — so a surface scoped to
        /// an identity *and* a link could never have both bound. Each name
        /// goes to the context whose type it is; a context none of them fits
        /// is bound from the actor when the actor is one.
        contexts: Vec<String>,
        negated: bool,
        line: usize,
    },
    /// `stipulate ada.is_at_limit = false`, or `stipulate may_invite(g, a) = true`
    Stipulate { subject: Subject, value: Term, line: usize },
}

impl Clause {
    #[must_use]
    pub fn line(&self) -> usize {
        match self {
            Clause::Does { line, .. }
            | Clause::After { line, .. }
            | Clause::Then { line, .. }
            | Clause::Sees { line, .. }
            | Clause::Stipulate { line, .. } => *line,
        }
    }
}

/// What must be true after the step above it.
///
/// Deliberately small. Anything an assertion cannot say is something the *spec*
/// should be saying — as an invariant, which is checked on every step anyway —
/// and a second, larger grammar for Allium expressions in this repository would
/// be a second implementation of the language that could disagree with the
/// first.
#[derive(Debug, Clone, PartialEq)]
pub enum Assertion {
    /// `loan.status = open`, `intent.targets.count > 0`
    Compare { left: Path, operator: Comparison, right: Term },
    /// `bruno_phone in entry.awaiting`
    Within { needle: Term, haystack: Path },
    /// `BorrowCopy fires`, `BorrowCopy does not fire`
    Fires { rule: String, negated: bool },
    /// `loan exists`, `loan does not exist`
    Exists { path: Path, negated: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

impl Comparison {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Comparison::Equal => "=",
            Comparison::NotEqual => "!=",
            Comparison::Less => "<",
            Comparison::LessOrEqual => "<=",
            Comparison::Greater => ">",
            Comparison::GreaterOrEqual => ">=",
        }
    }
}

/// What a `stipulate` or a `sees` line is about.
///
/// A path writes into the world. A **call** cannot: `may_invite(group, issuer)`
/// is a function the specification names and never defines, deliberately —
/// the policy has not been decided — so there is nothing to write to and
/// nothing this simulator could ever work out. It stays undecided forever, and
/// forever is what `stipulate` is for.
#[derive(Debug, Clone, PartialEq)]
pub enum Subject {
    /// `ada.is_at_limit = false`
    Path(Path),
    /// `may_invite(chat, ines) = true`
    Call { name: String, arguments: Vec<Term> },
}

impl Subject {
    #[must_use]
    pub fn as_written(&self) -> String {
        match self {
            Subject::Path(path) => path.as_written(),
            Subject::Call { name, arguments } => {
                let inside: Vec<String> = arguments.iter().map(Term::as_written).collect();
                format!("{name}({})", inside.join(", "))
            }
        }
    }
}

/// A name and the fields walked from it: `loan.copy.status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Path {
    /// A cast name, a `given` instance, something a step caught, or `config`.
    pub root: String,
    pub segments: Vec<String>,
}

impl Path {
    #[must_use]
    pub fn as_written(&self) -> String {
        if self.segments.is_empty() {
            return self.root.clone();
        }
        format!("{}.{}", self.root, self.segments.join("."))
    }
}

/// A value, or somewhere to read one from.
#[derive(Debug, Clone, PartialEq)]
pub enum Term {
    Literal(Value),
    Path(Path),
    /// `{note, other}` — a set of things already named.
    Set(Vec<Term>),
    /// `now`, `now + 1.day`, `now - 2.hours`.
    ///
    /// The only way a journey can name a *moment*. Every other literal form is
    /// absolute, and a timestamp written absolutely is unreadable and wrong the
    /// day after it is written: what a journey means is "this expires an hour
    /// from where the clock is", not "this expires at 2038-01-19T03:14:07Z".
    ///
    /// It is also the form the specifications need. A rule guarded by
    /// `requires: invitation.expires_at > now` cannot be reached from a world
    /// where `expires_at` holds an integer — the comparison is between an
    /// integer and a timestamp and is refused, correctly — so before this
    /// existed, every rule with a deadline in it was unreachable in a walk.
    Clock {
        /// How far either side of the world's clock, months and fixed time:
        /// `now - 1.month` is a month back on the calendar. Zero for bare `now`.
        offset: inspect_sim::Duration,
        /// As the author wrote it, for the report.
        written: String,
    },
}

impl Term {
    #[must_use]
    pub fn as_written(&self) -> String {
        match self {
            Term::Literal(value) => value.render(),
            Term::Path(path) => path.as_written(),
            Term::Set(items) => {
                let inside: Vec<String> = items.iter().map(Term::as_written).collect();
                format!("{{{}}}", inside.join(", "))
            }
            Term::Clock { written, .. } => written.clone(),
        }
    }

    /// Whether `name` is read anywhere in this term: `issue`, `issue.repo`,
    /// or a member of `{issue, other}`.
    #[must_use]
    pub fn mentions(&self, name: &str) -> bool {
        match self {
            Term::Path(path) => path.root == name,
            Term::Set(items) => items.iter().any(|item| item.mentions(name)),
            Term::Literal(_) | Term::Clock { .. } => false,
        }
    }
}
