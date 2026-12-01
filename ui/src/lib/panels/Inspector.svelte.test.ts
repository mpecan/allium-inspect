// @vitest-environment happy-dom

import { render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";

import type { ConstructDetail } from "../api/ConstructDetail";
import type { OutlineNode } from "../api/OutlineNode";
import type { Obligation } from "../api/Obligation";
import type { Prose } from "../api/Prose";
import type { DetailState } from "../detail";
import Inspector from "./Inspector.svelte";

/** A selection: what the outline says, and the detail the server sent. */
interface Picked {
  node: OutlineNode;
  construct: ConstructDetail;
}

const ENTITY = "delivery::entity::OutboxEntry";

function entity(prose: Partial<Prose>, fieldNote: string[] = []): Picked {
  return {
    node: {
      id: ENTITY,
      kind: "entity",
      name: "OutboxEntry",
      module: "delivery",
      qualified: "delivery/OutboxEntry",
      span: null,
      summary: {
        type: "entity",
        transitions: [],
        fields: [{ name: "status", type_expr: "queued | settled", enum_values: [], derived: false }],
      },
    },
    construct: {
      id: ENTITY,
      prose: { note: [], guidance: [], ...prose },
      detail: {
        type: "entity",
        kind: "internal",
        parent: null,
        transitions: [],
        fields: [
          {
            name: "status",
            type_expr: "queued | settled",
            enum_values: [],
            derived: false,
            relationship: false,
            when: null,
            note: fieldNote,
          },
        ],
      },
    },
  };
}

function ready(picked: Picked): DetailState {
  return { kind: "ready", digest: "d1", id: picked.node.id, construct: picked.construct };
}

function show(
  picked: Picked | null,
  obligations: Obligation[] = [],
  detail: DetailState = picked ? ready(picked) : { kind: "idle" },
  onretry = vi.fn(),
) {
  render(Inspector, {
    props: {
      node: picked?.node ?? null,
      detail,
      onretry,
      position: null,
      modulePath: "specs/delivery.allium",
      diagnostics: [],
      findings: [],
      obligations,
      links: { points: new Map(), written: new Map() },
      onselect: vi.fn(),
      onselectByName: vi.fn(),
      nameOf: (id: string) => id,
    },
  });
  return onretry;
}

describe("Inspector · prose", () => {
  it("shows what the author wrote above the declaration", () => {
    // More than half of a real spec is comment, and until this the panel showed
    // the fields and left the paragraph explaining them four lines up in a file
    // nobody had open.
    show(entity({ note: ["What this device has said", "and has not got rid of."] }));
    expect(screen.getByText("What this device has said and has not got rid of.")).toBeTruthy();
  });

  it("joins a wrapped paragraph and breaks where the author did", () => {
    // The lines were wrapped at their editor's column. Kept as lines in a panel
    // a third that width, a paragraph reads as a poem.
    show(entity({ note: ["first para", "wrapped", "", "second para"] }));
    expect(screen.getByText("first para wrapped")).toBeTruthy();
    expect(screen.getByText("second para")).toBeTruthy();
  });

  it("shows guidance under its own heading, and says nothing checks it", () => {
    // `@guidance` is advice to whoever builds this. Presenting it beside the
    // clauses without that would read as something the tool verified.
    show(entity({ guidance: ["A hub never pushes."] }));
    expect(screen.getByRole("heading", { name: "Guidance" })).toBeTruthy();
    expect(screen.getByText("A hub never pushes.")).toBeTruthy();
    expect(screen.getByText(/nothing checks it/)).toBeTruthy();
  });

  it("keeps a note and its guidance apart", () => {
    // Different acts: one is a comment the author left, the other a block the
    // language itself recognises. Merging them would be the tool deciding they
    // are the same thing.
    show(entity({ note: ["the note"], guidance: ["the guidance"] }));
    expect(screen.getByText("the note")).toBeTruthy();
    expect(screen.getByText("the guidance")).toBeTruthy();
  });

  it("puts a field's note under the field", () => {
    // Sixty-nine of them in one file. A section each would be sixty-nine
    // headings; under the field is where it was written.
    show(entity({}, ["An entry that lapses is deleted."]));
    expect(screen.getByText("An entry that lapses is deleted.")).toBeTruthy();
  });

  it("shows a backticked span as code rather than as backticks", () => {
    show(entity({ note: ["No `expired` here."] }));
    const code = screen.getByText("expired");
    expect(code.tagName).toBe("CODE");
    expect(screen.queryByText(/`expired`/)).toBeNull();
  });

  it("shows a starred span as emphasis rather than as stars", () => {
    show(entity({ note: ["ends up **staggered but whole**, not clipped"] }));
    expect(screen.getByText("staggered but whole").tagName).toBe("STRONG");
  });

  it("says nothing at all when there is nothing written", () => {
    show(entity({}));
    expect(screen.queryByRole("heading", { name: "Guidance" })).toBeNull();
  });

  it("draws no Fields section for a construct that declares none", () => {
    // A variant declares its own field inside its base expression rather than
    // in its body, so it can be written by rules and list no fields at all —
    // and an empty heading is a heading over nothing.
    const bare = entity({});
    bare.construct.detail = { ...bare.construct.detail, fields: [] } as typeof bare.construct.detail;
    show(bare);
    expect(screen.queryByRole("heading", { name: "Fields" })).toBeNull();
    expect(screen.queryByText(/"Written by" lists rules/)).toBeNull();
  });

  it("survives having nothing selected", () => {
    show(null);
    expect(screen.getByText(/Pick a construct/)).toBeTruthy();
  });
});

describe("Inspector · obligations", () => {
  it("lists two obligations that share an id", () => {
    // `allium plan` ids are not unique within a file: `watches` owes
    // `surface-provides.S` twice, for two operations. Keyed on the id alone,
    // the second throws `each_key_duplicate` and unmounts the panel.
    const owed = (start: number, description: string): Obligation => ({
      id: "surface-provides.S",
      category: "surface_provides",
      description,
      construct: "S",
      module: "watches",
      span: { start, end: start + 17 },
    });
    show(entity({}), [owed(945, "Verify the first operation"), owed(967, "Verify the second operation")]);
    expect(screen.getByRole("heading", { name: "Owes 2 tests" })).toBeTruthy();
    expect(screen.getByText("Verify the first operation")).toBeTruthy();
    expect(screen.getByText("Verify the second operation")).toBeTruthy();
  });
});

describe("Inspector · reading the detail", () => {
  const rule: Picked = {
    node: {
      id: "lending::rule::BorrowCopy",
      kind: "rule",
      name: "BorrowCopy",
      module: "lending",
      qualified: "lending/BorrowCopy",
      span: null,
      summary: {
        type: "rule",
        trigger: "MemberBorrows",
        source: "external",
        requires: 1,
        creates: [],
        emits: [],
      },
    },
    construct: {
      id: "lending::rule::BorrowCopy",
      prose: { note: ["Lending — the one path out of the building."], guidance: [] },
      detail: {
        type: "rule",
        trigger: "MemberBorrows",
        source: "external",
        clauses: [{ keyword: "requires", text: "copy.status = available", span: null }],
        creates: [],
        emits: [],
      },
    },
  };

  for (const state of [{ kind: "loading" }, { kind: "stale" }] as DetailState[]) {
    it(`says it is reading while ${state.kind}, and never that there is nothing`, () => {
      show(rule, [], state);
      // The header is the outline's, and is there at once.
      expect(screen.getByRole("heading", { name: "BorrowCopy" })).toBeTruthy();
      const placeholder = screen.getByText("Reading this construct…");
      expect(placeholder.closest("[aria-busy='true']")).toBeTruthy();
      expect(screen.queryByRole("heading", { name: "Clauses" })).toBeNull();
      expect(screen.queryByText(/Lending/)).toBeNull();
    });
  }

  it("shows the clauses once they are here, as the author wrote them", () => {
    show(rule);
    expect(screen.getByRole("heading", { name: "Clauses" })).toBeTruthy();
    expect(screen.getByText("copy.status = available")).toBeTruthy();
    expect(screen.getByText("Lending — the one path out of the building.")).toBeTruthy();
    expect(document.querySelector("[aria-busy='true']")).toBeNull();
  });

  it("does not show another construct's detail under this one's header", () => {
    show(rule, [], ready(entity({ note: ["the entity's note"] })));
    expect(screen.queryByText("the entity's note")).toBeNull();
    expect(screen.getByText("Reading this construct…")).toBeTruthy();
  });

  it("says a failure, and offers to ask again", async () => {
    const onretry = show(rule, [], { kind: "failed", message: "could not reach allium-inspect" });
    expect(screen.getByText(/could not reach allium-inspect/)).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Clauses" })).toBeNull();
    screen.getByRole("button", { name: "Retry" }).click();
    expect(onretry).toHaveBeenCalledOnce();
  });

  it("calls a construct the server left out a bug", () => {
    show(rule, [], { kind: "missing", qualified: "lending/BorrowCopy" });
    expect(screen.getByText(/This is a bug in allium-inspect/)).toBeTruthy();
    expect(screen.getByText("lending/BorrowCopy").tagName).toBe("CODE");
  });
});
