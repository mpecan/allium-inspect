// Turning laid-out nodes into the array Svelte Flow owns.
//
// Svelte Flow does not just read that array — it writes back to it, recording
// the box it measured each node to be. Those measurements are what edge
// routing is computed from: a node whose `measured` is missing has its handle
// bounds reset and is re-measured, and until that lands there is nowhere for an
// edge to attach, so the edge is not drawn.
//
// So repainting merges. The appearance comes from this side; the measurements
// are carried over from what the canvas last wrote. That is why this is a
// function rather than three lines inside the component, and why it is worth a
// test: getting it wrong does not break the nodes, it silently empties the
// graph of its edges.
//
// The edges are painted here too, so the rules for how one looks — lit,
// receding, labelled, dashed — are a function a test can ask, not a block
// inside a component.

import { type Edge as FlowEdge, MarkerType, type Node as FlowNode } from "@xyflow/svelte";

import type { Edge } from "../api/Edge";
import type { ViewKind } from "../client";
import type { Point } from "./route";
import type { Trace } from "./trace";

/**
 * `placed` repainted for the current selection and trace.
 *
 * `previous` is the array Svelte Flow has been writing to.
 */
export function paint(
  placed: FlowNode[],
  previous: FlowNode[],
  selected: string | null,
  trace: Trace | null,
): FlowNode[] {
  const measured = new Map(
    previous.flatMap((node) =>
      node.measured ? [[node.id, node] as const] : [],
    ),
  );
  return placed.map((node) => {
    const carried = measured.get(node.id);
    return {
      ...node,
      measured: carried?.measured,
      width: carried?.width,
      height: carried?.height,
      // Never a hull. Svelte Flow elevates the selected node above its
      // neighbours, which is right for a construct and ruinous for the plate
      // *behind* a file's constructs — it comes forward and hides them. The
      // plate is inert on the canvas, so a click cannot select one; this is
      // for the id arriving from anywhere else at all.
      selected: node.type !== "hull" && node.id === selected,
      data: {
        ...node.data,
        dimmed: trace !== null && !trace.nodes.has(node.id),
      },
    };
  });
}

/** How the canvas names an edge between two nodes: one per pair, in a view. */
export function edgeKey(edge: { from: string; to: string }): string {
  return `${edge.from}->${edge.to}`;
}

/**
 * `edges` as Svelte Flow draws them: along ELK's route, lit or receding with
 * the trace, and labelled where a label is worth its room.
 *
 * `dashed` names, by {@link edgeKey}, the edges drawn with a broken line — for
 * a picture whose arrows are of two kinds the label alone would have to tell
 * apart. Null where every arrow is drawn alike.
 */
export function paintEdges(
  edges: Edge[],
  view: ViewKind,
  trace: Trace | null,
  placed: { routes: Map<number, Point[]>; labels: Map<number, Point> },
  dashed: ReadonlySet<string> | null,
): FlowEdge[] {
  const onPath = new Set(trace ? [...trace.edges].map(edgeKey) : []);
  return edges.map((edge, index) => {
    const key = edgeKey(edge);
    const traced = trace !== null && onPath.has(key);
    const lit = trace === null || traced;
    const broken = dashed?.has(key) === true;
    return {
      id: `e${index}:${key}`,
      type: "routed",
      data: { points: placed.routes.get(index), labelAt: placed.labels.get(index) },
      source: edge.from,
      target: edge.to,
      // Labelled only on a traced path. A real spec set has hundreds of
      // edges, and a label on every one covers the graph it is describing —
      // the reader is following one chain, and that is the one worth naming.
      //
      // The modules view is the exception, because there the label *is* the
      // content: an edge weighted 16 and an edge weighted 1 are different
      // relationships, and hiding that leaves five boxes joined by arrows
      // that all look alike. It can afford it — one node per file means ten
      // edges where the others have hundreds.
      label: traced || view === "modules" ? edge.label : undefined,
      // Svelte Flow draws an animated edge dashed and moving. Where a dash
      // already says which kind an arrow is, that would draw every lit arrow
      // as the dashed kind; colour and weight say it is lit instead.
      animated: traced && dashed === null,
      // Opacity mixed into the stroke rather than set as a property: the
      // property applies to the arrowhead too, and an edge that recedes
      // correctly leaves a head too faint to read a direction from. The line
      // stays background; the head does not.
      style: `stroke: ${
        traced
          ? "var(--edge-active)"
          : `color-mix(in srgb, var(--edge) ${lit ? 70 : 14}%, var(--ground-canvas))`
      }; stroke-width: ${traced ? 1.8 : 1}; opacity: ${traced ? 0.9 : 1};${
        broken ? " stroke-dasharray: 5 4;" : ""
      }`,
      // The label is an HTML element, so the emphasis is `color`.
      labelStyle: traced || view === "modules" ? "color: var(--ink);" : undefined,
      // Every edge in this model is directed, and in one view the direction
      // is the whole content: a Copy goes `available -> on_loan` *and*
      // `on_loan -> available`, and without a head those are one line drawn
      // twice. Sized down from the library default, which is built for a
      // canvas of a dozen edges rather than a spec set with hundreds.
      markerEnd: {
        type: MarkerType.ArrowClosed,
        width: 14,
        height: 14,
        color: traced
          ? "var(--edge-active)"
          : `color-mix(in srgb, var(--edge) ${lit ? 100 : 16}%, var(--ground-canvas))`,
      },
    } satisfies FlowEdge;
  });
}
