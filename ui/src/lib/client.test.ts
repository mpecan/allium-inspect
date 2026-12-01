import { describe, expect, it, vi } from "vitest";

import { ApiError, InspectClient, StaleAnswer, type Fetcher } from "./client";

function answering(status: number, body: unknown) {
  return vi.fn<Fetcher>(
    async () =>
      new Response(typeof body === "string" ? body : JSON.stringify(body), {
        status,
        headers: { "content-type": "application/json" },
      }),
  );
}

describe("InspectClient · the spec in two halves", () => {
  it("asks for the outline", async () => {
    const fetcher = answering(200, { digest: "d1" });
    const outline = await new InspectClient(fetcher).outline();
    expect(fetcher.mock.calls[0]?.[0]).toBe("/api/spec/outline");
    expect(outline.digest).toBe("d1");
  });

  it("asks for a module's detail at the outline's digest", async () => {
    const fetcher = answering(200, { digest: "d1", module: "odd name", constructs: [] });
    await new InspectClient(fetcher).detail("odd name", "d1");
    expect(fetcher.mock.calls[0]?.[0]).toBe("/api/spec/detail/odd%20name?digest=d1");
  });

  it("asks for a module's source at the outline's digest", async () => {
    const fetcher = answering(200, { digest: "d1", module: "a/b", path: "p", text: "" });
    await new InspectClient(fetcher).source("a/b", "d&1");
    expect(fetcher.mock.calls[0]?.[0]).toBe("/api/spec/source/a%2Fb?digest=d%261");
  });

  it("asks for symbols with the query encoded, and the scope and limit only when given", async () => {
    const fetcher = answering(200, { digest: "d1", query: "a&b", total: 0, limit: 12, symbols: [] });
    const client = new InspectClient(fetcher);
    await client.symbols("a&b c");
    await client.symbols("overdue", { scope: "text", limit: 5 });
    expect(fetcher.mock.calls[0]?.[0]).toBe("/api/symbols?q=a%26b+c");
    expect(fetcher.mock.calls[1]?.[0]).toBe("/api/symbols?q=overdue&scope=text&limit=5");
  });

  it("turns a 409 into a refusal that names the version the server holds", async () => {
    const fetcher = answering(409, { digest: "d2", message: "the spec was re-read" });
    const asking = new InspectClient(fetcher).detail("lending", "d1");
    await expect(asking).rejects.toBeInstanceOf(StaleAnswer);
    await expect(asking).rejects.toMatchObject({
      current: "d2",
      status: 409,
      message: "the spec was re-read",
    });
  });

  it("still calls a refusal an API error, for code that only knows those", async () => {
    const fetcher = answering(409, "not JSON at all");
    const refusal = await new InspectClient(fetcher).detail("lending", "d1").catch((e) => e);
    expect(refusal).toBeInstanceOf(ApiError);
    expect(refusal).toBeInstanceOf(StaleAnswer);
    expect((refusal as StaleAnswer).current).toBe("");
  });

  it("keeps any other failure an ordinary API error", async () => {
    const fetcher = answering(404, "no module named `x` is loaded");
    const failure = await new InspectClient(fetcher).detail("x", "d1").catch((e) => e);
    expect(failure).toBeInstanceOf(ApiError);
    expect(failure).not.toBeInstanceOf(StaleAnswer);
    expect((failure as ApiError).message).toContain("no module named");
  });

  it("reads the message out of a JSON error body rather than showing the JSON", async () => {
    const fetcher = answering(400, {
      message: "`limit` must be a whole number",
    });
    const failure = await new InspectClient(fetcher)
      .symbols("copy")
      .catch((e) => e);
    expect(failure).toBeInstanceOf(ApiError);
    expect((failure as ApiError).status).toBe(400);
    expect((failure as ApiError).message).toBe(
      "`limit` must be a whole number",
    );
  });
});
