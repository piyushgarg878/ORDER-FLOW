"use client";

import Link from "next/link";
import { use, useCallback, useEffect, useState } from "react";
import { Icon } from "@/components/Icons";
import { usePrefs } from "@/components/Prefs";
import { StatusBadge } from "@/components/StatusBadge";
import { api } from "@/lib/api/client";
import type { Bot, LinkSession, LinkStep } from "@/lib/api/types";

const STEPS = [
  { key: "waiting", label: "stWaiting" },
  { key: "created", label: "stCreated" },
  { key: "webhook_set", label: "stWebhook" },
  { key: "live", label: "stLive" },
] as const satisfies readonly { key: LinkStep; label: string }[];

// Telegram link flow (ADR 021). Polls every 2 s while linking (ADR 023).
export default function BotPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const { t } = usePrefs();
  const [bot, setBot] = useState<Bot | null>(null);
  const [link, setLink] = useState<LinkSession | null>(null);
  const [token, setToken] = useState("");
  const [showToken, setShowToken] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(() => api.getBot(id).then(setBot).catch((e) => setError(e.message)), [id]);
  useEffect(() => {
    refresh();
  }, [refresh]);
  useEffect(() => {
    if (bot?.status !== "linking") return;
    const t = setInterval(refresh, 2000);
    return () => clearInterval(t);
  }, [bot?.status, refresh]);

  async function startLink() {
    setError(null);
    try {
      setLink(await api.startTelegramLink(id));
      refresh();
    } catch (e) {
      setError(e instanceof Error ? e.message : t("linkFail"));
    }
  }

  async function submitToken(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    try {
      setBot(await api.linkTelegramWithToken(id, token.trim()));
      setToken("");
    } catch (err) {
      setError(err instanceof Error ? err.message : t("tokenFail"));
    }
  }

  if (!bot) return error ? <p role="alert" style={{ color: "var(--ert)" }}>{error}</p> : <p className="mu text-sm">{t("loading")}</p>;
  const stepIdx = STEPS.findIndex((s) => s.key === bot.linkStep);

  return (
    <div className="mx-auto flex max-w-xl flex-col gap-5">
      <Link href="/bots" className="link self-start"><Icon name="back" size={20} /><span>{t("back")}</span></Link>
      <div className="flex items-center justify-between gap-3">
        <div className="flex min-w-0 items-center gap-3.5">
          <span className="tile" style={{ width: 48, height: 48 }}><Icon name="shop" /></span>
          <h1 className="truncate text-[28px] leading-tight md:text-[34px]">{bot.name}</h1>
        </div>
        <StatusBadge status={bot.status} />
      </div>

      {bot.status === "active" && (
        <div className="card flex items-start gap-3.5 p-6">
          <span className="dot" style={{ width: 44, height: 44, background: "var(--okb)", color: "var(--okt)" }}><Icon name="check" /></span>
          <div>
            <h2 className="text-[22px]">{t("liveT")}</h2>
            {bot.telegramUsername && <p className="mu mt-1">{t("customersMessage", { u: bot.telegramUsername })}</p>}
          </div>
        </div>
      )}

      {bot.status === "draft" && (
        <div className="card flex flex-col gap-4 p-6">
          <h2 className="text-[22px]">{t("linkTg")}</h2>
          <p className="mu">{t("linkB")}</p>
          <button className="btn w-full" onClick={startLink}><Icon name="send" size={20} />{t("linkTg")}</button>
          <div>
            <button type="button" onClick={() => setShowToken((v) => !v)} aria-expanded={showToken} className="link bg-transparent text-[15px] underline">{t("tokenQ")}</button>
            {showToken && (
              <form onSubmit={submitToken} className="mt-1.5 flex flex-col gap-2.5">
                <input className="input" placeholder="123456:ABC-DEF…" aria-label="BotFather token" value={token} onChange={(e) => setToken(e.target.value)} autoComplete="off" />
                <button className="btn2 self-start" disabled={!token.trim()}>{t("tokenBtn")}</button>
              </form>
            )}
          </div>
        </div>
      )}

      {bot.status === "linking" && (
        <div className="card flex flex-col gap-5 p-6">
          {link && (
            <div className="flex flex-col gap-1.5">
              <a className="btn" href={link.deepLink} target="_blank" rel="noreferrer"><Icon name="send" size={20} />{t("openTg")}</a>
              <p className="mu text-sm">{t("validUntil", { t: new Date(link.expiresAt).toLocaleTimeString() })}</p>
            </div>
          )}
          <div className="flex gap-1.5" aria-hidden="true">
            {STEPS.map((s, i) => (
              <span key={s.key} className="h-2 flex-1 rounded" style={{ background: i <= stepIdx ? "var(--ac)" : "var(--sf2)" }} />
            ))}
          </div>
          <ol className="flex list-none flex-col gap-3.5 p-0">
            {STEPS.map((s, i) => (
              <li key={s.key} className="flex items-center gap-3 text-base" style={{ fontWeight: i === stepIdx ? 700 : 500, color: i > stepIdx ? "var(--mu)" : undefined }}>
                {i < stepIdx ? (
                  <span className="dot" style={{ background: "var(--ac)", color: "var(--onac)" }}><Icon name="check" size={16} /></span>
                ) : i === stepIdx ? (
                  <span className="dot" style={{ border: "3px solid var(--ac)" }}><span className="h-2 w-2 rounded-full" style={{ background: "var(--ac)" }} /></span>
                ) : (
                  <span className="dot" style={{ border: "2px solid var(--bd2)" }} />
                )}
                {t(s.label)}
              </li>
            ))}
          </ol>
        </div>
      )}

      {bot.status === "error" && (
        <div className="card flex flex-col gap-4 p-6">
          <div className="alert" role="alert"><Icon name="alert" size={20} /><span>{t("failT")}</span></div>
          <button className="btn w-full" onClick={startLink}>{t("retry")}</button>
        </div>
      )}

      {error && <div className="alert" role="alert"><Icon name="alert" size={20} /><span>{error}</span></div>}
    </div>
  );
}
