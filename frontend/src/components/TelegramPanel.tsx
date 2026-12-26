"use client";

import { useState } from "react";
import { Icon } from "./Icons";
import { usePrefs } from "./Prefs";
import { api } from "@/lib/api/client";
import type { Bot, LinkSession, LinkStep } from "@/lib/api/types";

const STEPS = [
  { key: "waiting", label: "stWaiting" },
  { key: "created", label: "stCreated" },
  { key: "webhook_set", label: "stWebhook" },
  { key: "live", label: "stLive" },
] as const satisfies readonly { key: LinkStep; label: string }[];

/** Telegram link flow (ADR 021, 031). The parent polls the bot while it is linking. */
export function TelegramPanel({ bot, onBot, refresh }: { bot: Bot; onBot: (b: Bot) => void; refresh: () => void }) {
  const { t } = usePrefs();
  const [link, setLink] = useState<LinkSession | null>(null);
  const [token, setToken] = useState("");
  const [showToken, setShowToken] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const stepIdx = STEPS.findIndex((s) => s.key === bot.linkStep);

  async function startLink() {
    setError(null);
    try {
      setLink(await api.startTelegramLink(bot.id));
      refresh();
    } catch (e) {
      setError(e instanceof Error ? e.message : t("linkFail"));
    }
  }
  async function submitToken(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    try {
      onBot(await api.linkTelegramWithToken(bot.id, token.trim()));
      setToken("");
    } catch (err) {
      setError(err instanceof Error ? err.message : t("tokenFail"));
    }
  }

  return (
    <div className="flex flex-col gap-4">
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
          <button className="btn w-full sm:w-auto sm:self-start" onClick={startLink}><Icon name="send" size={20} />{t("linkTg")}</button>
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
          <ol className="flex list-none flex-col gap-3.5 p-0" aria-live="polite">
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
          <button className="btn w-full sm:w-auto sm:self-start" onClick={startLink}>{t("retry")}</button>
        </div>
      )}

      {error && <div className="alert" role="alert"><Icon name="alert" size={20} /><span>{error}</span></div>}
    </div>
  );
}
