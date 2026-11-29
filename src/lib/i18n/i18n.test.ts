import { describe, expect, it } from "vitest";
import { i18n, matchLocale, t, tn } from "./index.svelte";

describe("matchLocale", () => {
  it("maps OS tags to supported locales with English fallback", () => {
    expect(matchLocale("pl-PL")).toBe("pl");
    expect(matchLocale("pl")).toBe("pl");
    expect(matchLocale("en-GB")).toBe("en");
    expect(matchLocale("de-DE")).toBe("en");
    expect(matchLocale(null)).toBe("en");
  });
});

describe("translations", () => {
  it("defaults to English", () => {
    expect(i18n.locale).toBe("en");
    expect(t("app.run")).toBe("Run");
    expect(tn("lines", 1)).toBe("1 line");
  });

  it("uses Polish plural forms", () => {
    i18n.locale = "pl";
    expect([1, 2, 5, 22, 1000].map((n) => tn("lines", n))).toEqual(["1 linia", "2 linie", "5 linii", "22 linie", "1000 linii"]);
    expect(t("error.api", { status: 500, detail: "x" })).toBe("Serwer zwrócił HTTP 500: x");
    i18n.locale = "en";
  });
});
