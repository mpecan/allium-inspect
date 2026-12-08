# allium-inspect

A local tool that reads a spec set through allium's parser library — the four
documents its CLI prints — and serves an explorable graph, a rule simulator
and a journey runner in a browser. See `README.md` for what it does and
why; this file is about working on it.

## Layout

```
crates/inspect-model   allium output → one linked SpecGraph, its outline/detail split, view projections
crates/inspect-sim     three-valued evaluator, world, step engine
crates/inspect-journey journeys: grammar, static check, and the walk
crates/inspect-server  axum routes (outline, detail on request); the built UI via rust-embed
apps/inspect           args, `.allium-inspect.toml`, a free port, a browser, a watcher
apps/journey           `allium-journey`: the same walk without a browser
ui                     Svelte 5; wire types generated from the Rust by ts-rs
```

## Stipulations

These are the decisions everything else rests on. Changing one is a decision to
make deliberately, not a refactor to make in passing.

### 1. The simulator never guesses

An Allium expression can be true, false, or **undecidable by this simulator**.
The third case is not a defect to be papered over; it is the honest answer, and
`Truth::Unknown` carries the sub-expression and span that could not be settled.

Two failure modes to watch for in any change:

- treating unknown as false — rules get reported blocked by a precondition
  nothing checked;
- treating unknown as true — rules fire that should not have.

Both make the simulator state a conclusion it did not reach, which is worse than
useless in a tool people use to trust a specification.

**An unknown with no reason is indistinguishable from a bug.** Every path that
returns `Value::Unknown` must attach an `Unresolved` saying which sub-expression
and why. `crates/inspect-sim/tests/eval.rs` asserts this as a property.

**A stated, fixed convention may decide, and every use of it is reported.**
There is one, and it is narrow: when calendar months meet fixed time with no
date to anchor them — `1.month < 31.days` — they are weighed at 30 days to a
month and 360 to a year (`calendar::CONVENTION`). The answer is decided, and
it carries an `Assumption` naming the expression, the same way every unknown
carries an `Unresolved`; the assumption reaches the rule panel, the journey
view and `allium-journey walk`. Only an answer that *depends* on the
convention is noted: `12.months = 1.year` and `2.months + 1.day > 1.month`
are exact. A date anchoring the months needs no convention at all:
`closed_at + 13.months` is computed on the calendar, whose origin is fixed —
`now = 0` is 1970-01-01T00:00Z, proleptic Gregorian, UTC, no time zones.
So does a difference of two dates weighed against months: `now - closed_at
>= config.keep` is `closed_at + config.keep <= now`, on the calendar, and the
two spellings fall on the same day. A difference bound by a `let` arrives as
a length alone, and is weighed by the convention, noted.
`crates/inspect-sim/tests/calendar.rs` asserts the noting as a property.

So there is a third failure mode beside the two above:

- deciding by convention without saying so — a convention nobody reports is
  a guess with better manners, and a reader cannot tell it from a computed
  answer.

Adding a second convention is a decision to make here, not in a match arm.

### 2. Determinism is not negotiable

Ordered maps throughout, monotonic entity ids, and `now` is a field the user
advances — never a reading of the system clock. The same world and event produce
a byte-identical outcome.

Everything downstream assumes it: snapshot tests, a shared link, a diff between
two versions of a spec, and mutation testing having any signal at all. `HashMap`
iteration order or `Instant::now()` anywhere in the two pure crates breaks all
four at once.

### 3. Show what the author wrote

Clause and expression text is sliced from the spec source by byte span, never
reconstructed from the AST. The person reading the panel wrote the file; showing
them a normalised spelling of their own rule is a small lie that costs trust.

The one processing applied is dropping `--` comments from the collapsed one-line
form, because a surface's `exposes` block is mostly prose in a real spec and
collapsing it verbatim buries the field list in an essay. The untouched text is
one click away in the source strip.

### 4. Byte offsets are not string indices

