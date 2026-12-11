import { afterEach, describe, expect, it, vi } from "vitest";
import { fetchExamsRaw } from "./kpiApi";

const respond = (status: number, body: string, headers: Record<string, string> = {}) =>
  vi.stubGlobal("fetch", vi.fn(async () => new Response(body, { status, headers })));

afterEach(() => vi.unstubAllGlobals());

describe("fetchExamsRaw", () => {
  it("passes the raw answer on untouched, with the status", async () => {
    respond(200, '[{"subject":"X"}]');
    const r = await fetchExamsRaw(990001);
    expect(r).toMatchObject({ kind: "ok", httpStatus: 200, body: '[{"subject":"X"}]', error: null, groupId: 990001 });
  });
  it("404 is «not published», not a failure", async () => {
    respond(404, "");
    expect(await fetchExamsRaw(1)).toMatchObject({ kind: "not_found", httpStatus: 404 });
  });
  it("401/403/500 are failures that keep the status", async () => {
    for (const s of [401, 403, 500]) {
      respond(s, "forbidden");
      expect(await fetchExamsRaw(1)).toMatchObject({ kind: "failed", httpStatus: s, error: `HTTP ${s}` });
    }
  });
  it("a network or CORS error never throws", async () => {
    vi.stubGlobal("fetch", vi.fn(async () => { throw new TypeError("Failed to fetch"); }));
    const r = await fetchExamsRaw(1);
    expect(r.kind).toBe("failed");
    expect(r.httpStatus).toBeNull();
    expect(r.error).toContain("Failed to fetch");
  });
});
