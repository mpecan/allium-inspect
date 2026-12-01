import { describe, expect, it } from "vitest";

// The same table the server's symbol search is tested against
// (`crates/inspect-model/tests/search_cases.rs`). Ranking names is done twice,
// here and in Rust, and this file is what keeps the two from disagreeing.
import table from "../../../crates/inspect-model/tests/fixtures/search-cases.json";
import type { OutlineNode } from "./api/OutlineNode";
import { search, SHOWN } from "./search";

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

interface Declared {
  kind: OutlineNode["kind"];
  name: string;
  module: string;
}

const sets = table.sets as Record<string, Declared[]>;

describe("search · the case table shared with the server", () => {
  it("has the cases it is meant to", () => {
    expect(table.cases.length).toBeGreaterThanOrEqual(10);
  });

  for (const testCase of table.cases) {
    it(`${testCase.about} (${JSON.stringify(testCase.query)})`, () => {
      const nodes = (sets[testCase.set] ?? []).map((n) => node(n.kind, n.name, n.module));
      expect(nodes.length).toBeGreaterThan(0);
      expect(search(nodes, testCase.query).map((match) => match.node.id)).toEqual(testCase.ids);
    });
  }
});

describe("search", () => {
  const spec = (sets.spec ?? []).map((n) => node(n.kind, n.name, n.module));

  it("orders identically every time it is asked", () => {
    // Two constructs can match equally well, and a reader who searches twice
    // and clicks the second result has to get the same construct.
    const shuffled = [...spec].reverse();
    expect(search(shuffled, "copy").map((m) => m.node.id)).toEqual(
      search(spec, "copy").map((m) => m.node.id),
    );
  });

  it("reports every match, and leaves the truncation to whoever shows them", () => {
    // The count is worth telling the reader — "12 of 40" is a different
    // situation from "12", and only the full list can say which it is.
    const many = Array.from({ length: 40 }, (_, index) => node("rule", `Rule${index}`));
    expect(search(many, "rule")).toHaveLength(40);
    expect(SHOWN).toBeLessThan(40);
  });
});
