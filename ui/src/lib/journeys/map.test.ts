import { describe, expect, it } from "vitest";

import type { Ground } from "../api/Ground";
import type { Verdict } from "../api/Verdict";
import type { Walk } from "../api/Walk";
import {
  around,
  inChains,
  journeyId,
  journeyMap,
  journeyOf,
  type Placed,
  usedBy,
} from "./map";

/** `after: journey`. */
function after(journey: string): Ground {
  return {
    journey,
    title: journey,
    verdict: "specified",
    held: 1,
    of: 1,
    line: 2,
    kept: true,
    handed: [],
    asked: [],
    refused: [],
  };
}

/** `uses: journey with from as to, …`. */
function uses(journey: string, ...pairs: [string, string][]): Ground {
  return {
    ...after(journey),
    kept: false,
    handed: pairs.map(([from, to]) => ({ from, to })),
    asked: pairs.map(([from, to]) => ({ from, to })),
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
      world: {
        entities: {},
        config: {},
        now: 0,
        next_ordinal: {},
        answers: [],
      },
    })),
    stipulated: [],
    inherited: [],
    ground:
      before === null
        ? []
        : typeof before === "string"
          ? [after(before)]
          : before,
    notes: [],
    carried: [],
  };
}

function placed(
  w: Walk,
  verdict: Verdict = "specified",
  file = "shop.journey",
): Placed {
  return { walk: w, file, verdict };
}

describe("journeyMap", () => {
  it("draws each journey as a box saying how much of it holds, and where it is", () => {
    const { nodes } = journeyMap([
      placed(walk("SignsUp", null, ["specified", "refused"]), "refused"),
    ]);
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

  it("says a journey written wrong is the journey's to fix, not missing from the spec", () => {
    const { nodes } = journeyMap([placed(walk("Lost"), "miswritten")]);
    const verdict = nodes[0]?.summary;
    const row =
      verdict?.type === "config"
        ? verdict.parameters.find((p) => p.name === "verdict")
        : undefined;
    expect(row?.type_expr).toBe("fix journey");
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

  it("draws one arrow per pair of journeys, saying what every use between them handed over", () => {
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
    // One arrow, not two lying on top of each other with two labels fighting
    // for the gap between the boxes: how many uses, and who each one made.
    expect(edges.map((edge) => [edge.from, edge.to, edge.label])).toEqual([
      ["Shelves::journey", "Lends::journey", "uses"],
      ["SignsUp::journey", "Lends::journey", "×2 · user→ines, user→omar"],
    ]);
  });

  it("spells each hand-over as the used journey's name and the one it became", () => {
    const { edges } = journeyMap([
      placed(walk("SignsUp")),
      placed(walk("Shelves")),
      placed(
        walk("Lends", [
          uses("SignsUp", ["user", "ines"], ["card", "card"]),
          uses("SignsUp", ["user", "ines"]),
          uses("Shelves", ["copy", "book"]),
        ]),
      ),
    ]);
    // A name handed over as itself is still a hand-over, and is spelled as
    // one; the same hand-over written twice is said once.
    expect(edges.map((edge) => edge.label)).toEqual([
      "copy→book",
      "×2 · user→ines, card→card",
    ]);
  });

  it("marks a name handed over as itself on an arrow that also says then", () => {
    const { edges } = journeyMap([
      placed(walk("Shelves")),
      placed(
        walk("Lends", [after("Shelves"), uses("Shelves", ["copy", "copy"])]),
      ),
    ]);
    // A bare `copy` beside `then` would not say it came from a `uses:` line.
    expect(edges.map((edge) => edge.label)).toEqual(["×2 · then · copy→copy"]);
  });

  it("dashes an arrow that stands only for uses: lines, and leaves after: solid", () => {
    const drawn = journeyMap([
      placed(walk("SignsUp")),
      placed(walk("Shelves")),
      placed(walk("Buys", "SignsUp")),
      placed(
        walk("Lends", [uses("SignsUp", ["user", "ines"]), uses("Shelves")]),
      ),
      // Both at once: the arrow says `then`, so it is drawn as `after:` is.
      placed(
        walk("Returns", [after("Shelves"), uses("Shelves", ["copy", "book"])]),
      ),
    ]);
    expect([...drawn.dashed].sort()).toEqual([
      "Shelves::journey->Lends::journey",
      "SignsUp::journey->Lends::journey",
    ]);
  });

  it("says on the arrow when the line it stands for was refused", () => {
    const refused: Ground = {
      ...uses("SignsUp"),
      asked: [{ from: "member", to: "ines" }],
      refused: ["`SignsUp` binds no `member`"],
    };
    const { edges } = journeyMap([
      placed(walk("SignsUp")),
      placed(walk("Wrong", [refused])),
    ]);
    expect(edges.map((edge) => edge.label)).toEqual(["member→ines · refused"]);
  });

  it("draws no arrow into empty space for a journey continuing from one that does not exist", () => {
    const { nodes, edges } = journeyMap([
      placed(walk("Orphan", "NobodyWroteThis")),
    ]);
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
    expect(usedBy(walks, "SignsUp").map((w) => w.walk.name)).toEqual([
      "ChangesTheirEmail",
      "BuysSomething",
    ]);
    expect(usedBy(walks, "ReturnsIt")).toEqual([]);
    const lends = placed(
      walk("Lends", [
        uses("SignsUp", ["user", "ines"]),
        uses("SignsUp", ["user", "omar"]),
      ]),
    );
    const all = usedBy([...walks, lends], "SignsUp");
    expect(all.map((w) => w.walk.name)).toEqual([
      "ChangesTheirEmail",
      "BuysSomething",
      "Lends",
    ]);
    // Each with every use it makes of this one, and how it came out.
    expect(all[2]?.uses.map((use) => use.handed[0]?.to)).toEqual([
      "ines",
      "omar",
    ]);
    expect(all[2]?.verdict).toBe("specified");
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
    const lends = placed(
      walk("Lends", [uses("ReadsTheFaq", ["user", "ines"])]),
    );
    expect([...inChains([...walks, lends])].sort()).toEqual([
      "BuysSomething",
      "Lends",
      "ReadsTheFaq",
      "SignsUp",
    ]);
  });
});

describe("around", () => {
  it("lights the arrows into and out of the journey being read, and dims no box", () => {
    const drawn = journeyMap([
      placed(walk("SignsUp")),
      placed(walk("Lends", "SignsUp")),
      placed(walk("Returns", "Lends")),
      placed(walk("Shelves")),
      placed(walk("Browses", "Shelves")),
    ]);
    const trace = around(drawn, "Lends");
    expect(
      [...(trace?.edges ?? [])].map((edge) => `${edge.from} ${edge.to}`).sort(),
    ).toEqual([
      "Lends::journey Returns::journey",
      "SignsUp::journey Lends::journey",
    ]);
    // Every box stays lit: this says which arrows are this journey's, not
    // that the rest of the map stopped mattering.
    expect(trace?.nodes.size).toBe(5);
  });

  // A journey in no chain has no arrows to light, and an empty trace would
  // dim every arrow on the map for the sake of none.
  it("lights nothing, and dims nothing, for a journey with no arrow", () => {
    const drawn = journeyMap([
      placed(walk("SignsUp")),
      placed(walk("Lends", "SignsUp")),
      placed(walk("Alone")),
    ]);
    expect(around(drawn, "Alone")).toBeNull();
  });
});
