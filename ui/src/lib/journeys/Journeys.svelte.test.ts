// @vitest-environment happy-dom

import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";

import type { Assumption } from "../api/Assumption";
import type { JourneyReport } from "../api/JourneyReport";
import type { OutlineNode } from "../api/OutlineNode";
import type { Outcome } from "../api/Outcome";
import type { Resolution } from "../api/Resolution";
import type { Verdict } from "../api/Verdict";
import type { Walk } from "../api/Walk";
import type { World } from "../api/World";
import Journeys from "./Journeys.svelte";

/** A world with one member in it, which is all any of these need. */
function world(): World {
  return {
    entities: {
      "Member#1": {
        id: "Member#1",
        entity: "Member",
        module: "lending",
        fields: { name: { kind: "str", value: "Ada" } },
      },
    },
    config: { "lending.loan_limit": { kind: "int", value: 5 } },
    now: 0,
    next_ordinal: { Member: 2 },
    answers: [],
  };
}

function line(
  verdict: Verdict,
  about: string,
  detail: string | null = null,
): Outcome {
  return { line: 4, verdict, about, detail };
}

function walk(
  name: string,
  outcomes: Outcome[],
  stipulated: string[] = [],
  inherited: Walk["inherited"] = [],
  asides: Outcome[] = [],
  assumed: Assumption[] = [],
): Walk {
  return {
    name,
    title: name,
    cast: [
      {
        name: "ada",
        type_expr: "Member",
        entity: "Member#1",
        origin: "cast",
        line: 4,
      },
    ],
    goal: ["they borrow a copy and bring it back"],
    ends: ["the copy is back on the shelf"],
    line: 6,
    steps: [
      {
        number: 1,
        title: "they borrow it",
        line: 8,
        outcomes,
        asides,
        assumed,
        touched: [],
        world: world(),
      },
    ],
    stipulated: stipulated.map((said) => ({ said, through: null })),
    inherited,
    ground: [],
    notes: [],
    carried: [],
  };
}

function report(
  walks: Walk[],
  error: string | null = null,
  evidence: Resolution = { steps: {}, unknown: [], axes: {}, undeclared: [] },
): JourneyReport {
  return {
    evidence,
    files: [
      {
        path: "specs/journeys/lending.journey",
        name: "lending.journey",
        error,
        text: "journey ACopyGoesOut {\n    cast:\n        ada: Member\n\n    1. they borrow it\n}\n",
        walks,
      },
    ],
    holding: walks.filter((w) =>
      w.steps.every((s) => s.outcomes.every((o) => o.verdict === "specified")),
    ).length,
    total: walks.length,
  };
}

