# Priya Raman — the implementer

> "The spec says this exists. What am I on the hook for?"

Priya is building the delivery module against a spec they did not write. Their
job is to make the code satisfy it and to prove that it does. They run `allium
propagate` to generate the test scaffolding, and the obligations it produces —
712 of them across this spec set, in 22 categories — are their actual backlog.

They are the persona with the most concrete relationship to the tool: they are
looking up facts, one at a time, dozens of times a day, in the middle of writing
code. Every second between "I need to know the type of `expires_at`" and knowing
it is a second they are not writing code.

## What they come for

1. **Field-level truth.** What fields does `OutboxEntry` have, what are their
   types, which are derived, which is the identity? They need the answer to be
   exact, because they are about to write it into a struct.
2. **Their obligations for one construct.** Not all 712 — the ones this entity
   or this rule owes, so they can check them off. "Verify transition queued →
   settled on `OutboxEntry.status` is reachable via a witnessing rule" is a test
   they have to write.
3. **The source, immediately.** They have a name and need the lines. They would
   otherwise `rg 'entity OutboxEntry'` and open the file; the tool is only worth
   using if it is faster than that, and it must land on the right line.
4. **What touches this.** Before changing how a field is written, they need the
   rules that write it and the invariants that constrain it. That set spans
   modules and does not appear in any one view.

## What they know, and what they do not

They know the codebase and their own module. They read Allium well enough to
work from it, and they know what an obligation is because a generator hands them
one.

They do not know the other four modules. A reference to `membership/Group` is
a name, not a thing, and they need to get from the name to the definition
without knowing which file it is in.

They do not know which of the 22 obligation categories matter for what they are
doing right now, and a flat list of 712 is not a backlog, it is a wall.

## What good looks like

- Name in, definition out, in one gesture, wherever it lives.
- The obligations attached to the thing they are about, not in a separate report.
- Types shown as the spec writes them — `Set<identity/Device>`, not `Set`.
- They can get from a field to every rule that writes it without reading all 112
  rules.

## What would make them stop

- **It is slower than `rg`.** That is the whole bar. If they have to pan a
  canvas to find a box they already know the name of, they will use the editor.
- **It shows them a truncated type and makes them open the file anyway.** Then
  it has cost them a context switch and given them nothing.
- **The obligations are only a number.** A count they cannot act on is a
  reminder that they have work they cannot see.

## The checks they settle

- Time it: from a cold canvas, how many gestures from knowing the name
  `OutboxEntry` to reading its fields? To reading its source?
- Pick a field whose type is a qualified generic. Is the type readable in full
  anywhere in the tool, or only truncated?
- Select an entity. Are its obligations there, are they legible, and is it
  obvious which are about it rather than about its module?
- Take a field and find every rule that writes it. What does that cost?
- Follow a cross-module reference from a field to its definition. Does the tool
  take you, and does it bring the module back if it was switched off?