The parser counts **bytes**. JavaScript indexes strings in **UTF-16 units**. A
person reading a column expects **characters**. All three agree for ASCII, which
is exactly why conflating them survives every test written against an ASCII
fixture and then puts the highlight a line off on the first spec with an em-dash
in a comment — which is every real spec.

Any test touching spans must build them from byte offsets
(`TextEncoder().encode(text.slice(0, at)).length`), not from `indexOf`.

### 5. Allium is a library, and its binary is a second opinion

All four documents are `allium_parser` calls — allium's own crate, MIT, pinned
exactly in `Cargo.toml` to the version the recordings were made from. Against a
library, an upstream shape change is a **compile error**. Nothing needs to be
installed.

`model` and `plan` go through `AlliumRunner`, and that seam is the whole of
`Command`. `ChosenRunner` answers them from the library, or from a binary when
`--allium` (or `allium` in `.allium-inspect.toml`) names one: a way to see what
the CLI a reader has installed would say. Tests replay recordings through
`MapRunner`.

The library has to print what the binary prints, **byte for byte**. The CLI is
built without serde_json's `preserve_order`, so it prints every object's keys
sorted; this workspace turns `preserve_order` on, and the plan pass reads an
obligation's `detail` in key order. `LibraryRunner` sorts the keys, and
`tests/library_runner.rs` holds it to the recordings. allium-parser does not
export its version, so `ALLIUM_PARSER_VERSION` names it, and a test compares it
with `Cargo.lock`.

Recordings live in `crates/inspect-model/tests/fixtures/cli/` and are stamped
with the CLI version that produced them; a test fails loudly when the installed
version differs. Refresh with `just refresh-fixtures` and **read the diff**.

All four documents are recorded, for two different reasons. `model` and `plan`
are *replayed* by the ingestion and journey tests, and `tests/library_runner.rs`
asserts the library still prints them. `parse` and `analyse` are *compared
against* by `tests/agreement.rs`. Either way the point is that the library we
call still says what the binary a reader runs says — the two must not drift, or
`allium check` and this tool would describe the same file differently.

Hand-built fixtures prove the code does what you believed the CLI emits. Only
recorded output proves the belief was right. Four wrong beliefs have been caught
this way, including `external entity` being its own AST block kind and a
when-guard naming its target `action`. A fifth was caught by the library swap
itself: a diagnostic whose location carried no `file` is discarded whole, and
silently stops badging the construct it is about.

### 6. Ingest all four documents

`model` describes entities and carries no spans. `parse` is the only source of
rules, surfaces, actors, invariants and positions. `plan` supplies the trigger →
rule → entity chain already computed. `analyse` contributes findings. The passes
run in that order per file, and linking runs once over the whole set.

The two halves are typed differently, on purpose. The **evaluator** walks
`allium_parser::ast::Expr` directly — `inspect-sim` has `serde_json` under
dev-dependencies only, and a shape it does not handle is a compile error rather
than a run-time `unknown`. The **ingestion passes** still read the AST as JSON,
because what they want from it is spans and names rather than structure, and a
walker over ~35 typed variants to reach a field name would be more code saying
less. `ingest/clauses.rs` and `ingest/writes.rs` are the two that went typed,
because both actually care about the shape.

Converting the rest is a separate decision and not an obviously good one.

The expression trees go in `Program`, not in `SpecGraph`. The ASTs are an order
of magnitude larger than the graph and only the simulator reads them.

