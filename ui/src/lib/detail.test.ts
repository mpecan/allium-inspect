import { describe, expect, it, vi } from "vitest";

import type { ModuleDetail } from "./api/ModuleDetail";
import { ApiError, StaleAnswer } from "./client";
import {
  DetailCache,
  MissingConstruct,
  OUTRUN,
  belongs,
  find,
  refused,
  settle,
  settleModule,
  type Answer,
  type ModuleAnswer,
} from "./detail";

const ID = "lending::rule::BorrowCopy";

function moduleDetail(digest: string, ids: string[] = [ID]): ModuleDetail {
  return {
    digest,
    module: "lending",
    constructs: ids.map((id) => ({
      id,
      detail: { type: "none" },
      prose: { note: [`written at ${digest}`], guidance: [] },
      obligations: [],
    })),
    unattached: [],
  };
}

/** A promise and the means to settle it from outside. */
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe("DetailCache", () => {
  it("asks once for a module selected twice before it answered", async () => {
    const pending = deferred<ModuleDetail>();
    const fetch = vi.fn(() => pending.promise);
    const cache = new DetailCache("d1", fetch);

    const first = cache.get("lending");
    const second = cache.get("lending");
    pending.resolve(moduleDetail("d1"));

    expect(await first).toBe(await second);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(fetch).toHaveBeenCalledWith("lending", "d1");
  });

  it("keeps an answer, so a sibling is read without asking", async () => {
    const fetch = vi.fn(async () => moduleDetail("d1"));
    const cache = new DetailCache("d1", fetch);
    expect(cache.peek("lending")).toBeUndefined();
    await cache.get("lending");
    await cache.get("lending");
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(cache.peek("lending")?.digest).toBe("d1");
  });

  it("does not keep a failure, so a retry asks again", async () => {
    const fetch = vi
      .fn<(module: string, digest: string) => Promise<ModuleDetail>>()
      .mockRejectedValueOnce(new ApiError("/x", 0, "gone"))
      .mockResolvedValueOnce(moduleDetail("d1"));
    const cache = new DetailCache("d1", fetch);
    await expect(cache.get("lending")).rejects.toThrow("gone");
    expect(cache.peek("lending")).toBeUndefined();
    expect((await cache.get("lending")).digest).toBe("d1");
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("does not keep a refusal either", async () => {
    const fetch = vi
      .fn<(module: string, digest: string) => Promise<ModuleDetail>>()
      .mockRejectedValueOnce(new StaleAnswer("/x", "d2", "re-read"))
      .mockResolvedValueOnce(moduleDetail("d1"));
    const cache = new DetailCache("d1", fetch);
    await expect(cache.get("lending")).rejects.toBeInstanceOf(StaleAnswer);
    await cache.get("lending");
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("forgets an evicted module", async () => {
    const fetch = vi.fn(async () => moduleDetail("d1"));
    const cache = new DetailCache("d1", fetch);
    await cache.get("lending");
    cache.evict("lending");
    expect(cache.peek("lending")).toBeUndefined();
    await cache.get("lending");
    expect(fetch).toHaveBeenCalledTimes(2);
  });
});

describe("find", () => {
  it("finds the construct asked for", () => {
    expect(find(moduleDetail("d1", ["a", ID]), ID).id).toBe(ID);
  });

  it("calls an absent construct a bug rather than an empty one", () => {
    expect(() => find(moduleDetail("d1", ["a"]), ID)).toThrow(MissingConstruct);
  });
});

describe("belongs", () => {
  it("is late when the outline moved while it was in flight", () => {
    expect(belongs("d1", "d1", "d2")).toBe("late");
  });
  it("is from another version when the server answered for one", () => {
    expect(belongs("d2", "d1", "d1")).toBe("other");
  });
  it("belongs when all three agree", () => {
    expect(belongs("d1", "d1", "d1")).toBe("yes");
  });
});

describe("settle", () => {
  const ok = (asked: string, digest = asked): Answer => ({
    id: ID,
    asked,
    detail: moduleDetail(digest),
  });

  it("applies an answer at the outline's digest for the selected construct", () => {
    const settled = settle({ digest: "d1", selected: ID }, ok("d1"), "lending/BorrowCopy");
    expect(settled?.reloadWanted).toBe(false);
    expect(settled?.state).toMatchObject({ kind: "ready", digest: "d1", id: ID });
  });

  it("discards an answer for the old version that arrives after the outline moved", () => {
    // Asked at D1, answered at D1, but the outline on screen is D2 by now.
    // Showing it would put D1's text under D2's picture.
    expect(settle({ digest: "d2", selected: ID }, ok("d1"), "q")).toBeNull();
  });

  it("discards an answer for a previous selection", () => {
    expect(
      settle({ digest: "d1", selected: "lending::rule::Other" }, ok("d1"), "q"),
    ).toBeNull();
  });

  it("refuses an answer stamped with another version, and asks for a reload", () => {
    const settled = settle({ digest: "d1", selected: ID }, ok("d1", "d2"), "q");
    expect(settled).toEqual({ state: { kind: "stale" }, reloadWanted: true });
  });

  it("turns a 409 into stale and a reload, never into text", () => {
    const answer: Answer = { id: ID, asked: "d1", error: new StaleAnswer("/x", "d2", "m") };
    expect(settle({ digest: "d1", selected: ID }, answer, "q")).toEqual({
      state: { kind: "stale" },
      reloadWanted: true,
    });
  });

  it("discards a refusal asked under an outline that has since been replaced", () => {
    const answer: Answer = { id: ID, asked: "d1", error: new StaleAnswer("/x", "d2", "m") };
    expect(settle({ digest: "d2", selected: ID }, answer, "q")).toBeNull();
  });

  it("says a failure as one", () => {
    const answer: Answer = { id: ID, asked: "d1", error: new ApiError("/x", 0, "gone away") };
    expect(settle({ digest: "d1", selected: ID }, answer, "q")).toEqual({
      state: { kind: "failed", message: "gone away" },
      reloadWanted: false,
    });
  });

  it("drops an aborted request without a word", () => {
    const answer: Answer = {
      id: ID,
      asked: "d1",
      error: new DOMException("aborted", "AbortError"),
    };
    expect(settle({ digest: "d1", selected: ID }, answer, "q")).toBeNull();
  });

  it("calls a construct the answer lacks a bug, by its qualified name", () => {
    const answer: Answer = { id: ID, asked: "d1", detail: moduleDetail("d1", ["other"]) };
    expect(settle({ digest: "d1", selected: ID }, answer, "lending/BorrowCopy")).toEqual({
      state: { kind: "missing", qualified: "lending/BorrowCopy" },
      reloadWanted: false,
    });
  });
});

describe("settleModule", () => {
  const now = { digest: "d1", module: "lending" };
  const ok = (asked: string, digest = asked): ModuleAnswer => ({
    module: "lending",
    asked,
    detail: moduleDetail(digest),
  });

  it("applies an answer at the outline's digest for the module on screen", () => {
    expect(settleModule(now, ok("d1"))).toEqual({
      state: { kind: "ready", detail: moduleDetail("d1") },
      reloadWanted: false,
    });
  });

  it("discards an answer for another module, or one asked under an older outline", () => {
    expect(settleModule({ digest: "d1", module: "catalogue" }, ok("d1"))).toBeNull();
    expect(settleModule({ digest: "d2", module: "lending" }, ok("d1"))).toBeNull();
  });

  it("refuses an answer stamped with another version, and a 409, asking for a reload", () => {
    const stale = { state: { kind: "stale" }, reloadWanted: true };
    expect(settleModule(now, ok("d1", "d2"))).toEqual(stale);
    const refused: ModuleAnswer = {
      module: "lending",
      asked: "d1",
      error: new StaleAnswer("/x", "d2", "m"),
    };
    expect(settleModule(now, refused)).toEqual(stale);
  });

  it("says a failure as one, and drops an abort without a word", () => {
    const failed: ModuleAnswer = { module: "lending", asked: "d1", error: new Error("gone") };
    expect(settleModule(now, failed)).toEqual({
      state: { kind: "failed", message: "gone" },
      reloadWanted: false,
    });
    const aborted: ModuleAnswer = {
      module: "lending",
      asked: "d1",
      error: new DOMException("aborted", "AbortError"),
    };
    expect(settleModule(now, aborted)).toBeNull();
  });
});

describe("refused", () => {
  it("waits out two refusals in a row, and says so on the third", () => {
    expect(refused(1)).toEqual({ state: { kind: "stale" }, reload: true });
    expect(refused(2)).toEqual({ state: { kind: "stale" }, reload: true });
    expect(refused(3)).toEqual({ state: { kind: "failed", message: OUTRUN }, reload: false });
  });
});
