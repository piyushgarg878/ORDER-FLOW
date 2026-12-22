"use client";

import { usePrefs } from "./Prefs";
import { Icon } from "./Icons";

// Language (EN/Hindi) and light/dark toggles. `onInk` styles them for the dark sidebar.
export function PrefToggles({ onInk = false }: { onInk?: boolean }) {
  const { lang, theme, toggleLang, toggleTheme, t } = usePrefs();
  return (
    <div className={`flex gap-2 ${onInk ? "oi" : ""}`}>
      <button type="button" className="tg flex-1" onClick={toggleLang} aria-label={t("langAria")}>
        <Icon name="globe" size={20} />
        <span>{lang === "hi" ? "EN" : "हिं"}</span>
      </button>
      <button type="button" className="tg flex-1" onClick={toggleTheme} aria-label={t("themeAria")}>
        <Icon name={theme === "dark" ? "sun" : "moon"} size={20} />
      </button>
    </div>
  );
}
