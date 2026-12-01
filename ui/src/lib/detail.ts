// A construct's detail, asked for when it is selected.
//
// The outline the canvas is drawn from carries a summary of each construct,
// not its clauses, notes or operations. Those arrive per module, on the first
// selection in that module, and are kept for the rest of that outline's life.
//
// Two things can go wrong between the outline and the answer, and neither may
// put text on screen that the spec around it does not say:
//
// - the spec is re-read between the two requests. The server refuses an
//   answer for a version it no longer holds (409), and an answer that was in
//   flight across the swap is checked against the outline's digest *when it
//   arrives*, not when it was asked for. Either way the reader is shown
//   "reading", never the old text, and the outline is fetched again;
// - the answer lacks a construct the outline has. That is a bug in this tool,
//   and is said as one rather than shown as a construct with nothing in it.
//
// Pure — no Svelte — so all of it is driven directly by tests.

import type { ConstructDetail } from "./api/ConstructDetail";
import type { ModuleDetail } from "./api/ModuleDetail";
import { StaleAnswer } from "./client";

/** What the inspector can say about the selected construct's detail. */
export type DetailState =
  | { kind: "idle" }
  | { kind: "loading" }
  | { kind: "ready"; digest: string; id: string; construct: ConstructDetail }
  | { kind: "failed"; message: string }
  | { kind: "missing"; qualified: string }
  | { kind: "stale" };

/** A right-version answer that lacks a construct the outline has. */
export class MissingConstruct extends Error {
  constructor(readonly id: string) {
    super(`the server's detail has no entry for ${id}`);
    this.name = "MissingConstruct";
  }
}

/** Fetch one module's detail at one digest. */
export type FetchDetail = (module: string, digest: string) => Promise<ModuleDetail>;

/**
 * One outline's module details, each fetched at most once at a time.
 *
 * Made per outline digest, so a reload starts an empty one and nothing from
 * the old version can be served from here. A failure is never kept: a retry
 * asks again.
 */
export class DetailCache {
  private readonly pending = new Map<string, Promise<ModuleDetail>>();
  private readonly settled = new Map<string, ModuleDetail>();

  constructor(
    /** The digest of the outline this cache belongs to. */
    readonly digest: string,
    private readonly fetchDetail: FetchDetail,
  ) {}

  /** The module's detail, sharing a request already in flight. */
  get(module: string): Promise<ModuleDetail> {
    const ready = this.settled.get(module);
    if (ready) {
      return Promise.resolve(ready);
    }
    const inFlight = this.pending.get(module);
    if (inFlight) {
      return inFlight;
    }
    const asked = this.fetchDetail(module, this.digest).then(
      (detail) => {
        this.pending.delete(module);
        this.settled.set(module, detail);
        return detail;
      },
      (error: unknown) => {
        this.pending.delete(module);
        throw error;
      },
    );
    this.pending.set(module, asked);
    return asked;
  }

  /** The module's detail when it has already arrived, without waiting. */
  peek(module: string): ModuleDetail | undefined {
    return this.settled.get(module);
  }

  /** Forget a module, so the next `get` asks the server again. */
  evict(module: string): void {
    this.pending.delete(module);
    this.settled.delete(module);
  }
}

/** The construct `id` in `detail`, or {@link MissingConstruct}. */
export function find(detail: ModuleDetail, id: string): ConstructDetail {
  const construct = detail.constructs.find((candidate) => candidate.id === id);
  if (!construct) {
    throw new MissingConstruct(id);
  }
  return construct;
}

/** What came back for a selection, with what it was asked under. */
export type Answer =
  | { id: string; asked: string; detail: ModuleDetail }
  | { id: string; asked: string; error: unknown };

/** What the screen shows now: the outline's digest and the selection. */
export interface Now {
  digest: string | null;
  selected: string | null;
}

/** An answer's effect, or `null` when it is to be discarded unseen. */
export type Settled = { state: DetailState; reloadWanted: boolean } | null;

/**
 * Whether an answer stamped `answered`, asked for under `asked`, may be shown
 * while the outline on screen is `current`.
 *
 * `"late"` when the outline moved on while it was in flight — discard it, a
 * request at the new digest is already being made. `"other"` when the server
 * answered for a version that is not the one on screen — never show it, fetch
 * the outline again.
 */
export function belongs(
  answered: string,
  asked: string,
  current: string | null,
): "yes" | "late" | "other" {
  if (asked !== current) {
    return "late";
  }
  return answered === current ? "yes" : "other";
}

/**
 * What an answer does to the inspector, judged when it *arrives*.
 *
 * Comparing against the outline at arrival rather than at request is what
 * stops a late answer for the old version landing under the new outline.
 */
export function settle(now: Now, answer: Answer, qualified: string): Settled {
  if (answer.id !== now.selected) {
    // An answer for a previous selection.
    return null;
  }
  if ("error" in answer) {
    const error = answer.error;
    if (error instanceof DOMException && error.name === "AbortError") {
      return null;
    }
    if (answer.asked !== now.digest) {
      return null;
    }
    if (error instanceof StaleAnswer) {
      return { state: { kind: "stale" }, reloadWanted: true };
    }
    const message = error instanceof Error ? error.message : String(error);
    return { state: { kind: "failed", message }, reloadWanted: false };
  }
  switch (belongs(answer.detail.digest, answer.asked, now.digest)) {
    case "late":
      return null;
    case "other":
      return { state: { kind: "stale" }, reloadWanted: true };
    case "yes":
      break;
  }
  try {
    return {
      state: {
        kind: "ready",
        digest: answer.detail.digest,
        id: answer.id,
        construct: find(answer.detail, answer.id),
      },
      reloadWanted: false,
    };
  } catch (error: unknown) {
    if (error instanceof MissingConstruct) {
      return { state: { kind: "missing", qualified }, reloadWanted: false };
    }
    throw error;
  }
}

/**
 * How many refusals in a row are waited out before saying so.
 *
 * A spec saved several times a second can refuse every answer, each reload
 * landing just before the next save. Two in a row is ordinary; the third is
 * told to the reader rather than spun on silently.
 */
export const MOST_REFUSALS = 2;

/** The message once the refusals outrun {@link MOST_REFUSALS}. */
export const OUTRUN =
  "The spec is changing faster than it can be read; it will catch up on the next save.";

/** The state after the `count`th consecutive refusal, and whether to reload. */
export function refused(count: number): { state: DetailState; reload: boolean } {
  return count > MOST_REFUSALS
    ? { state: { kind: "failed", message: OUTRUN }, reload: false }
    : { state: { kind: "stale" }, reload: true };
}
