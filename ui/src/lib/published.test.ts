import { describe, expect, it, vi } from "vitest";

import { InspectClient, type Fetcher } from "./client";
import { pictureUrl } from "./journeys/evidence";
import {
  isPublished,
  publishedFetcher,
  publishedPicture,
  type Engine,
} from "./published";

const BASE = "https://someone.github.io/specs/";

/** A host serving `files` beside the page, counting what it was asked. */
function host(files: Record<string, string>) {
  const asked: string[] = [];
  const fetcher: Fetcher = async (input) => {
    asked.push(input);
    const path = input.startsWith(BASE) ? input.slice(BASE.length) : input;
    const body = files[path];
    return body === undefined
      ? new Response("", { status: 404 })
      : new Response(body);
  };
  return { fetcher, asked };
}

const SITE = JSON.stringify({
  digest: "d1",
  modules: ["catalogue", "lending"],
});

function engine(overrides: Partial<Engine> = {}): Engine {
  return {
    setup: () => JSON.stringify({ world: "seeded" }),
    step: (request) => JSON.stringify({ stepped: JSON.parse(request) }),
    symbols: (query, scope, limit) => JSON.stringify({ query, scope, limit }),
    ...overrides,
  };
}

function client(files: Record<string, string>, loaded: Engine = engine()) {
  const served = host({ "data/site.json": SITE, ...files });
  const load = vi.fn(async () => loaded);
  const api = new InspectClient(publishedFetcher(BASE, load, served.fetcher));
  return { api, load, asked: served.asked };
}

describe("a published page", () => {
  it("is recognised by the tag the export writes, and only by it", () => {
    const page = document.implementation.createHTMLDocument("page");
    expect(isPublished(page)).toBe(false);
    const meta = page.createElement("meta");
    meta.name = "allium-inspect";
    meta.content = "published";
    page.head.append(meta);
    expect(isPublished(page)).toBe(true);
  });

  it("reads the fixed answers from the files beside it", async () => {
    const { api } = client({
      "data/outline.json": '{"digest":"d1"}',
      "data/health.json": '{"revision":0}',
      "data/journeys.json": '{"files":[]}',
    });
    expect(await api.outline()).toEqual({ digest: "d1" });
    expect(await api.health()).toEqual({ revision: 0 });
    expect(await api.journeys()).toEqual({ files: [] });
  });

  it("finds a module's files by the number the site file gives it", async () => {
    const { api } = client({
      "data/detail/1.json": '{"module":"lending"}',
      "data/source/0.json": '{"module":"catalogue"}',
    });
    expect(await api.detail("lending", "d1")).toEqual({ module: "lending" });
    expect(await api.source("catalogue", "d1")).toEqual({
      module: "catalogue",
    });
  });

  it("says a module it does not hold is not on this page", async () => {
    const { api } = client({});
    await expect(api.detail("nowhere", "d1")).rejects.toThrow(
      "no module named `nowhere` is published on this page",
    );
  });

  it("names the file that is missing rather than blaming a server", async () => {
    const { api } = client({});
    await expect(api.outline()).rejects.toThrow(
      "this page is missing data/outline.json; export it again",
    );
  });

  it("asks the host for a file once, however often the page polls", async () => {
    const { api, asked } = client({ "data/health.json": '{"revision":0}' });
    await api.health();
    await api.health();
    await api.health();
    expect(asked.filter((url) => url.endsWith("health.json"))).toHaveLength(1);
  });

  it("asks again for a file that failed, since the reader may have been offline", async () => {
    let up = false;
    const fetcher: Fetcher = async () =>
      up ? new Response('{"revision":0}') : new Response("", { status: 503 });
    const api = new InspectClient(
      publishedFetcher(BASE, async () => engine(), fetcher),
    );
    await expect(api.health()).rejects.toThrow();
    up = true;
    expect(await api.health()).toEqual({ revision: 0 });
  });

  it("answers the simulator from the engine, started once from the bundle", async () => {
    const { api, load } = client({
      "data/engine.json": '{"digest":"d1","files":[]}',
    });
    expect(await api.setup()).toEqual({ world: "seeded" });
    const world = { entities: {} } as never;
    const event = { trigger: "Go" } as never;
    expect(await api.step(world, event)).toEqual({ stepped: { world, event } });
    expect(load).toHaveBeenCalledTimes(1);
    expect(load).toHaveBeenCalledWith('{"digest":"d1","files":[]}');
  });

  it("passes a search's parameters to the engine as the route would read them", async () => {
    const { api } = client({ "data/engine.json": "{}" });
    expect(await api.symbols("loan", { scope: "text", limit: 5 })).toEqual({
      query: "loan",
      scope: "text",
      limit: 5,
    });
    expect(await api.symbols("loan")).toEqual({ query: "loan" });
  });

  it("shows what the engine refused as the refusal the server would give", async () => {
    const refusing = engine({
      symbols: () => {
        throw new Error("`scope` must be `all` or `text`, not `every`");
      },
    });
    const { api } = client({ "data/engine.json": "{}" }, refusing);
    await expect(
      api.symbols("loan", { scope: "every" as "all" }),
    ).rejects.toThrow("`scope` must be `all` or `text`, not `every`");
  });

  it("refuses a route it has no answer for, by name", async () => {
    const served = host({});
    const fetch = publishedFetcher(BASE, async () => engine(), served.fetcher);
    const response = await fetch("/api/spec");
    expect(response.status).toBe(404);
    expect(await response.json()).toEqual({
      message: "/api/spec is not something a published page can answer",
    });
  });

  it("keeps its pictures beside it, under their own names", () => {
    expect(publishedPicture("their empty list.png")).toBe(
      "data/evidence/their%20empty%20list.png",
    );
    const frame = { image: "03-browser.png" } as never;
    expect(pictureUrl(frame, true)).toBe("data/evidence/03-browser.png");
    expect(pictureUrl(frame, false)).toBe("/api/evidence/03-browser.png");
  });
});
