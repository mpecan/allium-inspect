// @vitest-environment happy-dom

import { fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { OutlineNode } from "./api/OutlineNode";
import type { Symbol as Found } from "./api/Symbol";
import type { Symbols } from "./api/Symbols";
import { ApiError, type InspectClient } from "./client";
import Search, { AGAIN, PAUSE } from "./Search.svelte";

function node(kind: OutlineNode["kind"], name: string, module = "catalogue"): OutlineNode {
  return {
    id: `${module}::${kind}::${name}`,
    kind,
    name,
    module,
    qualified: `${module}/${name}`,
    span: null,
    summary: { type: "none" },
  };
}

const spec = [
  node("entity", "Copy"),
  node("entity", "CopyRequest"),
  node("rule", "BorrowCopy", "lending"),
];

function open(onpick = vi.fn()) {
  render(Search, { props: { nodes: spec, onpick } });
  const field = screen.getByRole("searchbox") as HTMLInputElement;
  const type = async (text: string) => {
    field.value = text;
    await fireEvent.input(field);
  };
  const press = (key: string, on: Element = field) => fireEvent.keyDown(on, { key });
  return { onpick, field, type, press };
}

/** The construct names on offer, in the order they are offered. */
const listed = () =>
  screen
    .queryAllByRole("button")
    .map((button) => button.querySelector(".found")?.textContent?.trim() ?? "");

describe("Search", () => {
  it("lists nothing until something is typed", () => {
    open();
    expect(listed()).toEqual([]);
  });

  it("lists what matches, best first", async () => {
    const { type } = open();
    await type("copy");
    expect(listed()).toEqual(["Copy", "CopyRequest", "BorrowCopy"]);
  });

  it("says where each result lives, because two modules can use one name", async () => {
    const { type } = open();
    await type("borrow");
    expect(screen.getByText("rule · lending")).toBeTruthy();
  });

  it("opens the first result on Enter, so the hands stay on the keys", async () => {
    const { type, press, onpick } = open();
    await type("copy");
    await press("Enter");
    expect(onpick).toHaveBeenCalledWith("catalogue::entity::Copy");
  });

  it("moves down the list with the arrows and opens what is highlighted", async () => {
    const { type, press, onpick } = open();
    await type("copy");
    await press("ArrowDown");
    await press("ArrowDown");
    await press("Enter");
    expect(onpick).toHaveBeenCalledWith("lending::rule::BorrowCopy");
  });

  it("wraps around rather than sticking at the end", async () => {
    const { type, press, onpick } = open();
    await type("copy");
    await press("ArrowUp");
    await press("Enter");
    expect(onpick).toHaveBeenCalledWith("lending::rule::BorrowCopy");
  });

  it("starts each new query at the top", async () => {
    // The row that was highlighted is a different construct now, and opening
    // whatever happens to be in that position is opening the wrong thing.
    const { type, press, onpick } = open();
    await type("copy");
    await press("ArrowDown");
    await type("borrow");
    await press("Enter");
    expect(onpick).toHaveBeenCalledWith("lending::rule::BorrowCopy");
    expect(onpick).toHaveBeenCalledTimes(1);
  });

  it("clears itself on Escape", async () => {
    const { type, press } = open();
    await type("copy");
    expect(listed().length).toBeGreaterThan(0);
    await press("Escape");
    expect(listed()).toEqual([]);
  });

  it("says so when nothing matches, rather than showing an empty list", async () => {
    const { type } = open();
    await type("zzz");
    expect(listed()).toEqual([]);
    expect(screen.getByText(/Nothing in this spec set/)).toBeTruthy();
  });

  it("does nothing on Enter when nothing matched", async () => {
    const { type, press, onpick } = open();
    await type("zzz");
    await press("Enter");
    expect(onpick).not.toHaveBeenCalled();
  });

  it("takes focus when the reader presses / anywhere on the page", async () => {
    const { field, press } = open();
    field.blur();
    await press("/", document.body);
    expect(document.activeElement).toBe(field);
  });

  it("leaves / alone while the reader is already typing in a field", async () => {
    // Otherwise a query cannot contain a slash, and `membership/Group` is how
    // the language itself writes a qualified name.
    const { field, press } = open();
    field.focus();
    const event = new KeyboardEvent("keydown", { key: "/", bubbles: true, cancelable: true });
    field.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
    await press("Escape");
  });
});

/** A text match for `name` in lending, found in its note. */
function found(name: string, hit = "overdue"): Found {
  return {
    id: `lending::rule::${name}`,
    name,
    kind: "rule",
    container: "lending",
    qualified: `lending/${name}`,
    location: { path: "specs/lending.allium", span: null, start: null },
    matched: {
      on: "text",
      site: "note",
      excerpt: {
        before: "Loans ",
        hit,
        after: " are chased — weekly.",
        clipped_before: true,
        clipped_after: false,
      },
    },
    rank: 4,
  };
}

function answer(query: string, symbols: Found[], digest = "d1", total = symbols.length): Symbols {
  return { digest, query, total, limit: 12, symbols };
}

type Ask = InspectClient["symbols"];

describe("Search · the words written in the spec", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  function openWith(symbols: Ask, props: { digest?: string | null; onstale?: () => void } = {}) {
    const onpick = vi.fn();
    const client = { symbols: vi.fn(symbols) };
    render(Search, { props: { nodes: spec, onpick, client, digest: "d1", ...props } });
    const field = screen.getByRole("searchbox") as HTMLInputElement;
    const type = async (text: string) => {
      field.value = text;
      await fireEvent.input(field);
    };
    const settle = async () => {
      await vi.advanceTimersByTimeAsync(PAUSE);
      await tick();
    };
    return { onpick, client, field, type, settle };
  }

  it("lists text matches after the names, saying where each was found", async () => {
    const { type, settle, client } = openWith(async (q) => answer(q, [found("Chase")]));
    await type("copy");
    await settle();
    expect(client.symbols).toHaveBeenCalledWith("copy", { scope: "text", limit: 12 }, expect.anything());
    expect(listed()).toEqual(["Copy", "CopyRequest", "BorrowCopy", "Chase"]);
    expect(screen.getByText("Found in text")).toBeTruthy();
    const excerpt = document.querySelector(".excerpt")?.textContent?.replace(/\s+/g, " ").trim();
    expect(excerpt).toBe("in the note: …Loans overdue are chased — weekly.");
    expect(document.querySelector(".excerpt mark")?.textContent).toBe("overdue");
  });

  it("reaches a text match with the arrows and opens it", async () => {
    const { type, settle, onpick } = openWith(async (q) => answer(q, [found("Chase")]));
    await type("copy");
    await settle();
    const field = screen.getByRole("searchbox");
    await fireEvent.keyDown(field, { key: "ArrowUp" });
    await fireEvent.keyDown(field, { key: "Enter" });
    expect(onpick).toHaveBeenCalledWith("lending::rule::Chase");
  });

  it("waits for typing to pause, and asks once", async () => {
    const { type, settle, client } = openWith(async (q) => answer(q, []));
    await type("o");
    await type("ov");
    await type("ove");
    await vi.advanceTimersByTimeAsync(PAUSE - 1);
    expect(client.symbols).not.toHaveBeenCalled();
    await settle();
    expect(client.symbols).toHaveBeenCalledTimes(1);
    expect(client.symbols.mock.calls[0]?.[0]).toBe("ove");
  });

  it("says it is still searching rather than that nothing was found", async () => {
    const { type } = openWith(async (q) => answer(q, []));
    await type("zzz");
    const busy = screen.getByText(/Searching the words written in it/);
    expect(busy.getAttribute("aria-busy")).toBe("true");
    expect(screen.queryByText(/^Nor does any note/)).toBeNull();
  });

  it("says when neither the names nor the text match", async () => {
    const { type, settle } = openWith(async (q) => answer(q, []));
    await type("zzz");
    await settle();
    expect(screen.getByText(/Nothing in this spec set is called that/)).toBeTruthy();
    // Not "the words do not say that": some of what the author wrote is not
    // searched, so the empty answer names where it looked.
    expect(
      screen.getByText(
        "Nor does any note, clause, condition, field, surface, invariant, enum value, config parameter or located obligation in it.",
      ),
    ).toBeTruthy();
  });

  it("ignores a slow answer to an earlier query that lands after a later one", async () => {
    let releaseFirst: (value: Symbols) => void = () => {};
    const { type, settle } = openWith((q) =>
      q === "chase"
        ? new Promise<Symbols>((resolve) => {
            releaseFirst = resolve;
          })
        : Promise.resolve(answer(q, [found("Remind")])),
    );
    await type("chase");
    await settle();
    await type("remind");
    await settle();
    releaseFirst(answer("chase", [found("Chase")]));
    await tick();
    await tick();
    expect(listed()).toEqual(["Remind"]);
  });

  it("drops an answer from another version of the spec and says so to the app", async () => {
    const onstale = vi.fn();
    const { type, settle } = openWith(async (q) => answer(q, [found("Chase")], "d2"), {
      onstale,
    });
    await type("overdue");
    await settle();
    expect(listed()).toEqual([]);
    expect(onstale).toHaveBeenCalledTimes(1);
    expect(screen.getByText(/Searching the words written in it/)).toBeTruthy();
  });

  it("asks again after a stale answer even when the digest on screen never moves", async () => {
    // Saved and reverted between asking and the poll: the outline reloads to
    // the digest already on screen, so nothing about the props changes.
    const onstale = vi.fn();
    let asked = 0;
    const { type, settle, client } = openWith(
      async (q) => {
        asked += 1;
        return answer(q, [found("Chase")], asked === 1 ? "d2" : "d1");
      },
      { onstale },
    );
    await type("overdue");
    await settle();
    expect(onstale).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(AGAIN);
    await settle();
    expect(client.symbols).toHaveBeenCalledTimes(2);
    expect(listed()).toEqual(["Chase"]);
    expect(screen.queryByText(/Searching the words written in it/)).toBeNull();
  });

  it("still finds names with the server gone, and says text needs it", async () => {
    const { type, settle } = openWith(async () => {
      throw new ApiError("/api/symbols", 0, "could not reach allium-inspect");
    });
    await type("copy");
    await settle();
    expect(listed()).toEqual(["Copy", "CopyRequest", "BorrowCopy"]);
    expect(screen.getByText(/Names only; searching the words written in the spec needs/)).toBeTruthy();
  });

  it("says why text could not be searched when the server refuses", async () => {
    const { type, settle } = openWith(async () => {
      throw new ApiError("/api/symbols", 400, "`limit` must be a whole number");
    });
    await type("copy");
    await settle();
    expect(screen.getByText(/Could not search the words .*`limit` must be a whole number/)).toBeTruthy();
  });

  it("says how many more the text holds than it lists", async () => {
    const { type, settle } = openWith(async (q) => answer(q, [found("Chase")], "d1", 30));
    await type("overdue");
    await settle();
    expect(screen.getByText(/29 more found in text/)).toBeTruthy();
  });

  it("asks nothing before an outline is on screen", async () => {
    const { type, settle, client } = openWith(async (q) => answer(q, []), { digest: null });
    await type("copy");
    await settle();
    expect(client.symbols).not.toHaveBeenCalled();
    expect(listed()).toEqual(["Copy", "CopyRequest", "BorrowCopy"]);
  });
});
