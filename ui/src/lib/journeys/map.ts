// The journeys as one picture: each a box, and an arrow wherever one stands on
// another — `after:`, or a `uses:` line.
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
import type { Ground } from "../api/Ground";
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
 * Every journey as a box, and an arrow from each journey stood on to the one
 * standing on it — one per use, so a journey used twice sends two.
 *
 * A journey whose ground is not among `walks` gets no arrow from it: its own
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
    .flatMap(({ walk }) =>
      drawnGround(walk, named).map((ground) => ({
        from: journeyId(ground.journey),
        to: journeyId(walk.name),
        kind: "triggers" as const,
        label: label(ground),
        span: null,
      })),
    )
    .sort((a, b) => {
      const left = `${a.from} ${a.to} ${a.label}`;
      const right = `${b.from} ${b.to} ${b.label}`;
      return left < right ? -1 : left > right ? 1 : 0;
    });
  return { nodes, edges };
}

/**
 * What an arrow says: `then` for `after:`, the names a use handed over, or
 * `uses` for one that handed over none.
 */
function label(ground: Ground): string {
  if (ground.kept) {
    return "then";
  }
  if (ground.handed.length === 0) {
    return "uses";
  }
  return ground.handed.map((handed) => `as ${handed.to}`).join(", ");
}

/** The journeys that stand on `name`, each once, in the order they are listed. */
export function usedBy(walks: Placed[], name: string): Walk[] {
  return walks
    .filter(({ walk }) => walk.ground.some((ground) => ground.journey === name))
    .map(({ walk }) => walk);
}

/** The ground of a walk that is among `named`: what draws an arrow. */
export function drawnGround(walk: Walk, named: Set<string>): Ground[] {
  return walk.ground.filter((ground) => named.has(ground.journey));
}

function row(name: string, value: string) {
  return { name, type_expr: value, default_expr: null };
}

/**
 * The journeys in some chain: each that stands on another drawn here, and each
 * that another stands on. The ones standing alone are what is left.
 */
export function inChains(walks: Placed[]): Set<string> {
  const named = new Set(walks.map((entry) => entry.walk.name));
  const linked = new Set<string>();
  for (const { walk } of walks) {
    for (const ground of drawnGround(walk, named)) {
      linked.add(walk.name);
      linked.add(ground.journey);
    }
  }
  return linked;
}

/** How many journeys stand on another drawn here. */
export function standing(walks: Placed[]): number {
  const named = new Set(walks.map((entry) => entry.walk.name));
  return walks.filter(({ walk }) => drawnGround(walk, named).length > 0).length;
}
