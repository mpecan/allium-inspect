import { describe, expect, it } from "vitest";

import type { Verdict } from "../api/Verdict";
import type { Walk } from "../api/Walk";
import { continuedBy, inChains, journeyId, journeyMap, journeyOf, type Placed } from "./map";

function walk(name: string, after: string | null = null, verdicts: Verdict[] = ["specified"]): Walk {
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
    after:
      after === null
        ? null
        : { journey: after, title: after, verdict: "specified", held: 1, of: 1 },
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

describe("continuedBy", () => {
  it("lists the journeys that start where this one ended, in list order", () => {
    const walks = [
      placed(walk("SignsUp")),
      placed(walk("ChangesTheirEmail", "SignsUp")),
      placed(walk("BuysSomething", "SignsUp")),
      placed(walk("ReturnsIt", "BuysSomething")),
    ];
    expect(continuedBy(walks, "SignsUp").map((w) => w.name)).toEqual([
      "ChangesTheirEmail",
      "BuysSomething",
    ]);
    expect(continuedBy(walks, "ReturnsIt")).toEqual([]);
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
  });
});
