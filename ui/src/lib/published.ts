// A published page: the same interface, with no server behind it.
//
// `allium-inspect --export` writes every answer that is fixed for a spec under
// `data/`, and marks `index.html` with a meta tag. On a page so marked, the
// client is handed `publishedFetcher` instead of `fetch`: it takes the same
// `/api/…` URLs and answers each from a file, or — for the two answers that
// depend on what the reader does, a simulator step and a text search — from
// the engine, which is the server's own code compiled to WebAssembly.
//
// So nothing else in the interface knows it is published. The client, the
// views and the simulator ask exactly what they ask the local tool.

import type { Fetcher } from "./client";

/** Whether this page was written by `allium-inspect --export`. */
export function isPublished(doc: Document = document): boolean {
  return (
    doc.querySelector('meta[name="allium-inspect"][content="published"]') !==
    null
  );
}

/** What the engine answers, as JSON text, in the shapes the routes answer. */
export interface Engine {
  setup(): string;
  step(request: string): string;
  symbols(query: string, scope?: string, limit?: number): string;
}

/** Read the bundle `data/engine.json` holds into a running engine. */
export type EngineLoader = (bundle: string) => Promise<Engine>;

/** `data/site.json`: the digest, and which number each module's files have. */
interface Site {
  digest: string;
  modules: string[];
}

/**
 * A fetcher answering the local tool's routes from the files beside `base`.
 *
 * A file is read once and held: the page polls `/api/health` once a second as
 * the local tool does, and a published page should not cost its host a
 * request a second for an answer that cannot change.
 */
export function publishedFetcher(
  base: string,
  loadEngine: EngineLoader,
  fetcher: Fetcher = (input, init) => fetch(input, init),
): Fetcher {
  const files = new Map<string, Promise<string>>();
  const file = (path: string): Promise<string> => {
    let held = files.get(path);
    if (!held) {
      held = fetcher(new URL(path, base).toString()).then(async (response) => {
        if (!response.ok) {
          throw new Missing(path, response.status);
        }
        return response.text();
      });
      // A failure is not held: the reader may be offline for a moment.
      held.catch(() => files.delete(path));
      files.set(path, held);
    }
    return held;
  };

  let engine: Promise<Engine> | null = null;
  const running = (): Promise<Engine> => {
    if (!engine) {
      engine = file("data/engine.json").then(loadEngine);
      engine.catch(() => {
        engine = null;
      });
    }
    return engine;
  };

  const numbered = async (module: string): Promise<number | null> => {
    const site = JSON.parse(await file("data/site.json")) as Site;
    const index = site.modules.indexOf(module);
    return index < 0 ? null : index;
  };

  return async (input, init) => {
    const url = new URL(input, "http://page.invalid");
    const path = url.pathname;
    try {
      if (path === "/api/health") return json(await file("data/health.json"));
      if (path === "/api/spec/outline")
        return json(await file("data/outline.json"));
      if (path === "/api/journeys")
        return json(await file("data/journeys.json"));

      const perModule = /^\/api\/spec\/(detail|source)\/(.+)$/.exec(path);
      if (perModule) {
        const [, kind, encoded] = perModule as unknown as [
          string,
          string,
          string,
        ];
        const module = decodeURIComponent(encoded);
        const index = await numbered(module);
        if (index === null) {
          return refusal(
            404,
            `no module named \`${module}\` is published on this page`,
          );
        }
        return json(await file(`data/${kind}/${index}.json`));
      }

      if (path === "/api/sim/setup") return json((await running()).setup());
      if (path === "/api/sim/step") {
        return json((await running()).step(String(init?.body ?? "")));
      }
      if (path === "/api/symbols") {
        const params = url.searchParams;
        const limit = params.get("limit");
        return json(
          (await running()).symbols(
            params.get("q") ?? "",
            params.get("scope") ?? undefined,
            limit === null ? undefined : Number(limit),
          ),
        );
      }
      return refusal(
        404,
        `${path} is not something a published page can answer`,
      );
    } catch (cause) {
      if (cause instanceof Missing) {
        return refusal(
          cause.status,
          `this page is missing ${cause.path}; export it again`,
        );
      }
      // What the engine throws is its own sentence: a bad scope, a spec it
      // could not read. Shown as a refusal, the way the server would.
      return refusal(
        400,
        cause instanceof Error ? cause.message : String(cause),
      );
    }
  };
}

/** Where a published page keeps a picture a sealed frame names. */
export function publishedPicture(image: string): string {
  return `data/evidence/${encodeURIComponent(image)}`;
}

/**
 * The engine the export ships, loaded from beside the page.
 *
 * Imported by URL at run time rather than bundled: it exists only when the
 * WebAssembly was built, and the local tool never needs it.
 */
export function shippedEngine(base: string): EngineLoader {
  return async (bundle) => {
    const glue = new URL("engine/inspect_engine.js", base).toString();
    const module = (await import(/* @vite-ignore */ glue)) as {
      default: (options: { module_or_path: string }) => Promise<unknown>;
      PageEngine: new (bundle: string) => Engine;
    };
    await module.default({
      module_or_path: new URL("engine/inspect_engine_bg.wasm", base).toString(),
    });
    return new module.PageEngine(bundle);
  };
}

class Missing extends Error {
  constructor(
    readonly path: string,
    readonly status: number,
  ) {
    super(`${path} returned ${status}`);
  }
}

function json(body: string): Response {
  return new Response(body, {
    status: 200,
    headers: { "content-type": "application/json" },
  });
}

function refusal(status: number, message: string): Response {
  return new Response(JSON.stringify({ message }), {
    status,
    headers: { "content-type": "application/json" },
  });
}
