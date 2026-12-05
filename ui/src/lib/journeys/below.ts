// What a journey stands on stood on: every level of a chain, under one row.
//
// The verdict carries up — a failure two levels down caps the journey on top —
// but where it happened does not, and the Stands on card names only the
// journeys this one names. Built from `Ground.under`, which is each journey
// below as it came out *under this one*: walked in the world the uses before
// it left, on this walk's clock. Not from each journey's own walk — walked
// alone a journey starts from nothing and may hold where here it did not,
// which would put a chain that held under a row that did not.
//
// The walker refuses a circle rather than walking it, so there is no circle
// here to stop at. What is stopped at is a journey reached twice that came
// out the same both times: unfolded every time, a few diamonds make a list
// nobody can read, and the second says nothing the first did not.
//
// Kept out of the component so that can be tested without mounting anything.

import type { Ground } from "../api/Ground";
import type { Outcome } from "../api/Outcome";
import type { Verdict } from "../api/Verdict";
import type { Walk } from "../api/Walk";
import { worst } from "./verdicts";

/**
 * Whether a note is one of this use's refusals. By line *and* by what it says:
 * a note a used journey made carries a line number from its own file, and the
 * same number on a different line is not this use's business.
 */
export function refuses(ground: Ground, note: Outcome): boolean {
  return note.line === ground.line && ground.refused.includes(note.detail ?? note.about);
}

/**
 * How one use came out, with any refusal of its own line counted: a use whose
 * journey held but whose line asked for a name it does not have did not give
 * the journey standing on it what it asked for.
 */
export function useVerdict(walk: Walk, ground: Ground): Verdict {
  return worst([
    ground.verdict,
    ...walk.notes.filter((note) => refuses(ground, note)).map((note) => note.verdict),
  ]);
}

/**
 * The same for a use further down, whose line is another journey's and whose
 * notes are not in this walk. It carries the refusals' words and not their
 * verdicts; every refusal of a `uses:` line is the journey file's to fix
 * (`refused` in `grounds.rs`), so a refused line is written wrong.
 */
export function underVerdict(ground: Ground): Verdict {
  return worst([ground.verdict, ...(ground.refused.length > 0 ? (["miswritten"] as const) : [])]);
}

/**
 * Whether a journey somewhere under this one is written wrong, as
 * `Ground::written_wrong_below` says it. One floor up that is undecided, which
 * is right for the verdict and wrong for the words: it is a journey file to
 * fix, not somewhere the specification does not support.
 */
export function writtenWrongBelow(ground: Ground): boolean {
  return (ground.under ?? []).some((under) => under.verdict === "miswritten" || writtenWrongBelow(under));
}

/** `2 of 3 steps held`. */
export function stepsHeld(ground: Ground): string {
  return `${ground.held} of ${ground.of} ${ground.of === 1 ? "step" : "steps"} held`;
}

/** `user as ines, loan as first`: what a use asked for, as written. */
export function asked(ground: Ground): string {
  return ground.asked.map((handed) => `${handed.from} as ${handed.to}`).join(", ");
}

/**
 * A use's link, read out whole: which journey, which names, how it went.
 * Starting with what the link shows, so a reader saying "click SignsUp" to
 * voice control reaches it; and saying "refused", which is otherwise only a
 * line through the names.
 */
export function useLabel(ground: Ground): string {
  const names = asked(ground);
  const said =
    names === ""
      ? ""
      : ground.refused.length > 0
        ? `, asked for ${names}, refused`
        : `, used with ${names}`;
  return `${ground.journey}${said}, ${stepsHeld(ground)}`;
}

/** One journey under a row, as the journey above it named it. */
export interface Below {
  /** The line of the journey above that named it, and how that one came out there. */
  ground: Ground;
  /** How it came out for the journey above, that line's refusals counted. */
  verdict: Verdict;
  /**
   * Whether what it stood on is left unlisted because another way down
   * already listed this journey, come out exactly the same.
   */
  above: boolean;
  under: Below[];
}

/**
 * What makes two times a journey was reached the same: everything but the
 * line that named it, which differs from one way down to another without
 * changing what the journey did.
 */
function sameness({ line: _line, ...rest }: Ground): string {
  return JSON.stringify(rest);
}

/**
 * Everything under one row of Stands on: what the journey `ground` names stood
 * on, as it came out there, and so on down, in the order each was walked.
 */
export function below(ground: Ground): Below[] {
  const seen = new Set<string>();
  const down = (grounds: Ground[]): Below[] =>
    grounds.map((next) => {
      const verdict = underVerdict(next);
      const key = sameness(next);
      // Only one with something under it is worth stopping: a repeat with
      // nothing to unfold says as much as "listed above" does, more plainly.
      if (seen.has(key) && (next.under?.length ?? 0) > 0) {
        return { ground: next, verdict, above: true, under: [] };
      }
      seen.add(key);
      return { ground: next, verdict, above: false, under: down(next.under ?? []) };
    });
  return down(ground.under ?? []);
}

function every(rows: Below[]): Below[] {
  return rows.flatMap((row) => [row, ...every(row.under)]);
}

/** How many journeys `rows` name, each once however often it was reached. */
function journeys(rows: Below[]): number {
  return new Set(rows.map((row) => row.ground.journey)).size;
}

/** How many journeys a row stands on beyond itself, each once. */
export function moreBelow(rows: Below[]): number {
  return journeys(every(rows));
}

/**
 * How many of those did not hold, each once — leaving out one written wrong,
 * which is the journey file's to fix rather than the specification's to
 * support, as the card above says them apart; and one undecided only because
 * a journey under it is written wrong, which is the same fix one floor down.
 */
export function failingBelow(rows: Below[]): number {
  return journeys(
    every(rows).filter(
      (row) =>
        row.verdict !== "specified" &&
        row.verdict !== "miswritten" &&
        !(row.verdict === "undecided" && writtenWrongBelow(row.ground)),
    ),
  );
}

/** How many of those are written wrong, each once. */
export function wrongBelow(rows: Below[]): number {
  return journeys(every(rows).filter((row) => row.verdict === "miswritten"));
}
