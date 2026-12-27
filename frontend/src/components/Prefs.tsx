"use client";

import { createContext, useCallback, useContext, useEffect, useState } from "react";
import { DICT, type Key, type Lang } from "@/lib/i18n";

type Theme = "light" | "dark";
interface Ctx {
  lang: Lang;
  theme: Theme;
  toggleLang: () => void;
  toggleTheme: () => void;
  t: (key: Key, vars?: Record<string, string | number>) => string;
}

const PrefsCtx = createContext<Ctx | null>(null);

// Language and theme live in localStorage. The inline script in layout.tsx sets
// data-theme before first paint; this provider keeps React in step with it.
export function PrefsProvider({ children }: { children: React.ReactNode }) {
  const [lang, setLang] = useState<Lang>("en");
  const [theme, setTheme] = useState<Theme>("light");

  useEffect(() => {
    const l = localStorage.getItem("of.lang");
    if (l === "hi" || l === "en") setLang(l);
    setTheme(document.documentElement.dataset.theme === "dark" ? "dark" : "light");
  }, []);
  useEffect(() => {
    document.documentElement.lang = lang === "hi" ? "hi" : "en";
  }, [lang]);

  const toggleLang = useCallback(() => {
    const next: Lang = lang === "en" ? "hi" : "en";
    setLang(next);
    localStorage.setItem("of.lang", next);
  }, [lang]);
  const toggleTheme = useCallback(() => {
    const next: Theme = theme === "light" ? "dark" : "light";
    setTheme(next);
    document.documentElement.dataset.theme = next;
    localStorage.setItem("of.theme", next);
  }, [theme]);
  const t = useCallback(
    (key: Key, vars?: Record<string, string | number>) => {
      let s = DICT[lang][key];
      for (const [k, v] of Object.entries(vars ?? {})) s = s.split(`{${k}}`).join(String(v));
      return s;
    },
    [lang],
  );

  return <PrefsCtx.Provider value={{ lang, theme, toggleLang, toggleTheme, t }}>{children}</PrefsCtx.Provider>;
}

export function usePrefs(): Ctx {
  const c = useContext(PrefsCtx);
  if (!c) throw new Error("usePrefs outside PrefsProvider");
  return c;
}
