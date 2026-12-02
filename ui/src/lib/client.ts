// The typed HTTP client.
//
// Every type it returns is generated from the Rust structs by ts-rs into
// `src/lib/api/`, and `just types-check` fails on any drift. Nothing in this
// file restates a shape the server already defines — the only thing here is
// which URL carries which one, and what to do when a request fails.

import type { Diagnostic } from "./api/Diagnostic";
import type { Event } from "./api/Event";
import type { StepOutcome } from "./api/StepOutcome";
import type { World } from "./api/World";
import type { Setup } from "./sim/setup";
import type { Finding } from "./api/Finding";
import type { Health } from "./api/Health";
import type { JourneyReport } from "./api/JourneyReport";
import type { NodeId } from "./api/NodeId";
import type { ModuleDetail } from "./api/ModuleDetail";
import type { ModuleSource } from "./api/ModuleSource";
import type { Obligation } from "./api/Obligation";
import type { Outline } from "./api/Outline";
import type { RefusedDetail } from "./api/RefusedDetail";
import type { Symbols } from "./api/Symbols";

export type {
  Diagnostic,
  Event,
  Finding,
  Health,
  JourneyReport,
  ModuleDetail,
  ModuleSource,
  NodeId,
  Obligation,
  Outline,
  StepOutcome,
  Symbols,
  World,
};

/** A request that did not produce the document it was supposed to. */
export class ApiError extends Error {
  constructor(
    readonly url: string,
    readonly status: number,
    message: string,
  ) {
    super(message);
    this.name = "ApiError";
  }
}

/**
 * An answer refused because it belongs to another version of the spec.
 *
 * The server answers 409 when the digest a request names is not the one it
 * holds, and says which one it does hold. The caller is showing an outline
 * from before a reload, and the only honest move is to fetch the new one —
 * never to show this module's text under the old picture.
 */
export class StaleAnswer extends ApiError {
  constructor(
    url: string,
    /** The digest the server holds now. */
    readonly current: string,
    message: string,
  ) {
    super(url, 409, message);
    this.name = "StaleAnswer";
  }
}

/** Which projection of the graph to draw.
 *
 * `simulate` is not a projection — it replaces the canvas rather than filtering
 * it — but it is a mode the rail switches between, so it lives in the same type.
 */
export type ViewKind = "domain" | "flow" | "lifecycle" | "chain" | "modules";
export type Mode = ViewKind | "simulate" | "journeys";

/**
 * `fetch`, narrowed to the shape this client uses.
 *
 * Injected rather than reached for globally so the tests drive the client with
 * a stub and no network, and so a caller can supply a signal.
 */
export type Fetcher = (
  input: string,
  init?: RequestInit & { signal?: AbortSignal },
) => Promise<Response>;

/**
 * Reads the spec graph and drives the simulator.
 *
 * The base URL is empty by default because the UI is served by the same binary
 * that answers these routes. It exists for the dev server, which runs on its
 * own port and proxies across.
 */
export class InspectClient {
  constructor(
    private readonly fetcher: Fetcher = (input, init) => fetch(input, init),
    private readonly base = "",
  ) {}

  /**
   * Whether the specification is in good order, and which revision this is.
   *
   * Cheap by design: it is asked once a second so that a spec edited under the
   * tool does not leave a reader studying a picture of a file that no longer
   * says that.
   */
  async health(signal?: AbortSignal): Promise<Health> {
    return this.json<Health>("/api/health", signal);
  }

  /**
   * What the canvas, the search, the rail and the reports need up front:
   * every node with a summary, every edge, diagnostic and finding. A
   * construct's full detail, prose and obligations are asked for on selection.
   */
  async outline(signal?: AbortSignal): Promise<Outline> {
    return this.json<Outline>("/api/spec/outline", signal);
  }

  /**
   * Every construct of `module` in full, as of the spec version `digest`.
   *
   * Rejects with {@link StaleAnswer} when the server has re-read the spec
   * since that outline was fetched.
   */
  async detail(module: string, digest: string, signal?: AbortSignal): Promise<ModuleDetail> {
    return this.json<ModuleDetail>(
      `/api/spec/detail/${encodeURIComponent(module)}?digest=${encodeURIComponent(digest)}`,
      signal,
    );
  }

