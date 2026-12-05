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
import { edgeKey } from "../graph/paint";
import { isJourneyNode, JOURNEY } from "../graph/views";
import type { Trace } from "../graph/trace";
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
 * Every journey as a box, and one arrow from each journey stood on to each one
 * standing on it — one per pair, however many uses it carries.
 *
 * One per use drew a journey used twice as two arrows on the same route, each
 * with a label wanting the same gap between the boxes; with a few journeys the
 * labels covered each other and the boxes. So the arrow says how many uses it
 * stands for and every name they handed over, and the Steps view has each use
 * on its own line.
 *
 * An arrow that stands only for `uses:` lines is drawn dashed, named in
 * `dashed`; one with an `after:` among it is solid. The label says which as
 * well, but a label is 9px on a map zoomed out to fit, and a stroke is still
 * a stroke at any size.
 *
 * A journey whose ground is not among `walks` gets no arrow from it: its own
 * report already says the journey it names does not exist, and an arrow into
 * empty space would say less than that.
 */
export function journeyMap(walks: Placed[]): Drawn {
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
  const dashed = new Set<string>();
  const edges: Edge[] = walks
    .flatMap(({ walk }) => {
      const pairs = new Map<string, Ground[]>();
      for (const ground of drawnGround(walk, named)) {
        pairs.set(ground.journey, [
          ...(pairs.get(ground.journey) ?? []),
          ground,
        ]);
      }
      return [...pairs].map(([from, grounds]) => {
        const edge = {
          from: journeyId(from),
          to: journeyId(walk.name),
          kind: "triggers" as const,
          label: label(grounds),
          span: null,
        };
        if (grounds.every((ground) => !ground.kept)) {
          dashed.add(edgeKey(edge));
        }
        return edge;
      });
    })
    .sort((a, b) => {
      const left = `${a.from} ${a.to} ${a.label}`;
      const right = `${b.from} ${b.to} ${b.label}`;
      return left < right ? -1 : left > right ? 1 : 0;
    });
  return { nodes, edges, dashed };
}

/** The map as drawn: the boxes, the arrows, and which arrows are dashed. */
export interface Drawn {
  nodes: OutlineNode[];
  edges: Edge[];
  /** The arrows standing only for `uses:` lines, by `edgeKey`. */
  dashed: Set<string>;
}

/**
 * What an arrow says: `then` for `after:`, the names its uses asked for, or
 * `uses` for one that asked for none — with how many uses when it is more than
 * one, and `refused` when any of their lines was.
 *
 * A name is spelled `user→ines`, the used journey's name and the one it became
 * here: `as ines` alone left a reader to open the journey to learn which of its
 * people Ines is. A name handed over as itself is spelled the same way,
 * `copy→copy`: a bare `copy` beside `then` would not say it came from a
 * `uses:` line, and on a dashed arrow would have no verb at all.
 */
function label(grounds: Ground[]): string {
  const parts: string[] = [];
  if (grounds.length > 1) {
    parts.push(`×${grounds.length}`);
  }
  if (grounds.some((ground) => ground.kept)) {
    parts.push("then");
  }
  const names = [
    ...new Set(
      grounds.flatMap((ground) =>
        ground.asked.map(({ from, to }) => `${from}→${to}`),
      ),
    ),
  ];
  if (names.length > 0) {
    parts.push(names.join(", "));
  } else if (grounds.some((ground) => !ground.kept)) {
    parts.push("uses");
  }
  if (grounds.some((ground) => ground.refused.length > 0)) {
    parts.push("refused");
  }
  return parts.join(" · ");
}

/** A journey standing on another, every use it makes of it, and how it came out. */
export interface Standing {
  walk: Walk;
  verdict: Verdict;
  uses: Ground[];
}

/** The journeys that stand on `name`, each once, in the order they are listed. */
export function usedBy(walks: Placed[], name: string): Standing[] {
  return walks
    .map(({ walk, verdict }) => ({
      walk,
      verdict,
      uses: walk.ground.filter((ground) => ground.journey === name),
    }))
    .filter((entry) => entry.uses.length > 0);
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

/**
 * The arrows into and out of the journey being read, as a trace the canvas can
 * light — with every box on it, so none is dimmed; or null when it has none. A map of a few dozen
 * journeys is a tangle of arrows; the reader's question is which of them are
 * this journey's, and the answer should not cost them the rest of the picture.
 */
export function around(
  drawn: { nodes: OutlineNode[]; edges: Edge[] },
  name: string,
): Trace | null {
  const id = journeyId(name);
  const edges = new Set(
    drawn.edges.filter((edge) => edge.from === id || edge.to === id),
  );
  // None to light: a trace of nothing would dim every arrow for no reason.
  if (edges.size === 0) {
    return null;
  }
  return {
    nodes: new Set(drawn.nodes.map((node) => node.id)),
    edges,
    depth: 1,
  };
}
