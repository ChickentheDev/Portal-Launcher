// Appearance theme: Dark / White (light) / System.
// The preference is stored in localStorage under THEME_STORAGE_KEY and the
// resolved theme ("dark" | "light") is written to <html data-theme="...">.
// ui/public/theme-init.js applies the same logic before first paint; keep both in sync.

export type ThemePreference = "dark" | "light" | "system";
export type ResolvedTheme = "dark" | "light";

export const THEME_STORAGE_KEY = "portal-launcher.theme";
export const DEFAULT_THEME: ThemePreference = "system";
export const THEME_OPTIONS: ReadonlyArray<{ value: ThemePreference; label: string }> = [
  { value: "dark", label: "Dark" },
  { value: "light", label: "White" },
  { value: "system", label: "System" },
];

const DARK_QUERY = "(prefers-color-scheme: dark)";

export function isThemePreference(value: unknown): value is ThemePreference {
  return value === "dark" || value === "light" || value === "system";
}

/** Unknown / missing / corrupt stored values fall back to System. */
export function normalizeThemePreference(value: unknown): ThemePreference {
  return isThemePreference(value) ? value : DEFAULT_THEME;
}

export function resolveTheme(pref: ThemePreference, systemPrefersDark: boolean): ResolvedTheme {
  if (pref === "system") return systemPrefersDark ? "dark" : "light";
  return pref;
}

type ReadableStorage = Pick<Storage, "getItem">;
type WritableStorage = Pick<Storage, "setItem">;

function safeLocalStorage(): Storage | null {
  try {
    return typeof localStorage !== "undefined" ? localStorage : null;
  } catch {
    return null; // storage disabled
  }
}

export function loadThemePreference(
  storage: ReadableStorage | null = safeLocalStorage()
): ThemePreference {
  try {
    return normalizeThemePreference(storage?.getItem(THEME_STORAGE_KEY));
  } catch {
    return DEFAULT_THEME;
  }
}

export function saveThemePreference(
  pref: ThemePreference,
  storage: WritableStorage | null = safeLocalStorage()
): void {
  try {
    storage?.setItem(THEME_STORAGE_KEY, pref);
  } catch {
    // Ignore quota / disabled storage; the theme still applies for this session.
  }
}

export function systemPrefersDark(): boolean {
  return typeof window !== "undefined" && typeof window.matchMedia === "function"
    ? window.matchMedia(DARK_QUERY).matches
    : true; // previous default look was dark
}

export function applyResolvedTheme(
  theme: ResolvedTheme,
  root: HTMLElement = document.documentElement
): void {
  root.setAttribute("data-theme", theme);
  root.style.colorScheme = theme;
}

export function applyThemePreference(pref: ThemePreference): ResolvedTheme {
  const resolved = resolveTheme(pref, systemPrefersDark());
  applyResolvedTheme(resolved);
  return resolved;
}

/** Apply + persist a new preference immediately. */
export function setThemePreference(pref: ThemePreference): ResolvedTheme {
  const normalized = normalizeThemePreference(pref);
  saveThemePreference(normalized);
  return applyThemePreference(normalized);
}

/**
 * Load the stored preference, apply it, and keep "System" in sync with OS
 * changes. Returns an unsubscribe function.
 */
export function initTheme(): () => void {
  applyThemePreference(loadThemePreference());
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return () => {};
  }
  const mq = window.matchMedia(DARK_QUERY);
  const onChange = () => {
    if (loadThemePreference() === "system") applyThemePreference("system");
  };
  // Another window changing the preference.
  const onStorage = (e: StorageEvent) => {
    if (e.key === THEME_STORAGE_KEY || e.key === null) {
      applyThemePreference(loadThemePreference());
    }
  };
  mq.addEventListener("change", onChange);
  window.addEventListener("storage", onStorage);
  return () => {
    mq.removeEventListener("change", onChange);
    window.removeEventListener("storage", onStorage);
  };
}
