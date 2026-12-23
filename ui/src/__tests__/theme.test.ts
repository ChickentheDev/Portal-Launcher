import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  DEFAULT_THEME,
  THEME_OPTIONS,
  THEME_STORAGE_KEY,
  loadThemePreference,
  normalizeThemePreference,
  resolveTheme,
  saveThemePreference,
  setThemePreference,
} from "../theme";

function memoryStorage(initial: Record<string, string> = {}) {
  const data = new Map(Object.entries(initial));
  return {
    getItem: (k: string) => (data.has(k) ? data.get(k)! : null),
    setItem: (k: string, v: string) => void data.set(k, String(v)),
    data,
  };
}

describe("theme resolution", () => {
  it("offers Dark, White and System with System as the default", () => {
    expect(THEME_OPTIONS.map((o) => o.label)).toEqual(["Dark", "White", "System"]);
    expect(DEFAULT_THEME).toBe("system");
  });

  it("resolves explicit preferences regardless of the OS setting", () => {
    expect(resolveTheme("dark", false)).toBe("dark");
    expect(resolveTheme("dark", true)).toBe("dark");
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("light", false)).toBe("light");
  });

  it("resolves System from prefers-color-scheme", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
  });

  it("normalizes unknown values to System", () => {
    expect(normalizeThemePreference("light")).toBe("light");
    expect(normalizeThemePreference("white")).toBe("system");
    expect(normalizeThemePreference(null)).toBe("system");
    expect(normalizeThemePreference(undefined)).toBe("system");
    expect(normalizeThemePreference(42)).toBe("system");
  });
});

describe("theme persistence", () => {
  it("defaults to System when nothing is stored", () => {
    expect(loadThemePreference(memoryStorage())).toBe("system");
  });

  it("round-trips each preference through storage", () => {
    const storage = memoryStorage();
    for (const pref of ["dark", "light", "system"] as const) {
      saveThemePreference(pref, storage);
      expect(storage.data.get(THEME_STORAGE_KEY)).toBe(pref);
      expect(loadThemePreference(storage)).toBe(pref);
    }
  });

  it("falls back to System for corrupt stored values", () => {
    expect(loadThemePreference(memoryStorage({ [THEME_STORAGE_KEY]: "neon" }))).toBe("system");
  });

  it("survives storage errors", () => {
    const broken = {
      getItem: () => {
        throw new Error("disabled");
      },
      setItem: () => {
        throw new Error("disabled");
      },
    };
    expect(loadThemePreference(broken)).toBe("system");
    expect(() => saveThemePreference("dark", broken)).not.toThrow();
    expect(loadThemePreference(null)).toBe("system");
  });
});

describe("applying the theme to the document", () => {
  let attrs: Record<string, string>;
  let store: Map<string, string>;

  beforeEach(() => {
    attrs = {};
    store = new Map();
    vi.stubGlobal("localStorage", {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => void store.set(k, v),
    });
    vi.stubGlobal("document", {
      documentElement: {
        setAttribute: (k: string, v: string) => void (attrs[k] = v),
        style: {} as Record<string, string>,
      },
    });
  });

  function stubSystemDark(dark: boolean) {
    vi.stubGlobal("window", { matchMedia: () => ({ matches: dark }) });
  }

  it("applies and persists Dark and White immediately", () => {
    stubSystemDark(false);
    expect(setThemePreference("dark")).toBe("dark");
    expect(attrs["data-theme"]).toBe("dark");
    expect(store.get(THEME_STORAGE_KEY)).toBe("dark");

    stubSystemDark(true);
    expect(setThemePreference("light")).toBe("light");
    expect(attrs["data-theme"]).toBe("light");
    expect(store.get(THEME_STORAGE_KEY)).toBe("light");
  });

  it("applies the OS theme when System is chosen", () => {
    stubSystemDark(false);
    expect(setThemePreference("system")).toBe("light");
    expect(attrs["data-theme"]).toBe("light");
    stubSystemDark(true);
    expect(setThemePreference("system")).toBe("dark");
    expect(attrs["data-theme"]).toBe("dark");
  });
});
