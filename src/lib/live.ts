import type { Direction } from "./api";
import type { LogRow } from "./fields";

/** How often live update polls Loki. */
export const LIVE_INTERVAL_MS = 5000;

/** Compares nanosecond timestamp strings numerically (they exceed JS number precision). */
export function cmpNs(a: string, b: string): number {
  return a.length - b.length || (a < b ? -1 : a > b ? 1 : 0);
}

const rowKey = (r: LogRow) => `${r.ns}\u0000${JSON.stringify(r.labels)}\u0000${r.line}`;

/** The newest row's timestamp in ms; rows are sorted by `direction`. */
export function newestMs(rows: LogRow[], direction: Direction): number | null {
  const r = direction === "backward" ? rows[0] : rows[rows.length - 1];
  return r ? r.ms : null;
}

/**
 * Merges rows from a live poll (queried from `newestMs(rows)` on) into `rows`, keeping the order
 * given by `direction`. Entries already shown are skipped, rows older than `fromMs` are dropped
 * and at most `limit` of the newest rows are kept. Existing row objects are reused, so views can
 * keep their scroll position and the selection.
 */
export function mergeLive(
  rows: LogRow[],
  fresh: LogRow[],
  direction: Direction,
  fromMs: number,
  limit: number,
): { rows: LogRow[]; capped: boolean } {
  // Work newest-first; the poll only overlaps the old rows at their newest edge.
  const old = direction === "backward" ? rows : [...rows].reverse();
  const edgeMs = old[0]?.ms ?? -Infinity;
  let edge = 0;
  while (edge < old.length && old[edge].ms >= edgeMs) edge++;
  const seen = new Set(old.slice(0, edge).map(rowKey));
  const added = fresh.filter((r) => !seen.has(rowKey(r)));

  let merged = old;
  if (added.length) {
    const head = [...old.slice(0, edge), ...added].sort((a, b) => cmpNs(b.ns, a.ns));
    merged = [...head, ...old.slice(edge)];
  }
  let end = merged.length;
  while (end > 0 && merged[end - 1].ms < fromMs) end--;
  const capped = end > limit;
  end = Math.min(end, limit);
  if (!added.length && end === merged.length) return { rows, capped: false };
  merged = merged.slice(0, end);
  return { rows: direction === "backward" ? merged : merged.reverse(), capped };
}
