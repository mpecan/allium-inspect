import { describe, expect, it } from "vitest";

import type { Ground } from "../api/Ground";
import type { Verdict } from "../api/Verdict";
import type { Walk } from "../api/Walk";
import { inChains, journeyId, journeyMap, journeyOf, type Placed, usedBy } from "./map";

/** `after: journey`. */
function after(journey: string): Ground {
  return { journey, title: journey, verdict: "specified", held: 1, of: 1, line: 2, kept: true, handed: [] };
}

/** `uses: journey with from as to, …`. */
function uses(journey: string, ...pairs: [string, string][]): Ground {
  return {
    ...after(journey),
    kept: false,
    handed: pairs.map(([from, to]) => ({ from, to })),
  };
}

function walk(
  name: string,
  before: string | null | Ground[] = null,
  verdicts: Verdict[] = ["specified"],
): Walk {
  return {
    name,
    title: name.replace(/([a-z])([A-Z])/g, "$1 $2"),
    cast: [],
    goal: [],
    ends: [],
    line: 1,
    steps: verdicts.map((verdict, at) => ({
      number: at + 1,
      title: `step ${at + 1}`,
      line: at + 2,
      outcomes: [{ line: at + 2, verdict, about: "x", detail: null }],
      asides: [],
      assumed: [],
      touched: [],
      world: { entities: {}, config: {}, now: 0, next_ordinal: {}, answers: [] },
    })),
    stipulated: [],
    inherited: [],
    ground: before === null ? [] : typeof before === "string" ? [after(before)] : before,
    notes: [],
  };
}

function placed(w: Walk, verdict: Verdict = "specified", file = "shop.journey"): Placed {
  return { walk: w, file, verdict };
}

describe("journeyMap", () => {
  it("draws each journey as a box saying how much of it holds, and where it is", () => {
    const { nodes } = journeyMap([placed(walk("SignsUp", null, ["specified", "refused"]), "refused")]);
    expect(nodes).toHaveLength(1);
    const [box] = nodes;
    expect(box?.id).toBe("SignsUp::journey");
    expect(box?.name).toBe("Signs Up");
    expect(box?.qualified).toBe("SignsUp");
    expect(box?.summary).toEqual({
      type: "config",
      parameters: [
        { name: "steps", type_expr: "1 of 2 hold", default_expr: null },
        { name: "verdict", type_expr: "spec differs", default_expr: null },
        { name: "file", type_expr: "shop", default_expr: null },
      ],
    });
  });

  it("draws an arrow from the journey stood on to each one standing on it", () => {
    const { edges } = journeyMap([
      placed(walk("SignsUp")),
      placed(walk("BuysSomething", "SignsUp")),
      placed(walk("ReturnsIt", "BuysSomething")),
      placed(walk("ChangesTheirEmail", "SignsUp")),
    ]);
    expect(edges.map((edge) => [edge.from, edge.to, edge.label])).toEqual([
      ["BuysSomething::journey", "ReturnsIt::journey", "then"],
      ["SignsUp::journey", "BuysSomething::journey", "then"],
      ["SignsUp::journey", "ChangesTheirEmail::journey", "then"],
    ]);
  });

  it("draws an arrow per use, saying what each handed over", () => {
    const { edges } = journeyMap([
      placed(walk("SignsUp")),
      placed(walk("Shelves")),
      placed(
        walk("Lends", [
          uses("SignsUp", ["user", "ines"]),
          uses("SignsUp", ["user", "omar"]),
          uses("Shelves"),
        ]),
      ),
    ]);
    // Two arrows from one box: one journey used twice is two people.
    expect(edges.map((edge) => [edge.from, edge.to, edge.label])).toEqual([
      ["Shelves::journey", "Lends::journey", "uses"],
      ["SignsUp::journey", "Lends::journey", "as ines"],
      ["SignsUp::journey", "Lends::journey", "as omar"],
    ]);
  });

  it("draws no arrow into empty space for a journey continuing from one that does not exist", () => {
    const { nodes, edges } = journeyMap([placed(walk("Orphan", "NobodyWroteThis"))]);
    expect(nodes).toHaveLength(1);
    expect(edges).toEqual([]);
  });
});

describe("journey ids", () => {
  it("reads back the journey a box stands for, and nothing else", () => {
    expect(journeyOf(journeyId("SignsUp"))).toBe("SignsUp");
    expect(journeyOf("lending::rule::BorrowCopy")).toBeNull();
  });
});

describe("usedBy", () => {
  it("lists the journeys that stand on this one, in list order, each once", () => {
    const walks = [
      placed(walk("SignsUp")),
      placed(walk("ChangesTheirEmail", "SignsUp")),
      placed(walk("BuysSomething", "SignsUp")),
      placed(walk("ReturnsIt", "BuysSomething")),
    ];
    expect(usedBy(walks, "SignsUp").map((w) => w.name)).toEqual([
      "ChangesTheirEmail",
      "BuysSomething",
    ]);
    expect(usedBy(walks, "ReturnsIt")).toEqual([]);
    const lends = placed(
      walk("Lends", [uses("SignsUp", ["user", "ines"]), uses("SignsUp", ["user", "omar"])]),
    );
    expect(usedBy([...walks, lends], "SignsUp").map((w) => w.name)).toEqual([
      "ChangesTheirEmail",
      "BuysSomething",
      "Lends",
    ]);
  });
});

describe("inChains", () => {
  it("names both ends of every link, and none of the journeys standing alone", () => {
    const walks = [
      placed(walk("SignsUp")),
      placed(walk("BuysSomething", "SignsUp")),
      placed(walk("ReadsTheFaq")),
      placed(walk("Orphan", "NobodyWroteThis")),
    ];
    expect([...inChains(walks)].sort()).toEqual(["BuysSomething", "SignsUp"]);
    const lends = placed(walk("Lends", [uses("ReadsTheFaq", ["user", "ines"])]));
    expect([...inChains([...walks, lends])].sort()).toEqual([
      "BuysSomething",
      "Lends",
      "ReadsTheFaq",
      "SignsUp",
    ]);
  });
});
