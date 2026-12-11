import { describe, expect, it, vi } from "vitest";
import { createTheme, parsePref, resolveTheme, THEME_STORAGE_KEY, type ThemePref } from "./theme";
import indexHtml from "../../index.html?raw";

function fakes({ systemDark = false, stored = null as string | null, saved = "system" as string } = {}) {
  const classes = new Set<string>();
  const listeners: (() => void)[] = [];
  const store = new Map<string, string>(stored === null ? [] : [[THEME_STORAGE_KEY, stored]]);
  const media = {
    matches: systemDark,
    addEventListener: (_: "change", l: () => void) => { listeners.push(l); },
  };
  const env = {
    media,
    root: { classList: { toggle: (c: string, on: boolean) => { if (on) classes.add(c); else classes.delete(c); return on; } } },
    storage: { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => { store.set(k, v); } },
    load: vi.fn(async () => saved),
    save: vi.fn(async (_: ThemePref) => {}),
  };
  const system = (dark: boolean) => { media.matches = dark; listeners.forEach((l) => l()); };
  return { env, store, system, isDark: () => classes.has("dark") };
}

describe("parsePref / resolveTheme", () => {
  it("treats anything unknown as «system»", () => {
    expect(parsePref("light")).toBe("light");
    expect(parsePref("dark")).toBe("dark");
    expect(parsePref(null)).toBe("system");
    expect(parsePref("sepia")).toBe("system");
  });

  it("follows the system only in «system»", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
  });
});

describe("theme controller", () => {
  it("applies the remembered choice at once, then the one from the database", async () => {
    const f = fakes({ stored: "dark", saved: "light" });
    const theme = createTheme(f.env);
    const done = theme.start();
    expect(f.isDark()).toBe(true);
    await done;
    expect(f.isDark()).toBe(false);
    expect(f.store.get(THEME_STORAGE_KEY)).toBe("light");
  });

  it("follows system changes live in «system» and ignores them otherwise", async () => {
    const f = fakes();
    const theme = createTheme(f.env);
    await theme.start();
    f.system(true);
    expect(f.isDark()).toBe(true);
    expect(theme.resolved()).toBe("dark");
    await theme.set("light");
    f.system(false);
    f.system(true);
    expect(f.isDark()).toBe(false);
  });

  it("saves the choice and tells subscribers", async () => {
    const f = fakes();
    const theme = createTheme(f.env);
    const seen = vi.fn();
    theme.subscribe(seen);
    await theme.set("dark");
    expect(f.env.save).toHaveBeenCalledWith("dark");
    expect(f.store.get(THEME_STORAGE_KEY)).toBe("dark");
    expect(theme.pref()).toBe("dark");
    expect(seen).toHaveBeenCalled();
  });

  it("goes back if saving fails", async () => {
    const f = fakes();
    f.env.save.mockRejectedValueOnce(new Error("disk"));
    const theme = createTheme(f.env);
    await expect(theme.set("dark")).rejects.toThrow("disk");
    expect(theme.pref()).toBe("system");
    expect(f.isDark()).toBe(false);
  });

  it("does not let a slow load overwrite a newer choice", async () => {
    const f = fakes({ saved: "light" });
    const theme = createTheme(f.env);
    const started = theme.start();
    await theme.set("dark");
    await started;
    expect(theme.pref()).toBe("dark");
  });

  it("keeps working when the database or storage is unavailable", async () => {
    const f = fakes({ systemDark: true });
    f.env.load.mockRejectedValueOnce(new Error("no backend"));
    f.env.storage.getItem = () => { throw new Error("blocked"); };
    const theme = createTheme(f.env);
    await theme.start();
    expect(f.isDark()).toBe(true);
  });
});

describe("the script in index.html (runs before the first paint)", () => {
  const script = /<script>([\s\S]*?)<\/script>/.exec(indexHtml)![1];

  it.each(["system", "light", "dark", null])("agrees with resolveTheme for %s", (stored) => {
    for (const systemDark of [true, false]) {
      const f = fakes({ systemDark, stored });
      new Function("localStorage", "matchMedia", "document", script)(
        f.env.storage, () => f.env.media, { documentElement: f.env.root },
      );
      expect(f.isDark()).toBe(resolveTheme(parsePref(stored), systemDark) === "dark");
    }
  });
});
