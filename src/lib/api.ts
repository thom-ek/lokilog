import { invoke } from "@tauri-apps/api/core";
import { t, type MessageKey } from "./i18n/index.svelte";
import type { BuilderModel } from "./logql/builder";
import type { TimeRange } from "./time";

export type ConnectionKind = "direct" | "grafana";
export type AuthKind = "none" | "basic" | "bearer";
export type Direction = "backward" | "forward";

export interface Profile {
  id: number | null;
  name: string;
  kind: ConnectionKind;
  url: string;
  datasource_uid: string | null;
  auth: AuthKind;
  username: string | null;
  tenant_id: string | null;
  tls_insecure: boolean;
  /** Extra trusted CA certificates (PEM), on top of the system roots. */
  ca_cert: string | null;
}

export interface Datasource {
  uid: string;
  name: string;
}

export type Labels = Record<string, string>;

export interface RawEntry {
  /** Nanoseconds since epoch. */
  t: string;
  /** Index into `streams`. */
  s: number;
  l: string;
}

export interface LogQueryResult {
  streams: Labels[];
  entries: RawEntry[];
  truncated: boolean;
}

export interface SavedQuery {
  id: number | null;
  name: string;
  query: string;
  builder: BuilderModel | null;
  time_range: TimeRange;
  profile_id: number | null;
}

export interface HistoryItem {
  query: string;
  profile_id: number | null;
  executed_at: number;
}

export const api = {
  listProfiles: () => invoke<Profile[]>("list_profiles"),
  saveProfile: (profile: Profile, secret: string | null) => invoke<number>("save_profile", { profile, secret }),
  deleteProfile: (id: number) => invoke<void>("delete_profile", { id }),
  grafanaDatasources: (args: {
    url: string;
    auth: AuthKind;
    username: string | null;
    secret: string | null;
    tlsInsecure: boolean;
    caCert: string | null;
    profileId: number | null;
  }) => invoke<Datasource[]>("grafana_datasources", args),
  listLabels: (profileId: number, startMs: number, endMs: number) =>
    invoke<string[]>("list_labels", { profileId, startMs, endMs }),
  labelValues: (profileId: number, name: string, selector: string | null, startMs: number, endMs: number) =>
    invoke<string[]>("label_values", { profileId, name, selector, startMs, endMs }),
  queryLogs: (
    profileId: number,
    query: string,
    startMs: number,
    endMs: number,
    limit: number,
    direction: Direction,
    recordHistory = true,
  ) => invoke<LogQueryResult>("query_logs", { profileId, query, startMs, endMs, limit, direction, recordHistory }),
  queryVolume: (profileId: number, query: string, startMs: number, endMs: number, stepS: number) =>
    invoke<[number, number][]>("query_volume", { profileId, query, startMs, endMs, stepS }),
  listSavedQueries: () => invoke<SavedQuery[]>("list_saved_queries"),
  saveQuery: (query: SavedQuery) => invoke<number>("save_query", { query }),
  deleteQuery: (id: number) => invoke<void>("delete_query", { id }),
  listHistory: () => invoke<HistoryItem[]>("list_history"),
  clearHistory: () => invoke<void>("clear_history"),
};

/** Error shape serialized by the Rust backend (`error.rs`). */
interface BackendError {
  code: string;
  message: string;
  status: number | null;
  detail: string | null;
}

function isBackendError(e: unknown): e is BackendError {
  return typeof e === "object" && e !== null && "code" in e && "message" in e;
}

/** User-facing, translated message for an error from a command call. */
export function errorMessage(e: unknown): string {
  if (isBackendError(e)) {
    const key = `error.${e.code}` as MessageKey;
    const msg = t(key, { status: e.status ?? "", detail: e.detail ?? "" });
    return msg === key ? e.message : msg;
  }
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