describe("Journeys", () => {
  it("tells a reader how to load journeys when none are loaded", () => {
    // The state most people meet first, and a blank panel would read as "you
    // have none" rather than "you did not ask for any".
    render(Journeys, { report: report([]), failure: null });
    expect(screen.getByText(/--journeys/)).toBeTruthy();
  });

  it("counts what holds rather than what does not", () => {
    // A journey is the demand written first, so most of it not being supported
    // yet is the ordinary case. Leading with a failure count would frame
    // ordinary progress as a broken build.
    render(Journeys, {
      report: report([walk("A", [line("specified", "then x = 1")])]),
      failure: null,
    });
    expect(screen.getByText(/1 of 1 hold end to end/)).toBeTruthy();
  });

  it("shows every reason one line failed, not just the first", () => {
    // An act can fail two checks at once: a surface the spec lacks and a cast
    // type it lacks. Keyed by line and text alone, the two collide, and a
    // duplicate key throws away the whole panel rather than one line.
    const act = "ines does Point(ines) on SetOfFiles";
    render(Journeys, {
      report: report([
        walk("A", [
          line("unspecified", act, "no surface called `SetOfFiles`"),
          line("unspecified", act, "no entity or actor called `SpecSet`"),
        ]),
      ]),
      failure: null,
    });
    expect(screen.getByText("no surface called `SetOfFiles`")).toBeTruthy();
    expect(
      screen.getByText("no entity or actor called `SpecSet`"),
    ).toBeTruthy();
  });

  it("shows the journey's own goal and ending, not just its verdicts", () => {
    // A list of verdicts with the intent stripped off cannot be read against
    // anything — the reader's question is whether the spec delivers *this*.
    render(Journeys, {
      report: report([walk("A", [line("specified", "then x = 1")])]),
      failure: null,
    });
    expect(
      screen.getByText(/they borrow a copy and bring it back/),
    ).toBeTruthy();
    expect(screen.getByText(/the copy is back on the shelf/)).toBeTruthy();
  });

  it("shows every line the journey wrote, not only the ones that failed", () => {
    // The terminal report shows only failures because forty passing lines do
    // not fit. The browser has the room, and seeing what the journey actually
    // claimed is half of reading the verdict.
    render(Journeys, {
      report: report([
        walk("A", [
          line("specified", "then loan.status = open"),
          line("refused", "then x = 1", "x is 2"),
        ]),
      ]),
      failure: null,
    });
    expect(screen.getByText("then loan.status = open")).toBeTruthy();
    expect(screen.getByText("then x = 1")).toBeTruthy();
    expect(screen.getByText("x is 2")).toBeTruthy();
  });

  it("shows what the checker remarked on a step without marking the step down", () => {
    // A misspelt word an act hands on is `check`'s remark. The browser shows
    // walks, so a remark the walk did not carry was one nobody in the browser
    // ever saw — and the step it sits on still holds.
    const { container } = render(Journeys, {
      report: report([
        walk(
          "A",
          [line("specified", "o does Tag(o, urgnet) on Desk")],
          [],
          [],
          [
            line(
              "remark",
              "o does Tag(o, urgnet) on Desk",
              "`urgnet` is nobody in this journey and no state the spec declares",
            ),
          ],
        ),
      ]),
      failure: null,
    });
    expect(screen.getByText(/`urgnet` is nobody in this journey/)).toBeTruthy();
    expect(container.querySelector("ol.steps > li.attention")).toBeNull();
    expect(container.querySelectorAll("ul.lines > li.aside")).toHaveLength(1);
  });

  it("says what a holding step assumed, without marking it undecided", () => {
    // A `then` weighing `13.months` against `390.days` holds at thirty days to
    // a month (issue #41). Decided — and said, or a reader could not tell a
    // computed answer from an assumed one.
    const convention = "taken at 30 days to a month and 360 to a year";
    const { container } = render(Journeys, {
      report: report([
        walk(
          "A",
          [line("specified", "then config.keep = 390.days")],
          [],
          [],
          [],
          [{ convention, expression: "config.keep = 390.days", span: null }],
        ),
      ]),
      failure: null,
    });
    expect(container.querySelectorAll("ul.lines > li.assumed")).toHaveLength(1);
    const assumed = container.querySelector("ul.lines > li.assumed");
    expect(assumed?.textContent).toContain("config.keep = 390.days");
    expect(assumed?.textContent).toContain(convention);
    expect(container.querySelector("ol.steps > li.attention")).toBeNull();
    expect(container.querySelector(".undecided")).toBeNull();
  });

  it("leads with what the journey was told rather than shown", () => {
    // The guardrail. An agent can make any journey pass; it cannot make one
    // pass invisibly.
    render(Journeys, {
      report: report([
        walk(
          "A",
          [line("specified", "then x = 1")],
          ["ada.is_at_limit = false"],
        ),
      ]),
      failure: null,
    });
    expect(screen.getByText(/Told rather than shown/)).toBeTruthy();
    expect(screen.getByText("ada.is_at_limit = false")).toBeTruthy();
  });

  // Two uses that set one thing differently: the later holds, and a reader
  // shown only that would not know the setup disagreed with itself.
  it("says what a stipulation overrode", () => {
    const one = walk("A", [line("specified", "then x = 1")]);
    const { container } = render(Journeys, {
      report: report([
        {
          ...one,
          stipulated: [
            { said: "config.loan_limit = 1", through: "TightLimit" },
            { said: "config.loan_limit = 3", through: "LooseLimit", over: "TightLimit" },
          ],
        },
      ]),
      failure: null,
    });
    const items = [...container.querySelectorAll(".stipulated li")].map((li) =>
      li.textContent?.replace(/\s+/g, " ").trim(),
    );
    expect(items).toEqual([
      "config.loan_limit = 1",
      "config.loan_limit = 3 over TightLimit",
    ]);
    const heads = [...container.querySelectorAll(".told-by")].map((head) => head.textContent?.trim());
    expect(heads).toEqual(["Set by TightLimit", "Set by LooseLimit"]);
  });

  // A column of `TheReaderReadsWhatArrivedAndTheSenderIsToldTheyDid` is work
  // nobody should be doing. The identifier is what an evidence marker spells
  // and what everything keys on, so it stays one hover away rather than going.
  it("heads a journey with its words apart, and keeps the name to hand", () => {
    const one = walk("A", [line("specified", "then x = 1")]);
    render(Journeys, {
      report: report([
        {
          ...one,
          name: "TheReaderReadsWhatArrived",
          title: "The Reader Reads What Arrived",
        },
      ]),
      failure: null,
    });
    const heading = screen.getByRole("heading", {
      name: "The Reader Reads What Arrived",
    });
    expect(heading.getAttribute("title")).toBe("TheReaderReadsWhatArrived");
  });

  // A list of lines cannot be given for the end state of another journey — it
  // is a world. What can be given is whether the ground itself held.
  it("names the journey this one continues from, and how it came out", () => {
    const one = walk("A", [line("specified", "then x = 1")]);
    render(Journeys, {
      report: report([
        {
          ...one,
          ground: [
            {
              journey: "SomeoneBorrowsACopy",
              title: "Someone Borrows A Copy",
              verdict: "specified",
              held: 3,
              of: 3,
              line: 2,
              kept: true,
              handed: [],
              asked: [],
              refused: [],
            },
          ],
        },
      ]),
      failure: null,
    });
    expect(screen.getByRole("heading", { name: "Stands on" })).toBeTruthy();
    expect(screen.getByText("SomeoneBorrowsACopy")).toBeTruthy();
    // Named in the sentence, not only in the list: "the world this journey
    // left" read as this one.
    expect(screen.getByText("Someone Borrows A Copy")).toBeTruthy();
    expect(screen.getByText(/3 of 3 steps held/)).toBeTruthy();
  });

  // One journey used twice is two different grounds, and the line has to
  // say which person each one made.
  it("lists each use with what it handed over", () => {
    const one = walk("A", [line("specified", "then x = 1")]);
    const use = (to: string, verdict: Verdict = "specified") => ({
      journey: "SignsUp",
      title: "Signs Up",
      verdict,
      held: verdict === "specified" ? 2 : 1,
      of: 2,
      line: 3,
      kept: false,
      handed: [{ from: "user", to }],
      asked: [{ from: "user", to }],
      refused: [],
    });
    const { container } = render(Journeys, {
      report: report([{ ...one, ground: [use("ines"), use("omar", "refused")] }]),
      failure: null,
    });
    const items = [...container.querySelectorAll(".ground li")].map((li) =>
      li.textContent?.replace(/\s+/g, " ").trim(),
    );
    expect(items).toEqual([
      "✓ SignsUp with user as ines 2 of 2 steps held line 3",
      "✗ SignsUp with user as omar 1 of 2 steps held line 3",
    ]);
    // Any one of them not holding is the journey not holding.
    expect(container.querySelector(".ground.unsound")).toBeTruthy();
    const prose = container.querySelector(".ground .prose")?.textContent?.replace(/\s+/g, " ");
    expect(prose).toContain("Not all of them hold,");
    expect(prose).not.toContain("do not hold");
  });

  // The one thing here a reader must not skim past.
  it("says plainly when the ground under a journey does not hold", () => {
    const one = walk("A", [line("specified", "then x = 1")]);
    const { container } = render(Journeys, {
      report: report([
        {
          ...one,
          ground: [
            {
              journey: "TheGroundGivesWay",
              title: "The Ground Gives Way",
              verdict: "undecided",
              held: 1,
              of: 3,
              line: 2,
              kept: true,
              handed: [],
              asked: [],
              refused: [],
            },
          ],
        },
      ]),
      failure: null,
    });
    expect(screen.getByText(/does not hold/)).toBeTruthy();
    expect(container.querySelector(".ground.unsound")).toBeTruthy();
  });

  // A ground that holds only because of where its `given:` put it reads just
  // like one the spec supports, unless the position travels with it (#65).
  it("says what each journey it stands on started from", async () => {
    const one = walk("A", [line("specified", "then x = 1")]);
    const use = (to: string, given: Walk["ground"][number]["given"]) => ({
      journey: "SignsUp",
      title: "Signs Up",
      verdict: "specified" as Verdict,
      held: 1,
      of: 1,
      line: 3,
      kept: false,
      handed: [{ from: "user", to }],
      asked: [{ from: "user", to }],
      refused: [],
      given,
    });
    const { container } = render(Journeys, {
      report: report([
        {
          ...one,
          ground: [
            use("ines", [
              { said: 'user.name = "Ines"', through: null },
              { said: "card.status = active", through: "Issues (as card)" },
              { said: "shelf.status = available", through: "Issues (as card)", from_the_file: true },
              { said: "desk.open = true", through: null, from_the_file: true },
            ]),
            use("omar", undefined),
          ],
        },
      ]),
      failure: null,
    });
    const rows = [...container.querySelectorAll(".ground > ul > li")];
    expect(rows).toHaveLength(2);
    // Quiet until asked for: one line saying how many, under the row it is about.
    const started = rows[0]?.querySelector("details.started");
    expect(started?.hasAttribute("open")).toBe(false);
    expect(started?.querySelector("summary")?.textContent?.replace(/\s+/g, " ").trim()).toBe(
      "started from 4 given values",
    );
    await fireEvent.click(started!.querySelector("summary")!);
    const lines = [...(started?.querySelectorAll("li") ?? [])].map((li) =>
      li.textContent?.replace(/\s+/g, " ").trim(),
    );
    // Where each came from ends where the line begins, in words a screen
    // reader says, not only in a gap on the screen.
    expect(lines).toEqual([
      'user.name = "Ines"',
      "through Issues (as card): card.status = active",
      "through Issues (as card), from the file: shelf.status = available",
      "from the file: desk.open = true",
    ]);
    // A use that was given nothing says nothing about it.
    expect(rows[1]?.querySelector("details.started")).toBeNull();
    // And the sentence above does not say the specification supports where
    // a given position began without saying it was given.
    const prose = container.querySelector(".ground .prose")?.textContent?.replace(/\s+/g, " ");
    // Not that the specification supports where this one begins: only that
    // it does from those values.
    expect(prose).not.toContain("begins somewhere the specification supports");
    expect(prose).toContain(
      "Each holds end to end, but 1 of them from values given rather than reached, listed under it",
    );
    expect(prose).toContain("the specification supports where this one begins only from those values");
  });

  it("says every journey it stands on started from given values when each did", () => {
    const one = walk("A", [line("specified", "then x = 1")]);
    const use = (journey: string) => ({
      journey,
      title: journey,
      verdict: "specified" as Verdict,
      held: 1,
      of: 1,
      line: 3,
      kept: false,
      handed: [],
      asked: [],
      refused: [],
      given: [{ said: "copy.status = available", through: null }],
    });
    const { container } = render(Journeys, {
      report: report([{ ...one, ground: [use("B"), use("C")] }]),
      failure: null,
    });
    const prose = container.querySelector(".ground .prose")?.textContent?.replace(/\s+/g, " ");
    expect(prose).toContain(
      "Each holds end to end, but each from values given to it rather than reached, listed under each",
    );
  });

  it("says a single journey it stands on started from one given value", () => {
    const one = walk("A", [line("specified", "then x = 1")]);
    const { container } = render(Journeys, {
      report: report([
        {
          ...one,
          ground: [
            {
              journey: "ACopyIsShelved",
              title: "A Copy Is Shelved",
              verdict: "specified",
              held: 1,
              of: 1,
              line: 2,
              kept: true,
              handed: [],
              asked: [],
              refused: [],
              given: [{ said: "copy.status = available", through: null }],
            },
          ],
        },
      ]),
      failure: null,
    });
    expect(container.querySelector("details.started summary")?.textContent?.trim()).toBe(
      "started from 1 given value",
    );
    const prose = container.querySelector(".ground .prose")?.textContent?.replace(/\s+/g, " ");
    expect(prose).not.toContain("begins somewhere the specification supports");
    expect(prose).toContain(
      "That one holds end to end, but from values given to it rather than reached, listed under it",
    );
    expect(prose).toContain("the specification supports where this one begins only from those values");
  });

  it("says nothing about ground when a journey stands on none", () => {
    render(Journeys, {
      report: report([walk("A", [line("specified", "then x = 1")])]),
      failure: null,
    });
    expect(screen.queryByRole("heading", { name: "Stands on" })).toBeNull();
  });

  it("shows what the file laid out before this journey said anything", () => {
    // The same guardrail one level out. A step holding because of a line
    // somewhere else in the file is passing invisibly until this says so.
    render(Journeys, {
      report: report([
        walk(
          "A",
          [line("specified", "then x = 1")],
          [],
          [{ said: "ada.status = active", line: 4, overridden: false }],
        ),
      ]),
      failure: null,
    });
    expect(screen.getByText(/Laid out by the file/)).toBeTruthy();
    expect(screen.getByText("ada.status = active")).toBeTruthy();
    expect(screen.getByText(/line 4/)).toBeTruthy();
  });

  // The third case, and the dangerous one: inherited, and then quietly made to
  // mean something else.
  it("marks a line the journey inherited and then changed", () => {
    const { container } = render(Journeys, {
      report: report([
        walk(
          "A",
          [line("specified", "then x = 1")],
          [],
          [
            { said: "copy.status = available", line: 5, overridden: true },
            { said: "ada.status = active", line: 4, overridden: false },
          ],
        ),
      ]),
      failure: null,
    });
    // By the mark rather than by the word: the paragraph above explains what
    // "overridden" means and so contains it too.
    const marked = [...container.querySelectorAll(".overridden")];
    expect(marked).toHaveLength(1);
    expect(marked[0]?.closest("li")?.textContent).toContain(
      "copy.status = available",
    );
  });

  it("says nothing about a world when the journey inherits none", () => {
    render(Journeys, {
      report: report([walk("A", [line("specified", "then x = 1")])]),
      failure: null,
    });
    expect(screen.queryByText(/Laid out by the file/)).toBeNull();
  });

  it("says nothing about stipulations when a journey made none", () => {
    render(Journeys, {
      report: report([walk("A", [line("specified", "then x = 1")])]),
      failure: null,
    });
    expect(screen.queryByText(/Told rather than shown/)).toBeNull();
  });

  it("names a file that would not parse instead of dropping it", () => {
    // A journey silently vanishing from the list reads as "it passed", which is
    // the worst answer available.
    render(Journeys, {
      report: report([], "line 12: expected `<name>: <Type>`"),
      failure: null,
    });
    expect(screen.getByText(/Would not parse/)).toBeTruthy();
    expect(screen.getByText(/line 12/)).toBeTruthy();
  });

  it("says which verdicts a journey carries and how many of each", () => {
    render(Journeys, {
      report: report([
        walk("A", [
          line("specified", "then a = 1"),
          line("specified", "then b = 2"),
          line(
            "unspecified",
            "ada does Nope on Desk",
            "no trigger called `Nope`",
          ),
        ]),
      ]),
      failure: null,
    });
    expect(screen.getByText("the spec does not have this yet")).toBeTruthy();
    expect(screen.getByText("2")).toBeTruthy();
  });

  it("shows the journey's own source, not just what the spec said about it", () => {
    // A journey is a document somebody wrote, the same as the spec it is
    // written against — and it was the one thing in this tool you could not
    // read. The strip carries the address, so the header no longer repeats it.
    render(Journeys, {
      report: report([walk("A", [line("specified", "then x = 1")])]),
      failure: null,
    });
    expect(screen.getByText("specs/journeys/lending.journey:6")).toBeTruthy();
    expect(screen.getByLabelText("Journey source")).toBeTruthy();
  });

  it("reports its own failure without claiming there are no journeys", () => {
    render(Journeys, { report: null, failure: "Could not load the journeys." });
    expect(screen.getByText("Could not load the journeys.")).toBeTruthy();
    expect(screen.queryByText(/--journeys/)).toBeNull();
  });
});

