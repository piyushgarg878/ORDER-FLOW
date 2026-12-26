"use client";

import Link from "next/link";
import { useCallback, useEffect, useState } from "react";
import { Icon } from "@/components/Icons";
import { usePrefs } from "@/components/Prefs";
import { StatusBadge } from "@/components/StatusBadge";
import { ErrorState, Skeleton } from "@/components/ui";
import { api } from "@/lib/api/client";
import type { Bot } from "@/lib/api/types";

// Bots home: a calm list, no placeholder statistics (ADR 057).
export default function BotsPage() {
  const { t, lang } = usePrefs();
  const [bots, setBots] = useState<Bot[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [name, setName] = useState("");

  const load = useCallback(() => {
    setErr(null);
    setBots(null);
    api.listBots().then(setBots).catch((e) => setErr(e instanceof Error ? e.message : ""));
  }, []);
  useEffect(() => {
    load();
    api.me().then((u) => u && setName(u.email.split("@")[0].replace(/^./, (c) => c.toUpperCase()))).catch(() => {});
  }, [load]);

  const live = (bots ?? []).filter((b) => b.status === "active").length;
  const needs = (bots ?? []).filter((b) => b.status === "draft" || b.status === "error").length;
  const date = (iso: string) => new Date(iso).toLocaleDateString(lang === "hi" ? "hi-IN" : "en-IN", { day: "numeric", month: "short" });

  return (
    <div className="mx-auto flex max-w-[1000px] flex-col gap-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[30px] leading-[1.1] md:text-[38px]">{t("greet")}{name && `, ${name}`}</h1>
          <p className="mu mt-1.5 text-[17px]">
            {bots && bots.length > 0 ? (needs > 0 ? t("summary", { a: live, n: needs }) : t("summaryNone", { a: live })) : t("greetSub")}
          </p>
        </div>
        <Link href="/bots/new" className="btn"><Icon name="plus" /><span>{t("createBot")}</span></Link>
      </div>

      {err !== null ? (
        <ErrorState message={err || undefined} onRetry={load} />
      ) : bots === null ? (
        <div className="grid gap-4 md:grid-cols-2" aria-busy="true" aria-label={t("loading")}>
          {[0, 1].map((i) => <Skeleton key={i} style={{ height: 132, borderRadius: 20 }} />)}
        </div>
      ) : bots.length === 0 ? (
        <div className="card flex flex-col items-center gap-3 px-6 py-14 text-center">
          <span className="tile" style={{ width: 72, height: 72, borderRadius: 36 }}><Icon name="bot" size={32} /></span>
          <h2 className="text-[22px]">{t("emptyT")}</h2>
          <p className="mu max-w-[340px]">{t("emptyB")}</p>
          <Link href="/bots/new" className="btn"><Icon name="plus" /><span>{t("createBot")}</span></Link>
        </div>
      ) : (
        <ul className="m-0 grid list-none gap-4 p-0 md:grid-cols-2">
          {bots.map((b) => {
            const todo = b.status === "draft" || b.status === "error";
            return (
              <li key={b.id}>
                <Link href={`/bots/${b.id}`} className="card card-link flex h-full flex-col gap-4 p-5 no-underline" style={{ color: "inherit", ...(todo ? { borderColor: b.status === "error" ? "var(--ert)" : "var(--ac)" } : {}) }}>
                  <div className="flex items-start gap-3.5">
                    <span className="tile" style={{ width: 48, height: 48 }}><Icon name="shop" /></span>
                    <span className="min-w-0 flex-1">
                      <span className="hd block truncate text-[19px] leading-tight">{b.name}</span>
                      <span className="mu block truncate text-sm">
                        {b.telegramUsername ? `@${b.telegramUsername}` : t("typeOrder")} · {t("created", { d: date(b.createdAt) })}
                      </span>
                    </span>
                    <StatusBadge status={b.status} />
                  </div>
                  {todo && (
                    <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl px-3.5 py-2.5" style={{ background: b.status === "error" ? "var(--erb)" : "var(--acs)" }}>
                      <span className="text-[15px] font-medium" style={{ color: b.status === "error" ? "var(--ert)" : "var(--act)" }}>{b.status === "error" ? t("needErrB", { name: b.name }) : t("needSetupB", { name: b.name })}</span>
                      <span className="link" style={{ minHeight: 0 }}>{b.status === "error" ? t("retry") : t("finish")}<span style={{ display: "inline-flex", transform: "scaleX(-1)" }}><Icon name="back" size={16} /></span></span>
                    </div>
                  )}
                  {b.status === "paused" && <span className="mu text-[15px]">{t("pausedS")}</span>}
                  {b.status === "active" && <span className="mu text-[15px]">{b.telegramUsername ? t("customersMessage", { u: b.telegramUsername }) : t("allSet")}</span>}
                </Link>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
