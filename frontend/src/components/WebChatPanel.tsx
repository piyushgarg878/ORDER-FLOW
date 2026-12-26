"use client";

import { useCallback, useEffect, useState } from "react";
import { CopyField, ErrorState, Skeleton } from "./ui";
import { Icon } from "./Icons";
import { usePrefs } from "./Prefs";
import { api } from "@/lib/api/client";
import type { WebChannel, WebSettings } from "@/lib/api/types";

const ORIGIN_RE = /^https:\/\/[a-z0-9.-]+(:\d+)?$|^http:\/\/(localhost|127\.0\.0\.1)(:\d+)?$/;
const COLOR_RE = /^#[0-9a-fA-F]{6}$/;
const EMPTY: WebSettings = { allowedOrigins: [], title: "", greeting: "", color: "" };
const SWATCHES = ["#12332D", "#E8832A", "#2563EB", "#7C3AED", "#DB2777", "#16A34A"];

/** Seller-facing web chat settings: link, embed snippet, allowed sites, look (ADR 058). */
export function WebChatPanel({ botId, botName, onEnabled }: { botId: string; botName: string; onEnabled: () => void }) {
  const { t } = usePrefs();
  const [ch, setCh] = useState<WebChannel | null | undefined>(undefined); // undefined = loading
  const [loadErr, setLoadErr] = useState<string | null>(null);
  const [form, setForm] = useState<WebSettings>(EMPTY);
  const [site, setSite] = useState("");
  const [siteErr, setSiteErr] = useState<string | null>(null);
  const [busy, setBusy] = useState<"" | "enable" | "save" | "rotate">("");
  const [err, setErr] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);

  const load = useCallback(() => {
    setLoadErr(null);
    setCh(undefined);
    api.getWebChannel(botId).then((c) => {
      setCh(c);
      if (c) setForm(c.settings);
    }).catch((e) => setLoadErr(e instanceof Error ? e.message : ""));
  }, [botId]);
  useEffect(load, [load]);

  const dirty = !!ch && JSON.stringify(form) !== JSON.stringify(ch.settings);
  const colorOk = form.color === "" || COLOR_RE.test(form.color);

  async function run(kind: "enable" | "save" | "rotate", fn: () => Promise<WebChannel>, msg?: string) {
    setBusy(kind); setErr(null); setNote(null);
    try {
      const c = await fn();
      setCh(c); setForm(c.settings);
      setNote(msg ?? t("wSaved"));
      if (kind === "enable") onEnabled();
    } catch (e) {
      setErr(e instanceof Error ? e.message : t("wSaveFail"));
    } finally {
      setBusy("");
    }
  }

  function addSite(e: React.FormEvent) {
    e.preventDefault();
    const v = site.trim().replace(/\/$/, "").toLowerCase();
    if (!ORIGIN_RE.test(v)) return setSiteErr(t("wSiteBad"));
    if (form.allowedOrigins.includes(v)) return setSiteErr(t("wSiteDup"));
    setSiteErr(null); setSite("");
    setForm({ ...form, allowedOrigins: [...form.allowedOrigins, v] });
  }

  if (loadErr !== null) return <ErrorState message={loadErr || undefined} onRetry={load} />;
  if (ch === undefined) return (
    <div className="flex flex-col gap-4" aria-busy="true" aria-label={t("loading")}>
      <Skeleton style={{ height: 150 }} /><Skeleton style={{ height: 220 }} />
    </div>
  );

  if (ch === null) return (
    <div className="card flex flex-col items-start gap-4 p-6">
      <span className="tile" style={{ width: 56, height: 56, borderRadius: 28 }}><Icon name="chat" size={26} /></span>
      <h2 className="text-[22px]">{t("wEnableT")}</h2>
      <p className="mu max-w-[520px]">{t("wEnableB")}</p>
      <button className="btn" disabled={busy === "enable"} onClick={() => run("enable", () => api.createWebChannel(botId, { ...EMPTY, title: botName }), t("wSaved"))}>
        {busy === "enable" ? t("wEnabling") : t("wEnableBtn")}
      </button>
      {err && <div className="alert w-full" role="alert"><Icon name="alert" size={20} /><span>{err}</span></div>}
    </div>
  );

  const accent = COLOR_RE.test(form.color) ? form.color : "#12332D";
  return (
    <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_300px]">
      <div className="flex min-w-0 flex-col gap-5">
        <section className="card flex flex-col gap-3 p-6">
          <h2 className="text-[20px]">{t("wLinkT")}</h2>
          <p className="mu text-[15px]">{t("wLinkB")}</p>
          <CopyField value={ch.chatUrl} label={t("wLinkT")} />
          <a className="link self-start" href={ch.chatUrl} target="_blank" rel="noreferrer"><Icon name="link" size={18} />{t("wOpenLink")}</a>
        </section>

        <section className="card flex flex-col gap-3 p-6">
          <h2 className="text-[20px]">{t("wEmbedT")}</h2>
          <p className="mu text-[15px]">{t("wEmbedB")}</p>
          <CopyField value={ch.embedSnippet} label={t("wEmbedT")} code />
        </section>

        <form className="card flex flex-col gap-5 p-6" onSubmit={(e) => { e.preventDefault(); if (colorOk) run("save", () => api.updateWebChannel(botId, form)); }}>
          <div>
            <h2 className="text-[20px]">{t("wSitesT")}</h2>
            <p className="mu mt-1 text-[15px]">{t("wSitesB")}</p>
          </div>
          {form.allowedOrigins.length === 0 ? (
            <p className="mu text-[15px]">{t("wSitesNone")}</p>
          ) : (
            <ul className="m-0 flex list-none flex-wrap gap-2 p-0">
              {form.allowedOrigins.map((o) => (
                <li key={o} className="tag">{o}
                  <button type="button" aria-label={t("wRemoveSite", { s: o })} onClick={() => setForm({ ...form, allowedOrigins: form.allowedOrigins.filter((x) => x !== o) })}><Icon name="x" size={16} /></button>
                </li>
              ))}
            </ul>
          )}
          <div>
            <div className="flex flex-col gap-2 sm:flex-row">
              <input className="input" inputMode="url" aria-label={t("wSitesT")} placeholder={t("wSitePh")} value={site} onChange={(e) => { setSite(e.target.value); setSiteErr(null); }} aria-invalid={!!siteErr} />
              <button type="button" className="btn2 flex-none" onClick={addSite} disabled={!site.trim()}><Icon name="plus" size={18} />{t("wAddSite")}</button>
            </div>
            {siteErr && <p role="alert" className="mt-1.5 text-sm" style={{ color: "var(--ert)" }}>{siteErr}</p>}
          </div>

          <hr style={{ border: 0, borderTop: "1px solid var(--bd)" }} />
          <h2 className="text-[20px]">{t("wLook")}</h2>
          <div>
            <label className="lbl" htmlFor="wt">{t("wTitle")}</label>
            <input id="wt" className="input" maxLength={60} placeholder={t("wTitlePh")} value={form.title} onChange={(e) => setForm({ ...form, title: e.target.value })} />
          </div>
          <div>
            <label className="lbl" htmlFor="wg">{t("wGreeting")}</label>
            <textarea id="wg" className="input" maxLength={200} placeholder={t("wGreetingPh")} value={form.greeting} onChange={(e) => setForm({ ...form, greeting: e.target.value })} />
            <p className="mu mt-1 text-right text-sm">{form.greeting.length}/200</p>
          </div>
          <div>
            <label className="lbl" htmlFor="wc">{t("wColor")}</label>
            <div className="flex flex-wrap items-center gap-2">
              {SWATCHES.map((c) => (
                <button key={c} type="button" aria-label={c} aria-pressed={form.color.toLowerCase() === c.toLowerCase()} onClick={() => setForm({ ...form, color: c })}
                  className="h-10 w-10 rounded-full" style={{ background: c, border: "3px solid var(--sf)", boxShadow: form.color.toLowerCase() === c.toLowerCase() ? `0 0 0 3px var(--tx)` : "0 0 0 1px var(--bd2)" }} />
              ))}
              <input id="wc" className="input" style={{ width: 130 }} maxLength={7} placeholder="#2563eb" value={form.color} onChange={(e) => setForm({ ...form, color: e.target.value })} aria-invalid={!colorOk} />
              {form.color && <button type="button" className="link bg-transparent" onClick={() => setForm({ ...form, color: "" })}>{t("wColorDefault")}</button>}
            </div>
            {!colorOk && <p role="alert" className="mt-1.5 text-sm" style={{ color: "var(--ert)" }}>{t("wColorBad")}</p>}
          </div>

          {err && <div className="alert" role="alert"><Icon name="alert" size={20} /><span>{err}</span></div>}
          <div className="flex flex-wrap items-center gap-3">
            <button className="btn" disabled={!dirty || !colorOk || busy === "save"}>{busy === "save" ? t("wSaving") : t("wSave")}</button>
            <span className="mu text-sm" role="status">{dirty ? t("wUnsaved") : note}</span>
          </div>
        </form>

        <section className="card flex flex-col items-start gap-3 p-6">
          <h2 className="text-[20px]">{t("wKeyT")}</h2>
          <p className="mu text-[15px]">{t("wKeyB")}</p>
          <button type="button" className="btn3 btn-danger" disabled={busy === "rotate"} onClick={() => { if (window.confirm(t("wKeyConfirm"))) run("rotate", () => api.rotateWebKey(botId), t("wKeyDone")); }}>
            <Icon name="refresh" size={18} />{t("wKeyBtn")}
          </button>
        </section>
      </div>

      <aside className="lg:sticky lg:top-6 lg:self-start" aria-label={t("previewBot")}>
        <p className="eyebrow mb-2">{t("previewBot")}</p>
        <div className="card overflow-hidden">
          <div className="px-4 py-3 font-semibold" style={{ background: accent, color: "#fff" }}>{form.title || t("chatPreviewTitle")}</div>
          <div className="flex min-h-[200px] flex-col gap-2 p-4" style={{ background: "var(--sf2)" }}>
            <span className="bubble" style={{ background: "var(--sf)", borderRadius: "18px 18px 18px 4px", alignSelf: "flex-start" }}>{form.greeting || t("chatPreviewGreet")}</span>
            <span className="bubble" style={{ background: accent, color: "#fff", borderRadius: "18px 18px 4px 18px", alignSelf: "flex-end" }}>{t("previewMsg")}</span>
          </div>
        </div>
      </aside>
    </div>
  );
}
