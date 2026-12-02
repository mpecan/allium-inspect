// A step, or a whole journey, as the route it took through the spec.
//
// The walk reports what each step touched as the graph's own ids (see
// `touched.rs`); this turns that into what the canvas draws — those constructs
// and the relationships between them — and into the plain list beside it that
// says how each one was touched, because a box on a canvas cannot say "this
// rule was refused".
//
// Nothing is dropped quietly. An id the outline on screen does not have (the
// journey report and the outline are fetched apart, and a reload can land
// between them) is returned as `missing`, for the panel to say so.

import type { Edge } from "../api/Edge";
import type { OutlineNode } from "../api/OutlineNode";
import type { Touch } from "../api/Touch";
import type { Touched } from "../api/Touched";
import type { Walk } from "../api/Walk";

/** The order the ways are listed in: what started it, what ran, what it made. */
export const WAYS: readonly Touched[] = [
  "set_off",
  "fired",
  "fired_in_part",
  "refused",
  "undecided",
  "not_simulated",
  "created",
];

/** How each way of being touched reads in the list. */
export const WAY: Record<Touched, string> = {
  set_off: "set off",
  fired: "fired",
  fired_in_part: "fired, but not all it ensures was applied",
  refused: "refused by the spec",
  undecided: "could not be decided",
  not_simulated: "not run by this simulator",
  created: "made",
};

/** What one step touched, or every step of a journey, in the order touched. */
export function touchesOf(walk: Walk, step: number | null): Touch[] {
  const steps = step === null ? walk.steps : walk.steps.filter((s) => s.number === step);
  const seen = new Set<string>();
  const all: Touch[] = [];
  for (const each of steps) {
    for (const touch of each.touched) {
      const key = `${touch.node} ${touch.how}`;
      if (!seen.has(key)) {
        seen.add(key);
        all.push(touch);
      }
    }
  }
  return all;
}

/** The route as the canvas draws it, and what it could not place. */
export interface Route {
  nodes: OutlineNode[];
  edges: Edge[];
  /** Ways, in `WAYS` order, each with the constructs touched that way. */
  ways: { how: Touched; nodes: OutlineNode[] }[];
  /** Ids the outline does not have, so nothing on screen stands for them. */
  missing: string[];
}

/** The constructs `touches` name, the relationships among them, and how each was touched. */
export function route(touches: Touch[], nodes: OutlineNode[], edges: Edge[]): Route {
  const byId = new Map(nodes.map((node) => [node.id, node]));
  const drawn: OutlineNode[] = [];
  const missing: string[] = [];
  for (const touch of touches) {
    const node = byId.get(touch.node);
    if (!node) {
      if (!missing.includes(touch.node)) {
        missing.push(touch.node);
      }
    } else if (!drawn.includes(node)) {
      drawn.push(node);
    }
  }
  const on = new Set(drawn.map((node) => node.id));
  const ways = WAYS.map((how) => ({
    how,
    nodes: touches
      .filter((touch) => touch.how === how)
      .map((touch) => byId.get(touch.node))
      .filter((node): node is OutlineNode => node !== undefined),
  })).filter((way) => way.nodes.length > 0);
  return {
    nodes: drawn,
    edges: edges.filter((edge) => on.has(edge.from) && on.has(edge.to)),
    ways,
    missing,
  };
}
