import { describe, expect, it } from "vitest";
import { addFilter, emptyModel, parseLogQL, toLogQL, type BuilderModel } from "./builder";

const model: BuilderModel = {
  selectors: [
    { label: "app", op: "=", value: "api" },
    { label: "env", op: "=~", value: "prod|stage" },
  ],
  lineFilters: [
    { op: "|=", value: 'say "hi"' },
    { op: "|~", value: "user_\\d+" },
  ],
  parser: "json",
  fieldFilters: [
    { field: "level", op: "=", value: "error" },
    { field: "duration_ms", op: ">", value: "250" },
  ],
};

describe("toLogQL", () => {
  it("renders all parts in order", () => {
    expect(toLogQL(model)).toBe(
      '{app="api", env=~"prod|stage"} |= "say \\"hi\\"" |~ `user_\\d+` | json | level="error" | duration_ms>250',
    );
  });

  it("skips empty line filters", () => {
    expect(toLogQL({ ...emptyModel(), selectors: [{ label: "a", op: "=", value: "b" }], lineFilters: [{ op: "|=", value: "" }] })).toBe(
      '{a="b"}',
    );
  });
});

describe("parseLogQL", () => {
  it("round-trips builder output", () => {
    expect(parseLogQL(toLogQL(model))).toEqual(model);
  });

  it("accepts hand-written queries", () => {
    expect(parseLogQL('{job="x"}|="timeout" | logfmt | status >= 500')).toEqual({
      selectors: [{ label: "job", op: "=", value: "x" }],
      lineFilters: [{ op: "|=", value: "timeout" }],
      parser: "logfmt",
      fieldFilters: [{ field: "status", op: ">=", value: "500" }],
    });
  });

  it("treats a label named json as a field filter", () => {
    expect(parseLogQL('{a="b"} | json="x"')?.fieldFilters).toEqual([{ field: "json", op: "=", value: "x" }]);
  });

  it.each([
    'sum(rate({a="b"}[1m]))',
    '{a="b"} | line_format "{{.msg}}"',
    '{a="b"} | x="1" | json',
    '{a="b"',
    '{a="b"} |= "unterminated',
  ])("rejects unsupported %s", (q) => {
    expect(parseLogQL(q)).toBeNull();
  });
});

describe("addFilter", () => {
  it("adds stream labels to the selector and replaces the opposite matcher", () => {
    let m = addFilter(emptyModel(), "app", "api", false, true);
    m = addFilter(m, "app", "api", true, true);
    expect(m.selectors).toEqual([{ label: "app", op: "!=", value: "api" }]);
  });

  it("adds parsed fields as field filters", () => {
    const m = addFilter(emptyModel(), "level", "error", false, false);
    expect(m.fieldFilters).toEqual([{ field: "level", op: "=", value: "error" }]);
  });
});
