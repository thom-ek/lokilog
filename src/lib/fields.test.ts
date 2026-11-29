import { describe, expect, it } from "vitest";
import { detectLevel, fieldStats, parseLine, type LogRow } from "./fields";

const row = (line: string, labels: Record<string, string> = {}, id = 0): LogRow => ({ id, ns: "1", ms: 0, labels, line });

describe("parseLine", () => {
  it("flattens JSON like Loki's json parser", () => {
    expect(parseLine('{"level":"info","http":{"status":200,"user-agent":"curl"},"tags":["a"]}')).toEqual({
      level: "info",
      http_status: "200",
      http_user_agent: "curl",
      tags: '["a"]',
    });
  });

  it("parses logfmt with quoted values", () => {
    expect(parseLine('ts=2026 level=warn msg="slow \\"query\\"" took=1.2s empty=')).toEqual({
      ts: "2026",
      level: "warn",
      msg: 'slow "query"',
      took: "1.2s",
      empty: "",
    });
  });

  it("falls back to logfmt for invalid JSON", () => {
    expect(parseLine("{broken a=b")).toEqual({ a: "b" });
  });
});

describe("detectLevel", () => {
  it("prefers labels, then fields, then text", () => {
    expect(detectLevel(row("INFO x", { level: "ERROR" }))).toBe("error");
    expect(detectLevel(row('{"severity":"warning"}'))).toBe("warn");
    expect(detectLevel(row("2026-10-31 DEBUG starting"))).toBe("debug");
    expect(detectLevel(row("nothing here"))).toBeNull();
  });
});

describe("fieldStats", () => {
  it("counts labels and parsed fields separately", () => {
    const rows = [row("level=info", { app: "api" }, 0), row("level=error", { app: "api" }, 1), row("level=info", { app: "web" }, 2)];
    const { stats } = fieldStats(rows);
    expect(stats.map((s) => [s.name, s.source, s.count, s.distinct])).toEqual([
      ["app", "label", 3, 2],
      ["level", "field", 3, 2],
    ]);
    expect(stats[1].top[0]).toEqual(["info", 2]);
  });
});