The browser does not get the `SpecGraph` either; `--print-graph` and
`/api/spec` do. It gets an `Outline` (`graph/outline.rs`): every node with a
`NodeSummary` — what its box and the lifecycle view need — and every edge,
diagnostic and finding. A module's full `NodeDetail`, `Prose` and obligations
come from `/api/spec/detail/{module}` when something in it is selected. The two
halves rebuild the graph's nodes exactly, and a test says so — the detail and
prose, that is: the rebuild never reads a summary. What a summary carries is
pinned by `summary_from_detail` and, over the recordings, by reading each
summary against its detail's JSON; a summary that quietly drops something is a
reader shown less than the spec says. Obligations are attached on the server,
each to exactly one construct (`Obligation::owner`: a rule and the trigger named
after it share a name, and the rule owns it), and what attaches to none is
carried as the module's `unattached`, so the join can neither lose one nor list
one twice. That list is real, not defensive: allium plan owes tests to
constructs this tool draws no node for — a `contract`'s signature — and
`payments.allium` in the fixtures declares one so it has an instance. An
obligation's `expression` is located in the source (`ingest/expression.rs`) and
shown as sliced; when it cannot be found, the CLI's text is kept and labelled as
the CLI's, per stipulation 3. Its `detail` (which fields, which two states) is
kept key by key as `PlanFact`s rather than typed: it is the CLI's account, its
shape differs by category, and it is shown as allium plan's words. Every half
carries the `digest` of the inspection (`graph/digest.rs`), the server refuses
a request naming another one with 409, and the UI checks an answer against the
outline on screen *when it arrives* — so text from one version of a spec is
never shown under a picture of another. `SpecGraph` and `Node` deliberately
have no generated TypeScript, so a UI read of `.detail` off something it holds
up front is a type error.

