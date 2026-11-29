import { t, type MessageKey } from "./i18n/index.svelte";

export type TimeRange =
  | { type: "relative"; value: string }
  | { type: "absolute"; from: number; to: number };

export const PRESETS = ["5m", "15m", "30m", "1h", "3h", "6h", "12h", "24h", "2d", "7d", "today", "yesterday"];

export function presetLabel(value: string): string {
  return PRESETS.includes(value) ? t(`time.preset.${value}` as MessageKey) : t("time.last", { value });
}

const UNIT_MS: Record<string, number> = { s: 1000, m: 60_000, h: 3_600_000, d: 86_400_000, w: 604_800_000 };

export function parseDuration(s: string): number | null {
  const m = /^(\d+)([smhdw])$/.exec(s.trim());
  return m ? Number(m[1]) * UNIT_MS[m[2]] : null;
}

/** Resolves a range to absolute epoch milliseconds. */
export function resolveRange(r: TimeRange, now = Date.now()): { from: number; to: number } {
  if (r.type === "absolute") return { from: r.from, to: r.to };
  if (r.value === "today" || r.value === "yesterday") {
    const d = new Date(now);
    d.setHours(0, 0, 0, 0);
    const midnight = d.getTime();
    return r.value === "today" ? { from: midnight, to: now } : { from: midnight - UNIT_MS.d, to: midnight };
  }
  return { from: now - (parseDuration(r.value) ?? UNIT_MS.h), to: now };
}

export function describeRange(r: TimeRange): string {
  if (r.type === "relative") {
    return presetLabel(r.value);
  }
  return `${formatDateTime(r.from)} → ${formatDateTime(r.to)}`;
}

const pad = (n: number, w = 2) => String(n).padStart(w, "0");

export function formatDateTime(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

/** Formats a nanosecond timestamp string with millisecond precision, local time. */
export function formatNs(ns: string): string {
  const ms = nsToMs(ns);
  return `${formatDateTime(ms)}.${pad(new Date(ms).getMilliseconds(), 3)}`;
}

export function nsToMs(ns: string): number {
  return ns.length > 6 ? Number(ns.slice(0, -6)) : 0;
}

/** Value for `<input type="datetime-local">`. */
export function toLocalInput(ms: number): string {
  return formatDateTime(ms).replace(" ", "T");
}

export function fromLocalInput(s: string): number {
  return new Date(s).getTime();
}

const NICE_STEPS_S = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 10800, 21600, 43200, 86400];

/** Histogram bucket size giving roughly `buckets` bars across the range. */
export function histogramStep(fromMs: number, toMs: number, buckets = 120): number {
  const ideal = (toMs - fromMs) / 1000 / buckets;
  return NICE_STEPS_S.find((s) => s >= ideal) ?? Math.ceil(ideal / 86400) * 86400;
}
