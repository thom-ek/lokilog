/**
 * Visual query builder model and its conversion to/from LogQL.
 *
 * The builder covers a common subset of LogQL:
 *   {label="v", ...} |= "text" != "text" |~ "re" | json | field="v" | n > 10
 * `parseLogQL` returns null for anything outside this subset, so the UI can
 * fall back to the raw editor without losing the user's query.
 */

export type MatcherOp = "=" | "!=" | "=~" | "!~";
export type LineFilterOp = "|=" | "!=" | "|~" | "!~";
export type FieldOp = MatcherOp | ">" | ">=" | "<" | "<=";
export type ParserKind = "none" | "json" | "logfmt";

export interface LabelMatcher {
  label: string;
  op: MatcherOp;
  value: string;
}

export interface LineFilter {
  op: LineFilterOp;
  value: string;
}

export interface FieldFilter {
  field: string;
  op: FieldOp;
  value: string;
}

export interface BuilderModel {
  selectors: LabelMatcher[];
  lineFilters: LineFilter[];
  parser: ParserKind;
  fieldFilters: FieldFilter[];
}

export const MATCHER_OPS: MatcherOp[] = ["=", "!=", "=~", "!~"];
export const LINE_FILTER_OPS: LineFilterOp[] = ["|=", "!=", "|~", "!~"];
export const FIELD_OPS: FieldOp[] = ["=", "!=", "=~", "!~", ">", ">=", "<", "<="];

const NUMERIC_OPS = new Set<FieldOp>([">", ">=", "<", "<="]);

export function emptyModel(): BuilderModel {
  return { selectors: [], lineFilters: [], parser: "none", fieldFilters: [] };
}

export function quote(s: string): string {
  // Backticks keep regexes readable (no double escaping) when possible.
  if (s.includes("\\") && !s.includes("`")) return "`" + s + "`";
  return '"' + s.replace(/\\/g, "\\\\").replace(/"/g, '\\"') + '"';
}

export function selectorToLogQL(selectors: LabelMatcher[]): string {
  const parts = selectors.filter((m) => m.label).map((m) => `${m.label}${m.op}${quote(m.value)}`);
  return `{${parts.join(", ")}}`;
}

export function toLogQL(m: BuilderModel): string {
  let q = selectorToLogQL(m.selectors);
  for (const f of m.lineFilters) {
    if (f.value !== "") q += ` ${f.op} ${quote(f.value)}`;
  }
  if (m.parser !== "none") q += ` | ${m.parser}`;
  for (const f of m.fieldFilters) {
    if (!f.field) continue;
    const value = NUMERIC_OPS.has(f.op) ? f.value.trim() || "0" : quote(f.value);
    q += ` | ${f.field}${f.op}${value}`;
  }
  return q;
}

type Token =
  | { kind: "punct"; v: string }
  | { kind: "string"; v: string }
  | { kind: "ident"; v: string }
  | { kind: "literal"; v: string };

const PUNCT = ["|=", "|~", "!=", "!~", "=~", ">=", "<=", "{", "}", ",", "|", "=", ">", "<"];

function tokenize(src: string): Token[] | null {
  const tokens: Token[] = [];
  let i = 0;
  while (i < src.length) {
    const c = src[i];
    if (/\s/.test(c)) {
      i++;
    } else if (c === '"') {
      let v = "";
      i++;
      while (i < src.length && src[i] !== '"') {
        if (src[i] === "\\" && i + 1 < src.length) {
          const n = src[i + 1];
          v += n === "n" ? "\n" : n === "t" ? "\t" : n;
          i += 2;
        } else {
          v += src[i++];
        }
      }
      if (i >= src.length) return null;
      i++;
      tokens.push({ kind: "string", v });
    } else if (c === "`") {
      const end = src.indexOf("`", i + 1);
      if (end < 0) return null;
      tokens.push({ kind: "string", v: src.slice(i + 1, end) });
      i = end + 1;
    } else if (/[A-Za-z_]/.test(c)) {
      const m = /^[A-Za-z_][A-Za-z0-9_.]*/.exec(src.slice(i))!;
      tokens.push({ kind: "ident", v: m[0] });
      i += m[0].length;
    } else if (/[0-9-]/.test(c)) {
      const m = /^-?[0-9][0-9A-Za-z.]*/.exec(src.slice(i));
      if (!m) return null;
      tokens.push({ kind: "literal", v: m[0] });
      i += m[0].length;
    } else {
      const p = PUNCT.find((p) => src.startsWith(p, i));
      if (!p) return null;
      tokens.push({ kind: "punct", v: p });
      i += p.length;
    }
  }
  return tokens;
}

/** Parses a LogQL query into a builder model, or null if it uses unsupported syntax. */
export function parseLogQL(src: string): BuilderModel | null {
  const t = tokenize(src);
  if (!t) return null;
  let i = 0;
  const peek = () => t[i];
  const isPunct = (v: string) => t[i]?.kind === "punct" && t[i].v === v;

  const model = emptyModel();
  if (!isPunct("{")) return null;
  i++;
  while (!isPunct("}")) {
    const label = t[i++];
    const op = t[i++];
    const value = t[i++];
    if (label?.kind !== "ident" || op?.kind !== "punct" || value?.kind !== "string") return null;
    if (!MATCHER_OPS.includes(op.v as MatcherOp)) return null;
    model.selectors.push({ label: label.v, op: op.v as MatcherOp, value: value.v });
    if (isPunct(",")) i++;
    else if (!isPunct("}")) return null;
  }
  i++;

  while (i < t.length) {
    const tok = peek();
    if (tok.kind !== "punct") return null;
    if (["|=", "|~", "!=", "!~"].includes(tok.v)) {
      const value = t[i + 1];
      if (value?.kind !== "string") return null;
      model.lineFilters.push({ op: tok.v as LineFilterOp, value: value.v });
      i += 2;
    } else if (tok.v === "|") {
      const name = t[i + 1];
      if (name?.kind !== "ident") return null;
      if ((name.v === "json" || name.v === "logfmt") && !t[i + 2]?.v.match(/^(!?=~?|[<>]=?)$/)) {
        // A filter before the parser would only see stream labels; reordering would change meaning.
        if (model.parser !== "none" || model.fieldFilters.length) return null;
        model.parser = name.v;
        i += 2;
        continue;
      }
      const op = t[i + 2];
      const value = t[i + 3];
      if (op?.kind !== "punct" || !FIELD_OPS.includes(op.v as FieldOp)) return null;
      if (value?.kind !== "string" && value?.kind !== "literal") return null;
      model.fieldFilters.push({ field: name.v, op: op.v as FieldOp, value: value.v });
      i += 4;
    } else {
      return null;
    }
  }
  return model;
}

/** Adds a `label op value` filter, as a stream selector if `label` is a stream label, otherwise as a field filter. */
export function addFilter(m: BuilderModel, label: string, value: string, negate: boolean, isStreamLabel: boolean): BuilderModel {
  const op = negate ? "!=" : "=";
  if (isStreamLabel) {
    const selectors = m.selectors.filter((s) => !(s.label === label && s.op === (negate ? "=" : "!=") && s.value === value));
    if (!selectors.some((s) => s.label === label && s.op === op && s.value === value)) {
      selectors.push({ label, op, value });
    }
    return { ...m, selectors };
  }
  const fieldFilters = m.fieldFilters.filter((f) => !(f.field === label && f.value === value));
  fieldFilters.push({ field: label, op, value });
  return { ...m, fieldFilters };
}
