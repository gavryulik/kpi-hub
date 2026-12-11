/**
 * Light / dark / as the system. The choice lives in the database (`settings.theme`), with a copy in
 * localStorage for the script in index.html, which sets `.dark` before the first paint.
 */

export const THEME_PREFS = ["light", "dark", "system"] as const;
export type ThemePref = (typeof THEME_PREFS)[number];
export type ResolvedTheme = "light" | "dark";

/** Also written in index.html. */
export const THEME_STORAGE_KEY = "kpi-theme";

export const parsePref = (value: unknown): ThemePref =>
  value === "light" || value === "dark" ? value : "system";

export const resolveTheme = (pref: ThemePref, systemDark: boolean): ResolvedTheme =>
  pref === "system" ? (systemDark ? "dark" : "light") : pref;

export type ThemeEnv = {
  media: { matches: boolean; addEventListener: (type: "change", listener: () => void) => void };
  root: { classList: { toggle: (name: string, force: boolean) => unknown } };
  storage: { getItem: (key: string) => string | null; setItem: (key: string, value: string) => void };
  load: () => Promise<string>;
  /** Persists the choice and switches the native window theme. */
  save: (pref: ThemePref) => Promise<void>;
};

export function createTheme(env: ThemeEnv) {
  let pref: ThemePref = "system";
  let choices = 0;
  const listeners = new Set<() => void>();
  const resolved = () => resolveTheme(pref, env.media.matches);

  const apply = () => {
    env.root.classList.toggle("dark", resolved() === "dark");
    listeners.forEach((l) => l());
  };
  const use = (next: ThemePref) => {
    pref = next;
    try { env.storage.setItem(THEME_STORAGE_KEY, next); } catch { /* only the first paint depends on it */ }
    apply();
  };

  env.media.addEventListener("change", apply);

  return {
    pref: () => pref,
    resolved,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => { listeners.delete(listener); };
    },
    async start() {
      try { pref = parsePref(env.storage.getItem(THEME_STORAGE_KEY)); } catch { /* keep «system» */ }
      apply();
      const before = choices;
      try {
        const saved = parsePref(await env.load());
        if (choices === before) use(saved);
      } catch (e) {
        console.error("theme load failed", e);
      }
    },
    async set(next: ThemePref) {
      const previous = pref;
      choices++;
      use(next);
      try {
        await env.save(next);
      } catch (e) {
        use(previous);
        throw e;
      }
    },
  };
}
