"use client";

import Link from "next/link";
import { use, useCallback, useEffect, useState } from "react";
import { StatusBadge } from "@/components/StatusBadge";
import { api } from "@/lib/api/client";
import type { Bot, LinkSession, LinkStep } from "@/lib/api/types";

const STEPS: { key: LinkStep; label: string }[] = [
  { key: "waiting", label: "Waiting for you to confirm in Telegram" },
  { key: "created", label: "Bot created" },
  { key: "webhook_set", label: "Connecting the bot" },
  { key: "live", label: "Live" },
];

// Telegram link flow (ADR 021). Polls every 2 s while linking (ADR 023).
export default function BotPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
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
      setError(e instanceof Error ? e.message : "Could not start linking");
    }
  }

  async function submitToken(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    try {
      setBot(await api.linkTelegramWithToken(id, token.trim()));
      setToken("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not link bot");
    }
  }

  if (!bot) return error ? <p role="alert" className="text-red-600">{error}</p> : <p className="text-sm text-slate-500">Loading…</p>;
  const stepIdx = STEPS.findIndex((s) => s.key === bot.linkStep);

  return (
    <div className="max-w-xl space-y-6">
      <Link href="/bots" className="text-sm text-slate-600 hover:underline">← All bots</Link>
      <div className="flex items-center justify-between">
        <h1 className="text-xl font-semibold">{bot.name}</h1>
        <StatusBadge status={bot.status} />
      </div>

      {bot.status === "active" && (
        <div className="card">
          <p className="font-medium">Telegram is linked.</p>
          {bot.telegramUsername && <p className="text-sm text-slate-600">Customers can message @{bot.telegramUsername}.</p>}
        </div>
      )}

      {bot.status === "draft" && (
        <div className="card space-y-3">
          <h2 className="font-medium">Link Telegram</h2>
          <p className="text-sm text-slate-600">
            We open Telegram, you tap confirm once, and we create and connect the bot. You never handle a token.
          </p>
          <button className="btn" onClick={startLink}>Link Telegram</button>
          <button className="block text-xs text-slate-500 underline" onClick={() => setShowToken((v) => !v)}>
            Already have a bot? Use a BotFather token instead
          </button>
          {showToken && (
            <form onSubmit={submitToken} className="space-y-2">
              <input className="input" placeholder="123456:ABC-DEF…" value={token} onChange={(e) => setToken(e.target.value)} autoComplete="off" />
              <button className="btn-secondary" disabled={!token.trim()}>Link with token</button>
            </form>
          )}
        </div>
      )}

      {bot.status === "linking" && (
        <div className="card space-y-4">
          {link && (
            <div className="space-y-1">
              <a className="btn" href={link.deepLink} target="_blank" rel="noreferrer">Open Telegram</a>
              <p className="text-xs text-slate-500">Link valid until {new Date(link.expiresAt).toLocaleTimeString()}. Tap Start, then confirm creating the bot.</p>
            </div>
          )}
          <ol className="space-y-2 text-sm">
            {STEPS.map((s, i) => (
              <li key={s.key} className={i <= stepIdx ? "font-medium" : "text-slate-400"}>
                {i < stepIdx ? "✓" : i === stepIdx ? "●" : "○"} {s.label}
              </li>
            ))}
          </ol>
        </div>
      )}

      {bot.status === "error" && (
        <div className="card">
          <p className="mb-3 text-sm text-red-700">Linking failed.</p>
          <button className="btn" onClick={startLink}>Try again</button>
        </div>
      )}

      {error && <p role="alert" className="text-sm text-red-600">{error}</p>}
    </div>
  );
}
