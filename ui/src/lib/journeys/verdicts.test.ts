import { describe, expect, it } from "vitest";

import type { Verdict } from "../api/Verdict";
import { BRIEF, MARK, MEANING, beneath, needsAttention, ownNotes, tally, worst } from "./verdicts";

const ALL: Verdict[] = [
  "specified",
  "undecided",
  "refused",
  "unspecified",
  "miswritten",
  "unexposed",
  "remark",
];

describe("MARK", () => {
  it("gives the three kinds of not-passing three different marks", () => {
    // The distinction this whole feature exists to draw. "The spec forbids it",
    // "the spec has never heard of it" and "this tool could not tell" are three
    // different pieces of work, and a reader who sees one glyph for all three
    // will go and change a specification that is not wrong.
    const marks = [MARK.refused, MARK.unspecified, MARK.undecided];
    expect(new Set(marks).size).toBe(3);
  });

  it("marks only the two gaps the same, because they are the same kind of gap", () => {
    expect(MARK.unspecified).not.toBe(MARK.unexposed);
  });

  it("gives a journey written wrong a mark and words no verdict about the spec has", () => {
    // A refused `uses:` line or a cast nobody can supply used to read "the
    // spec does not have this yet", and sent its author into the `.allium`
    // files for a typo in the `.journey` one.
    for (const other of ALL.filter((verdict) => verdict !== "miswritten")) {
      expect(MARK.miswritten).not.toBe(MARK[other]);
      expect(MEANING.miswritten).not.toBe(MEANING[other]);
      expect(BRIEF.miswritten).not.toBe(BRIEF[other]);
    }
    expect(MEANING.miswritten).toMatch(/journey/);
    expect(MEANING.miswritten).not.toMatch(/the spec does not have/);
  });

  it("has a mark and a meaning for every verdict the server can send", () => {
    // A verdict added to the Rust enum and not here renders as undefined, which
    // shows as a blank cell rather than as an error.
    for (const verdict of ALL) {
      expect(MARK[verdict]).toBeTruthy();
      expect(MEANING[verdict].length).toBeGreaterThan(8);
    }
  });

  it("says what each verdict means without using the word failed", () => {
    // A journey is written before the spec it demands, so most of these are
    // ordinary states of work in progress. Wording them as failures would make
    // the view read as a broken test suite.
    for (const verdict of ALL) {
      expect(MEANING[verdict]).not.toMatch(/fail|error|wrong/i);
    }
  });
});

describe("needsAttention", () => {
  it("leaves a holding line and a remark alone", () => {
    expect(needsAttention("specified")).toBe(false);
    expect(needsAttention("remark")).toBe(false);
  });

  it("flags every verdict a reader has to do something about", () => {
    for (const verdict of ["miswritten", "refused", "unspecified", "unexposed", "undecided"] as const) {
      expect(needsAttention(verdict)).toBe(true);
    }
  });
});

describe("tally", () => {
  it("counts each verdict and drops the ones nothing carries", () => {
    const counted = tally(["specified", "specified", "refused"]);
    expect(counted).toEqual([
      { verdict: "refused", count: 1 },
      { verdict: "specified", count: 2 },
    ]);
  });

  it("puts what the spec forbids before what it never said", () => {
    // Both fail and a reader can only act on one at a time. A refusal is a
    // disagreement about behaviour that is specified; the rest are gaps.
    const counted = tally(["specified", "undecided", "unspecified", "refused"]);
    expect(counted.map((entry) => entry.verdict)).toEqual([
      "refused",
      "unspecified",
      "undecided",
      "specified",
    ]);
  });

  it("counts a journey written wrong apart from what the spec lacks, and first", () => {
    // The count a team reads as "what the spec still lacks" must not be
    // swelled by journey typos — and the journey's own fault is the one to fix
    // before any other line can be read.
    const counted = tally(["unspecified", "miswritten", "refused", "miswritten"]);
    expect(counted).toEqual([
      { verdict: "miswritten", count: 2 },
      { verdict: "refused", count: 1 },
      { verdict: "unspecified", count: 1 },
    ]);
  });

  it("counts nothing as nothing", () => {
    expect(tally([])).toEqual([]);
  });
});

describe("worst", () => {
  it("reports the worst verdict in the list, whichever end it is at", () => {
    expect(worst(["specified", "refused"])).toBe("refused");
    expect(worst(["refused", "specified"])).toBe("refused");
    expect(worst(["specified", "undecided", "specified"])).toBe("undecided");
  });

  it("ranks every pair the same way round either way round", () => {
    const order: Verdict[] = [
      "miswritten",
      "refused",
      "unspecified",
      "unexposed",
      "undecided",
      "remark",
      "specified",
    ];
    for (const [at, worse] of order.entries()) {
      for (const better of order.slice(at + 1)) {
        expect(worst([better, worse])).toBe(worse);
        expect(worst([worse, better])).toBe(worse);
      }
    }
  });

  it("calls an empty journey specified rather than inventing a complaint", () => {
    expect(worst([])).toBe("specified");
  });
});

describe("beneath", () => {
  // A journey on one written wrong has nothing of its own to fix: it could
  // not be decided. Everything else carries up as it is.
  it("sees a ground written wrong as undecided, and nothing else differently", () => {
    expect(beneath("miswritten")).toBe("undecided");
    for (const verdict of ["specified", "undecided", "refused", "unspecified", "unexposed", "remark"] as const) {
      expect(beneath(verdict)).toBe(verdict);
    }
  });
});

describe("ownNotes", () => {
  // One for one: a note said here and also carried up from below is said here once.
  it("takes out what was carried up, once each", () => {
    const note = (line: number) => ({ line, verdict: "miswritten" as const, about: "x", detail: null });
    expect(ownNotes([note(1), note(2), note(2)], [note(2)])).toEqual([note(1), note(2)]);
    expect(ownNotes([note(1)], [])).toEqual([note(1)]);
  });
});
