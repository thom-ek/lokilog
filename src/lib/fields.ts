import type { Labels, LogQueryResult } from "./api";
import { nsToMs } from "./time";

export interface LogRow {
  id: number;
  ns: string;
  ms: number;
  labels: Labels;
  line: string;
}

export type Level = "error" | "warn" | "info" | "debug" | "trace";

/** `firstId` keeps ids unique when rows from several queries are merged (live update). */
export function toRows(r: LogQueryResult, firstId = 0): LogRow[] {
  return r.entries.map((e, i) => ({ id: firstId + i, ns: e.t, ms: nsToMs(e.t), labels: r.streams[e.s] ?? {}, line: e.l }));
}

const fieldCache = new WeakMap<LogRow, Record<string, string>>();

/** Fields parsed from the line (JSON, or logfmt), named like Loki's `| json` / `| logfmt` output. */
export function rowFields(row: LogRow): Record<string, string> {
  let f = fieldCache.get(row);
  if (!f) {
    f = parseLine(row.line);
    fieldCache.set(row, f);
  }
  return f;
}

export function parseLine(line: string): Record<string, string> {
  const trimmed = line.trimStart();
  if (trimmed.startsWith("{")) {
    try {
      const out: Record<string, string> = Object.create(null);
      flatten(JSON.parse(trimmed), "", out);
      return out;
    } catch {
      // Not JSON after all; try logfmt.
    }
  }
  return parseLogfmt(line);
}

function flatten(v: unknown, prefix: string, out: Record<string, string>) {
  if (v !== null && typeof v === "object" && !Array.isArray(v)) {
    for (const [k, child] of Object.entries(v)) {
      flatten(child, prefix ? `${prefix}_${sanitize(k)}` : sanitize(k), out);
    }
  } else if (prefix) {
    out[prefix] = typeof v === "string" ? v : JSON.stringify(v);
  }
}

/** Loki replaces characters invalid in label names with `_`. */
function sanitize(k: string): string {
  return k.replace(/[^A-Za-z0-9_]/g, "_");
}

const LOGFMT_RE = /([A-Za-z_][\w.\-]*)=("(?:[^"\\]|\\.)*"|[^\s"]*)/g;

export function parseLogfmt(line: string): Record<string, string> {
  const out: Record<string, string> = Object.create(null);
  for (const m of line.matchAll(LOGFMT_RE)) {
    let v = m[2];
    if (v.startsWith('"')) {
      try {
        v = JSON.parse(v);
      } catch {
        v = v.slice(1, -1);
      }
    }
    out[sanitize(m[1])] = v;
  }
  return out;
}

const LEVEL_KEYS = ["level", "detected_level", "severity", "lvl", "log_level", "loglevel"];
const LEVEL_RE = /\b(ERROR|ERR|FATAL|CRIT(?:ICAL)?|PANIC|WARN(?:ING)?|INFO|DEBUG|TRACE)\b/i;

export function normalizeLevel(v: string): Level | null {
  const s = v.toLowerCase();
  if (/^(err|error|fatal|crit|critical|panic|emerg|alert)/.test(s)) return "error";
  if (s.startsWith("warn")) return "warn";
  if (s.startsWith("info") || s === "notice") return "info";
  if (s.startsWith("debug") || s === "dbg") return "debug";
  if (s.startsWith("trace")) return "trace";
  return null;
}

export function detectLevel(row: LogRow): Level | null {
  for (const k of LEVEL_KEYS) {
    const v = row.labels[k];
    if (v) return normalizeLevel(v);
  }
  const f = rowFields(row);
  for (const k of LEVEL_KEYS) {
    if (f[k]) return normalizeLevel(f[k]);
  }
  const m = LEVEL_RE.exec(row.line.slice(0, 200));
  return m ? normalizeLevel(m[1]) : null;
}

export interface FieldStat {
  name: string;
  /** "label" for stream labels (usable in the selector), "field" for values parsed from the line. */
  source: "label" | "field";
  /** Rows (in the sample) having the field. */
  count: number;
  distinct: number;
  top: [string, number][];
}

/** Field statistics over the first `sampleSize` rows, sorted with stream labels first. */
export function fieldStats(rows: LogRow[], sampleSize = 2000): { stats: FieldStat[]; sampled: number } {
  const sample = rows.slice(0, sampleSize);
  const acc = new Map<string, { source: "label" | "field"; count: number; values: Map<string, number> }>();
  const add = (name: string, source: "label" | "field", value: string) => {
    let a = acc.get(name);
    if (!a) acc.set(name, (a = { source, count: 0, values: new Map() }));
    else if (source === "label") a.source = "label";
    a.count++;
    a.values.set(value, (a.values.get(value) ?? 0) + 1);
  };
  for (const row of sample) {
    for (const [k, v] of Object.entries(row.labels)) add(k, "label", v);
    for (const [k, v] of Object.entries(rowFields(row))) {
      if (!(k in row.labels)) add(k, "field", v);
    }
  }
  const stats = [...acc.entries()].map(([name, a]) => ({
    name,
    source: a.source,
    count: a.count,
    distinct: a.values.size,
    top: [...a.values.entries()].sort((x, y) => y[1] - x[1]).slice(0, 10),
  }));
  stats.sort((a, b) => (a.source === b.source ? a.name.localeCompare(b.name) : a.source === "label" ? -1 : 1));
  return { stats, sampled: sample.length };
}

/** Value of a column: stream label, parsed field, or empty. */
export function rowValue(row: LogRow, name: string): string {
  return row.labels[name] ?? rowFields(row)[name] ?? "";
}