  /** One module's source text, for the span-anchored source panel. */
  async source(module: string, digest: string, signal?: AbortSignal): Promise<ModuleSource> {
    return this.json<ModuleSource>(
      `/api/spec/source/${encodeURIComponent(module)}?digest=${encodeURIComponent(digest)}`,
      signal,
    );
  }

  /**
   * Constructs matching `query`, after the language server's
   * `workspace/symbol`. `scope: "text"` asks only for what matched on the
   * words written in a construct, which the browser no longer holds; names it
   * searches itself. The answer carries the digest it was searched at, and the
   * caller drops it when that is not the outline on screen.
   */
  async symbols(
    query: string,
    options: { scope?: "all" | "text"; limit?: number } = {},
    signal?: AbortSignal,
  ): Promise<Symbols> {
    const params = new URLSearchParams({ q: query });
    if (options.scope) {
      params.set("scope", options.scope);
    }
    if (options.limit !== undefined) {
      params.set("limit", String(options.limit));
    }
    return this.json<Symbols>(`/api/symbols?${params.toString()}`, signal);
  }

  /**
   * Every authored journey, walked against the spec as it stands.
   *
   * Recomputed server-side with the graph rather than cached, so the verdicts
   * here always describe the specification the rest of the browser is showing.
   */
  async journeys(signal?: AbortSignal): Promise<JourneyReport> {
    return this.json<JourneyReport>("/api/journeys", signal);
  }

  /** A seeded world, and what can be done to it. */
  async setup(signal?: AbortSignal): Promise<Setup> {
    return this.json<Setup>("/api/sim/setup", signal);
  }

  /**
   * Fire `event` against `world`.
   *
   * The world goes out and the world comes back: the server keeps no session,
   * so a step is a pure function call over HTTP and going back is the client
   * simply holding on to the world it had.
   */
  async step(world: World, event: Event, signal?: AbortSignal): Promise<StepOutcome> {
    return this.json<StepOutcome>("/api/sim/step", signal, { world, event });
  }

  private async json<T>(path: string, signal?: AbortSignal, body?: unknown): Promise<T> {
    const url = `${this.base}${path}`;
    const init: RequestInit & { signal?: AbortSignal } =
      body === undefined
        ? { signal }
        : {
            signal,
            method: "POST",
            headers: { "content-type": "application/json" },
            body: JSON.stringify(body),
          };

    let response: Response;
    try {
      response = await this.fetcher(url, init);
    } catch (cause) {
      // A rejected fetch is the server having gone away — the user stopped the
      // process, or the machine slept. Saying that is more useful than
      // "TypeError: Failed to fetch".
      if (cause instanceof DOMException && cause.name === "AbortError") {
        throw cause;
      }
      throw new ApiError(
        url,
        0,
        `could not reach allium-inspect at ${url}. Is it still running?`,
      );
    }

    if (response.status === 409) {
      const refused = (await response.json().catch(() => null)) as RefusedDetail | null;
      throw new StaleAnswer(
        url,
        refused?.digest ?? "",
        refused?.message ?? `${url} belongs to another version of the spec`,
      );
    }

    if (!response.ok) {
      const detail = await response.text().catch(() => "");
      throw new ApiError(
        url,
        response.status,
        messageIn(detail) || `${url} returned ${response.status}`,
      );
    }

    try {
      return (await response.json()) as T;
    } catch {
      throw new ApiError(url, response.status, `${url} did not return JSON`);
    }
  }
}

/**
 * What an error body says. Routes that refuse a parameter answer JSON with a
 * `message`; showing that JSON raw to a reader would be the shape of the
 * answer rather than the answer. Anything else is shown as it came.
 */
function messageIn(body: string): string {
  const text = body.trim();
  try {
    const parsed: unknown = JSON.parse(text);
    if (
      typeof parsed === "object" &&
      parsed !== null &&
      "message" in parsed &&
      typeof parsed.message === "string"
    ) {
      return parsed.message;
    }
  } catch {
    /* Not JSON: a plain-text error, shown as it is. */
  }
  return text;
}
