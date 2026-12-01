// @vitest-environment happy-dom

import { render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";

import type { Assumption } from "../api/Assumption";
import type { StepOutcome } from "../api/StepOutcome";
import Trace from "./Trace.svelte";

// A plan whose term is `1.year`, under 365 days at 360 to a year (issue #41).
const CONVENTION =
  "taken at 30 days to a month and 360 to a year: a length in months has no fixed number " +
  "of days, and this comparison counted it from no date";

function assumed(expression: string): Assumption {
  return { convention: CONVENTION, expression, span: null };
}

const outcome: StepOutcome = {
  world: { entities: {}, config: {}, answers: [], now: 86_400_000, next_ordinal: {} },
  event: { trigger: "Plan", module: "retention", arguments: {}, positional: [], emitted: false },
  rules: [
    {
      rule: "retention::rule::Shorten",
      name: "Shorten",
      module: "retention",
      disposition: "fired",
      requires: [
        {
          text: "plan: Plan.term < 365.days",
          truth: "true",
          unresolved: [],
          assumed: [assumed("Plan.term < 365.days")],
        },
        { text: "not plan.short", truth: "true", unresolved: [], assumed: [] },
      ],
      effects: [],
      unresolved: [],
      unapplied: [],
      // What a `let` or an `ensures` assumed, beside what a clause did.
      assumed: [assumed("Plan.term < 365.days"), assumed("p.term = 12.months")],
    },
  ],
  invariants: [
    {
      id: "retention::invariant::TermsAreUnderTwoYears",
      name: "TermsAreUnderTwoYears",
      truth: "true",
      already_broken: false,
      unresolved: [],
      assumed: [assumed("p.term < 730.days")],
    },
  ],
  newly_enabled: [
    {
      rule: "retention::rule::Shorten",
      name: "Shorten",
      module: "retention",
      trigger: "Plan",
      source: "state",
      over: [{ kind: "ref", value: "Plan#1" }],
      binding: "plan",
      undecided: [],
      unsettled_over: [],
      assumed: [assumed("Plan.term < 365.days")],
    },
  ],
  emitted: [],
};

describe("Trace", () => {
  it("says what a decided answer assumed, under the clause, the rule, the invariant and the listing", () => {
    const { container } = render(Trace, { props: { outcome, onfire: vi.fn() } });
    // Under the clause, and under the listing: twice, and not a third time
    // under the rule, which shows only what no clause already said.
    expect(screen.getAllByText("Plan.term < 365.days")).toHaveLength(2);
    expect(screen.getByText("p.term = 12.months")).toBeTruthy();
    expect(screen.getByText("p.term < 730.days")).toBeTruthy();
    expect(screen.getAllByText(CONVENTION, { exact: false }).length).toBe(4);
    // Decided, so nothing is styled undecided.
    expect(container.querySelector(".rule.undecided")).toBeNull();
    expect(container.querySelectorAll(".assumed").length).toBe(4);
  });

  it("says nothing about assumptions when nothing was assumed", () => {
    const plain: StepOutcome = {
      ...outcome,
      rules: outcome.rules.map((rule) => ({
        ...rule,
        assumed: [],
        requires: rule.requires.map((clause) => ({ ...clause, assumed: [] })),
      })),
      invariants: [],
      newly_enabled: [],
    };
    const { container } = render(Trace, { props: { outcome: plain, onfire: vi.fn() } });
    expect(container.querySelectorAll(".assumed").length).toBe(0);
    expect(screen.queryByText(CONVENTION, { exact: false })).toBeNull();
  });
});