Search is split the same way. Names, kinds and modules are in the outline, so
`ui/src/lib/search.ts` searches them in the browser and keeps answering with
the server gone. The author's text is not, so `/api/symbols`
(`graph/symbols.rs`, after the language server's `workspace/symbol`) searches
it and ranks those matches after every name match. Ranks 0–3 therefore exist
twice, and `crates/inspect-model/tests/fixtures/search-cases.json` is read by
both test suites so the two cannot drift. Case is folded per character with a
map back to the author's bytes (`graph/fold.rs`), and an excerpt goes over the
wire as three strings, never as offsets — stipulation 4.

### 7. Gates must be able to fail

Every gate is driven in both directions by `scripts/gates-selftest.sh`, which
runs inside `just check`. A gate that cannot fail is worse than no gate: it
reports success and suppresses scrutiny.

Shapes that have shipped green-forever in sister repos:

- `find … | while read; do status=1; done` — the body is a subshell, so the
  assignment is discarded and the gate always exits 0. Use `done < <(find …)`.
- `covered=$(grep -c '^DA:' f | grep -v ',0$')` — a *count* piped into a filter,
  so the value is always 1.
- `grep -rql` — `-q` suppresses the list `-l` asks for.

**When you add or change a gate, prove both directions**: construct an input that
must fail, see the non-zero exit, then confirm the clean tree still passes.

### 8. Never edit a shell script while it is running

Bash reads a script incrementally by byte offset. Editing one mid-execution makes
it resume mid-token. This happened here: a 16-minute mutation run completed and
then died in its own scoring step on `cope: command not found`.

### 9. Evidence says which step, or it says nothing

A journey verdict answers *does the specification support this step*. It does
not answer *does the software do it*, and the second is what a reader assumes
they are being told unless the two are kept apart. So they are: separate
counts, separate marks, and separate words in `journeys/evidence.ts`.

The chain is a marker in code, a log a harness appends to, and a seal:

```
// journey: SomebodyMeetsASpecTheyDidNotWrite.3
```

Three rules hold it together, and each exists because the alternative is a
quiet lie rather than an untidiness.

- **`seal` refuses.** A frame naming a step no journey has is a rename half
  done. Dropping it would leave that step reading as never covered.
- **A sealed frame stores the step's words, not a hash of them.** When they
  stop matching, a reader can be shown what the step said then beside what it
  says now. "Digest mismatch" is a fact about the tool, not about the step.
- **The code is scanned as well as the manifest.** Without markers, a harness
  that quietly stopped photographing and a step nobody ever covered leave the
  same trace — none — and the first would be reported as the second. That is
  stipulation 7 one layer out.

A step may be photographed more than once, and a frame's `tags` say what each
picture is *of* beyond which step: `theme: dark`, `platform: ios`. **Named, not
bare**, and that is the whole reason the panel can offer a dropdown: the name
says which pictures are alternatives to each other, so picking `dark` declines
`light` and says nothing about `platform`. A flat `["dark", "ios"]` would leave
a reader to work out which of a pile of words were answers to the same question.

A journey **declares** the ways it should be shown, beside `cast:` and `given:`:

```
shows:
    theme: dark, light
```

That is the difference between evidence a harness happened to produce and
evidence the journey asked for. The control appears before a picture exists,
with the values nothing has answered marked *none yet* — a declaration is a
demand written before the thing it asks for, the same as a step, so it is
reported and is **not** a failure. A tag outside the declaration is: usually a
typo, which without this quietly becomes a second axis nobody meant.

Declaring nothing constrains nothing. A journey with no `shows:` block reads its
axes off whatever the pictures carry and reports no tag, so a set that has never
used this is never suddenly told about every tag it has. Declaring one axis is
opting in to being told about the rest.

The tool never learns what a key means. A picture that says nothing on an axis
is shown whatever is picked on it — silence is not disagreement.

`just walk` is the producer and is **not** in `check`: it needs a browser
downloaded and costs minutes, so it is a decision like `mutants`. The walk
asserts almost nothing on purpose — a journey's verdicts are the assertion, and
a browser test re-litigating them would be a second opinion with no standing.

## Quality gates

| Gate | Recipe | In `check`? |
|---|---|---|
| Format | `just fmt-check` | yes |
| Clippy (denies unwrap/expect/panic outside tests) | `just lint` | yes |
| Doc, warnings denied | `just doc` | yes |
| Tests | `just test` | yes |
| File size — 500 warn, 700 fail; tests exempt | `just file-size` | yes |
| Gate self-test | `just gates-selftest` | yes |
| Generated types in sync | `just types-check` | yes |
| Third-party notice matches the bundle | `just third-party-check` | yes |
| Frontend typecheck and tests | `just ui-check`, `just ui-test` | yes |
| Coverage freshness | `just coverage-fresh` | yes |
| **Mutation debt** | `just mutation-debt` | yes, sub-second |
| Coverage measurement | `just coverage-check` | `check-all` |
| **Mutation run** | `just mutants` | `check-all` |
| Dependency audit | `just deny` | `check-all` |
| **Browser walk** | `just walk` | no |

Every row was checked against `justfile:16` rather than against memory. The
`types-check` row said *yes* for a while and was in neither `check` nor
`check-all` — a gate documented as running and not running, which is the exact
failure stipulation 7 is about, sitting in the table that describes the gates.

**Coverage** has a floor in `scripts/coverage-floor.txt` that `just
coverage-ratchet` raises toward 95% and never lowers. It is enforced by proxy in
the hot path: `coverage-check` writes a receipt, and the sub-second
`coverage-fresh` blocks once HEAD is more than ten Rust-touching commits past it.
So `check` says *coverage was measured recently and cleared the floor*, not
*coverage passes now*; the drift bound is what keeps that gap small.

**Receipts certify sources, not commits.** Both receipts record a fingerprint
of the Rust sources they measured (`rust_fingerprint` in `scripts/common.sh`,
over the same `*.rs` pathspec the drift counters use) beside the commit where
those sources were found. PRs are squash-merged, so on main that commit is
usually gone; the gates then count drift from the oldest commit within
`INSPECT_RECEIPT_SEARCH_DEPTH` (100) Rust-touching first-parent commits that has
the same fingerprint, and say "same Rust sources as". A commit that is present
but not in HEAD's history counts as gone, a fingerprint that is not the Rust at
its own commit fails as inconsistent, a shallow clone is not searched, and no
match or a receipt with no fingerprint still fails.

The consequence to plan for: **the drift budget does not carry across a
squash-merge.** On the branch the receipt's commit exists and up to 10 (coverage)
or 20 (mutation) Rust commits of drift pass; on main only an exact match of the
sources survives. So the receipts must be refreshed *after the last Rust change*
before merging — a review fix after them turns main red. While HEAD's Rust
differs from a receipt's, the gate prints a `NOTE` saying so.

**A branch merged after main moved on lands as sources main never had** — its
change on top of someone else's — so the fingerprint finds nothing. For that, a
receipt written on a branch also records an *anchor* (its merge-base with
`INSPECT_MAIN_REF`, default `origin/main`) and a *delta id* (`git patch-id` of
the zero-context Rust diff from the anchor). On main the gates then find the
commit after the anchor whose own Rust change has that id, and count drift from
it **plus everything between the anchor and it**: the other PRs that landed
first and were never measured with this one. Nothing measured is lost, nothing
unmeasured is forgiven, and a squash whose change differs from what was measured
(a conflict resolved while merging) matches nothing and still fails. After such
a merge `just mutants` scopes its pass from the anchor, so the unmeasured range
is mutated too. This was added after #52 landed behind #53 and #55 and main went
red with a receipt for sources that no longer existed anywhere.

`just mutants` with no Rust changed since a 0-survivor receipt has nothing to
mutate, and re-stamps the receipt onto HEAD if nothing else the run depended on
changed either (`MUTATION_INPUTS` in `scripts/run-mutants.sh`: the crates, the
Cargo files, the specs and journey docs the tests read). A re-stamped receipt
keeps the time the mutants ran and says which commit it was re-stamped from.

**Mutation is a decision, not a step.** It is the strongest signal here —
coverage says a line ran, mutation asks whether any assertion would notice it
changing — and it costs about twenty minutes for a full pass. Run it when the
assurance is worth buying. What runs automatically is the debt gate, which
measures Rust lines changed since the last recorded run (working tree included,
untracked files included) and escalates: silent under 250, warns to 500, blocks
past that or past 20 Rust-touching commits.

A green `just check` therefore says: it compiles, it is linted, its tests pass,
coverage was recently measured, and mutation is not overdue. It does **not** say
the tests would notice the code changing. Only `just mutants` says that.

## Definition of done

1. `just check` exits 0 — the whole recipe, not the part you ran.
2. Tests you wrote ran and passed, and you saw them fail first.
3. No new code is unreachable from a test or a running path.
4. Every new dependency has a one-line rent comment in `Cargo.toml` saying who
   uses it and for what.
5. Anything you could not finish is stated plainly in your summary, not left
   implied by silence.
6. **Anything touching the graph or the simulator has been run in the browser.**
   Not reviewed — run. Three defects shipped past a green suite and were found
   in the first minute of using it: a duplicate list key that unmounted the
   whole canvas, byte-versus-UTF-16 drift in the source panel, and every
   invariant reporting "could not be checked" while the panel claimed to check
   them. `just run crates/inspect-model/tests/fixtures/specs/` is two seconds.

## Words

Journeys, fixtures, specs, docs and comments use gender-neutral language: a
role or a plain noun in names (`SomeoneJoins`, not `SheJoins`), and singular
*they* with the plural verb in sentences (`they borrow it`). The details are in
`docs/journeys/reference.md`, under *Words that fit anybody*.
`crates/inspect-journey/tests/anybody.rs` holds every file in the repository to
it, except what `.gitignore` keeps out and the generated and quoted ones in its
`NOT_OURS` list (`CHANGELOG.md` is written from commit messages) — a gendered
pronoun as a word, or as a piece of a `snake_case` or `CamelCase` name, fails
the suite. Quoting somebody else's words is the one reason to need one:
paraphrase, or name the file and the word in its `ALLOWED` list.

## Commit conventions

- Conventional Commits: `type(scope): description`
- Types: `feat`, `fix`, `docs`, `test`, `refactor`, `chore`, `ci`, `perf`
- Scopes: `model`, `sim`, `journey`, `server`, `app`, `ui`
- Stage explicit paths. Never `git add -A` — it sweeps in whatever else is in
  the tree.
