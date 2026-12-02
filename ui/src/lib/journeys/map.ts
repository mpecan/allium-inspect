// The journeys as one picture: each a box, and an arrow wherever one starts
// where another ended (`after:`).
//
// Drawn on the same canvas as the spec, the way the modules view draws files:
// as `config`-shaped boxes whose rows are a census, because that is the one
// renderer that is a name and a few name-and-value lines. A journey is not a
// configuration block; it borrows the shape, not the meaning.
//
// What the picture is for is the thing the list cannot show: which journeys
// stand on which, so a broken foundation and everything resting on it are
// seen together rather than discovered one journey at a time.

import type { Edge } from "../api/Edge";
import type { OutlineNode } from "../api/OutlineNode";
import type { Verdict } from "../api/Verdict";
import type { Walk } from "../api/Walk";
import { isJourneyNode, JOURNEY } from "../graph/views";
import { BRIEF } from "./verdicts";

/** The canvas id of a journey's box. Journey names are unique across a set. */
export function journeyId(name: string): string {
  return `${name}${JOURNEY}`;
}

/** The journey a box stands for, or null for anything else. */
export function journeyOf(id: string): string | null {
  return isJourneyNode(id) ? id.slice(0, -JOURNEY.length) : null;
}

/** One journey, the file it is in, and how it came out. */
export interface Placed {
  walk: Walk;
  file: string;
  verdict: Verdict;
}

/**
 * Every journey as a box, and every `after:` as an arrow from the journey
 * stood on to the one standing on it.
 *
 * A journey whose predecessor is not among `walks` gets no arrow: its own
 * report already says the journey it names does not exist, and an arrow into
 * empty space would say less than that.
 */
export function journeyMap(walks: Placed[]): { nodes: OutlineNode[]; edges: Edge[] } {
  const named = new Set(walks.map((entry) => entry.walk.name));
  const nodes: OutlineNode[] = walks.map(({ walk, file, verdict }) => {
    const held = walk.steps.filter((step) =>
      step.outcomes.every((outcome) => outcome.verdict === "specified"),
    ).length;
    return {
      id: journeyId(walk.name),
      kind: "config",
      name: walk.title,
      module: file,
      qualified: walk.name,
      span: null,
      summary: {
        type: "config",
        parameters: [
          row("steps", `${held} of ${walk.steps.length} hold`),
          row("verdict", BRIEF[verdict]),
          row("file", file.replace(/\.journey$/, "")),
        ],
      },
    };
  });
  const edges: Edge[] = walks
    .filter(({ walk }) => walk.after !== null && named.has(walk.after.journey))
    .map(({ walk }) => ({
      from: journeyId(walk.after?.journey ?? ""),
      to: journeyId(walk.name),
      kind: "triggers" as const,
      label: "then",
      span: null,
    }))
    .sort((a, b) => (a.from + a.to < b.from + b.to ? -1 : a.from + a.to > b.from + b.to ? 1 : 0));
  return { nodes, edges };
}

/** The journeys that start where `name` ended, in the order they are listed. */
export function continuedBy(walks: Placed[], name: string): Walk[] {
  return walks.filter(({ walk }) => walk.after?.journey === name).map(({ walk }) => walk);
}

function row(name: string, value: string) {
  return { name, type_expr: value, default_expr: null };
}

/**
 * The journeys in some chain: each that continues from another drawn here, and
 * each that another continues from. The ones standing alone are what is left.
 */
export function inChains(walks: Placed[]): Set<string> {
  const named = new Set(walks.map((entry) => entry.walk.name));
  const linked = new Set<string>();
  for (const { walk } of walks) {
    if (walk.after !== null && named.has(walk.after.journey)) {
      linked.add(walk.name);
      linked.add(walk.after.journey);
    }
  }
  return linked;
}
