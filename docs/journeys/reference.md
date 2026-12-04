# Writing a journey

The design and the reasoning behind it are in [`README.md`](README.md). This is
the reference: everything a `.journey` file can contain, with an example of each
that runs.

Every example here is checked against the fixture spec set in
`crates/inspect-model/tests/fixtures/specs/`, so you can copy any of them and
run it:

```sh
allium-journey walk crates/inspect-model/tests/fixtures/specs/ your.journey --text
```

## The shape of a file

A file holds one or more journeys. Nothing outside a `journey` block is read.

```
-- Comments start with two dashes and run to the end of the line.

journey ACopyGoesOut {
    goal: What this is for, in the actor's terms. Prose. Never load-bearing —
          nothing checks it, and it can run across as many lines as you like.

    cast:
        ada:  Member
        copy: catalogue/Copy

    given:
        ada.is_at_limit = false
        copy.status = available

    1. they borrow it
        ada does MemberBorrows(ada, copy) on MemberShelf
        then copy.status = on_loan

    ends: What is true afterwards, in words. Prose, like `goal`.
}
```

Blocks may be left out. A journey with no `cast` and no `given` starts from a
world seeded with the spec's own configuration defaults and nothing else. A
journey can change a default — see [configuration](#configuration--running-with-a-switch-turned-on).

**Indentation is meaningful in exactly one way**: a line indented *deeper* than
the clause above it continues that clause. That is how a long act wraps.

```
    1. they borrow it
        ada does MemberBorrows(ada, copy) on MemberShelf
            creating loan: Loan
```

`goal:` and `ends:` wrap the same way, onto any word — including `then`,
`after` and `stipulate`, which open clauses. A line starting with one of those
is still refused when it is level with its `goal:` or `ends:`, or when it reads
as a whole clause (`then loan.status = open`): that is a clause written before
any step, and absorbing it into the prose would run the journey with one
assertion fewer than somebody wrote. The error says which: a line that reads as
a clause, move it under a step; otherwise, level with the key, indent it under
the prose if it continues it.

"Reads as a clause" is wider than it looks, because the clause grammar is
forgiving. `then the bell fires` reads as an assertion about a rule named
`the bell`, `then hands it in person` as a test that `hands it` is in
`person`, and `then a < b, roughly` as a comparison. Prose like that is
refused at any depth, and indenting it will not help: reword the line so it
does not open with `then`, `after` or `stipulate`. The error says so.

`goal:` alone on its line, with the prose beneath it, wraps the same way: the
prose lines are deeper than the key, so a line in them starting with `then`
is prose unless it reads as a clause.

One trade-off follows from that. A line deeper than the key that starts with a
clause word but does *not* read as a clause — `then loan.status open`, missing
its `=` — is taken as prose. A hanging indent and a stray clause look the same
on the page, so a clause with a typo, written before any step, is not caught
here. Write clauses under a step.

## `cast` — who is in it

```
cast:
    ada:  Member
    bob:  Member
    copy: catalogue/Copy
```

`name: Type`. The type is written as the spec writes it, so a cross-module
reference keeps its module: `catalogue/Copy`.

Each line makes **an instance**, not a role. `ada` and `bob` above are two
different members — which is the point, because "two people of the same kind
with different preconditions" is the ordinary case rather than the interesting
one.

The names are what every clause below refers to.

**A type may be an actor.** `ines: Reader` makes somebody who *is* a `Reader`,
by the journey's say-so, and every surface facing a `Reader` faces them — the
actor's `identified_by` condition is not asked of them, because the cast line is
where the claim is made and where a reader looks for it. Cast them as the entity
instead — `ines: Person` with `ines.role = reader` in `given` — and the
condition is asked, which is what to do when whether they are one is the point.
See [the surface has to face whoever acts](#does--somebody-acts).

**A type the spec does not declare is miswritten**, not unspecified: `ada:
Archivist` against a spec with no `Archivist` is `` no entity or actor called
`Archivist` ``, marked as the journey's to fix. A cast *presumes* a kind of thing
the spec has, where a step *demands* what it does — and nobody can be cast as a
kind the walk cannot make, so every step that names them reads against nobody.
The same for an instance `given` makes. An act that catches one — `creating
renewal: Renewal` — is still **unspecified**: that is the step demanding the
spec have it. See [what comes back](#what-comes-back).

## `shows` — how it should be demonstrated

Optional, and only worth writing when a journey is photographed more than one
way. Each line is a question a picture can answer and the answers worth having.

```
shows:
    theme: dark, light
```

The Journeys view grows one dropdown per key, offering it **before any picture
exists** and marking the values nothing has answered *none yet*: a declaration
is a demand written before the thing it asks for, the same as a step. A tag
outside the declaration is reported — which is the typo it exists to catch.

An axis needs at least two values (a control offering one does nothing) and may
not list the same value twice. Declaring nothing constrains nothing.

See [`evidence.md`](evidence.md) for the whole chain.

## `given` — what is already true

Three forms.

**An assignment** sets a field on something already cast:

```
given:
    ada.name = "Ada"
    ada.is_at_limit = false
    copy.status = available
```

**An instance** creates something and describes it in one line:

```
given:
    res: Reservation { member: ada, status: waiting }
```

**An answer** says what a call the specification never defines comes back as,
from the start — the same answer a [`stipulate`](#stipulate--say-it-rather-than-show-it)
gives mid-journey, matched the same way:

```
given:
    may_reserve(ada, book) = true
```

All three are *told*, not shown — nothing ran to make them true. That is the point of
`given`: it is the starting position, and the journey is what happens next.

An answer is listed with the journey's stipulations, because a field set in
`given` is a position the spec describes and a black box answered is a policy
it does not: `stipulated  may_reserve(ada, book) = true`. `stipulate` may
lead a `given` line, as it leads one in a step, and changes nothing about what
the line says. Answers are put in force after every field in the block is
written, so `allowed(note.author)` reads the author whichever line set it. An
argument that still has no value — `allowed(ada.team)` with no `team` set — or
an answer that has none — `allowed(ada) = ada.team` — is **undecided**, says
which term, and is not listed, in `given` or in a file's `world`, in a step's
`stipulate` or in a `where` under `creating`: no call could ever be answered by
it, and a ledger line for it would be a receipt for nothing.
A later answer about the same call with the same arguments replaces an earlier
one, so a `stipulate` in a step changes what `given` said rather than standing
beside it, and of two such lines in one `given` only the later is listed.

The line is listed as written — `may_reserve(ada, book) = true`, not the ids
those names resolved to — the way a `world` lists its lines, and so is an answer
to a call wherever it is said: in a step's `stipulate` or a `where`, `audience(issue)
= {repo}` and not `{Repo#1}`. A `stipulate` in a step that sets a *field* lists
the value it resolved to, because there the clock and the world have moved since
the journey began.

Values may be a number (`5`, `2_000_000`), a duration (`21.days`, `13.months`,
`1.year`), a string
(`"Ada"`), `true`, `false`, `null`, a set (`{a, b}`), a name the journey cast, or
a bare word, which is read as a state the spec declares — and is checked
against the spec before anything runs, see [a word the spec does not
declare](#a-word-the-spec-does-not-declare).

A set is written on one line, and may be empty:

```
given:
    repo.tags = {"a", "b"}
    repo.owners = {ada, bob}
    repo.labels = {}
```

What tells an assignment from an instance is an `=` before the first brace, not the brace:
`note: Message { body: "a = b" }` is still an instance.

### A word the spec does not declare

Nothing in the grammar tells a state apart from somebody the journey cast:
`copy.status = available` and `loan.member = ada` are the same shape. The walk
decides — a name the journey bound is what it is bound to, and any other word
is the state it spells. So before anything runs, every such word is checked
against the states the spec declares, the way the simulator checks a word one
of the spec's own rules hands on:

- **Written into a field the checker can name** — in `given`, in an inline
  instance, in `stipulate <path> = …`, or on the right of a `then` comparison —
  the word must be one of *that field's* states: its inline `open | returned`,
  or the values of the enumeration it is typed by. The field is followed hop
  by hop from the type the journey cast the name as, as long as each hop is an
  entity or value type the spec declares. The enumeration's name is read in
  the module that declares the field: two modules may each have an `enum
  Status`, and an issue's `status` takes its own module's values, not the first
  `Status` in the set. Where a name could mean either and nothing says which,
  the field's states count as unknown, and the next rule applies.
- **Anywhere else** — a field typed by an entity, a `String`, a collection, a
  path the checker cannot follow — any state the spec declares anywhere will
  do, because nothing says which one is meant.

A word that fails is **unspecified**, names the field and the states it does
declare, and suggests the nearest one when it is a slip away:

```text
`availble` is no state of `Copy.status`, which declares available, on_loan, lost — did you mean `available`?
`bob` is nobody in this journey and no state the spec declares
```

On a `then` or `stipulate` line nothing is compared or written, as with any
unspecified line. In `given`, the field is **left unset** rather than holding
the word, so a rule that reads it is undecided and names the field, instead of
refused on the strength of a state the spec has never heard of. A set with one
such word in it, `hold.reviewers = {ada, bbo}`, is left unset whole: each bad
member is reported, and laying out the rest would let `then ada in
hold.reviewers` hold beside a line saying the set is wrong. Wherever the walk
leaves a `given` unwritten the line carries a note saying why, so nothing is
dropped without a word. The names a
`given` block makes are known on every line of it, in any order: `copy: spare`
may come before `spare: catalogue/Copy { … }`. A word that is
a state — of another field — is still reported where the field is known:
`then loan.status = available` can never hold when `available` is a copy's.
A path through another entity is followed the same way, each hop in the module
of the entity declaring the field: `bo.item.stage` on a `queue/Issue` with
`item: Item` is the queue's `Item`, even when another module declares one too.

The file's `world` is laid out before the journey's own cast, so a world line
can name only the world's own cast and instances, and the journeys this one
continues from. A world line naming somebody only the journey casts is
**miswritten** — `` `ada` is cast by this journey, and the file's world is
laid out before the journey's cast `` — and left unset: the order is the
file's, and no spec could change it.

**An act's arguments** have no field to check against: a trigger's parameters
carry no types. A word nobody cast and nothing declares there is reported as
**unspecified** when a rule on that trigger compares the parameter against
states (it can never match), and as a **remark** otherwise — worth a look, as
it is usually somebody missing from the cast, and walked, since no rule has to
match it. A remark is an *aside*: shown under the step by `check`, by the
walk and in the browser alike, and no part of the step's verdict, which reads
`holds` when everything the step asserts held.

Left alone: a stipulated *call*'s arguments and answer — `stipulate can(r,
code) = true` matches the words the spec writes in that call, which no
enumeration need declare — anything under `config`, which the walk checks
against the parameter's declared type, and a capitalised word, which is a
collection (`Loans` is every loan — see [`then`](#then--assert-something)).

### Configuration — running with a switch turned on

A walk starts from the spec's `config` defaults. Much of a real system is off
until somebody turns it on, so a journey can set a parameter wherever it can set
a field — in `given`, in a file's `world`, and in a `stipulate`:

```
given:
    config.loan_limit = 1
    lending/config.loan_period = 7.days
```

`config.<name>` is the parameter whichever module declares it. When two modules
each declare one by that name, the bare form is refused rather than guessed
between, and the module goes in front the way it does on a type:
`lending/config.loan_limit`. A parameter with no default can be set the same
way, and until it is, a rule that reads it is undecided and names it.

**Which defaults are in force.** A default is read from the text the spec wrote,
and these are read:

- a literal — `5`, `1.5`, `21.days`, `"draft"`, `true`, `null`;
- a value of the enumeration the parameter's type names — `favourite: App = c`;
- a set or list of either — `apps: Set<App> = {a, b}`, `labels: Set<String> =
  {"alpha", "beta"}`, `sizes: List<Integer> = [3, 1]`, and `{}`.

A collection's members are separated as `allium parse` separates them: by a
comma, a line break or a space, with a `--` note running to the end of its line
and a comma allowed after the last member. So the shape a long default takes
is read:

```allium
config {
    units: Set<Unit> = {
        code, -- the repository's files
        issues
        pulls, -- and a comma after the last
    }
}
```

A set holds each member once, as the language says: `{a, b, a}` is `{a, b}`,
in a default, in a rule and in a journey alike, so a `requires: config.apps =
{a, b, a}` written the way the default was holds against it.

So a journey does not restate a collection default to get past it; `then
config.apps = {a, b}` holds from the start, and a rule iterating `config.apps`
makes one of whatever it makes per member. The undecided reason a `then`
gives about a parameter is the same one the rule reading it gives, whether the
line compares it or asks what is `in` it.

A default that is an expression — `other + 1`, `core/config.base`, or a bare word
that names another parameter, as `{a, favourite}` does — is not evaluated, and
neither is a set with even one member like that: the set without it would be a
smaller set read back as known. The parameter is left unset, so it is
undecided, and the walk says which one:

```text
A Default Built From Another  —  0 of 2 steps hold
   1. choose                                           undecided
        bx does Choose(bx) on Panel
          nothing of kind `Thing` was created for `t` — `Choose` fired, but part of what it ensures was not applied: `for x in config.chosen`: `config.chosen` was never settled, so the clauses inside it were not applied
        then t.app = a
          t.app is unknown
   2. read it back                                     undecided
        then config.chosen = {a, c}
          config.chosen is unknown — `config.chosen` has no value: the spec gives it no default this simulator can read, and nothing set it
```

A bare word is a value only when the parameter's type is an enumeration that
declares it and no parameter of the same block has that name; otherwise it is
left unset rather than picked. Setting the parameter in `given` works for every
one of these, as it always has.

**It is reported as a stipulation**, unlike a field set in `given`. A field is
the starting position; a parameter is a world the spec's own defaults say is not
the one it describes, and a step holding on the strength of that is a step
holding invisibly unless the report says so:

```text
Config In Given  —  1 of 1 steps hold
    stipulated  config.lfs_enabled = true
   1. use LFS on an instance that enabled it           holds
```

A line in the file's `world` is listed once, as `from the file` — under a
journey that continues from another as well, since the line is still the
file's. One a journey this one continues from set in its own `given` is listed
`through` it. The line is listed as the author wrote it — `config.lfs_enabled =
r.lfs_used`, not the `unknown` that evaluated to. A world line and a journey
line about the same parameter are an override however each spells it:
`switches/config.lfs_enabled` overrides `config.lfs_enabled`.

What is written is checked against what the spec declares, and nothing is
written when it does not fit:

- a name no `config` block declares is **unspecified** — the spec has not got
  that switch — and the default stays in force;
- a value that is not of the parameter's declared type (`config.loan_limit =
  true`) is **undecided**, naming the type. `Boolean`, `Integer`, `Decimal`,
  `String`, `Duration` and `Timestamp` are checked; any other type is taken as
  written.

`then config.loan_limit = 1` reads a parameter back, resolved the way a write
is: a name no block declares reads **unspecified**, and a bare name two modules
declare reads **undecided**, each with the reason a write of it would give.

Parameter names are checked by `walk`, which has the spec's `config` blocks to
check them against, and not by `check`: a `given` naming a switch the spec does
not have passes the static half and is reported when the journey is walked.

## `world` — what a whole file starts from

Thirty-nine journeys in one set wrote 166 `given` lines between them, 58 of them
distinct — and 125 of the 166 were repeats of seventeen. A file can say those
once, above the journeys that take them:

```
world {
    cast:
        ada:  Member
        copy: catalogue/Copy
    given:
        copy.status = available
}
```

Every journey below it starts there — answers to black boxes included, which is
usually the reason to write one: a permission predicate asked by every rule it
guards is said once, here, rather than stipulated in the first step of every
journey that reaches one. `cast:` and `given:` and nothing else — a
world says who is there and how things stand; a step is something somebody
*does*, and a world that could act would be a journey nobody named.

**A journey can decline it**, which the design needs: one about somebody who has
no identity yet cannot start from a world where they have one, and belongs in the
file with the others about them.

```
journey AMemberHasNoCopyYet {
    world: none

    cast:
        ada:  Member
        copy: catalogue/Copy

    1. they borrow a copy nobody has described
        ada does MemberBorrows(ada, copy) on MemberShelf
}
```

**A journey can override a line**, and is reported doing it. Eight journeys
wanting the same two-member membership and one wanting it `departed` is the
ordinary case; forbidding the override splits the file, and allowing it silently
is the thing that must not happen. The journey's own `cast` and `given` are laid
down after the world's, so a line about the same thing wins.

One world per file, declared before the journeys that take it, and no
inheritance across files. A world reaching in from somewhere else, or a world
built on another world, and *where did this come from* stops having a short
answer.

### What it costs, and why the report grows

This is the one feature that can break the rule everything else here rests on:

> Every stipulation is reported, first and always. An agent can make any journey
> pass; it cannot make one pass invisibly.

A step holding because of a line in another part of the file **is** passing
invisibly. So a journey that inherits a world reports every line it inherited,
where each was written, and which of them it went on to change — above its own
stipulations, because the world was there first. An answer the world gives is
listed here, `from the file  can(r, code) = true`, and a journey writing an
answer about the same call with the same arguments overrides it. *The same
arguments* means the same values once the world is laid out, not the same
words: a world answering `can(r, r.level)` with `level` at 1 and a journey that
sets `level` to 2 and answers `can(r, r.level)` again have answered two
different calls, and the world's line is not marked:

```text
TheCopyIsAlreadyGone  —  1 of 1 steps hold
    from the file  ada: Member
    from the file  copy: catalogue/Copy
    from the file  overridden copy.status = available
   1. they cannot borrow it                            holds
```

A journey that inherits nothing reports nothing here — printing its own `given`
block back at it would say nothing at all.

## `after` — the journey this one continues from

Journeys do not happen in a vacuum. Somebody arrives, and *then* reads what was
sent to them, and *then* takes it back — three journeys about one afternoon, and
the second and third spend their `given` blocks rebuilding what the first
already established.

```
journey SomeoneBorrowsACopy {
    cast:
        ada:  Member
        copy: catalogue/Copy
    given:
        copy.status = available

    1. they borrow it
        ada does MemberBorrows(ada, copy) on MemberShelf creating loan: Loan
}

journey AndBringsItBack {
    after: SomeoneBorrowsACopy

    1. they bring it back, without saying again that they had it
        ada does MemberReturns(loan) on MemberShelf
        then loan.status = returned
}
```

The named journey is walked to its end and this one starts in the world it
left — its cast, its instances, everything a step of it caught. This journey's
own `cast` and `given` go on top. Its file's `world` is **not** laid out again
when a journey earlier in the chain already started from it: a second over the
top would make a second `ada`, and put back every field and switch the earlier
journey changed. Its lines are still listed `from the file`.

Chains carry as far as they are written, and across files: a name is unique
across the whole set, and a life does not stop at a file boundary. Written down,
the chain reads as a life rather than as three unrelated mornings.

A journey that continues from one that does not exist is told so. So is a circle
of them — reported and not followed, because the journeys in it are real and
their steps are still worth walking; only the loop is refused. Both are
**miswritten**: the journey file's to fix, and nothing the spec could gain.

`after:` is also a clause — `after 1.hour` — and the two are told apart the way
every block key is: a colon, and a place above the steps rather than under one.

### What makes it safe

Different in kind from what makes `world` safe. A world is a list of lines and
every one of them is reported; the end state of another journey **is a world**
and cannot be listed. What can be said, and is, is that the ground under this is
itself checked, and what its verdict was:

```text
And Brings It Back  —  1 of 1 steps hold
    after  SomeoneBorrowsACopy  —  1 of 1 steps held
          given  copy.status = available
   1. they bring it back, without saying again that they had it   holds
```

Under it, what that journey's `given` set: a ground that holds only because of
the position it was handed reads exactly like one the spec supports, unless the
position is said beside it. Each field and instance it wrote is listed as
written — a parameter or an answer is a stipulation and is listed with those
instead, below — and so is what the `given` of each journey *it* stands on
set, marked `through` the way it came. A line that wrote nothing is left out,
and an instance is listed with only the fields written into it: a field the
walk refused is not a value it started with.

A used journey that takes its file's `world`, standing under a journey that
does not take the same one, started from that world too, and nothing else
would say so — this journey's own ledger lists only its own file's lines. Those
lines are listed as well, marked `from the file`. Under a journey that takes
the same world they are already in its ledger, and are not said twice.

In the JSON — `allium-journey walk`'s findings and `allium-inspect --check
--json` alike — these are `given` on the `after` entry, and on each entry under
`uses`, each with `said`, `through` and — when it came from a file's world —
`from_the_file: true`; in the browser, a quiet *started from N given values*
under each row of *Stands on*, opened on asking, and the sentence above the
rows says the specification supports where this journey begins only from those
values.

A journey it stands on that stands on others carries a second fold under its
row: *stands on N more*, how many of them do not hold, and how many are
written wrong — apart, as the sentence above the rows keeps them apart. The
verdict already carries up the chain, and this says where: opened, it lists
what that journey stood on, and what those stood on, every level down, each
indented under the one that named it with its own mark, name, steps held and
any refusal of the line that named it.

Each is how that journey came out **here**: walked in the world the uses
before it left, on this journey's clock — `under` on each ground of the walk
the browser reads (`allium-journey walk`'s JSON does not carry it). That is
not always how it comes out walked alone. A journey that holds on its own can
fail under another that set the loan limit to nothing first, and its own page
will show it holding; the fold shows it failing, because that is what this
journey stood on.

A journey reached a second way and come out exactly the same is listed as
*listed above* and not unfolded again; one that came out differently is
unfolded, because the difference is the news. Each is counted once. A circle
is refused rather than walked, so nothing is folded under it: the row is
written wrong, and the note saying which journeys go round is in the journey's
notes.

And when it did not hold, the line says so and **the journey standing on it
cannot come out better than it**:

```text
What Stands On It  —  1 of 1 steps hold
    after  TheGroundGivesWay  —  0 of 1 steps held, so this begins somewhere the spec does not fully support
```

A ground that is **miswritten** says that instead — `, and it is written wrong
— fix its journey file first` — because it is not yet anything about the spec.
The journey standing on it comes out **undecided**, not miswritten: it has no
line of its own to fix, and whether the spec supports it is not known until the
journey below is fixed. It does not hold, and it is not an error of its own —
the journey written wrong is, under its own name, and fails the run.

One floor further up the same holds, and is said the same way: a ground that is
undecided only because a journey somewhere under it is written wrong says `,
and a journey below it is written wrong — fix that one first`, not that this
begins somewhere the spec does not support, and the fold under it does not
count it among those that do not hold. The note saying what is wrong is that
journey's, on its lines: it is printed under that journey's own header, and in
the JSON it is listed among this journey's `notes` marked `carried: true`, as
seen from on top (undecided) and with no `line`, because the line is in
another journey's file.

Every step above was answered in a world that journey built, so a green report
over a broken foundation is the same invisible pass everything else here
refuses — with more distance between the two halves of it than usual.

A chain also carries its **stipulations** forward, each marked with whose it
was. An agent that could make this journey pass by stipulating in the one before
it would have found the loophole that rule exists to close.

## `uses` — another journey, as setup

`after:` makes setup a prefix: it runs once, and its people keep the names it
gave them. A journey about Ines lending Omar a book needs two people who each
joined, and `after:` can say one of them. `uses:` can be written as often as it
is needed, and each line says which of the used journey's names this one takes
over, and as what:

```
journey SomeoneJoins {
    cast:
        user: Member
    given:
        user.name = "someone"

    1. they are on the books with nothing out
        then user.open_loan_count = 0
}

journey ACopyIsShelved {
    cast:
        copy: catalogue/Copy
    given:
        copy.status = available

    1. it is on the shelf
        then copy.status = available
}

journey InesLendsOmarABook {
    uses: SomeoneJoins with user as ines
    uses: SomeoneJoins with user as omar
    uses: ACopyIsShelved with copy as book

    1. ines borrows the book
        ines does MemberBorrows(ines, book) on MemberShelf creating loan: Loan
        then loan.member = ines
}
```

Each line walks the named journey to its end, in the world the line before it
left, in the order they are written — then this journey's own `cast` and
`given`, then its steps. `with a as b` gives the used journey's `a` to this one
as `b`; several are separated by commas. A use with no `with` adds what it did to
the world and lends this journey no names.

The rules, each chosen so that nothing a use does is invisible:

- **Names are private unless taken.** Whatever a use binds and does not hand
  over still exists in the world, and no line here can name it — so a second use
  of the same journey makes its own `user`, and the two cannot collide. A line
  that reads one is told which use kept it, and how to hand it over; one that
  reads a name a use handed over under another is told the name to read
  instead; and one that reads a name a refused hand-over was to bind is pointed
  at the line that was refused.
- **A name taken twice is refused.** A use handing over a name this journey also
  casts, or its file's world names, or one another use already made, would leave
  the name meaning whichever ran last.
- **Handing in somebody who already exists.** `uses: SomeoneBorrowsACopy with user
  as ines`, after Ines joined, means its `user` *is* Ines: they are not made again.
  Only a name in the used journey's own `cast` can be handed in, and only
  somebody of that member's type; a name it makes in a step, or gets from its
  own ground, is refused, and the check says why.
- **The file's world is laid out once**, as with `after:`, and its names are
  this journey's whichever use laid it out.
- **The clock adds up.** A use that waits a fortnight moves the clock for
  everything after it; moving a line moves time.
- **An override is said.** A parameter set again — in a later use's `given` or
  `stipulate`, or in this journey's own — is listed `over` the use that set it
  first, and so is a call answered again in a `given`: the later is what holds.
- **Every use is ground.** It is reported as `after:` is, with what it handed
  over, and a use that did not hold caps this journey's verdict. So does a use
  two levels down. In the JSON each entry under `uses` carries `handed`,
  `asked` — the names as the line wrote them — and `refused`, why any of it
  was refused, so a use refused into handing over nothing does not read as
  one that held — and `given`, what its journey's `given` set, as under
  [`after`](#what-makes-it-safe).
- **Stipulations travel with their source**, marked `through SomeoneJoins (as
  ines)` — or `through Wrap → SomeoneJoins (as ines)` when a use's journey used it.
  A journey used twice tells the ledger the same thing once.
- **Circles are refused across both keys**, and the journeys in one are still
  walked.
- **A refusal is miswritten.** Every refused `uses:` line — a name the used
  journey never binds, a name taken twice, somebody handed in who cannot be —
  and a `uses:` naming no journey is the journey file's to fix, and is counted
  as such rather than as something the spec lacks.

`uses:` lines go above the steps, which they run before. `after: X` is the use
that keeps every name: `uses: X` with each name handed
over as itself, walked first wherever it is written. The two are one mechanism,
so they cannot drift apart. A use's steps are run and not reported, as
`after:`'s are.

```text
Ines Lends Omar A Book  —  1 of 1 steps hold
    uses   SomeoneJoins with user as ines  —  1 of 1 steps held
          given  user.name = "someone"
    uses   SomeoneJoins with user as omar  —  1 of 1 steps held
          given  user.name = "someone"
    uses   ACopyIsShelved with copy as book  —  1 of 1 steps held
          given  copy.status = available
   1. ines borrows the book                            holds
```

Not yet: values passed into a use (`with email = "x"`) — this journey's own
`given` overrides instead — and uses across spec sets.

## Steps

A step is a line beginning `<number>.` followed by a sentence:

```
1. they borrow it
2. a fortnight passes
3. they bring it back
```

The number is yours — it is reported back, not checked. The sentence is what the
report shows beside the verdict, so write it for whoever reads the failure.

### Words that fit anybody

A journey is about a role — a member, a reader, a librarian — and whoever reads
it should be able to picture themselves in it. So the words do not pick a
gender:

- **Name the role, not a pronoun**, where a name is needed: `SomeoneJoins`,
  `AMemberBorrowsACopy`, `TheReaderSwitchesAFileOff` rather than `SheJoins`.
  A role also says more about what the journey is for.
- **Use singular *they* in sentences**, with the plural verb, as for any
  *they*: `they borrow it`, `they are on the books`, `their own copy` — not
  `they borrows`. Or repeat the name: `ines borrows it`.
- **A cast member's name is a person's**, and any name will do; the sentences
  around it still say *they*.

The repository's own journeys, fixtures and docs are held to this by a test,
`crates/inspect-journey/tests/anybody.rs`; a journey set of your own is not.

Under each step come its clauses, in the order they happen.

## Clauses

### `does` — somebody acts

```
ada does MemberBorrows(ada, copy) on MemberShelf
```

`<actor> does <Trigger>(<arguments>) on <Surface>`. Arguments are positional,
which is how the spec writes the act and how you read it back. Each rule the act
wakes takes them under the names its own `when` clause gives them, in order —
see [how a trigger's arguments reach a rule](#how-a-triggers-arguments-reach-a-rule).

To keep what the act created:

```
ada does MemberBorrows(ada, copy) on MemberShelf
    creating loan: Loan
```

`loan` is then a name like any cast member, usable by every clause after it —
including as the actor of a later step.

An act that makes more than one thing catches each with a line of its own:

```
ada does MemberBorrows(ada, copy) on MemberShelf
    creating loan: Loan
    creating notice: Notice
```

Each `creating` line is a name, and a name may be caught once per act. Lines of
one kind catch instances of it in the order they were made — see [which
instance `creating` catches](#which-instance-creating-catches).

What a call the spec never defines answers for the instance being made is said
under the same act, with [`where`](#stipulate--say-it-rather-than-show-it):
`creating issue: Issue` then `where audience(issue) = {}`.

**An act runs everything it sets off.** A rule that emits a trigger wakes the
rules waiting on that trigger, and those wake the next — so `creating` can name
what a rule two hops away made, and `then <Rule> fires` can ask about it. The
Simulate view in the browser stops at the first rule and offers you the emission
to follow, because there a person is picking. A journey has already picked.

That includes a trigger handed to another module. `ensures:
admin/FailureReported(kind: "migration", description: "boom")` is the trigger
of the module this one imported `as admin` — here `failures`, from `use
"./failures.allium" as admin` — and wakes the rules that would hear that module
emit it: its own `when: FailureReported(kind, description)`, and any module
that `use`s it. A journey names what that rule made by the module, not by the
alias: `creating n: failures/Notice`. An alias leading to no module in the set
wakes nobody, and the step is **undecided** saying which mistake it is —
`` `migrations` imports `admin` from "./failures.allium", which is not in this
spec set `` when that file was not walked, or `` `migrations` imports nothing as
`ghost` `` when the alias was never imported — rather than waking every rule of
that name on a guess.

**The surface has to face whoever acts.** A surface's `facing` names who is on
the other side of it, and an actor's `identified_by` says who that is:

```text
actor SiteAdmin {
    identified_by: User where is_admin = true
}

surface AdminPanel {
    facing admin: SiteAdmin
    provides:
        Flip(admin)
}
```

`bob does Flip(bob) on AdminPanel` asks the actor's condition of Bob before
anything fires, the same three ways a `requires` is asked:

- **It holds**, and the act goes ahead to the rules behind it.
- **It is definitely false**, and the act is refused without firing anything,
  so a rule that restates nothing of the surface's actor is still closed to
  somebody the surface does not face. The world is the one they walked up to, and
  a `then Flip fires` after it is told the surface is why.
- **Nothing settles it** — `is_admin` never set — and the rules behind the act
  are still asked, because an act goes through only if the surface faces them
  *and* its rule lets them. A rule that refuses them anyway decides the line:
  `cannot do` holds and `does` is refused, each saying both halves. Otherwise
  the act is undecided, with the condition as written and what was missing from
  it; the world is put back, and every rule it would have woken is undecided
  too, so a `then Flip does not fire` after it is not answered by a rule nobody
  ran. It is never let through and never blocked on a condition nothing
  checked.

```text
`AdminPanel` faces `SiteAdmin`, and `bob` is not one: not `is_admin = true`
whether `bob` is the `SiteAdmin` `AdminPanel` faces could not be settled — `is_admin = true`: `bob` has no `is_admin` set
```

An actor declared in another module (`facing admin: admins/SiteAdmin`) is read
the same way.

Four cases ask nothing:

- An actor that is only a type — `identified_by: User` — demands nothing
  beyond the type.
- Nor does a surface facing an entity directly (`facing c: Clock`).
- A type that differs from whoever acts is not adjudicated when the actor has
  no condition: a surface facing a `Member` and an act by an `Identity` is
  either a small inconsistency or one person being both, and a walk that
  picked would be guessing. So it goes ahead, as it always has.
- Somebody [cast as the actor itself](#cast--who-is-in-it) — `boss: SiteAdmin`
  — is one, because the journey said so. Not when an entity has the actor's
  name: an instance of that entity is somebody else, and is asked the
  condition like anybody.

An actor identified `within` a context, at a surface that is at two contexts of
that type, is undecided: which one the actor is identified within is not said.

An actor *with* a condition asked of somebody of another type — `crew: Team`
acting on `AdminPanel` — is undecided, naming both types: the condition is a
demand on a `User`'s fields, and nothing says whether a `Team` meets it.

An actor identified **`within`** a context —
`identified_by: Seat where workspace = within` beside `within: Workspace` —
reads `within` as the instance of the surface's context it is at. An act says
which one through the surface's own `provides`: `provides: Archive(workspace)`
passes the context as the first argument, so `seat does Archive(desk) on
WorkspacePanel` is at `desk`. A surface at no context of that type has no way
to say, and an act or look on it is undecided, both ways, saying so — casting
the person as the actor is then the one thing that settles it. Two contexts of
the type on one surface, and which one is meant is not picked for you: it is
undecided, naming the ambiguity.

An act that carries something *belonging* to the context rather than the
context itself — reading a message carries the message, not its group — says
which one through a **guard on its `provides` line**, written once on the
surface:

```allium
surface Conversation {
    facing reader: Member
    context group: Group
    provides:
        MemberPosts(group, reader)
        PersonReadsMessage(message, reader) when message.group = group
        MemberLeaves(membership, successor) when membership.group = group
}
```

The guard is read for a *tie*: `group = …` or `… = group`, on its own or as
one side of an `and`. The other side is evaluated with the line's parameters
bound to the act's arguments, so `ada does PersonReadsMessage(note, ada) on
Conversation` is at `note.group`, and Ada is asked whether they are a `Member`
of *that* group. A member of another group only is refused, with the condition
quoted. A `note` whose `group` nothing set leaves the act undecided, naming
the field — "`Conversation` passes `group` as `message.group`, and `note` has
no `group` set". Nothing looser is read as a tie: under an `or` the act is
offered at a group the tie does not name, an inequality names none, a tie
that lands on something other than a `Group` names none, and two ties landing
on different groups leave the choice to the walk. Each is undecided, saying
which. An act on a line with no guard is undecided as before, and the reason
names the guard that would settle it.

Only the tie is read. Whether the guard as a whole holds — whether the
operation is offered at all — is not something the walk asks yet.

A specification that restates every permission as a rule's `requires` as well is
still a good one — a rule should not trust its caller — but it no longer has to,
for a journey to notice that a surface is closed to somebody.

**A fan-out runs once per member.** A rule that wraps some of its clauses in
`for w in Hooks where active = true:` applies them once for each member the
filter keeps, with `w` bound to that member, and the clauses after the loop
still run once. The filter reads the member's fields bare (`active`) or through
the loop's name (`w.active`). A collection with no members — no `Hook` in the
world — is iterated zero times: nothing is emitted, nothing chained from it
runs, and that is decided. It is the same whether the clock or an act set the
rule off. Members are the instances the journey cast or the walk created; a
journey that wants none simply casts none.

A member the filter cannot decide about — a hook whose `active` nobody stated
— is not applied to and not quietly left out either. The filter reads the
member's own `active` even when the rule's trigger has an argument of the same
name: a hook that has none is undecided, not answered by the argument. The rule
still fired, and `then Fan fires` holds; but the world may be missing what it
would have done for that member, so the act or the `after` that set it off is
undecided, saying what was not applied:

```text
c does Poke(c) on Console
  `Fan` fired, but part of what it ensures was not applied: `for w in Hooks` could not tell whether its filter keeps Hook#1, so the clauses inside it were not applied to it — in `active = true`
```

The same goes for a collection nobody settled, `for h in b.hooks` with `b.hooks`
never stated.

**A filter reads what each member computes, too.** A projection may filter on a
field the member derives rather than stores — `active_watches: watches where
is_watching = true` on a repository, with `is_watching: a or b` on the watch.
Each watch is asked for its own `is_watching`, computed in the watch's scope:
the watch is `this` there and only its fields are bare, so a field of the
repository spelled the same way, computed or stored, does not answer for it. A
watch with `a` true is kept — whether or not anyone stated `b`, because `true
or` anything is true — and a watch with both false is left out, and a `for w
in r.active_watches` over them is decided. A watch whose `a` is false and whose
`b` nobody stated cannot be decided, and the loop says so with that watch's
reason inside — by the name the journey cast it as:

```text
r does Poke(r) on S
  `Poke` fired, but part of what it ensures was not applied: `for w in r.active_watches` may be missing members it could not decide on (`w` has no `b` set), so the clauses inside it were not applied to them — in `r.active_watches`
```

Only the first reason is shown in the parenthesis, and it is always a member
that could not be decided — a watch decided by half of its `or` leaves nothing
to say. It is usually the one to fix, a field the journey did not set on a
member it cast.

**A `requires` inside the loop is the rule's, for every member the filter
keeps.** The reading this tool takes: a `requires` is a precondition of the
rule wherever it is written, and inside a `for` it is quantified over the loop.
One kept member failing it refuses the whole rule, and nothing it ensures is
applied — not to that member, not to the others, not the clauses after the
loop. It is not a guard that skips the member: the loop's `where` and an `if`
inside it are how a spec says that, and reading `requires` as a third way would
make it mean something different inside a loop from everywhere else. The
language does not settle this, so the refusal says which reading was taken.

```allium
rule Muster {
    when: Muster(c)
    for h in Hooks where h.armed = true:
        requires: h.active = true
        ensures: h.swept = true
    ensures: c.done = true
}
```

It is decided the way `all` is over the same members, which are the ones the
loop's `ensures` are applied to:

- no hook, or no armed one: it holds — there is nothing for it to be false
  about — and `Muster` fires;
- every armed hook active: it holds, and an idle hook the filter leaves out is
  not asked;
- one armed hook inactive: `Muster` refuses, quoting `h.active = true` and
  naming the loop and the hook — `` `for h in Hooks`: Hook#2 does not satisfy
  this precondition, and a `requires` inside a loop is read for every member
  the loop keeps, so the whole rule is refused `` — whatever else is
  undecided;
- an armed hook nobody said was active: undecided, naming the loop and the
  member — `` `for h in Hooks` could not decide this precondition for Hook#1 ``;
- a hook whose `armed` nobody stated counts only if it fails: active, it passes
  whether the filter keeps it or not;
- a collection that may be missing members — `for h in r.hooks` over
  `hooks: Hook with rack = this`, with a hook whose `rack` nobody set — is
  undecided when every hook it holds passes, because the one it may be missing
  was never asked, and it says so, with the first reason it could not decide:
  `` `for h in r.hooks` may be missing members it could not decide on
  (`h2` has no `rack` set) ``, naming the hook as the journey cast it. A hook it
  does hold failing still refuses.

A `let` written inside the loop above the clause is bound per member, so
`let live = h.active` then `requires: live = true` reads each hook's own.
The clause is shown as the spec wrote it, sliced from its own span.

A loop that takes its members apart, `for (h, ok) in Hooks`, is not read at
all: the simulator binds a member to one name, and leaving `ok` unbound would
let a trigger argument or a rule-level `let ok` answer for it. A `requires`
inside one is undecided and nothing it ensures is applied, each quoting the
binding as written — `` `for (h, ok) in Hooks` takes each member apart into
names, which this simulator does not do ``.

**A rule that fired and left part of what it ensures unapplied leaves the step
undecided**, `for` or not. Six things count, and only these: a member of a
`for` the filter could not decide about, a `for` over something that is not a
collection, a `for` over a collection that may be missing members it could not
decide on, an `if` whose condition could not be decided, an assignment to
something that is not an instance, and a postcondition of a form the simulator
does not model. A postcondition that was decided and applied is not one of
them, even when deciding it left notes about what it did not need — an `any`
settled by one member, an `or` settled by its left side. An assignment whose
value could not be decided *was* applied: the field now holds an undecided
value, and the `then` lines that read it say so.

While the step is unsettled this way, `then <Rule> does not fire` about a rule
that did not run is undecided too, because whatever was not applied is what
might have woken it — and so is one that was woken and refused, because the
firing that was not applied might have woken it again with something it takes.
A `then` about a field in the same step is undecided either way, with what it
read and why the world is not settled: `then b.fired = false` holding when the
member that would have set it was never visited would be the walk guessing.

**A creation is followed the same way.** A rule written `when: o: Order.created`
runs once for each order the act's rules create, about that order, and whatever
it changes is there for the `then` lines after it. It is not a condition over
the world: an order that was already in the cast, or made by an earlier step, was
not just created, so nothing reacts to it again — and a firing about an order for
some other reason does not wake it either. In the browser the reaction is listed
under *Now possible*, labelled *created*, as reacting to the instances that were.

Because it is not a condition, `then Welcome fires` about it is decided either
way. If the act made no order, it did not run. If its `requires` refused, the
line quotes the clause that did.

A reaction can itself create, including another of what it reacts to. Each new
instance is a new event, so no memory of what already ran will stop a rule that
makes a cell every time a cell is made. After 32 rounds the act is reported
*undecided*, naming what was still being set off, rather than being judged on a
world cut off partway through. A reaction that makes *two* of what it reacts to
doubles every round and would not reach that bound for hours, so one step also
stops after 512 firings and says so the same way.

Two modules may each declare an `Order`. A reaction written `o: Order.created`
reacts to its own module's orders, and `memo/Order.created` to those of the
module imported `as memo`. Another module's `Order` being made does not wake it.

A creation written through another module's name — `ensures: memo/Note.created(…)`
— is a creation like any other, placed in the module the `use … as memo` names.
An unqualified `Order.created(…)` goes in the creating module when that module
declares an `Order`, and a reaction written `when: n: memo/Note.created`
reacts to it. `creating n: Note` catches a `Note` from whichever module made
it; `creating n: notes/Note` catches only one `notes` declares — the module's
own name, as a qualified answer uses, not the alias a `use` gives it. A type
qualified by a module that declares no such entity is refused: ``no entity or
actor called `tally/Tag` ``, even when another module has a `Tag`.

#### Which instance `creating` catches

`creating` catches the first instance of that kind made since the act began,
in the order they were made. That is the act's own creation when it made one,
even if a reaction to it made another of the same kind afterwards.

With several `creating` lines under one act, each catches the first instance of
its kind that no line above it caught. Two lines of one kind therefore name two
instances, in the order they were made — `creating first: Comment` then
`creating second: Comment` under an act whose rule makes two comments names the
first `first` and the second `second`, not the first one twice. The order the
lines are written in decides nothing else: lines of different kinds do not
compete. A line left with nothing of its kind to catch is listed with nothing
behind it, and the act's outcome says so by name — ``nothing of kind `Comment`
was created for `second` `` — beside the lines that did catch. That note is on
the act's line in the browser and the JSON report; the text report prints an
act's detail only when its step does not hold. A later line reading the name
says why it is nobody: `` `second` caught nothing, on line 12``.

A line keeps the instance it caught. If something the act set off removes it,
that line names nothing afterwards, as a single `creating` would, and the lines
below it of the same kind keep theirs — they are not moved up to fill the gap.
The act says what happened rather than that nothing was made — `` `first`
caught `Tag#1`, which `Dedup` removed `` — and so does a later line reading
the name.

### How a trigger's arguments reach a rule

A trigger is declared by nothing but the rules that listen for it: `when:
Published(doc)` *is* the declaration, for that rule. So each rule a firing wakes
binds what it carries on its own terms, whether the firing was an act or an
`ensures:` emission:

- **By position, under the rule's own names.** `ensures: Announced(doc)` reaches
  `when: Announced(thing)` as `thing`, `when: Announced(doc)` as `doc`, and
  `when: chains/Announced(story)` in another module as `story`. Two listeners
  need not agree on what to call an argument, and each is handed it.
- **By name, under that name only.** `ensures: Published(item: doc)` binds
  `item`. A rule waiting on `when: Published(doc)` is not handed it, even
  though it has only the one parameter: which of a rule's names an argument
  written for another name was *meant* for is a guess, and the walk does not
  make one.
- **By neither, when it is handed both.** `ensures: Moved(doc, to: doc.owner)`
  against `when: Moved(to, from)` says two things about `to` — `doc` by
  position, `doc.owner` by name — and picking one is the same guess, so `to`
  is left unbound and the reason says it was handed both.
- **`?` is `null` when nothing was passed.** `when: Reported(loan, note?)` fired
  with one argument binds `note` to `null`. Not when the firing named an
  argument the rule has no parameter for: `Noted(doc: d, reason: d)` against
  `when: Noted(doc, cause?)` may have meant `reason` for `cause`, so `cause`
  is left unbound and the reason names `reason`.
- **`_` takes its place and binds nothing.** A discard is never read, so it is
  never waited on. `when: Moved(_, to)` drops the first argument passed by
  position and binds the second as `to`. `ensures: Published(doc: doc, by:
  doc)` against `when: Published(doc, _)` binds `doc`, and `by` goes to no
  one, which is what the `_` is there to say. `_?` is a discard the same way;
  `_by` is an ordinary name. A `_` does not make an optional
  parameter beside it `null`, though: against `when: Noted(doc, _, cause?)`
  the unmatched `reason` may be meant for the `_` or for `cause`, misnamed. That
  is a guess, so `cause` stays unbound, as above.

A parameter nothing bound is the rule run about nothing, so the rule is
**undecided** — not run, and not refused — and says which name it waited for
and what the firing carried instead. The act that set it off is undecided with
it:

```text
d does Publish(d) on Desk
  what it set off: `MarkSeen` could not be decided: nothing this firing of `Published` carried binds `doc`: it was handed `item` by name, and a named argument binds only the parameter it names — in `Published(doc)`
```

The fix is in the spec: name the argument the way the listener does
(`Published(doc: doc)`), pass it by position (`Published(doc)`), or rename the
listener's parameter. A precondition that is definitely false still refuses
the rule, because that is decided whatever the missing name would have been.

#### Said before anything runs

Which parameters an emission binds depends only on its *shape* — the names it
passed and how many arguments it passed by position — so it does not need a
journey to find out. Two places say it up front, from the same rules the walk
binds by (one function answers all three, so they cannot disagree):

- **The spec, in the browser and at the terminal.** Every `ensures:` emission
  that leaves some listener's parameter unbound is a warning at the emission,
  on the emitting rule, coded `inspect.trigger.unbound` — not `allium.*`,
  because allium did not say it. Every pair is reported, whether or not a
  journey reaches it:

  ```text
  `Publish` emits `Published(item: doc)` without binding `doc` for `MarkSeen`, which listens for `Published(doc)`: it was handed `item` by name, and a named argument binds only the parameter it names
  ```

- **`check`, on the act that sets it off.** An act whose trigger wakes a rule
  that emits — or wakes a rule woken by one that emits, however far down — is
  given a **remark** for each such listener parameter, with the same words and
  the file and line of the emission — once a journey, on the first act that
  reaches it. A remark and not a verdict: whether the
  emission is reached in a world is the walk's question (it may sit in a branch
  no world takes), so it is an aside beside the step and the step still
  counts toward "N of M steps hold". The walk does not stop at a remark; it
  shows it beside the step, runs the act and, when the emission is reached,
  reports the listener **undecided** as above. An act the journey says is
  refused (`cannot do`) sets nothing off and gets no remark.

The reading this takes of the language, where the reference is silent:

- **What an emission is.** A call to a name, bare or qualified, in an
  `ensures:` — at the top
  of the clause, in a block, in either branch of an `if`, in the body of a
  `for` that names its member once, or as the value of a `let` — a `for (a,
  b) in …` is never applied, so nothing inside one is reached.
  `Entity.created(…)` is a creation, and a
  call inside a value (`x.n = f(y)`) is evaluated rather than emitted.
- **Whose trigger it is.** A bare `Published(…)` is the emitting module's. A
  qualified one, `admin/FailureReported(…)`, hands work to another module: it
  is the trigger of the module this one imported `as admin`, and is heard
  exactly as though that module had emitted it. An alias this module does not
  import, or whose `use` leads to no module in the set, names nobody's
  trigger: nothing is emitted, the walk reports the emitting rule's step
  **undecided** naming the alias, and nothing is checked here.
- **Which rules it wakes.** A rule whose `when:` calls that trigger name and
  *hears* the module the emission is from: an unqualified `when:
  Published(doc)` hears its own module, every module it `use`s and every
  module that `use`s it — whose bare `Published(…)` may be this module's
  trigger — and a qualified `when: chains/Published(doc)` hears only the
  module it imported `as chains`. Two modules neither of which imports the
  other and each have a
  `Closed` have two triggers that share a word, and neither's emission wakes
  the other's listener — in the walk, in the browser's *follow*, and here
  alike. A trigger nobody emitted — an act, or one fired from the browser's
  form — still wakes every rule waiting on its name, because which module's
  trigger a person meant is not something to guess.
- **A listener's own `let`** of a parameter's name is bound before its `when`
  is read, so a parameter it gives itself is not reported.
- **Not followed:** what a rule *reacting to a creation* emits. `check` follows
  an act through emissions only; which module's `Order.created` a reaction
  answers is a question about the instance. The spec-level warning still
  reports such an emission, and the walk still reports the listener.

### Rules woken by one firing are not a sequence

Every rule one firing wakes reads its `let`s, its `when` and its `requires` in
the world **as the trigger found it** — not as another rule woken by the same
firing left it. Rules listening for one trigger are alternatives to each other,
each guarded by its own `requires`, or independent reactions to it; nothing in
the language says one sees what the other did.

```allium
rule CreateIfMissing {
    when: Put(name)
    requires: not exists Box{name: name}
    ensures: Box.created(name: name)
}
rule ReplaceIfPresent {
    when: Put(name)
    let old = Box{name: name}
    requires: exists old
    ensures: not exists old
    ensures: Box.created(name: name)
}
```

`Put("y")` on a world with no box called `y` runs `CreateIfMissing` and refuses
`ReplaceIfPresent`, whichever is declared or named first: the box the creation
makes is not there yet for the replacement to find. Likewise two reactions to
one act — `Stamp` setting `lamp.touched = true` and `Tally` requiring
`lamp.touched = false` — both run, the second not refused by what the first
wrote.

What they ensure is read in that same world. `lamp.shade = lamp.colour` in a
rule woken beside one that sets `lamp.colour = "red"` copies the colour the
lamp had when the trigger fired, whichever rule is declared or named first,
and a state change the lifecycle refuses is refused from the value the trigger
found — so it is that rule's own refusal, and the other's write stands.

What they ensure then lands in one world, in the walk's own order. The only
thing that order could still decide is which of two values written to one
field stands, and it is not allowed to. Two rules that set the same field to
different values leave it **undecided**, and the act says which two:

```text
b does Paint(l) on Shelf
  `PaintRed` fired, but part of what it ensures was not applied: `PaintBlue` and `PaintRed` were both woken by `Paint`: `PaintBlue` set `l.colour` to "blue" and `PaintRed` set it to "red"; the specification does not say which of the two runs first, so which value stands is undecided
then l.colour = "red"
  l.colour is unknown — `l.colour` was set to a value nothing settled — when it was written: `PaintBlue` and `PaintRed` were both woken by `Paint`: …
```

It stays undecided for the rest of the walk, and whatever a third rule woken
by the same firing writes to it: agreeing with one of the two does not settle
the question between them. A later step that reads it is undecided, and says
the field "was set to a value nothing settled", with the clash as what was so
when it was written: it is kept with the field, not only on the act. Writes that agree, writes to
different fields, and a removal beside an assignment to what it removed come
out the same in either order, and stand. Two writes agree when the spec would
call the values equal — `{red, blue}` and `{blue, red}` are one set — and
neither was computed from the field itself: two rules that each say `c.n =
c.n + 1` both write `1` over the `0` the trigger found, a value no order of
the two produces, so the field is undecided and the reason says each read it
as the trigger found it. Settle a clash in the spec — a
`requires` on one rule that rules the other out — and the walk can decide it.

A rule that **should** see another's work is a rule that listens for what the
other emits, not for the same trigger: `ensures: Boxed(box)` and `when:
Boxed(box)`.

### What a rule removes has nothing left to read

A rule's `ensures` clauses are a set of postconditions about the state the
rule leaves, not a sequence, so the order they are written in does not change
a verdict. That matters most for a rule that removes something and, in another
line, says something about it:

```allium
rule Complete {
    when: Complete(upload)
    ensures: not exists upload
    ensures: Blob.created(name: upload.name)
}
```

A creation's parameters, an emission's arguments and an assigned value are
all read **in the state the rule leaves**, where the upload is gone. So
`upload.name` is undecided — written above the removal or below it, the same
verdict in the same words — and the act says so too, because the rule fired
and part of what it ensures is not in the world:

```text
up does Complete(up) on Desk
  `Complete` fired, but part of what it ensures was not applied: rule `Complete` removes `upload` (`up`) with `not exists upload`, so `upload.name` has nothing to read in the state it leaves, whichever line comes first; to keep what it held, bind `let name = upload.name` beside the `when` — a `let` inside `ensures` reads the state the rule leaves too
```

That is said on the act even when no line of the journey reads the value: an
emission's argument reaches its listener as nothing settled, and the listener
cannot say why. It used to depend on the order: removed first, the read was
undecided ("`up` is not in this world"); read first, it took the name and the
step held. The fix the reason names is the one to write — a `let` beside the
`when` is read before the rule changes anything, so it keeps the value the
upload had:

```allium
rule Complete {
    when: Complete(upload)
    let name = upload.name
    ensures: not exists upload
    ensures: Blob.created(name: name)
}
```

A `let` written **inside** `ensures` does not do that. It is a name for a
read, and it reads what the read would wherever the name is used: in the state
the rule leaves where a value is left behind, and as below where something is
decided. Earlier versions kept the value whenever it was written above the
removal; a spec that relied on that now reads undecided there, and the reason
names the `let` to move beside the `when`.

The advice is given only when the read starts from a name bound beside the
`when`. A loop's member is not one: `for t in upload.thumbs:
Blob.created(name: t.name); not exists t` records and removes each thumb, and
no `let` beside the `when` names each `t`. This is deliberate — each
`Blob.created` is still a postcondition about the state the rule leaves, where
`t` is gone — so the read is undecided, and the reason says `` `t` is not a
name bound there `` rather than advising a `let` nobody can write. An
emission from the loop does not help: its argument is read in the same state.
Nothing beside the `when` can name each member's value, so a rule that
records and removes each member in one loop stays undecided, and says so.

What **decides** which postconditions apply reads the world the rule found —
with what it removes as it was before any of its lines ran: an `if`'s
condition, a `for`'s collection and filter, and what a `not exists` or an
assignment is about. `if upload.big: not exists upload` asks whether to remove
it, and asked of the state the removal produces the question has no answer.
What the rule's own lines wrote to the instance it removes is part of that
world, as it would be if nothing removed it: `upload.big = false` above `if
upload.big:` decides the `if` from `false` with or without `not exists upload`
below it.
So a small upload stays and its name is read; a big one goes, decided, and its
name is not there to read. `not exists upload` and `not exists upload.thumb`
remove both, in either order, and `for t in upload.thumbs: not exists t`
removes every thumb the upload had.

A relationship read in the state the rule leaves has none of what the rule
removes: after `for t in upload.thumbs: not exists t`, `upload.thumbs.name` is
empty, written above the loop or below it. `exists upload` is false there.

Which instances a rule removes is found before any of its lines is applied,
by reading them through until two readings agree — a removal decided from an
instance another line removes is found too, however deep the chain: `not exists
link`, `not exists link.next`, `not exists link.next.next` and so on remove the
whole chain, top line first or bottom line first. A rule written so that the answer
never settles — a value left behind, read from what it removes, deciding
whether it is removed — is not answered by whichever reading came last.
Everything any reading removed reads as gone, and the act is undecided,
saying whether the rule removes it is undecided and where to bind what
decides it.

Only what the rule itself removes. An instance a **sibling** woken by the same
firing removes is the race described above, and an instance the world never
held is still "not in this world".

### `cannot do` — the spec refuses, and that is the point

```
ada cannot do MemberBorrows(ada, copy) on MemberShelf
```

The mirror of `cannot see`. A step where a block *works* is a step where the act
is refused — and written as `does` it reports `refused`, which is the correct
verdict about the specification and the wrong one about the journey. Correct,
and shaped exactly like a step that is simply wrong.

Satisfied when the spec refuses, and it says which precondition held the line —
or which actor, when [the surface does not face whoever acts](#does--somebody-acts):
`bob cannot do Flip(bob) on AdminPanel` holds for a user who is not an admin even
when `Flip` has no `requires` at all.
**Refused when the act goes through**, which is the whole reason this is a
clause and not a comment. Undecided stays undecided: a refusal that came back
green because nothing could work out whether the act happens is the same failure
as a `cannot see` that passed unchecked.

It takes no `creating` — an act the spec refuses makes nothing to name.

`then <Rule> does not fire` is close and does not do this: it sits under a `does`
that has already been marked refused, so the step's own verdict still reads as a
failure.

### `after` — time passes

```
after 14.days
after 1.hour
```

The clock is a field you advance, never a reading of the system clock, so a run
reproduces exactly. Advancing it also runs whatever the new time made true: a
state-condition rule is not fired by anybody, and a journey that says a fortnight
passed has already said that whatever became true in it happened.

The clock starts at 1970-01-01T00:00 UTC, and months move on the calendar:
`after 1.month` from 31 January lands on the last day of February, and `now -
1.month` from 31 March on 28 February. A deadline `closed_at + 13.months` from
1 January 1970 falls on 1 February 1971 — day 396, not the 390 thirty-day
months would say — and nothing about that is assumed:

```
after 1.month
after 1.year
```

The retention fixture's `AMonthFromTheThirtyFirst` walks exactly that: an order
closed on 31 January and kept `1.month` is not archived on 27 February and is
on the 28th.

**A `null` deadline is not due.** `when: task: Task.stopped_at + config.ttl <=
now` asks whether a deadline has passed, and a task whose `stopped_at` is `null`
has not stopped — there is no deadline yet, so the answer is no and the rule does
not run. No guard is needed in the trigger (the language has nowhere to write
one). This holds for a state rule's own `when`, in the shape that asks *has it
passed*:

- the deadline on the earlier side and the clock on the later — `d <= now`,
  `d < now`, `now >= d`, `now > d`, the clock moved or not (`now - 1.day`);
- the deadline `null`, or `null` moved by durations the world knows —
  `stopped_at`, `stopped_at + config.ttl`, `config.ttl + stopped_at`,
  `sent_at + a + b` — in fixed time or in months: `null + 13.months` is no
  deadline either.

The comparison is the whole `when`: allium rejects an `and` or an `or` in a
state trigger (`allium.rule.invalidTrigger`), and a conjunct belongs in
`requires`.

The deadline has to be written in the trigger. A derived field that computes
one — `expires_at: stopped_at + config.ttl`, then `when: t: Task.expires_at <=
now` — evaluates to an unknown rather than a `null`, and stays undecided.

`then <Rule> does not fire` about such a rule is answered — and about any
state rule: when the clock settled the world in that step and none of the
listings it read was unsure about the rule, every one of them said *no*, and
the line holds. If any was unsure, or the step did not move the clock (an act
settles nothing), it is still undecided.

Everywhere else a `null` is read as it always is. `null + 1.hour` in a
`requires`, an invariant or a `then` is not a timestamp, and is undecided with
that reason. So is the opposite question in a trigger — `when: offer:
Offer.opens_at > now`, *is it still ahead* — because a `null` answers it neither
way, and reading "no deadline" as "never ahead" or "always ahead" would be the
tool choosing a meaning the spec did not write. The walk says which:

```text
1. a day passes over an offer with no opening       undecided
     after 1.day
       while the clock moved, what it set off: `Withdraw` could not be decided: a null cannot be ordered against a timestamp — in `Offer.opens_at > now`
```

That line is about any temporal rule the clock leaves undecided over the world it
settled on, not only a `null`: a loan whose `window` nobody set is not known to
be overdue three weeks on, and `after 21.days` says so rather than holding.
Each such rule is woken on the instance it could not settle before it is
reported, so one whose `requires` already refuses — a loan already returned —
is not. A rule whose `when` binds nothing — `when: Task.due_at <= now` — is never
listed at all, so the clock's silence about it is not a *no*: `then <Rule> does
not fire` about it is undecided, and says its condition is not visible from
here. A *state* rule that is not temporal is not reported on the clock's line:
time does not decide it, and a `then <Rule> fires` about it, when a listing
could not decide it, still says it could not be told.

**An instance that is gone has no state left to check.** A state rule's trigger
is its entity, so the one event that runs `Cleanup` — `when: d:
Delivery.is_expired`, `ensures: not exists d` — reaches every other rule on
`Delivery` too, `TimesOut` among them, after the delivery is gone. What that
rule comes to turns on whether it was due when the event woke them both.

If it was not — the delivery was `done`, so never overdue — it does not apply:
it is refused, decided, and the refusal says which rule removed the instance:

```text
`TimesOut` refused: d: Delivery.is_overdue — `d` was removed in this step, by `Cleanup`, so it has no state left for this condition to be about
```

That holds whatever the second rule calls the instance. `Lapse` reading `l:
Lease.is_lapsed` is woken by an event that carries the lease as `Expire`'s `e`,
and is still answered about that lease. No guard such as `requires: exists d`
is needed for this case.

If it was due — the delivery was still `sending` — the two rules raced over one
delivery, and the specification does not say which runs first. The walk runs
them in an order of its own — by module, then rule name — so a verdict either way would be
that order's and would flip if a rule were renamed. It is undecided instead,
whichever of the two the walk reaches first, and says which two rules raced:

```text
while the clock moved, what it set off: `TimesOut` could not be decided: `TimesOut` was due on `d` when this step began, and `Cleanup` removed it in the same step; the specification does not say which of the two runs first — in `d: Delivery.is_overdue`
```

A rule that removes the instance itself is not racing anybody over it, and is
read as usual. A deadline that is not there — `d.stopped_at + config.keep <=
now` with no `stopped_at` — was never due, so a rule waiting on one is refused
beside the removal, not raced.

The same holds a round wider. Everything due is listed before anything fires,
so an instance one firing removes can still be waiting for its own event. That
event is not fired about an instance another firing of the round removes —
whichever of the two events comes first — and the rules it would have woken
are not dropped either: they were due, so they are undecided the same way:

```text
`GiveUp` could not be decided: `GiveUp` was due on `p` in the same round, and `Close` removed it; the specification does not say which of the two runs first
```

A race leaves the step undecided, and every `then` about the world after it
with it: the world the walk reached is one order's. Settle it in the spec — a
`requires` on one rule that rules the other out — and the walk can decide it.

Only an instance the walk removed. A reference to something the world never
held is not answered this way — it is still undecided, as `` `Delivery#9` is
not in this world ``.

#### `assumed` — an answer decided by convention

Months weighed against days with no date to anchor them have no answer on any
calendar, so they are taken at 30 days to a month and 360 to a year. `then
config.keep = 390.days` over a `13.months` holds; `1.year < 365.days` in a rule
holds, and `1.year = 365.days` does not. Every such answer — a `then` line's, or
a rule's condition the step set off, whether it fired or was held back — is
listed under the step, with what it assumed:

```text
1. a day passes                                     holds
     assumed  Plan.term < 365.days
       taken at 30 days to a month and 360 to a year: a length in months has no fixed number of days, and this comparison counted it from no date
```

It is no part of any verdict: the step above holds, and would read the same
undecided or refused. Only an answer that depends on the convention is listed —
`12.months = 1.year` and `2.months + 1.day > 1.month` are exact — and a date
anchoring the months needs none, including `now - closed_at >= 13.months`,
which is counted from `closed_at` on the calendar. In the JSON a step carries `assumed`, and
`allium-journey walk` emits an `allium.journey.assumed` diagnostic at `info`
on the step's line.

### `then` — assert something

```
then loan.status = open
then copy.status != available
then ada.open_loan_count <= 5
then BorrowCopy fires
then ReturnCopy does not fire
then loan exists
then reservation does not exist
then loan in Loans
```

| Form | Means |
|---|---|
| `<path> = <value>` | and `!=`, `<`, `<=`, `>`, `>=` |
| `<Rule> fires` | the rule ran during the step above |
| `<Rule> does not fire` | it did not |
| `<name> exists` | the name resolves to something in the world |
| `<name> does not exist` | it does not |
| `<term> in <collection>` | `Loans` is every loan; `Copies` every copy |

`==` is not this grammar and is refused rather than read as `=`.

Two things to expect. A **derived** field — `open_loan_count` is
`open_loans.count` — is computed from its definition, and when that cannot be
settled it comes back `undecided` with the simulator's reason on the line:

```text
then r.ne = true
  r.ne is unknown — `r` has no `other` set
```

`stipulate` is how a journey gets past that deliberately.

A **stored** field a rule wrote with a value it could not settle says so, and
what the write could not settle comes with it — kept with the field until
something settles it, so the `then` a step later can still give it:

```text
b does Name(b) on Desk
then b.out = "s"
  b.out is unknown — `b.out` was set to a value nothing settled — when it was written: nothing defines `summary`, and no stipulation answers this call (in `summary(box)`)
```

*When it was written* is meant: a stored value is not computed again, so a
`stipulate summary(b) = "s"` a step later does not settle `b.out` — the
rule has to run again — and the reason says what was so then, not that
nothing answers `summary` now. A rule that reads the field names its own
clause — *in `box.out`* — not a sub-expression of the rule that wrote it. A
field that nothing set and nothing computes says that instead:
``b.done is unknown — `b` has no `done` set``.

The reason names the cast member the way the journey did, not by the
simulator's id for it. And an assertion about a path nothing has set is `undecided`
**both ways round**: `exists` does not refuse it and `does not
exist` does not hold, because neither is something the world said.

### `sees` — what a boundary shows

```
ada sees loan.status on MemberShelf
ada cannot see copy.shelfmark on MemberShelf
ada sees loan.status on MyLoans in ada
```

A `sees` may name a **call** as well as a path, because a surface may expose
one — `exposes: announces_reads(owner)` shows a person whether they announce
reads, and there is no field to name for it. Write it with whoever is looking
in the argument: `ada sees announces_reads(ada) on PrivacyControls`.

Being able to *do* something and being able to *see* the result are different
claims, and a system that does the right thing and tells nobody is a real
failure. `cannot see` is how a privacy claim gets written down.

**The clause is walked, not merely matched.** The question is never "does this
surface expose labels" but "does it show me *this* label", so

```text
context borrower: Member
exposes:
    for loan in borrower.open_loans:
        loan.status
```

shows a reader the loans on their own shelf and answers `cannot see` for
everybody else's.

The walk is matched **whole**, not by its last field. A surface reaching
something through another noun —

```text
for m in group.messages:
    m.attachment.size_bytes
```

— shows an attachment's size, and a journey names the attachment it caught:
`ada sees shot.size_bytes on Conversation`. Those are the same walk written
from two places. `loan.shelfmark` is not, and does not match `loan.copy.
shelfmark` merely because both end in the same word.

**A `when` guard is read against the world.** An item the language marks as
conditionally visible —

```text
context doc: Doc
exposes:
    doc.owner
    doc.secret when doc.is_private = false
```

— is shown while its guard holds and hidden while it does not, the same as a
`for … where` filter: `sees` holds and `cannot see` is refused for a public
document, and the other way round for a private one. Inside a `for` body the
guard is about the element being visited, so one shelf can show one document's
secret and hide the next. The guard may read whoever the surface faces, so
`doc.secret when viewer.owner = doc.owner` shows the same field to one reader
and not the next. A hidden field says which guard hid it — ``… shows
`d.secret` only `when doc.is_private = false`, which does not hold here`` —
because the answer is in the journey's `given:`, not in the surface.

A guard nothing could settle — `is_private` never set — leaves **both** `sees`
and `cannot see` undecided, and the reason quotes the guard as written, ``…
`when doc.is_private = false` could not be settled``, followed by what was
missing. So does a guard that came back something other than true or false,
and so does one computed over a filtered set that left a member out because
nothing could decide it: `(shelf.docs where is_private = true).count > 0` is
not settled while one document's privacy is unsaid, however definite the count
looks, and the same holds for a `for … where` filter. The guard reaches only
the item it is written on; `doc.owner` beside it is shown whatever the guard
says.

**Say which one with `in`.** A surface scoped to a `Group` shows one group's
business, and a person is usually in several — so
`bruno sees proposal.decision on GroupMembers in room` says which room they have
open, and nothing else can.

Without it the context is bound from the actor, and only when the actor is an
instance of its type — which is right for `context identity: Identity` and
impossible for anything else. Walking from a person to a plausible group would
be this tool deciding which room somebody has open, which is a fact about their
afternoon and not about the specification. So the tool asks, and the reason on
an undecided `sees` names the surface and the type it wants.

`in` is for `sees` alone. An act names which one with its arguments — or,
when it carries something of the context rather than the context, through
[a guard on its `provides` line](#does--somebody-acts). A `sees` has no
`provides` line to read, so it names one with `in`.

**A surface shows nothing to somebody it does not face.** The actor's
condition is asked of whoever is looking, the same as
[for an act](#does--somebody-acts): definitely not one, and `cannot see` holds
— with the actor and the condition — while `sees` reads *unexposed*. Not
settled, and a `sees` it would otherwise show is undecided, and so is a
`cannot see`; a field the surface does not carry at all is still settled from
the clause text, whoever is looking. An actor identified `within` a context
reads `within` as the instance `in` named (or the one bound from the actor), so
`mine sees desk.archived on WorkspacePanel in desk` asks whether *this* seat is
in *that* workspace. Nothing naming one leaves it undecided, with the `in` that
would settle it — or, on a surface at no context of that type, saying that no
`in` can.

Undecided is still the answer whenever anything under it is: a filtered
collection keeps its definite members and notes what it could not settle, and a
subject missing from a result like that might have belonged. Saying *this
surface does not show you that* on those grounds is the same failure as saying
yes, pointed the other way — and a privacy claim that passed because nothing
checked it would be the worst answer this tool could give.

### `stipulate` — say it rather than show it

```
stipulate ada.is_at_limit = false
stipulate may_invite(chat, ada) = true
```

Sets a value directly, mid-journey, the way `given` does at the start (where a
call [can be answered too](#given--what-is-already-true), and in a file's
`world`, once for every journey). Use it
when reaching a state honestly would take ten steps that are not what this
journey is about. A configuration parameter is set the same way —
`stipulate config.loan_limit = 1` — and checked the same way as
[in `given`](#configuration--running-with-a-switch-turned-on).

**A call, as well as a path.** A specification names functions it never
defines — a policy nobody has decided yet — and no simulator can work one out,
now or ever. Every rule guarded by one is permanently undecided until somebody
says, and this is how they say it. The answer is matched on the argument
*values*, so the rule's `may_invite(group, issuer)` and the journey's
`may_invite(chat, ada)` are the same call; and it is about the arguments it
names, so answering for Ada says nothing about Bob.

Both answers are sayable. `= false` refuses the rule, or this would be a way of
making journeys pass rather than a way of saying what nobody has decided.

**A word as an argument.** Permission checks naturally take a kind:
`requires: can(repo, code)`, where `code` is a word the rule binds to nothing.
Write the same word in the stipulation:

```
stipulate can(r, code) = true
```

The journey reads its own `code` as the state it spells, and the spec's `code`
is read the same way *only to match a stipulation that names that word in that
place* — the judgement `copy.status = available` makes, with the journey's
stipulation as the side that says it is a state. `can(r, issues)` does not
answer `can(repo, code)`, and with no stipulation naming `code` the rule stays
undecided and says what would answer it:

```text
`Grant` could not be decided: nothing defines `can`, and no stipulation answers this call — in `can(repo, code)`
```

A name that could mean something else is never read as its spelling, because
then the call is about a value nobody knows rather than about a word:

- a name the rule binds, even to a value nobody knows;
- a parameter of the rule that nobody passed — `Ask(repo)` emitted for
  `when: Ask(repo, kind)` leaves `kind` a question, not the state `kind`;
- any bare name inside an entity's own definition. `allowed: can(this, level)`
  reads `level` as the repo's field, and a field nobody set is not bound — so
  inside an entity no word is read, and the call stays undecided.

**Whose call: a module before the name.** Two modules may each name a black
box the same — `parcels` and `tally` each asking `watchers(t)` of a new tag —
and those are two questions. Written bare, an answer is every module's:
`watchers(tag) = {}` answers both. Written with a module, it is that module's
alone, wherever it is said — `given`, a file's `world`, `stipulate`, or a
`where`:

```no-check
ada does Pack("x") on Desk
    creating tag: parcels/Tag
    where tally/watchers(tag) = {}
    where parcels/watchers(tag) = {ada}
```

The module is the one a journey names a type by — the spec file's name, as in
`parcels/Tag` — not the alias a `use` gives it; an alias is refused, and the
refusal names the module it stands for. Where a bare and a qualified answer are
both about the same arguments, a rule in the named module reads the qualified
one and every other module reads the bare one; neither replaces the other in
the ledger, because they are not about the same call. A bare answer said while
a qualified one stands says so — beside a `stipulate`, as a remark on a `given`
line, and beside the act for a `where` — since it does not reach that module.

A call is the module's that **wrote** it. One inside an entity's definition —
`open: is_open(this)` in `parcels` — is `parcels`'s wherever the field is read
from, so a rule in `tally` reading `crate.open` is answered by
`parcels/is_open(crate)`, and `tally/is_open(crate)` answers nothing there.
The reason for such a call says whose it is even when nothing answered it yet
— "this one is `parcels`'s, read in its definition" — so an answer naming
`parcels` that came after the act is called too late, not the wrong module.

A rule in another module that asks a call of that name is not answered, and
when the act set it off the walk says so beside the act rather than leaving the
ledger line to read as if it should have been:

```text
        remark  ada does Pack("x") on Desk
          `Stamp` asked `watchers(t)`, which `where tally/watchers(tag)` does not answer — it answers `tally`'s `watchers` and no other module's
```

The rule's own reason says the same of every answer — `given` and `stipulate`
too — that named another module than the one asking: "nothing defines
`watchers`, and no stipulation answers this call; `tally/watchers` answers
`tally`'s `watchers`, and this one is `parcels`'s".

A module the specification does not have is **undecided** on the line and not
listed, since no rule could ever ask it:

```text
        stipulate ghost/watchers(ada) = {}
          the specification has no module `ghost`, so this answers no call the specification can ask
```

**About what the act makes: `where`.** A reaction to a creation often asks a
black box about the new instance — who hears about an issue, `audience(issue)`,
the moment it is opened. `stipulate` cannot answer that: before the act there is
no issue to name, and after it the reaction has already asked and been left
undecided. So the answer goes under the act, beside the `creating` that names
the instance:

```no-check
repo does Open(repo, "crash") on Tracker
    creating issue: Issue
    where audience(issue) = {}
```

It is in force from the engine turn after the one that made the instance
`creating` will catch: for everything that creation sets off, and not for the
rule that made it. It is listed in the ledger like any other stipulation:

```text
Nobody Is In The Audience  —  1 of 1 steps hold
    stipulated  audience(issue) = {}
   1. open an issue whose audience is empty            holds
```

As many `where` lines as there are calls to answer, each `where <call> =
<value>`, and each held to what it is for:

- **It needs a `creating`**, because without one there is nothing to wait for.
  Under an act with more than one, each `where` belongs to the `creating` line
  above it, and must name that line's instance — `creating review: Review` with
  `where watchers(review) = {}`, then `creating comment: Comment` with `where
  mentions(comment) = {}`. A `where` naming only another line's instance is
  refused with the line it belongs under.

  An answer may also read another line's instance, whichever line is written
  first: `where mentions(comment) = {review}`. It is weighed once both the
  comment and the review this act makes exist — a turn later, if a reaction
  makes the review — and never against whatever `review` named before the act.
  If the act never makes a review, the answer is refused on the act's line
  rather than given about something else.
- **It is a call, never a field.** What the act writes into what it makes is
  what the specification says, and overruling it mid-act would be a `then` that
  cannot fail. `stipulate` it after the act if that is really what you mean.
- **It names the caught instance** — `audience(issue)`, `muted(issue, repo)`,
  `reach({issue, other})`. An answer about anything else can be said with
  `stipulate` before the act, and is refused here so there is one place to say
  it.
- **It answers for that instance and no other.** An act that makes two issues
  has its first caught and answered; the second's audience is still nobody's
  answer, and the step stays undecided, with a remark beside the act saying
  the call was asked of something the answer is not about.
- **The rule that makes the instance cannot read it.** A rule that creates the
  issue and asks `audience(issue)` in its own `ensures` asked before the answer
  existed; the step stays undecided, and the remark beside the act says so.
- **Its arguments are read when the instance is made.** `reach(issue.repo)`
  reads `issue.repo` as it stood then; a field the cascade sets later is not
  what the answer is about.
- **Its words are not checked.** A bare word in the value is a word, as it is
  in a `stipulate` about a call: `{rpo}` is a set holding the word `rpo`, not
  the repo.
- **Nothing made, nothing listed.** An act that makes nothing of the kind, or
  that its surface refuses, answered no call, and the ledger does not claim it
  did.
- **An answer with no value is refused**, as in `given`: `where audience(issue)
  = repo.name` with no `name` set is undecided on the act's line, and not
  listed. It is one of the step's lines, not an aside: a step whose act held
  is still undecided over an answer it could not give.

Written as a `stipulate` after the act instead, the answer still lands — a later
act may ask the same question — but the step stays undecided, and when what the
act set off asked that very call the walk says why beside the line rather than
leaving it to look like the next line answers it:

```text
        remark  stipulate audience(issue) = {}
          said after the act that made `issue`, so nothing the act set off could read it — to answer `audience(issue)` for what it set off, write `where` under `creating issue: Issue`
```

**Every stipulation is reported, first and always.** An agent can make any
journey pass; it cannot make one pass invisibly.

## What comes back

Seven verdicts, and telling them apart is the whole point.

| Verdict | Means | In the report |
|---|---|---|
| **holds** | the spec does this | ✓ |
| **refused** | the spec does something else | ✗ |
| **unspecified** | the spec has not got this yet | + |
| **unexposed** | it happens, and nobody is shown it | ⊘ |
| **undecided** | this tool could not tell | ◈ |
| **remark** | worth a look | · |
| **miswritten** | the journey is written wrong: fix it there, not in the spec | ✎ |

**miswritten is about the journey, not the spec.** A step whose actor nobody
cast, a `then` or `sees` reading a path through a name nobody in the journey
is (`then bob.open_loan_count = 0` with no `bob`), an `in` naming nothing the
journey has, a `uses:` or `after:` naming no
journey, journeys standing on each other in a circle, a refused `uses:` line, a
world line naming somebody the journey casts later, a cast member or `given`
instance of a kind the spec does not declare. The test is where the fix is: no
change to the specification would make these lines hold, or the journey cannot
be set up as written. The last is the cast and `given` types: declaring the type
would also make the line hold, but a cast presumes a kind of thing where a step
demands one, so the verdict points at the line that presumed it. They used to read **unspecified**, which sent an author
into the `.allium` files for a typo in the `.journey` one and swelled the count
a team reads as "what the spec still lacks" with journey typos. What a step
*demands* that the spec has not got — a surface, a rule, a field, a state, an
argument count — is still **unspecified**: that is the backlog, and a journey is
written before it is met.

A journey's verdict is the worst of its lines and of what it stands on — a
ground that is miswritten counting as undecided, because the fault is in that
journey's file and not this one's — in this order, worst first: **miswritten**, **refused**, **unspecified**,
**unexposed**, **undecided**, **remark**, **holds**. Miswritten is first
because every other verdict is an answer about the spec, and a journey written
wrong has had its other lines answered against a journey that is not the one
its author meant — a refusal beside a `uses:` line that handed over nobody is
not yet a conclusion about the specification, and stating it as the journey's
verdict would be. It is also the fix to make before any other can be read.
Then the three that fail a strict run, and only then undecided, which does not:
ranked above unexposed, one undecided line would hide an unexposed one from the
strict gate. The browser's tally counts each in its own row, so the spec's
backlog is never swelled by the journey's faults.

A step marked **remark** is an act no rule waits for: not a failure, and not
the spec supporting anything either, so it is not counted in "N of M steps
hold". A remark `check` makes about a line — a bare word no rule compares, an
emission some listener cannot bind — is not a step's verdict at all: it is an
aside, shown under the step, and a step whose every line holds still holds
beside one.

The three that are not "holds" are three different pieces of work. "The spec
forbids this", "the spec has never heard of this" and "this tool could not tell"
send you to three different places, and a report that called all of them
*failed* would send you to change a specification that is not wrong.

**undecided is not a polite no.** An expression this simulator cannot evaluate —
a field nobody stated, a name nobody bound — comes back undecided
with the sub-expression that could not be settled, never as false.

**A collection a journey filled in is asked about member by member.**
`box.items.all(i => i.kind = a)` and `box.items.any(i => i.kind = b)` are
computed over whatever the set holds — a `stipulate box.items = {x, y}`, a
relationship the spec computes, or every instance of a type — by the same
three-valued rules as `and` and `or`. So one member that settles the answer
settles it: a `b` among the items makes `all … = a` false whatever the others
are, and an empty set makes `all` true and `any` false. Only when nothing
settled it does a member nobody described leave the step undecided, and the
reason names that member's field: `` `Item#2` has no `kind` set — in `i.kind` ``.
A relationship is only as complete as what decides it: with
`items: Item with box = this`, an item whose `box` nobody stated may or may
not be in the box, so the items it does hold can refute `all` (or satisfy
`any`) but cannot settle it by agreeing — that comes back undecided, naming
the field nobody stated. `for i in box.items: …` reads the same way, and so do
`box.items.count`, which is then not known at all; `x in box.items`, which a
member it holds settles and nothing else does; and `exists`, which one member
settles and none does not. As a postcondition, `for i in box.items:` applies
its clauses to the items it holds and says the rest were not applied, so the
act is undecided.
Write the quantifier the spec means rather than a black-box predicate a
journey then has to stipulate — the predicate hides the logic the journey was
meant to check.

**A word one rule hands the next.** `ensures: Finish(repo, cancel)` passes a
word nothing binds. When the spec declares it as a state — `enum Ending {
cancel | fail }`, or a field's inline `cancel | fail` — the rule waiting on
`Finish` receives that state, so its `how = cancel` is decided and a
`may_close(repo, how)` it calls is answered by `stipulate may_close(r, cancel)`.
A word the spec does **not** declare stays undecided: a trigger's parameters
carry no types, so nothing else says the word is a state rather than something
this simulator does not model. Declare the enumeration and the chain decides.

**A word a definition returns.** `status_now: if status = waiting: waiting
else: running` returns a bare word, and inside an entity's definition a word
the spec declares as a state — in any enumeration, or any field's inline
`waiting | running` — is that state. So `status_now` is `waiting`, and
`stale: status_now != status` is decided. A word no enumeration declares stays
undecided and names itself (*nothing is bound to `paused`*). Outside a
definition a bare word is still read as a state only where a comparison's
other side is one, a rule hands it on as above, or it is a member of a set
written out, as below — with one exception that follows from how a filter is
read: inside `Runs where …` in a rule or an invariant, each run is `this`, so
the run's own unset fields and declared words are read there exactly as in a
definition.

**A word in a set written out.** `for k in {a, b}:` with `enum Kind { a | b }`
ranges over the two states, so the clauses inside are applied once with `k` as
`a` and once as `b`; `[b, a]` is the same, in that order. Each member is put to
the test a definition's word is: declared as a state somewhere in the spec set,
and not a name already in scope — a rule parameter, a `let`, a field of `this`
whether set or not. A name in scope is what it holds; a word declared nowhere
stays undecided and names itself, so `for k in {a, c}`, with `c` declared
nowhere, says *`for k in {a, c}` may be missing members it could not decide on
(nothing is bound to `c`)*, and the step is undecided. So does a member bound
to a value nobody knows: `let x = box.preferred` with `preferred` unset makes
`{x, b}` say *`x` is bound to a value nobody knows* rather than read as a set
of two. A set that is one side of a comparison — `requires: kind in {a, b}` —
is read by the comparison's rule instead: once one member is a state, the other
unbound words are read as states too, declared or not.

**A comparison with an undecided side is undecided.** `copy.status =
available` reads `available` as a state because the other side is one. That
reading is never given to a name that already means something: one of the
entity's own fields nobody set, a computed field that came back undecided, a
rule parameter nobody passed, or a name bound to something undecided — nor,
inside a filter, one of the *element's* fields: on a shelf, `docs where status
= active` over a doc with no `status` is undecided, not a doc whose status is
the state `status`. Each of those is a value nobody knows, so `other != status`
with `other` unset is undecided and says *`` `r` has no `other` set ``* — not
`true` because the state `other` is not `waiting`. A field spelled like a state
is still the field.

**What an act set off counts too.** A rule one hop down a chain that could not
be decided is on no line of the journey, so the act that set it off is
undecided even when its own rule fired, and says which rule and why:

```text
r does Halt(r) on Settings
  what it set off: `Halted` could not be decided: nothing is bound to `abort` — in `abort`
```

Every refusal after it in the same step is undecided with it, and the step does
not hold, whichever way a `then` about what `Halted` would have written comes
out — a *yes* about a field included, because the world it was read from is
not one the act leads to. A later step is not softened: it reads the world as
the walk left it, and a refusal there stays a refusal. The step that acted is the one that says
something was undecided, so look there first.

**`??` and `+` between strings are evaluated.** `a ?? b` is `a` when `a` is
set, and `b` when `a` is null — the same answer as `if a != null: a else: b`,
and like that `if`, `b` is only read when it is reached. When nobody said
whether `a` is null — a field never set, a call nobody answered — neither
side is the answer, and the line is undecided naming `a`: taking `b` would be
reading *unknown* as *null*. `"a" + " " + extra` concatenates; `+` between a
string and anything else, and `-`, `*`, `/` between strings, are undecided
and say which two kinds of value met — *`` `+` is not defined between a string
and an integer ``*, or *a string and a duration*, and so on — because which
spelling a number would take is a choice the spec did not make. A name bound
by a `let`, or a field read bare inside a computed field, carries the reason
it is undecided to wherever it is read.

`all` and `any` are the two methods that take a lambda here. Any other —
`items.filter(i => …)` — and a lambda anywhere else is still undecided, with
the reason *a lambda is not simulated*.

## Running them

```sh
allium-journey walk specs/ journeys/          # JSON, one document per file
allium-journey walk specs/ journeys/ --text   # for a person
allium-journey check specs/ journeys/         # the static half, no world
allium-inspect --journeys journeys/ specs/    # in the browser
```

Exit `0` nothing to say, `1` something reported, `2` nothing to read. `--report`
exits 0 anyway, which is the mode a journey is *written* in: the steps the spec
cannot support are the backlog, not an error. A journey that is **miswritten**
is not backlog, so `--report` does not excuse it, as it does not excuse one
that will not parse: there is no answer to read from it yet. In the JSON it is
an `error`, code `allium.journey.miswritten`; the backlog stays a `warning`.
`allium-inspect --check` without `--strict` fails on it for the same reason.

In `walk`'s JSON, every line of a journey that did not hold is a diagnostic at
that line, with why: a step's clauses, and what sits above the steps — a
`uses:` or `after:` line naming no journey, or refused what it hands over, a
cast member the spec cannot supply, a `given` the walk could not write. A
journey it stands on that did not hold is a diagnostic on the `uses:` or
`after:` line that named it, saying how it came out; why is in that journey's
own diagnostics, at its own lines and in its own file's document, never
repeated at a line of this one.

`check` gives the same diagnostics for a journey's own steps and cast, refuses
a `uses:` line handing over a name its journey never binds, and says a `uses:`
or `after:` naming no journey, and a circle the journey is in, on the line that
wrote it — so `check --report` fails on those as `walk --report` does. It walks
no journey, so a used journey that did not hold is `walk`'s to report. There a
ground that is miswritten is an `info` diagnostic, `allium.journey.undecided`,
on the line that named it: the error is in that journey's own document.
