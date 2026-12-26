"use client";

import { useState } from "react";
import { Icon } from "./Icons";
import { usePrefs } from "./Prefs";

export function Skeleton({ className = "", style }: { className?: string; style?: React.CSSProperties }) {
  return <div className={`skel ${className}`} style={style} aria-hidden="true" />;
}

/** Friendly load failure with a retry (ADR 057). */
export function ErrorState({ message, onRetry }: { message?: string; onRetry?: () => void }) {
  const { t } = usePrefs();
  return (
    <div className="card flex flex-col items-center gap-3 px-6 py-10 text-center" role="alert">
      <span className="tile" style={{ width: 64, height: 64, borderRadius: 32, background: "var(--erb)", color: "var(--ert)" }}><Icon name="alert" size={30} /></span>
      <h2 className="text-[20px]">{t("errT")}</h2>
      <p className="mu max-w-[360px]">{message || t("errB")}</p>
      {onRetry && <button type="button" className="btn2" onClick={onRetry}><Icon name="refresh" size={20} />{t("retry")}</button>}
    </div>
  );
}

/** Read-only value with a copy button. Falls back to a hint when the clipboard is blocked. */
export function CopyField({ value, label, code = false }: { value: string; label: string; code?: boolean }) {
  const { t } = usePrefs();
  const [state, setState] = useState<"idle" | "ok" | "fail">("idle");
  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      setState("ok");
    } catch {
      setState("fail");
    }
    setTimeout(() => setState("idle"), 2000);
  }
  return (
    <div className="flex flex-col gap-2 sm:flex-row sm:items-start">
      <code className={code ? "code" : "code"} aria-label={label} tabIndex={0}>{value}</code>
      <button type="button" className="btn3 flex-none" onClick={copy} aria-live="polite">
        <Icon name={state === "ok" ? "check" : "copy"} size={18} />
        {state === "ok" ? t("copied") : state === "fail" ? t("copyFail") : t("copy")}
      </button>
    </div>
  );
}

export function Tabs<T extends string>({ tabs, value, onChange, label }: { tabs: { key: T; label: string }[]; value: T; onChange: (k: T) => void; label: string }) {
  return (
    <div className="tabs" role="tablist" aria-label={label}>
      {tabs.map((tb) => (
        <button key={tb.key} role="tab" id={`tab-${tb.key}`} aria-selected={value === tb.key} aria-controls={`panel-${tb.key}`} className="tab" onClick={() => onChange(tb.key)}>
          {tb.label}
        </button>
      ))}
    </div>
  );
}
