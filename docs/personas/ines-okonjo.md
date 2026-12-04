# Ines Okonjo — the spec author

> "I have just written twenty lines. Tell me what I did."

Ines maintains the specification for a mesh messaging product: five modules,
about 6,700 lines, cross-referenced (`membership/Group`, `identity/Identity`).
They have been writing Allium for eight months and read it faster than they
read the code it describes. Their editor is open on `delivery.allium` all day,
and `allium check` runs on save.

They are the person the language was designed for, and they are the one most
likely to catch the tool being wrong, because they already know the answer to
most of what it shows them. That makes them the hardest reader to satisfy and
the most useful one to satisfy first.

## What they come for

They do not come to browse. They come with a specific thing they just changed
and a specific worry about it.

1. **They added a rule and want to see it join the chain.** `QueueOnSend`
   consumes `MessageSent` from another module. The CLI will tell them it parses;
   it will not tell them the chain now runs surface → trigger → rule → entity →
   trigger across a module boundary. That is a picture, and it is why they open
   a browser at all.
2. **They renamed a field and want to know what broke.** Twelve rules read
   `Message.status`. Grep finds the string; it does not find the three rules
   whose `requires` now compares an enum against a state that no longer exists.
3. **They want the reachability answer they cannot get by reading.** Is this
   rule dead? Can this transition ever fire? `allium analyse` knows. They want
   it attached to the construct rather than in a JSON blob.
4. **They want to check a suspicion in seconds.** "If a member is at their loan
   limit, does `BorrowCopy` actually refuse, or did I write the comparison
   backwards?" That is the simulator, and it is worth opening only if it takes
   less time than reasoning it out.

## What they know, and what they do not

They know the language, the module layout, and their own naming conventions.
They know what `ensures` means and do not need it explained.

They do not know what this tool derived versus what their spec states. That
distinction is the whole trust relationship: a trace is reconstructed from
`provides` and `emits`, not specified, and if the tool ever presents a
derivation as a fact they will stop believing the rest of it.

They also do not know, and should not have to work out, why an expression could
not be evaluated. "Undecided" without a reason is indistinguishable from a bug
in the tool.

## What good looks like

- They save the file and the browser is correct within a second, without
  touching it.
- A rule they just wrote is one search away, not one pan-and-zoom away.
- What the spec says and what the tool worked out are visibly different things.
- The text they read back is the text they wrote, at the byte offsets the parser
  reported.

## What would make them stop

- **It shows them a stale graph.** They save a broken file, the tool keeps
  serving the last good one and says nothing, and they spend ten minutes reading
  a picture of a spec that no longer exists.
- **It normalises their prose.** They wrote a clause across three lines with a
  comment in the middle. A reconstructed one-line version of their own rule is a
  small lie, and they will notice it before they notice anything else.
- **It guesses.** A precondition reported as blocking when nothing evaluated it
  is worse than no simulator.

## The checks they settle

- Edit a spec while the tool is open. Does the browser follow, and how fast?
- Break a spec — remove a closing brace — and save. What does it say, and does
  it still show the last good graph, and is it clear which of the two you are
  looking at?
- Add a rule that consumes a trigger emitted in another module. Does the chain
  join up in the Flow view without a reload?
- Select any clause. Is the text byte-identical to the file, including a clause
  that wraps and a spec containing a non-ASCII character?
- Fire a rule whose precondition reads a derived value. Does it say what it
  could not decide and why, or does it pick a side?
