import { invoke } from "@tauri-apps/api/core";
import { en } from "./en";
import { pl } from "./pl";

export type Locale = "en" | "pl";

type Source = typeof en;
type Plural = { other: string } & Partial<Record<Intl.LDMLPluralRule, string>>;
/** Every locale must define every key of `en`; plural entries may use any CLDR categories. */
export type Messages = { [K in keyof Source]: Source[K] extends string ? string : Plural };
export type MessageKey = { [K in keyof Source]: Source[K] extends string ? K : never }[keyof Source];
export type PluralKey = Exclude<keyof Source, MessageKey>;

const dictionaries: Record<Locale, Messages> = { en, pl };

export const LOCALES: { value: Locale; label: string }[] = [
  { value: "en", label: "English" },
  { value: "pl", label: "Polski" },
];

/** "system" follows the OS language; otherwise an explicit choice. */
export type LocalePreference = "system" | Locale;

const PREF_KEY = "lokilog.locale";
/** Last resolved OS locale, so the first paint is already in the right language. */
const SYSTEM_CACHE_KEY = "lokilog.systemLocale";

function read(key: string): string | null {
  return typeof localStorage !== "undefined" ? localStorage.getItem(key) : null;
}

function asLocale(v: string | null | undefined): Locale | null {
  return v === "en" || v === "pl" ? v : null;
}

/** Maps an OS language tag (e.g. "pl-PL") to a supported locale; English is the fallback. */
export function matchLocale(tag: string | null | undefined): Locale {
  return tag?.toLowerCase().startsWith("pl") ? "pl" : "en";
}

const initialPreference: LocalePreference = asLocale(read(PREF_KEY)) ?? "system";

export const i18n = $state<{ preference: LocalePreference; locale: Locale; systemLocale: Locale }>({
  preference: initialPreference,
  locale: initialPreference === "system" ? (asLocale(read(SYSTEM_CACHE_KEY)) ?? "en") : initialPreference,
  systemLocale: asLocale(read(SYSTEM_CACHE_KEY)) ?? "en",
});

function apply() {
  i18n.locale = i18n.preference === "system" ? i18n.systemLocale : i18n.preference;
  document.documentElement.lang = i18n.locale;
  invoke("set_menu_labels", { labels: menuLabels() }).catch(() => {});
}

/** Resolves the OS language (via Rust — the WebView doesn't report it reliably) and applies the locale. */
export async function initLocale() {
  try {
    i18n.systemLocale = matchLocale(await invoke<string | null>("system_locale"));
    localStorage.setItem(SYSTEM_CACHE_KEY, i18n.systemLocale);
  } catch {
    // Keep the cached/English fallback.
  }
  apply();
}

export function setLocalePreference(preference: LocalePreference) {
  i18n.preference = preference;
  if (preference === "system") localStorage.removeItem(PREF_KEY);
  else localStorage.setItem(PREF_KEY, preference);
  apply();
}

/** Labels for the native macOS app menu (`menu.rs`). */
function menuLabels() {
  return {
    about: t("menu.about"),
    settings: t("menu.settings"),
    connections: t("menu.connections"),
    services: t("menu.services"),
    hide: t("menu.hide"),
    hideOthers: t("menu.hideOthers"),
    showAll: t("menu.showAll"),
    quit: t("menu.quit"),
    file: t("menu.file"),
    newConnection: t("menu.newConnection"),
    edit: t("menu.edit"),
    undo: t("menu.undo"),
    redo: t("menu.redo"),
    cut: t("menu.cut"),
    copy: t("menu.copy"),
    paste: t("menu.paste"),
    selectAll: t("menu.selectAll"),
    view: t("menu.view"),
    fullscreen: t("menu.fullscreen"),
    window: t("menu.window"),
    minimize: t("menu.minimize"),
    zoom: t("menu.zoom"),
    close: t("menu.close"),
    bringAllToFront: t("menu.bringAllToFront"),
  };
}

function interpolate(s: string, params?: Record<string, string | number>): string {
  return params ? s.replace(/\{(\w+)\}/g, (m, k) => (k in params ? String(params[k]) : m)) : s;
}

/** Translates a message; reactive in templates because it reads `i18n.locale`. */
export function t(key: MessageKey, params?: Record<string, string | number>): string {
  return interpolate(dictionaries[i18n.locale][key] ?? en[key] ?? key, params);
}

/** Translates a plural message, formatting `n` with locale digit grouping as `{n}`. */
export function tn(key: PluralKey, n: number, params?: Record<string, string | number>): string {
  const forms = dictionaries[i18n.locale][key];
  const rule = new Intl.PluralRules(i18n.locale).select(n);
  return interpolate(forms[rule] ?? forms.other, { ...params, n: formatNumber(n) });
}

export function formatNumber(n: number): string {
  return n.toLocaleString(intlLocale());
}

/** BCP 47 tag for Intl/Date APIs. */
export function intlLocale(): string {
  return i18n.locale === "pl" ? "pl-PL" : "en-US";
}
