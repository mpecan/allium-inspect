import { describe, expect, it } from "vitest";

import type { Edge } from "../api/Edge";
import type { OutlineNode } from "../api/OutlineNode";
import type { Touch } from "../api/Touch";
import type { Walk } from "../api/Walk";
import { route, touchesOf } from "./path";

function node(id: string): OutlineNode {
  const [module = "", kind = "rule", name = ""] = id.split("::");
  return {
    id,
    kind: kind as OutlineNode["kind"],
    name,
    module,
    qualified: `${module}.${name}`,
    span: null,
    summary: { type: "none" },
  };
}

const TRIGGER = "lending::trigger::MemberBorrows";
const RULE = "lending::rule::BorrowCopy";
const LOAN = "lending::entity::Loan";
const OTHER = "lending::rule::ReturnCopy";

const NODES = [TRIGGER, RULE, LOAN, OTHER].map(node);
const EDGES: Edge[] = [
  { from: TRIGGER, to: RULE, kind: "triggers", label: "", span: null },
  { from: RULE, to: LOAN, kind: "creates", label: "", span: null },
  { from: OTHER, to: LOAN, kind: "mutates", label: "", span: null },
];

function walk(steps: Touch[][]): Walk {
  return {
    name: "W",
    title: "W",
    cast: [],
    goal: [],
    ends: [],
    line: 1,
    steps: steps.map((touched, at) => ({
      number: at + 1,
      title: `step ${at + 1}`,
      line: at + 2,
      outcomes: [],
      asides: [],
      assumed: [],
      touched,
      world: { entities: {}, config: {}, now: 0, next_ordinal: {}, answers: [] },
    })),
    stipulated: [],
    inherited: [],
    ground: [],
    notes: [],
    carried: [],
  };
}

describe("touchesOf", () => {
  const borrowed: Touch[] = [
    { node: TRIGGER, how: "set_off" },
    { node: RULE, how: "fired" },
  ];
  const refused: Touch[] = [
    { node: TRIGGER, how: "set_off" },
    { node: RULE, how: "refused" },
  ];

  it("gives one step's touches as the walk reported them", () => {
    expect(touchesOf(walk([borrowed, refused]), 2)).toEqual(refused);
  });

  it("gives a whole journey's touches once each, in the order first touched", () => {
    // The same rule fired in one step and refused in another is two facts,
    // and both stay; the trigger set off twice is one.
    expect(touchesOf(walk([borrowed, refused]), null)).toEqual([
      { node: TRIGGER, how: "set_off" },
      { node: RULE, how: "fired" },
      { node: RULE, how: "refused" },
    ]);
  });
});

describe("route", () => {
  it("draws the touched constructs and only the relationships among them", () => {
    const drawn = route(
      [
        { node: TRIGGER, how: "set_off" },
        { node: RULE, how: "fired" },
        { node: LOAN, how: "created" },
      ],
      NODES,
      EDGES,
    );
    expect(drawn.nodes.map((n) => n.id)).toEqual([TRIGGER, RULE, LOAN]);
    // ReturnCopy also touches Loan, and was not part of this route.
    expect(drawn.edges.map((e) => `${e.from}>${e.to}`)).toEqual([
      `${TRIGGER}>${RULE}`,
      `${RULE}>${LOAN}`,
    ]);
    expect(drawn.missing).toEqual([]);
  });

  it("lists how each was touched, in a fixed order of ways", () => {
    const drawn = route(
      [
        { node: LOAN, how: "created" },
        { node: RULE, how: "refused" },
        { node: TRIGGER, how: "set_off" },
      ],
      NODES,
      EDGES,
    );
    expect(drawn.ways.map((way) => [way.how, way.nodes.map((n) => n.name)])).toEqual([
      ["set_off", ["MemberBorrows"]],
      ["refused", ["BorrowCopy"]],
      ["created", ["Loan"]],
    ]);
  });

  it("returns an id the outline does not have as missing rather than dropping it", () => {
    const drawn = route(
      [
        { node: RULE, how: "fired" },
        { node: "gone::rule::Vanished", how: "fired" },
        { node: "gone::rule::Vanished", how: "refused" },
      ],
      NODES,
      EDGES,
    );
    expect(drawn.nodes.map((n) => n.id)).toEqual([RULE]);
    expect(drawn.missing).toEqual(["gone::rule::Vanished"]);
  });
});
