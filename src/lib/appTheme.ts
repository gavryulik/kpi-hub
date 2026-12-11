import { useSyncExternalStore } from "react";
import { api } from "./api";
import { createTheme } from "./theme";

export const appTheme = createTheme({
  media: window.matchMedia("(prefers-color-scheme: dark)"),
  root: document.documentElement,
  storage: window.localStorage,
  load: () => api.getTheme(),
  save: (pref) => api.setTheme(pref),
});

export const useThemePref = () => useSyncExternalStore(appTheme.subscribe, appTheme.pref);
export const useResolvedTheme = () => useSyncExternalStore(appTheme.subscribe, appTheme.resolved);
