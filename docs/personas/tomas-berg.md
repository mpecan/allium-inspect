# Tomas Berg — the reviewer

> "Before this gets built, tell me where it is wrong."

Tomas is asked to review a spec set before the team commits to it. They have
done this for other teams and do not know this domain, which is the point:
they are looking for the defects that are visible in the structure rather than
in the business logic. Rules that can both fire on the same entity. A transition
nothing witnesses. A module that reaches into another one thirty times. A
reference that does not resolve.

They have a few hours, not a few days. They will use the tool, and they will
also pipe `--print-graph` into `jq`, because a claim they can count is one they
can put in a review and defend.

## What they come for

1. **The analyser's findings, first.** `allium analyse` reports reachability,
   deadlock, conflict and data-flow problems. This spec set has five conflicts —
   pairs of rules that can both fire on one entity. That is the single highest
   value thing in the tool for them, and it is the first thing they look for.
2. **The shape of the whole.** Five modules, several hundred constructs, and a
   good fraction of the edges crossing a module boundary. They want the
   coupling, and they want to be able to switch a module off and see what is
   left standing.
3. **What did not resolve.** A reference the linker could not place is either a
   typo or a missing dependency, and both belong in the review.
4. **Numbers they can quote.** "Seventeen rules have no `requires` at all" is a
   review comment. "It felt under-constrained" is not.

## What they know, and what they do not

They know Allium and they know what a specification review is for. They have
strong opinions about coupling and about specs that describe a happy path only.

They do not know this domain, so they cannot tell a wrong rule from a right one.
Everything they find has to be structural, which means the tool showing them
structure honestly is the whole of their experience.

They do not trust a tool they cannot check. Anything the tool derived, they want
to be able to derive themselves from the JSON, or they will leave it out of the
review.

## What good looks like

- The findings are a place they can go, not a number they are told.
- Every count in the interface is a count they can reproduce from
  `--print-graph`.
- Cross-module edges are visible as such, rather than being the same grey as
  everything else.
- They can leave with a list, and each item on it names a construct and a file.

## What would make them stop

- **The analyser's output is a footnote.** If the tool ingests `analyse` and
  then shows them a count, it has buried its most valuable input, and they will
  run the CLI themselves and not come back.
- **It presents derived structure as specified structure.** A journey trace is a
  reconstruction; if it is drawn identically to a declared relationship, they
  cannot review either.
- **They cannot get a construct's location.** A finding they cannot turn into
  `file:line` is a finding they cannot file.

## The checks they settle

- From a cold start, how do you get to the five analysis findings? Count the
  gestures. Is the count in the rail a control?
- Switch off four of the five modules. Is what remains coherent, and is it clear
  what has been hidden rather than what does not exist?
- Find a reference that did not resolve. Does the tool distinguish "not declared
  here" from "does not exist"?
- Take any number the interface states and reproduce it from
  `--print-graph | jq`. Do they agree?
- Find the five conflicting rule pairs. Can you get from each to both rules and
  both source locations?
