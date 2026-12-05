import { describe, expect, it } from "vitest";

import type { Ground } from "../api/Ground";
import type { Verdict } from "../api/Verdict";
import type { Walk } from "../api/Walk";
import {
  type Below,
  below,
  failingBelow,
  moreBelow,
  underVerdict,
  useLabel,
  useVerdict,
  writtenWrongBelow,
  wrongBelow,
} from "./below";

function on(journey: string, verdict: Verdict = "specified", ...under: Ground[]): Ground {
  return {
    journey,
    title: journey,
    verdict,
    held: verdict === "specified" ? 1 : 0,
    of: 1,
    line: 2,
    kept: true,
    handed: [],
    asked: [],
    refused: [],
    ...(under.length > 0 ? { under } : {}),
  };
}

function walk(name: string, ...ground: Ground[]): Walk {
  return {
    name,
    title: name,
    cast: [],
    goal: [],
    ends: [],
    line: 1,
    steps: [],
    stipulated: [],
    inherited: [],
    ground,
    notes: [],
    carried: [],
  };
}

/** The rows as `name verdict` lines, indented two spaces a level, with why each stops. */
function outline(rows: Below[], depth = 0): string[] {
  return rows.flatMap((row) => [
    `${"  ".repeat(depth)}${row.ground.journey} ${row.verdict}${row.above ? " (above)" : ""}`,
    ...outline(row.under, depth + 1),
  ]);
}

describe("below", () => {
  it("lists what a journey stood on stood on, every level down", () => {
    const middle = on("Middle", "refused", on("Bottom", "refused", on("Floor")), on("Side"));
    const rows = below(middle);
    expect(outline(rows)).toEqual(["Bottom refused", "  Floor specified", "Side specified"]);
    expect(rows[0]?.ground.held).toBe(0);
    expect(moreBelow(rows)).toBe(3);
    expect(failingBelow(rows)).toBe(1);
  });

  it("has nothing below a journey that stood on none", () => {
    expect(below(on("Middle"))).toEqual([]);
  });

  // The issue the fold exists for: a journey that holds walked alone and not
  // where it was used. What is shown is how it came out *here*, which is what
  // the ground carries; there is no other walk for the fold to read.
  it("shows how a journey came out under this one, not walked alone", () => {
    const row = on("Middle", "refused", on("HasRoom", "refused", on("SomeoneJoins")));
    const rows = below(row);
    expect(outline(rows)).toEqual(["HasRoom refused", "  SomeoneJoins specified"]);
    expect(failingBelow(rows)).toBe(1);
  });

  // Two ways down to one journey that came out the same: listed both times,
  // unfolded once, counted once.
  it("unfolds a journey reached twice and come out the same only the first time", () => {
    const base = () => on("Base", "specified", on("Deep"));
    const rows = below(on("Mid", "specified", on("Left", "specified", base()), on("Right", "specified", base())));
    expect(outline(rows)).toEqual([
      "Left specified",
      "  Base specified",
      "    Deep specified",
      "Right specified",
      "  Base specified (above)",
    ]);
    expect(moreBelow(rows)).toBe(4);
  });

  // Reached twice in two different worlds, the second time is news.
  it("unfolds a journey reached twice that came out differently each time", () => {
    const rows = below(
      on(
        "Mid",
        "refused",
        on("Left", "specified", on("Base", "specified", on("Deep"))),
        on("Right", "refused", on("Base", "refused", on("Deep", "refused"))),
      ),
    );
    expect(outline(rows)).toEqual([
      "Left specified",
      "  Base specified",
      "    Deep specified",
      "Right refused",
      "  Base refused",
      "    Deep refused",
    ]);
    expect(failingBelow(rows)).toBe(3);
  });

  it("counts a journey that does not hold once, however often it is reached", () => {
    const rows = below(on("Mid", "unspecified", on("Base", "unspecified"), on("Other", "unspecified", on("Base", "unspecified"))));
    expect(failingBelow(rows)).toBe(2);
    expect(moreBelow(rows)).toBe(2);
  });

  // The card above says "written wrong" and "does not hold" apart; a summary
  // that called both "does not hold" would send the reader to the spec.
  it("counts a journey written wrong apart from one that does not hold", () => {
    const rows = below(on("Mid", "undecided", on("Wrong", "miswritten"), on("Short", "refused")));
    expect(failingBelow(rows)).toBe(1);
    expect(wrongBelow(rows)).toBe(1);
  });

  // Undecided only because the journey under it is written wrong: that is a
  // journey file to fix, and counting it as not holding sends the reader to
  // the spec.
  it("does not count a journey undecided by one written wrong under it as not holding", () => {
    const rows = below(on("Top", "undecided", on("Mid", "undecided", on("Wrong", "miswritten"))));
    expect(failingBelow(rows)).toBe(0);
    expect(wrongBelow(rows)).toBe(1);
    expect(writtenWrongBelow(on("Mid", "undecided", on("Wrong", "miswritten")))).toBe(true);
    expect(writtenWrongBelow(on("Mid", "undecided", on("Short", "refused")))).toBe(false);
    expect(writtenWrongBelow(on("Wrong", "miswritten"))).toBe(false);
  });

  it("marks a row down for a refusal of the line that named it", () => {
    const refusal = "`Base` binds no `member` to hand over";
    const refused = { ...on("Base"), line: 7, refused: [refusal] };
    const rows = below(on("Mid", "undecided", refused));
    expect(rows[0]?.verdict).toBe("miswritten");
    expect(underVerdict(refused)).toBe("miswritten");
    expect(wrongBelow(rows)).toBe(1);
    expect(failingBelow(rows)).toBe(0);
  });
});

describe("useVerdict", () => {
  it("counts this walk's refusal of the line, and not a note on that line about something else", () => {
    const refusal = "`Base` binds no `member` to hand over";
    const refused = { ...on("Base"), line: 7, refused: [refusal] };
    const mid = {
      ...walk("Mid", refused),
      notes: [{ line: 7, verdict: "miswritten" as const, about: "uses Base", detail: refusal }],
    };
    expect(useVerdict(mid, refused)).toBe("miswritten");
    const other = { ...mid, notes: [{ ...mid.notes[0]!, detail: "something else" }] };
    expect(useVerdict(other, refused)).toBe("specified");
  });
});

describe("useLabel", () => {
  it("says refused aloud, which is otherwise only a line through the names", () => {
    const asked = [{ from: "member", to: "ines" }];
    expect(useLabel({ ...on("Base"), asked, refused: ["no"] })).toBe(
      "Base, asked for member as ines, refused, 1 of 1 step held",
    );
    expect(useLabel({ ...on("Base"), asked, handed: asked })).toBe("Base, used with member as ines, 1 of 1 step held");
    expect(useLabel(on("Base"))).toBe("Base, 1 of 1 step held");
  });
});
