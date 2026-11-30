import { describe, expect, it } from "vitest";
import type { LogRow } from "./fields";
import { cmpNs, mergeLive, newestMs } from "./live";

let nextId = 0;
const row = (ms: number, line = `l${ms}`, labels: Record<string, string> = { app: "a" }, sub = 0): LogRow => ({
  id: nextId++,
  ns: `${ms}${String(sub).padStart(6, "0")}`,
  ms,
  labels,
  line,
});
const lines = (rows: LogRow[]) => rows.map((r) => r.line);

describe("cmpNs", () => {
  it("compares numerically, not lexically", () => {
    expect(cmpNs("999", "1000")).toBeLessThan(0);
    expect(cmpNs("1001", "1000")).toBeGreaterThan(0);
    expect(cmpNs("1000", "1000")).toBe(0);
  });
});

describe("newestMs", () => {
  it("follows the direction", () => {
    const rows = [row(3), row(2)];
    expect(newestMs(rows, "backward")).toBe(3);
    expect(newestMs([...rows].reverse(), "forward")).toBe(3);
    expect(newestMs([], "backward")).toBeNull();
  });
});

describe("mergeLive", () => {
  it("prepends new rows when newest first and skips duplicates", () => {
    const old = [row(20, "b"), row(10, "a")];
    const fresh = [row(30, "c"), { ...old[0], id: 99 }];
    const { rows, capped } = mergeLive(old, fresh, "backward", 0, 100);
    expect(lines(rows)).toEqual(["c", "b", "a"]);
    expect(rows[1]).toBe(old[0]);
    expect(capped).toBe(false);
  });

  it("appends new rows when oldest first", () => {
    const old = [row(10, "a"), row(20, "b")];
    const { rows } = mergeLive(old, [row(30, "c"), row(25, "x")], "forward", 0, 100);
    expect(lines(rows)).toEqual(["a", "b", "x", "c"]);
  });

  it("keeps distinct entries sharing the boundary millisecond", () => {
    const old = [row(20, "b", { app: "a" }, 5), row(10, "a")];
    const fresh = [row(20, "b", { app: "a" }, 5), row(20, "b", { app: "other" }, 5), row(20, "late", { app: "a" }, 1)];
    const { rows } = mergeLive(old, fresh, "backward", 0, 100);
    expect(rows.map((r) => `${r.line}/${r.labels.app}`)).toEqual(["b/a", "b/other", "late/a", "a/a"]);
  });

  it("drops rows that left the time window and caps to the limit", () => {
    const old = [row(20, "b"), row(10, "a"), row(5, "gone")];
    expect(lines(mergeLive(old, [], "backward", 8, 100).rows)).toEqual(["b", "a"]);
    const { rows, capped } = mergeLive(old, [row(30, "c")], "backward", 0, 2);
    expect(lines(rows)).toEqual(["c", "b"]);
    expect(capped).toBe(true);
  });

  it("caps oldest-first results at the oldest end", () => {
    const old = [row(10, "a"), row(20, "b")];
    const { rows, capped } = mergeLive(old, [row(30, "c")], "forward", 0, 2);
    expect(lines(rows)).toEqual(["b", "c"]);
    expect(capped).toBe(true);
  });

  it("returns the same array when nothing changed", () => {
    const old = [row(20, "b"), row(10, "a")];
    expect(mergeLive(old, [{ ...old[0] }], "backward", 0, 100).rows).toBe(old);
  });

  it("handles an empty result", () => {
    expect(lines(mergeLive([], [row(30, "c"), row(20, "b")], "backward", 0, 100).rows)).toEqual(["c", "b"]);
  });
});
