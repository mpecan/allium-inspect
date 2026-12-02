// @vitest-environment happy-dom

import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";

import type { Obligation } from "../api/Obligation";
import type { ModuleState } from "../detail";
import ModulePanel from "./ModulePanel.svelte";

const ORPHAN: Obligation = {
  id: "contract-signature.Ledger.post",
  category: "contract_signature",
  description: "Verify Ledger.post has the declared signature",
  construct: "Ledger.post",
  module: "payments",
  span: { start: 4, end: 9 },
  expression: null,
  detail: [],
};

function show(detail: ModuleState) {
  const onretry = vi.fn();
  render(ModulePanel, {
    props: {
      report: { module: "lending", held: 3, exported: [], neighbours: [] },
      path: "specs/lending.allium",
      onselect: vi.fn(),
      detail,
      onretry,
      onspan: vi.fn(),
    },
  });
  return onretry;
}

function ready(unattached: Obligation[]): ModuleState {
  return { kind: "ready", detail: { digest: "d1", module: "lending", constructs: [], unattached } };
}

describe("ModulePanel · obligations owed by constructs not drawn", () => {
  it("lists them, naming what they are owed by and that it is not drawn here", () => {
    // Dropping them would leave the module owing fewer tests than allium plan
    // said, and nothing on screen would show it. Saying they name *no*
    // construct would be false: a contract is one, this tool just draws none.
    const other = { ...ORPHAN, id: "contract-signature.Ledger.void", construct: "Ledger.void" };
    show(ready([ORPHAN, other, ORPHAN]));
    expect(screen.getByRole("heading", { name: "Owed by constructs not drawn here" })).toBeTruthy();
    const said = screen.getByText(/3 obligations in this module/);
    // Each name once, in the order allium plan gave them.
    expect(said.textContent).toMatch(/Ledger\.post, Ledger\.void/);
    expect(said.textContent).not.toMatch(/Ledger\.post.*Ledger\.post/);
    expect(screen.getAllByText("Verify Ledger.post has the declared signature")).toHaveLength(3);
  });

  it("says nothing when every obligation found its construct", () => {
    show(ready([]));
    expect(screen.queryByRole("heading", { name: "Owed by constructs not drawn here" })).toBeNull();
    expect(screen.queryByText(/Reading what this module owes/)).toBeNull();
  });

  for (const state of [{ kind: "loading" }, { kind: "stale" }] as ModuleState[]) {
    it(`says it is reading while ${state.kind}, rather than implying there are none`, () => {
      show(state);
      const reading = screen.getByText("Reading what this module owes…");
      expect(reading.closest("[aria-busy='true']")).toBeTruthy();
    });
  }

  it("says a failure as one, with a retry", async () => {
    const onretry = show({ kind: "failed", message: "could not reach allium-inspect" });
    expect(screen.getByRole("alert").textContent).toMatch(/could not reach allium-inspect/);
    await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(onretry).toHaveBeenCalledTimes(1);
  });
});