describe("Journeys cast panel", () => {
  it("names everybody the journey named, with their type", () => {
    // A journey names instances rather than roles, so this is a list of people
    // and things — and the type is what tells a reader where to look them up.
    render(Journeys, {
      report: report([walk("A", [line("specified", "then x = 1")])]),
      failure: null,
    });
    expect(screen.getByText("ada")).toBeTruthy();
    expect(screen.getByText("Member")).toBeTruthy();
  });

  it("says where each name came from", () => {
    render(Journeys, {
      report: report([walk("A", [line("specified", "then x = 1")])]),
      failure: null,
    });
    expect(screen.getByText("cast")).toBeTruthy();
  });

  it("shows the configuration the journey ran against", () => {
    // The other half of why a step came out the way it did. A panel showing
    // Ada's fields but not the limit leaves the deciding value invisible.
    render(Journeys, {
      report: report([walk("A", [line("specified", "then x = 1")])]),
      failure: null,
    });
    expect(screen.getByText("loan_limit")).toBeTruthy();
    expect(screen.getByText("5")).toBeTruthy();
  });

  it("opens a cast member to show what the world held", async () => {
    render(Journeys, {
      report: report([walk("A", [line("specified", "then x = 1")])]),
      failure: null,
    });
    await fireEvent.click(screen.getByRole("button", { name: /ada/ }));
    expect(screen.getByText("name")).toBeTruthy();
    // Quoted, because the simulator's renderer quotes strings — `"5"` and `5`
    // are different values and a field panel is where that matters.
    expect(screen.getByText('"Ada"')).toBeTruthy();
  });

  it("keeps a member closed until it is asked for", () => {
    // Eight fields under every one of six members buries the journey the panel
    // sits beside.
    render(Journeys, {
      report: report([walk("A", [line("specified", "then x = 1")])]),
      failure: null,
    });
    expect(screen.queryByText('"Ada"')).toBeNull();
  });

  describe("evidence", () => {
    function standing(
      kind: "shown" | "failing" | "stale" | "claimed" | "unclaimed",
      extra: Partial<Resolution["steps"][string]> = {},
    ): Resolution {
      return {
        steps: {
          "ACopyGoesOut.1": {
            standing: kind,
            frames: [],
            claims: [],
            says_now: null,
            ...extra,
          },
        },
        unknown: [],
        axes: {},
        undeclared: [],
      };
    }

    const picture = {
      step: "ACopyGoesOut.1",
      image: "01-they-borrow-it.png",
      caption: "the copy in their hands",
      passed: true,
      taken_at: "2026-08-24T09:00:00Z",
      source: null,
      said: "1. they borrow it",
      tags: {},
    };

    it("shows a picture of a step somebody photographed", () => {
      render(Journeys, {
        report: report(
          [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
          null,
          standing("shown", { frames: [picture] }),
        ),
        failure: null,
      });

      const shot = screen.getByRole("img", { name: "the copy in their hands" });
      expect(shot.getAttribute("src")).toBe(
        "/api/evidence/01-they-borrow-it.png",
      );
    });

    /// The state the source scan exists for, and the one a reader must be able
    /// to tell from silence.
    it("says when a test claims a step and showed nothing", () => {
      render(Journeys, {
        report: report(
          [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
          null,
          standing("claimed", {
            claims: [{ step: "ACopyGoesOut.1", file: "walk.ts", line: 12 }],
          }),
        ),
        failure: null,
      });

      // Twice: once in the count above the walk, once on the step itself.
      expect(screen.getAllByText("claimed")).toHaveLength(2);
      expect(screen.getByText("walk.ts:12")).toBeTruthy();
    });

    it("puts what a stale step said beside what it says now", () => {
      render(Journeys, {
        report: report(
          [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
          null,
          standing("stale", {
            frames: [{ ...picture, said: "1. they take one off the shelf" }],
            says_now: "1. they borrow it",
          }),
        ),
        failure: null,
      });

      expect(screen.getByText("1. they take one off the shelf")).toBeTruthy();
      expect(screen.getByText("1. they borrow it")).toBeTruthy();
      expect(screen.getByText(/reworded after this was taken/)).toBeTruthy();
    });

    /// Most steps of most journeys have never been photographed. A strip
    /// saying so under every one of them would be the loudest thing on the
    /// page while carrying nothing.
    it("says nothing at all about a step nobody has shown", () => {
      const { container } = render(Journeys, {
        report: report(
          [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
          null,
          standing("unclaimed"),
        ),
        failure: null,
      });

      expect(container.querySelector(".evidence")).toBeNull();
      expect(screen.queryByText("not shown")).toBeNull();
    });

    it("says nothing when no evidence was loaded at all", () => {
      const { container } = render(Journeys, {
        report: report([
          walk("ACopyGoesOut", [line("specified", "ada does Borrow")]),
        ]),
        failure: null,
      });
      expect(container.querySelector(".evidence")).toBeNull();
    });

    it("opens a picture and closes it again", async () => {
      render(Journeys, {
        report: report(
          [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
          null,
          standing("shown", { frames: [picture] }),
        ),
        failure: null,
      });

      const button = screen.getByRole("button", {
        name: "the copy in their hands",
      });
      expect(button.getAttribute("aria-pressed")).toBe("false");

      await fireEvent.click(button);
      expect(button.getAttribute("aria-pressed")).toBe("true");

      await fireEvent.click(button);
      expect(button.getAttribute("aria-pressed")).toBe("false");
    });

    describe("tags", () => {
      const dark = {
        ...picture,
        image: "01-dark.png",
        tags: { theme: "dark" },
      };
      const light = {
        ...picture,
        image: "01-light.png",
        tags: { theme: "light" },
      };

      function tagged() {
        return report(
          [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
          null,
          standing("shown", { frames: [dark, light] }),
        );
      }

      it("shows every picture of a step until the reader narrows", () => {
        render(Journeys, { report: tagged(), failure: null });
        expect(
          screen.getAllByRole("img", { name: "the copy in their hands" }),
        ).toHaveLength(2);
      });

      it("offers one control per question the pictures answer", () => {
        render(Journeys, { report: tagged(), failure: null });
        const control = screen.getByRole("combobox", { name: "theme" });
        const options = [...control.querySelectorAll("option")].map(
          (o) => o.textContent,
        );
        expect(options).toEqual(["either", "dark", "light"]);
      });

      it("offers nothing to narrow by when nothing is tagged", () => {
        render(Journeys, {
          report: report(
            [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
            null,
            standing("shown", { frames: [picture] }),
          ),
          failure: null,
        });
        expect(screen.queryByRole("combobox")).toBeNull();
      });

      it("switches the pictures when the reader picks one", async () => {
        render(Journeys, { report: tagged(), failure: null });

        await fireEvent.change(
          screen.getByRole("combobox", { name: "theme" }),
          {
            target: { value: "light" },
          },
        );

        const shown = screen.getAllByRole("img", {
          name: "the copy in their hands",
        });
        expect(shown).toHaveLength(1);
        expect(shown[0]?.getAttribute("src")).toBe(
          "/api/evidence/01-light.png",
        );
      });

      it("goes back to both when the reader picks either", async () => {
        render(Journeys, { report: tagged(), failure: null });
        const control = screen.getByRole("combobox", { name: "theme" });

        await fireEvent.change(control, { target: { value: "dark" } });
        expect(
          screen.getAllByRole("img", { name: "the copy in their hands" }),
        ).toHaveLength(1);

        await fireEvent.change(control, { target: { value: "" } });
        expect(
          screen.getAllByRole("img", { name: "the copy in their hands" }),
        ).toHaveLength(2);
      });

      it("labels each picture with what it is of", () => {
        const { container } = render(Journeys, {
          report: tagged(),
          failure: null,
        });
        // Scoped to the strip: the words are also in the dropdown, which is a
        // different thing saying a different thing.
        const chips = [...container.querySelectorAll(".tags li")].map(
          (li) => li.textContent,
        );
        expect(chips).toEqual(["theme dark", "theme light"]);
      });

      /// The point of declaring: a journey that says how it should be shown
      /// gets the control before anybody has photographed anything.
      it("offers what the journey asked for before any picture exists", () => {
        render(Journeys, {
          report: report(
            [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
            null,
            {
              steps: {},
              unknown: [],
              axes: {
                ACopyGoesOut: [
                  {
                    key: "theme",
                    values: ["dark", "light"],
                    missing: ["dark", "light"],
                    line: 4,
                  },
                ],
              },
              undeclared: [],
            },
          ),
          failure: null,
        });

        const control = screen.getByRole("combobox", { name: "theme" });
        const options = [...control.querySelectorAll("option")].map((o) =>
          o.textContent?.trim(),
        );
        expect(options).toEqual([
          "either",
          "dark — none yet",
          "light — none yet",
        ]);
      });

      it("stops saying none yet once something answers", () => {
        render(Journeys, {
          report: report(
            [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
            null,
            {
              steps: {
                "ACopyGoesOut.1": {
                  standing: "shown",
                  frames: [dark],
                  claims: [],
                  says_now: null,
                },
              },
              unknown: [],
              axes: {
                ACopyGoesOut: [
                  {
                    key: "theme",
                    values: ["dark", "light"],
                    missing: ["light"],
                    line: 4,
                  },
                ],
              },
              undeclared: [],
            },
          ),
          failure: null,
        });

        const options = [
          ...screen
            .getByRole("combobox", { name: "theme" })
            .querySelectorAll("option"),
        ].map((o) => o.textContent?.trim());
        expect(options).toEqual(["either", "dark", "light — none yet"]);
      });

      /// The typo the declaration exists to catch. Not styled as a failure:
      /// the picture it names is a real picture of a real run.
      it("reports a tag the journey does not ask for", () => {
        render(Journeys, {
          report: report(
            [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
            null,
            {
              steps: {},
              unknown: [],
              axes: {
                ACopyGoesOut: [
                  {
                    key: "theme",
                    values: ["dark", "light"],
                    missing: [],
                    line: 4,
                  },
                ],
              },
              undeclared: [
                {
                  step: "ACopyGoesOut.1",
                  image: "01.png",
                  key: "them",
                  value: "dark",
                  key_undeclared: true,
                },
              ],
            },
          ),
          failure: null,
        });

        expect(screen.getByText("no such tag")).toBeTruthy();
        expect(screen.getByText("them=dark")).toBeTruthy();
        expect(screen.getByText("01.png")).toBeTruthy();
      });

      it("says nothing about another journey's tags", () => {
        render(Journeys, {
          report: report(
            [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
            null,
            {
              steps: {},
              unknown: [],
              axes: {},
              undeclared: [
                {
                  step: "Elsewhere.1",
                  image: "99.png",
                  key: "x",
                  value: "y",
                  key_undeclared: true,
                },
              ],
            },
          ),
          failure: null,
        });

        expect(screen.queryByText("no such tag")).toBeNull();
      });

      /// A step that was photographed, just not the way the reader asked to see
      /// it. The standing above still reads `shown` — that is a fact about the
      /// step, not about the filter — so saying nothing here would leave the
      /// panel contradicting itself.
      it("says so when narrowing hides every picture of a step", async () => {
        // Step 1 was only ever photographed dark. `light` is on the axis
        // because another step of the walk was photographed that way.
        const lopsided: Resolution = {
          steps: {
            "ACopyGoesOut.1": {
              standing: "shown",
              frames: [dark],
              claims: [],
              says_now: null,
            },
            "ACopyGoesOut.2": {
              standing: "shown",
              frames: [light],
              claims: [],
              says_now: null,
            },
          },
          unknown: [],
          axes: {},
          undeclared: [],
        };

        render(Journeys, {
          report: report(
            [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
            null,
            lopsided,
          ),
          failure: null,
        });

        expect(
          screen.getAllByRole("img", { name: "the copy in their hands" }),
        ).toHaveLength(1);

        await fireEvent.change(
          screen.getByRole("combobox", { name: "theme" }),
          {
            target: { value: "light" },
          },
        );

        expect(
          screen.queryByRole("img", { name: "the copy in their hands" }),
        ).toBeNull();
        expect(
          screen.getByText(/not the way you have asked to see it/),
        ).toBeTruthy();
        // And the standing is unchanged, because the step has not changed.
        expect(screen.getAllByText("shown").length).toBeGreaterThan(0);
      });
    });

    /// The two counts answer different questions and are drawn apart, so the
    /// header has to carry both without either standing in for the other.
    it("counts what was shown beside what the spec supports", () => {
      render(Journeys, {
        report: report(
          [walk("ACopyGoesOut", [line("specified", "ada does Borrow")])],
          null,
          standing("shown", { frames: [picture] }),
        ),
        failure: null,
      });

      expect(screen.getByText("the spec does this")).toBeTruthy();
      expect(screen.getAllByText("shown")).toHaveLength(2);
    });
  });
});

describe("Journeys · how they join, and where they go in the spec", () => {
  function ground(name: string) {
    return {
      journey: name,
      title: name,
      verdict: "specified" as const,
      held: 1,
      of: 1,
      line: 2,
      kept: true,
      handed: [],
      asked: [],
      refused: [],
    };
  }

  const signsUp = walk("SignsUp", [line("specified", "ada does SignUp")]);
  const buys = { ...walk("BuysSomething", [line("specified", "ada does Buy")]), ground: [ground("SignsUp")] };

  it("links a journey to the one it continues from, and that one back to it", async () => {
    render(Journeys, { report: report([signsUp, buys]), failure: null });
    // The first listed is read first: the foundation, and what rests on it.
    expect(screen.getByRole("heading", { level: 2, name: "SignsUp" })).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Used by · 1" })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Stands on" })).toBeNull();

    await fireEvent.click(screen.getByTitle("Read BuysSomething"));
    expect(screen.getByRole("heading", { level: 2, name: "BuysSomething" })).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Stands on" })).toBeTruthy();

    // The name in the banner is a way there, not only a label.
    await fireEvent.click(screen.getByTitle("Read SignsUp"));
    expect(screen.getByRole("heading", { level: 2, name: "SignsUp" })).toBeTruthy();
  });

  it("says nothing continues from a journey nothing continues from", () => {
    render(Journeys, { report: report([signsUp]), failure: null });
    expect(screen.queryByRole("heading", { name: /^Used by/ })).toBeNull();
  });

  it("offers a map of every journey, and says how many stand on another", async () => {
    const alone = walk("ReadsTheFaq", [line("specified", "ada does Read")]);
    render(Journeys, { report: report([signsUp, buys, alone]), failure: null });
    await fireEvent.click(screen.getByRole("button", { name: "Map" }));
    expect(screen.getByText(/1 stands on another/)).toBeTruthy();
    // The one in no chain is left off the picture, and the caption says so.
    expect(screen.getByText(/1 in no chain is not drawn/)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Draw them too" }));
    expect(screen.getByRole("button", { name: "Only the 2 in a chain" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Steps" }));
    expect(screen.queryByText(/stands on another/)).toBeNull();
  });

  // The verdict carries up a chain; where it went wrong has to be findable
  // from the top too, or the reader opens one journey after another to find it.
  it("shows what a journey it stands on stood on, every level down, on asking", async () => {
    const step = [line("specified", "ada does Something")];
    type Standing = Walk["ground"][number];
    const under = (name: string, verdict: Verdict = "specified", held = 1, of = 1, ...below: Standing[]) => ({
      ...ground(name),
      verdict,
      held,
      of,
      ...(below.length > 0 ? { under: below } : {}),
    });
    // Floor twice and the same both times: under Bottom, and named by Middle
    // itself — a diamond.
    const floor = () => under("Floor", "specified", 1, 1, under("Deep"));
    const middle = under("Middle", "refused", 1, 2, under("Bottom", "refused", 0, 2, floor()), floor());
    const top = { ...walk("Top", step), ground: [middle, under("Alone")] };
    // Middle walked alone held: the fold says how it came out under Top.
    const { container } = render(Journeys, {
      report: report([top, walk("Middle", step), walk("Bottom", step), walk("Floor", step), walk("Alone", step)]),
      failure: null,
    });
    const rows = [...container.querySelectorAll(".ground > ul > li")];
    expect(rows).toHaveLength(2);
    // A row that stands on nothing says nothing about it.
    expect(rows[1]?.querySelector("details.below")).toBeNull();
    const fold = rows[0]?.querySelector("details.below");
    expect(fold?.hasAttribute("open")).toBe(false);
    expect(fold?.querySelector("summary")?.textContent?.replace(/\s+/g, " ").trim()).toBe(
      "stands on 3 more, 1 of which does not hold",
    );
    await fireEvent.click(fold!.querySelector("summary")!);
    const listed = [...(fold?.querySelectorAll("li") ?? [])].map((li) =>
      li.querySelector(":scope > .use")?.textContent?.replace(/\s+/g, " ").trim(),
    );
    expect(listed).toEqual([
      "Bottom 0 of 2 steps held",
      "Floor 1 of 1 step held",
      "Deep 1 of 1 step held",
      "Floor 1 of 1 step held listed above",
    ]);
    // Indented a level for each: Floor under Bottom, Deep under that.
    expect(fold?.querySelectorAll(":scope > ul > li")).toHaveLength(2);
    expect(fold?.querySelectorAll(":scope > ul > li > ul > li")).toHaveLength(1);
    expect(fold?.querySelectorAll(":scope > ul > li > ul > li > ul > li")).toHaveLength(1);
    // With the mark the journey's own row would have.
    expect(fold?.querySelector("li .verdict")?.getAttribute("aria-label")).toBe(
      "the spec does something else",
    );
    // And each name is a way there, with the way back.
    await fireEvent.click(screen.getAllByTitle("Read Floor")[0]!);
    expect(screen.getByRole("heading", { level: 2, name: "Floor" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: /Back to/ }));
    expect(screen.getByRole("heading", { level: 2, name: "Top" })).toBeTruthy();
  });

  // A refused hand-over further down is said where it was written, and said
  // aloud: a line through the names is all a sighted reader gets otherwise.
  it("says why a line further down was refused, and that it was", async () => {
    const step = [line("specified", "ada does Something")];
    const asked = [{ from: "member", to: "ines" }];
    const refused = { ...ground("Base"), asked, refused: ["`Base` binds no `member` to hand over"] };
    const top = {
      ...walk("Top", step),
      ground: [{ ...ground("Mid"), verdict: "undecided" as const, under: [refused] }],
    };
    const { container } = render(Journeys, { report: report([top]), failure: null });
    const fold = container.querySelector(".ground details.below");
    // Written wrong is the journey file's to fix, not the spec's to support.
    expect(fold?.querySelector("summary")?.textContent?.replace(/\s+/g, " ").trim()).toBe(
      "stands on 1 more, 1 written wrong",
    );
    await fireEvent.click(fold!.querySelector("summary")!);
    expect(fold?.querySelector("li .verdict")?.getAttribute("aria-label")).toBe(
      "fix this in the journey, not the spec",
    );
    expect(fold?.querySelector("li .refusal")?.textContent).toBe("`Base` binds no `member` to hand over");
    expect(fold?.querySelector("li .journey-link")?.getAttribute("aria-label")).toBe(
      "Base, asked for member as ines, refused, 1 of 1 step held",
    );
  });

  // Two journeys standing on each other: the walker refuses the circle rather
  // than walking it, so there is nothing under the row to fold.
  it("folds nothing under a row whose journey stood on nothing it could walk", () => {
    const step = [line("specified", "ada does Something")];
    const one = { ...walk("One", step), ground: [{ ...ground("Two"), verdict: "miswritten" as const }] };
    const { container } = render(Journeys, { report: report([one, walk("Two", step)]), failure: null });
    expect(container.querySelector(".ground details.below")).toBeNull();
  });

  // A dash is a convention nobody guesses; the caption says what each line
  // means, and only for the kinds the map has.
  it("says which line is after: and which is uses:, for the kinds the map draws", async () => {
    const lends = {
      ...walk("Lends", [line("specified", "ines does Lend")]),
      ground: [{ ...ground("SignsUp"), kept: false, asked: [{ from: "user", to: "ines" }] }],
    };
    const { container, unmount } = render(Journeys, { report: report([signsUp, buys]), failure: null });
    await fireEvent.click(screen.getByRole("button", { name: "Map" }));
    const said = () =>
      [...container.querySelectorAll(".key li")].map((li) => li.textContent?.replace(/\s+/g, " ").trim());
    expect(said()).toEqual(["after:"]);
    unmount();
    const both = render(Journeys, { report: report([signsUp, buys, lends]), failure: null });
    await fireEvent.click(screen.getByRole("button", { name: "Map" }));
    expect(
      [...both.container.querySelectorAll(".key li")].map((li) => li.textContent?.replace(/\s+/g, " ").trim()),
    ).toEqual(["after:", "uses:"]);
    // Each line drawn as the arrows are: the dashed one dashed.
    const lines = [...both.container.querySelectorAll(".key li line")];
    expect(lines.map((l) => l.getAttribute("stroke-dasharray"))).toEqual([null, "5 4"]);
  });

  it("says how to join journeys when none are joined yet", async () => {
    render(Journeys, { report: report([signsUp]), failure: null });
    await fireEvent.click(screen.getByRole("button", { name: "Map" }));
    expect(screen.getByText(/none stands on another yet/)).toBeTruthy();
  });

  const TRIGGER = "lending::trigger::MemberBorrows";
  const RULE = "lending::rule::BorrowCopy";
  function node(id: string): OutlineNode {
    const [module = "", kind = "rule", name = ""] = id.split("::");
    return {
      id,
      kind: kind as OutlineNode["kind"],
      name,
      module,
      qualified: `${module}/${name}`,
      span: null,
      summary: { type: "none" },
    };
  }

  function touching(touched: Walk["steps"][number]["touched"]): Walk {
    const w = walk("ACopyGoesOut", [line("refused", "ada does MemberBorrows")]);
    return { ...w, steps: w.steps.map((step) => ({ ...step, touched })) };
  }

  it("draws the route a step took, says how each was touched, and shows one on the canvas", async () => {
    const onshow = vi.fn();
    render(Journeys, {
      report: report([
        touching([
          { node: TRIGGER, how: "set_off" },
          { node: RULE, how: "refused" },
        ]),
      ]),
      failure: null,
      nodes: [node(TRIGGER), node(RULE)],
      edges: [{ from: TRIGGER, to: RULE, kind: "triggers", label: "", span: null }],
      onshow,
    });
    await fireEvent.click(screen.getByRole("button", { name: "In the spec" }));
    const ways = screen.getByRole("region", { name: "How each was touched" });
    expect(ways.textContent).toContain("set off");
    expect(ways.textContent).toContain("refused by the spec");
    await fireEvent.click(screen.getByTitle("Show BorrowCopy on the main canvas"));
    expect(onshow).toHaveBeenCalledWith(RULE);
  });

  it("says so when the walk reached a construct the outline on screen does not have", async () => {
    render(Journeys, {
      report: report([touching([{ node: "gone::rule::Vanished", how: "fired" }])]),
      failure: null,
      nodes: [node(TRIGGER)],
      edges: [],
    });
    await fireEvent.click(screen.getByRole("button", { name: "In the spec" }));
    expect(screen.getByRole("status").textContent).toMatch(/gone::rule::Vanished/);
    // And the stage does not contradict it by saying the step reached nothing.
    expect(screen.queryByText(/This step reached nothing/)).toBeNull();
    expect(screen.getByText(/Nothing this reached is in the spec on screen/)).toBeTruthy();
  });

  it("closes the route when a re-walk no longer has the journey it was for", async () => {
    const shown = render(Journeys, {
      report: report([touching([{ node: RULE, how: "fired" }])]),
      failure: null,
      nodes: [node(RULE)],
      edges: [],
    });
    await fireEvent.click(screen.getByRole("button", { name: "In the spec" }));
    expect(screen.getByRole("region", { name: "How each was touched" })).toBeTruthy();
    // Renamed in the file: the list falls back to the first journey there is,
    // and the open route must not carry on under another journey's title.
    const renamed = { ...touching([{ node: RULE, how: "fired" }]), name: "Renamed", title: "Renamed" };
    await shown.rerender({ report: report([renamed]), failure: null, nodes: [node(RULE)], edges: [] });
    expect(screen.queryByRole("region", { name: "How each was touched" })).toBeNull();
  });

  it("offers no route for a step that reached nothing in the spec", () => {
    render(Journeys, { report: report([touching([])]), failure: null });
    expect(screen.queryByRole("button", { name: "In the spec" })).toBeNull();
  });
});

describe("Journeys · what a use says when it did not go to plan", () => {
  function use(over: Partial<Walk["ground"][number]> = {}): Walk["ground"][number] {
    return {
      journey: "SignsUp",
      title: "Signs Up",
      verdict: "specified",
      held: 1,
      of: 1,
      line: 3,
      kept: false,
      handed: [{ from: "user", to: "ines" }],
      asked: [{ from: "user", to: "ines" }],
      refused: [],
      ...over,
    };
  }
  const signsUp = walk("SignsUp", [line("specified", "ada does SignUp")]);
  const refusal = "`SignsUp` binds no `member` to hand over: it binds `user`";
  const wrongName = {
    ...walk("WrongName", [line("specified", "then x = 1")]),
    ground: [use({ handed: [], asked: [{ from: "member", to: "ines" }], refused: [refusal] })],
    notes: [{ line: 3, verdict: "miswritten" as const, about: "uses SignsUp with member as ines", detail: refusal }],
  };

  // The Rust side has always counted it; the list, the heading and the map
  // did not, and put a tick under a card saying it could not hold.
  it("does not mark a journey as holding when what it stands on does not", () => {
    const broken = { ...walk("OnTop", [line("specified", "then x = 1")]), ground: [use({ verdict: "refused", held: 0 })] };
    const { container } = render(Journeys, { report: report([broken]), failure: null });
    const heading = container.querySelector("header .title [role=img]");
    expect(heading?.getAttribute("aria-label")).toBe("the spec does something else");
  });

  // The tally counts this journey's own lines. A setup that held is not one of
  // them, and one that did not is already counted where its fault is: its
  // notes come up into this walk, and counting its verdict too said one fault
  // twice. The heading and the card say what the setup did to this journey.
  it("tallies its own lines, and leaves a setup to the heading and its card", () => {
    const tallied = (ground: Walk["ground"]) => {
      const one = { ...walk("One", [line("refused", "then x = 1")]), ground };
      const { container, unmount } = render(Journeys, { report: report([one]), failure: null });
      const tally = [...container.querySelectorAll(".tally li")].map((li) => li.textContent?.replace(/\s+/g, " ").trim());
      unmount();
      return tally;
    };
    expect(tallied([use()])).toEqual(["✗ 1 the spec does something else"]);
    expect(tallied([use({ verdict: "unspecified" })])).toEqual(["✗ 1 the spec does something else"]);
  });

  // Issue #64. A refused `uses:` line is the journey file's to fix: the
  // heading, the list and the tally say so in their own words, and the count
  // of what the spec lacks does not include it.
  it("says a journey written wrong is the journey's to fix, not the spec's", () => {
    const { container } = render(Journeys, { report: report([wrongName]), failure: null });
    const heading = container.querySelector("header .title [role=img]");
    expect(heading?.getAttribute("aria-label")).toBe("fix this in the journey, not the spec");
    const listed = container.querySelector(`[data-journey="WrongName"] [role=img]`);
    expect(listed?.getAttribute("aria-label")).toBe("fix this in the journey, not the spec");
    const tally = [...container.querySelectorAll(".tally li")].map((li) => li.textContent?.replace(/\s+/g, " ").trim());
    expect(tally).toEqual(["✎ 1 fix this in the journey, not the spec", "✓ 1 the spec does this"]);
    expect(container.textContent).not.toMatch(/the spec does not have this yet/);
  });

  it("does not blame the spec for standing on a journey written wrong", () => {
    const onTop = { ...walk("OnTop", [line("specified", "then x = 1")]), ground: [use({ verdict: "miswritten", held: 0, kept: true, asked: [], handed: [] })] };
    const { container } = render(Journeys, { report: report([onTop]), failure: null });
    const ground = container.querySelector(".ground")?.textContent?.replace(/\s+/g, " ") ?? "";
    expect(ground).not.toMatch(/does not fully support/);
    expect(ground).toMatch(/written wrong/);
  });

  // A line of the journey below, written wrong, comes up into this walk as a
  // note. It is that journey's to fix: this one, whose own lines are fine,
  // could not be decided, and is not told to fix itself.
  it("does not tell a journey on one written wrong to fix itself", () => {
    const below = { line: 6, verdict: "miswritten" as const, about: "line 6", detail: "`bob` is nobody in this journey" };
    const onTop = {
      ...walk("OnTop", [line("specified", "then x = 1")]),
      ground: [use({ verdict: "miswritten", held: 0, kept: true, asked: [], handed: [] })],
      notes: [below],
      carried: [below],
    };
    const { container } = render(Journeys, { report: report([onTop]), failure: null });
    const heading = container.querySelector("header .title [role=img]");
    expect(heading?.getAttribute("aria-label")).toBe("this tool could not tell");
    const listed = container.querySelector(`[data-journey="OnTop"] [role=img]`);
    expect(listed?.getAttribute("aria-label")).toBe("this tool could not tell");
    const tally = [...container.querySelectorAll(".tally li")].map((li) => li.textContent?.replace(/\s+/g, " ").trim());
    expect(tally.some((entry) => entry?.startsWith("✎"))).toBe(false);
    // Nor listed among its own lines: the line is the journey below's.
    const notes = container.querySelector(".notes")?.textContent ?? "";
    expect(notes).not.toMatch(/✎/);
    expect(notes).not.toMatch(/line 6/);
  });

  // Undecided only because a journey two floors down is written wrong: still
  // a journey file's to fix, not somewhere the spec does not support.
  it("does not blame the spec for a ground undecided by a journey written wrong under it", () => {
    const setup = use({ journey: "Setup", title: "Setup", verdict: "miswritten", held: 0, of: 0, kept: true, asked: [], handed: [] });
    const middle = use({
      journey: "Middle",
      title: "Middle",
      verdict: "undecided",
      held: 0,
      of: 0,
      kept: true,
      asked: [],
      handed: [],
      under: [setup],
    });
    const onTop = { ...walk("Consumer", [line("specified", "then x = 1")]), ground: [middle] };
    const { container } = render(Journeys, { report: report([onTop]), failure: null });
    const ground = container.querySelector(".ground .prose")?.textContent?.replace(/\s+/g, " ") ?? "";
    expect(ground).not.toMatch(/does not (fully support|hold)/);
    expect(ground).toMatch(/under that one is written wrong/);
    const summary = container.querySelector(".ground .below summary")?.textContent?.replace(/\s+/g, " ") ?? "";
    expect(summary).not.toMatch(/does not hold/);
  });

  it("strikes out only the names a refused line did not hand over", () => {
    const half = {
      ...walk("Half", [line("specified", "then x = 1")]),
      ground: [
        use({
          asked: [{ from: "user", to: "ines" }, { from: "member", to: "omar" }],
          handed: [{ from: "user", to: "ines" }],
          refused: [refusal],
        }),
      ],
    };
    const { container } = render(Journeys, { report: report([half]), failure: null });
    const struck = [...container.querySelectorAll(".ground .struck")].map((name) => name.textContent?.trim());
    expect(struck).toEqual(["member as omar"]);
  });

  it("names a use's link by what it shows, and says when its line was refused", () => {
    render(Journeys, { report: report([signsUp, wrongName]), failure: null });
    return fireEvent.click(screen.getByTitle("WrongName")).then(() => {
      const link = screen.getByTitle("Read Signs Up");
      expect(link.getAttribute("aria-label")).toBe("SignsUp, asked for member as ines, refused, 1 of 1 step held");
    });
  });

  it("says in the cast which use handed a member over", () => {
    const base = walk("Uses", [line("specified", "then x = 1")]);
    const used = {
      ...base,
      cast: [{ ...base.cast[0]!, name: "ines", origin: "used" as const }],
      ground: [use()],
    };
    const { container } = render(Journeys, { report: report([used]), failure: null });
    const type = container.querySelector(".members .type")?.textContent?.replace(/\s+/g, " ").trim();
    expect(type).toBe("Member · from SignsUp (user)");
  });

  it("keeps a refused hand-over on the row of its use, with why", async () => {
    const { container } = render(Journeys, { report: report([signsUp, wrongName]), failure: null });
    await fireEvent.click(screen.getByTitle("WrongName"));
    {
      const row = container.querySelector(".ground li");
      expect(row?.textContent).toContain("with member as ines");
      expect(row?.textContent).toContain(refusal);
      expect(container.querySelector(".ground.unsound")).toBeTruthy();
      const prose = container.querySelector(".ground .prose")?.textContent ?? "";
      expect(prose).not.toContain("holds end to end");
      // Said once, where it belongs, rather than again in the box of notes.
      expect(container.querySelector(".notes")).toBeNull();
    }
  });

  // A note a used journey said on its own line 3, in its own file, is not this
  // journey's line 3: moving the refusal onto its row must not take it along.
  it("moves only the refusal itself onto the row, not another note on the same line number", () => {
    const elsewhere = "`Inner` stands on `Missing`, which no journey file declares";
    const both = {
      ...wrongName,
      notes: [...wrongName.notes, { line: 3, verdict: "undecided" as const, about: "line 3", detail: elsewhere }],
    };
    const { container } = render(Journeys, { report: report([both]), failure: null });
    expect(container.querySelector(".notes")?.textContent).toContain(elsewhere);
    expect(container.querySelector(".notes")?.textContent).not.toContain(refusal);
    // And the row is marked by its own refusal, not by the other note.
    expect(container.querySelector(".ground li [role=img]")?.getAttribute("aria-label")).toBe(
      "fix this in the journey, not the spec",
    );
  });

  it("marks each use with its own verdict, in words a screen reader hears", () => {
    const two = {
      ...walk("Two", [line("specified", "then x = 1")]),
      ground: [use(), use({ line: 4, handed: [{ from: "user", to: "omar" }], asked: [{ from: "user", to: "omar" }], verdict: "undecided" })],
    };
    const { container } = render(Journeys, { report: report([two]), failure: null });
    const marks = [...container.querySelectorAll(".ground li [role=img]")].map((mark) => mark.getAttribute("aria-label"));
    expect(marks).toEqual(["the spec does this", "this tool could not tell"]);
    const links = screen.getAllByTitle("Read Signs Up").map((link) => link.getAttribute("aria-label"));
    // Starting with what the link shows, so "click SignsUp" finds it.
    expect(links).toEqual([
      "SignsUp, used with user as ines, 1 of 1 step held",
      "SignsUp, used with user as omar, 1 of 1 step held",
    ]);
  });

  it("points the source strip at the line a use was written on", async () => {
    const { container } = render(Journeys, {
      report: report([{ ...walk("Uses", [line("specified", "then x = 1")]), ground: [use()] }, signsUp]),
      failure: null,
    });
    await fireEvent.click(screen.getByRole("button", { name: "line 3" }));
    expect(container.querySelector(".strip.open")).toBeTruthy();
    const lit = () => container.querySelector(".strip .highlit .gutter")?.textContent;
    expect(lit()).toBe("3");
    // Gone once the reader goes somewhere else and comes back: the strip is
    // about what is being read, not about a click two journeys ago.
    await fireEvent.click(screen.getByTitle("Read Signs Up"));
    await fireEvent.click(screen.getByRole("button", { name: /Back to Uses/ }));
    expect(lit()).toBe("6");
  });

  it("lists who stands on a journey with how each came out and what it took", () => {
    const ok = { ...walk("Lends", [line("specified", "then x = 1")]), ground: [use(), use({ line: 4, handed: [{ from: "user", to: "omar" }], asked: [{ from: "user", to: "omar" }] })] };
    const bad = { ...walk("Breaks", [line("refused", "then x = 2")]), ground: [use()] };
    const { container } = render(Journeys, { report: report([signsUp, ok, bad]), failure: null });
    expect(screen.getByRole("heading", { name: /Used by.*2/ })).toBeTruthy();
    const rows = [...container.querySelectorAll(".continued li")];
    expect(rows.map((row) => row.querySelector("[role=img]")?.getAttribute("aria-label"))).toEqual([
      "the spec does this",
      "the spec does something else",
    ]);
    expect(rows[0]?.textContent).toContain("user as ines · user as omar");
  });

  it("goes back to the journey a link was followed from", async () => {
    const onTop = { ...walk("OnTop", [line("specified", "then x = 1")]), ground: [use()] };
    render(Journeys, { report: report([onTop, signsUp]), failure: null });
    await fireEvent.click(screen.getByTitle("Read Signs Up"));
    expect(screen.getByRole("heading", { level: 2, name: "SignsUp" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: /Back to OnTop/ }));
    expect(screen.getByRole("heading", { level: 2, name: "OnTop" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Back to/ })).toBeNull();
  });

  // Not the first in the list: going back to the first one says nothing about
  // whether "back" went anywhere, because that is also where nothing lands.
  it("goes back to a journey that is not the first in the list", async () => {
    const onTop = { ...walk("OnTop", [line("specified", "then x = 1")]), ground: [use()] };
    render(Journeys, { report: report([signsUp, onTop]), failure: null });
    await fireEvent.click(screen.getByTitle("OnTop"));
    await fireEvent.click(screen.getByTitle("Read Signs Up"));
    expect(screen.getByRole("heading", { level: 2, name: "SignsUp" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: /Back to OnTop/ }));
    expect(screen.getByRole("heading", { level: 2, name: "OnTop" })).toBeTruthy();
  });

  // Picked on the map is somewhere new, the same as picked from the list: a
  // way back left over from before would skip what was read in between.
  it("forgets the way back when a journey is picked somewhere new", async () => {
    const onTop = { ...walk("OnTop", [line("specified", "then x = 1")]), ground: [use()] };
    render(Journeys, { report: report([onTop, signsUp]), failure: null });
    await fireEvent.click(screen.getByTitle("Read Signs Up"));
    expect(screen.getByRole("button", { name: /Back to OnTop/ })).toBeTruthy();
    await fireEvent.click(screen.getByTitle("OnTop"));
    expect(screen.queryByRole("button", { name: /Back to/ })).toBeNull();
  });

  it("groups what it was told under the journey that told it", () => {
    const one = walk("A", [line("specified", "then x = 1")]);
    const { container } = render(Journeys, {
      report: report([
        {
          ...one,
          stipulated: [
            { said: "set.parsed = true", through: "ASpecSetHasBeenRead (as tomas, set)" },
            { said: "set.module_count = 4", through: "ASpecSetHasBeenRead (as tomas, set)" },
            { said: "x = 1", through: null },
          ],
        },
      ]),
      failure: null,
    });
    const card = container.querySelector(".stipulated:not(.ground):not(.inherited)");
    expect(card?.querySelector(".prose")?.textContent).toContain("or by a journey this one stands on");
    const heads = [...(card?.querySelectorAll(".told-by") ?? [])].map((head) => head.textContent?.replace(/\s+/g, " ").trim());
    expect(heads).toEqual(["Set by ASpecSetHasBeenRead (as tomas, set)"]);
  });
});
