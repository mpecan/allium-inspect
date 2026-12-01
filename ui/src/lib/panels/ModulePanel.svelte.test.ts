// @vitest-environment happy-dom

import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";

import type { Obligation } from "../api/Obligation";
import type { ModuleState } from "../detail";
import ModulePanel from "./ModulePanel.svelte";

const ORPHAN: Obligation = {
  id: "rule-success.Gone",
  category: "rule_success",
  description: "Verify rule Gone succeeds",
  construct: "Gone",
  module: "lending",
  span: { start: 4, end: 9 },
  expression: null,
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

describe("ModulePanel · obligations naming no construct", () => {
  it("lists them, and says the tool found nowhere to attach them", () => {
    // Dropping them would leave the module owing fewer tests than allium plan
    // said, and nothing on screen would show it.
    show(ready([ORPHAN]));
    expect(screen.getByRole("heading", { name: "Owed by no construct" })).toBeTruthy();
    expect(screen.getByText(/1 obligation in this module names no construct in it/)).toBeTruthy();
    expect(screen.getByText("Verify rule Gone succeeds")).toBeTruthy();
  });

  it("says nothing when every obligation found its construct", () => {
    show(ready([]));
    expect(screen.queryByRole("heading", { name: "Owed by no construct" })).toBeNull();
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
