// How a journey verdict is shown.
//
// Kept out of the component so it can be tested without mounting anything, and
// because the mapping is a decision rather than markup: which of the seven
// verdicts share a glyph is the same question as which of them a reader should
// treat the same way, and the answer is "none of them".

import type { Outcome } from "../api/Outcome";
import type { Verdict } from "../api/Verdict";

/** The glyph kind each verdict is drawn with. */
export const MARK = {
  specified: "true",
  undecided: "unknown",
  refused: "false",
  unspecified: "unspecified",
  miswritten: "miswritten",
  unexposed: "unexposed",
  remark: "info",
} as const satisfies Record<Verdict, string>;

/**
 * A verdict in a word or two, for a box on the journeys map whose rows are too
 * narrow for a sentence. Kept beside `MEANING` so the two cannot drift apart.
 */
export const BRIEF = {
  specified: "holds",
  undecided: "undecided",
  refused: "spec differs",
  unspecified: "not in spec",
  miswritten: "fix journey",
  unexposed: "not shown",
  remark: "remark",
} as const satisfies Record<Verdict, string>;

/**
 * What each verdict means, in the reader's terms rather than the tool's.
 *
 * The wording matters more here than anywhere else in the interface. Four of
 * these seven are ways of not passing, and a reader who reads them all as
 * "failed" will go and change a specification that is not wrong. One of them
 * is not about the specification at all: `miswritten` is the journey file's
 * to fix, so it says where to go rather than what is missing.
 */
export const MEANING = {
  specified: "the spec does this",
  undecided: "this tool could not tell",
  refused: "the spec does something else",
  unspecified: "the spec does not have this yet",
  miswritten: "fix this in the journey, not the spec",
  unexposed: "it happens, and nobody is shown it",
  remark: "worth a look",
} as const satisfies Record<Verdict, string>;

/** Whether this verdict is one a reader has to do something about. */
export function needsAttention(verdict: Verdict): boolean {
  return verdict !== "specified" && verdict !== "remark";
}

/**
 * The verdicts in a journey, worst first, with how many carry each.
 *
 * What the list badge shows. A journey with one unsupported step among nine is
 * not summarised by "nine steps", and it is not summarised by "failed" either
 * — the useful sentence is which kind of gap, and how much of it.
 *
 * The same order as the Rust `worst`. A journey written wrong comes first:
 * every other line was answered against a journey that is not the one its
 * author meant, and it is the fix to make before any of them can be read.
 */
export function tally(verdicts: Verdict[]): { verdict: Verdict; count: number }[] {
  const ORDER: Verdict[] = [
    "miswritten",
    "refused",
    "unspecified",
    "unexposed",
    "undecided",
    "remark",
    "specified",
  ];
  return ORDER.map((verdict) => ({
    verdict,
    count: verdicts.filter((each) => each === verdict).length,
  })).filter((entry) => entry.count > 0);
}

/** The worst verdict among `verdicts`, in the order a reader cares about them. */
export function worst(verdicts: Verdict[]): Verdict {
  return tally(verdicts)[0]?.verdict ?? "specified";
}

/**
 * What a verdict below a journey makes of the journey standing on it: the
 * Rust `beneath`. Written wrong down there is undecided up here — the fault is
 * in another journey's file, so this one has nothing to fix, and whether the
 * spec supports it is not known until that file is fixed.
 */
export function beneath(verdict: Verdict): Verdict {
  return verdict === "miswritten" ? "undecided" : verdict;
}

/**
 * The notes a journey said on its own lines: `notes` with what was `carried`
 * up from a journey below taken out, one for one, as `Walk::own_notes` does.
 */
export function ownNotes(notes: Outcome[], carried: Outcome[]): Outcome[] {
  const left = [...carried];
  return notes.filter((note) => {
    const at = left.findIndex(
      (said) =>
        said.line === note.line &&
        said.verdict === note.verdict &&
        said.about === note.about &&
        said.detail === note.detail,
    );
    if (at === -1) return true;
    left.splice(at, 1);
    return false;
  });
}

