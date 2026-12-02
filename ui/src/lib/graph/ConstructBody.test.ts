// @vitest-environment happy-dom

import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";

import type { OutlineNode } from "../api/OutlineNode";
import type { NodeSummary } from "../api/NodeSummary";
import ConstructBody from "./ConstructBody.svelte";

function node(kind: OutlineNode["kind"], name: string, detail: NodeSummary): OutlineNode {
  return {
    id: `m::${kind}::${name}`,
    kind,
    name,
    module: "m",
    qualified: `m/${name}`,
    span: null,
    summary: detail,
  };
}

function draw(construct: OutlineNode) {
  return render(ConstructBody, { props: { node: construct } });
}

describe("ConstructBody", () => {
  it("shows a construct's kind and name", () => {
    draw(node("entity", "Book", { type: "none" }));
    expect(screen.getByText("Book")).toBeTruthy();
    expect(screen.getByText("entity")).toBeTruthy();
  });

  it("calls a file's box a module and a journey's box a journey, not the shape they borrow", () => {
    // Both are drawn as `config` boxes for the census rows; saying "config"
    // over a journey would name a kind of construct it is not.
    draw({ ...node("config", "lending", { type: "none" }), id: "lending::module" });
    expect(screen.getByText("module")).toBeTruthy();
    draw({ ...node("config", "Signs Up", { type: "none" }), id: "SignsUp::journey" });
    expect(screen.getByText("journey")).toBeTruthy();
    expect(screen.queryByText("config")).toBeNull();
  });

  it("renders a rule that creates two entities", () => {
    // The shape that took the whole canvas down. `summaryRows` emits one row
    // per created entity, both labelled `creates`, and keying the list by label
    // made that a duplicate key — which Svelte 5 throws on, unmounting
    // everything rather than just this node.
    const rule = node("rule", "SendMessage", {
      type: "rule",
      trigger: "MemberSends",
      source: "external",
      requires: 0,
      creates: ["Message", "Attachment"],
      emits: ["MessageSent", "MessageQueued"],
    });
    expect(() => draw(rule)).not.toThrow();
    expect(screen.getAllByText("creates")).toHaveLength(2);
    expect(screen.getAllByText("emits")).toHaveLength(2);
    expect(screen.getByText("Attachment")).toBeTruthy();
  });

  it("renders an entity whose fields repeat a type", () => {
    const entity = node("entity", "Loan", {
      type: "entity",
      transitions: [],
      fields: [
        { name: "opened_at", type_expr: "Timestamp", enum_values: [], derived: false },
        { name: "due_at", type_expr: "Timestamp", enum_values: [], derived: false },
      ],
    });
    expect(() => draw(entity)).not.toThrow();
    expect(screen.getAllByText("Timestamp")).toHaveLength(2);
  });

  it("marks an unresolved reference as undeclared", () => {
    draw(node("external", "Phantom", { type: "none" }));
    expect(screen.getByText("not declared")).toBeTruthy();
  });

  it("badges a severity with an accessible name", () => {
    const { container } = render(ConstructBody, {
      props: { node: node("entity", "Copy", { type: "none" }), severity: "warning" },
    });
    const badge = container.querySelector(".severity");
    expect(badge?.getAttribute("aria-label")).toContain("warning");
  });

  it("shows no severity badge when nothing was reported", () => {
    const { container } = draw(node("entity", "Book", { type: "none" }));
    expect(container.querySelector(".severity")).toBeNull();
  });

  it("carries the family and kind as classes, which is what colours and shapes it", () => {
    const { container } = draw(node("trigger", "MemberSends", { type: "none" }));
    const box = container.querySelector(".construct");
    expect(box?.classList.contains("behaviour")).toBe(true);
    expect(box?.classList.contains("kind-trigger")).toBe(true);
  });

  it("dims when a trace excludes it", () => {
    const { container } = render(ConstructBody, {
      props: { node: node("entity", "Book", { type: "none" }), dimmed: true },
    });
    expect(container.querySelector(".construct")?.classList.contains("dimmed")).toBe(true);
  });
});
