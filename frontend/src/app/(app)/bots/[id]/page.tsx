"use client";

import Link from "next/link";
import { use, useCallback, useEffect, useState } from "react";
import { Icon } from "@/components/Icons";
import { usePrefs } from "@/components/Prefs";
import { CatalogPanel } from "@/components/CatalogPanel";
import { OrdersPanel } from "@/components/OrdersPanel";
import { StatusBadge } from "@/components/StatusBadge";
import { TelegramPanel } from "@/components/TelegramPanel";
import { WebChatPanel } from "@/components/WebChatPanel";
import { ErrorState, Skeleton, Tabs } from "@/components/ui";
import { api } from "@/lib/api/client";
import type { Bot } from "@/lib/api/types";

type Tab = "overview" | "orders" | "catalog" | "telegram" | "web";

// Bot detail: Overview, Telegram and Web chat tabs (ADR 057). Polls every 2 s while linking (ADR 023).
export default function BotPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const { t } = usePrefs();
  const [bot, setBot] = useState<Bot | null>(null);
  const [loadErr, setLoadErr] = useState<string | null>(null);
  const [webOn, setWebOn] = useState<boolean | null>(null);
  const [tab, setTab] = useState<Tab>("overview");

  const refresh = useCallback(() => api.getBot(id).then((b) => { setBot(b); setLoadErr(null); }).catch((e) => setLoadErr(e instanceof Error ? e.message : "")), [id]);
  const loadWeb = useCallback(() => api.getWebChannel(id).then((c) => setWebOn(!!c)).catch(() => setWebOn(null)), [id]);
  useEffect(() => { refresh(); loadWeb(); }, [refresh, loadWeb]);
  useEffect(() => {
    const q = new URLSearchParams(window.location.search).get("tab");
    if (q === "telegram" || q === "web" || q === "orders" || q === "catalog") setTab(q);
  }, []);
  useEffect(() => {
    if (bot?.status !== "linking") return;
    const timer = setInterval(refresh, 2000);
    return () => clearInterval(timer);
  }, [bot?.status, refresh]);

  const back = <Link href="/bots" className="link self-start"><Icon name="back" size={20} /><span>{t("back")}</span></Link>;
  if (!bot) {
    return (
      <div className="mx-auto flex max-w-3xl flex-col gap-5">
        {back}
        {loadErr !== null ? <ErrorState message={loadErr || undefined} onRetry={refresh} /> : (
          <div className="flex flex-col gap-4" aria-busy="true" aria-label={t("loading")}><Skeleton style={{ height: 56 }} /><Skeleton style={{ height: 48 }} /><Skeleton style={{ height: 180 }} /></div>
        )}
      </div>
    );
  }

  const channels = [
    { key: "telegram" as const, icon: "send" as const, title: t("chTg"), body: bot.telegramUsername ? t("customersMessage", { u: bot.telegramUsername }) : t("chTgB"), on: bot.status === "active", busy: bot.status === "linking" },
    { key: "web" as const, icon: "chat" as const, title: t("chWeb"), body: t("chWebB"), on: webOn === true, busy: false },
  ];
  const anyOn = channels.some((c) => c.on);

  return (
    <div className="mx-auto flex max-w-4xl flex-col gap-5">
      {back}
      <div className="flex items-center justify-between gap-3">
        <div className="flex min-w-0 items-center gap-3.5">
          <span className="tile" style={{ width: 48, height: 48 }}><Icon name="shop" /></span>
          <h1 className="truncate text-[28px] leading-tight md:text-[34px]">{bot.name}</h1>
        </div>
        <StatusBadge status={bot.status} />
      </div>

      <Tabs label={t("tabsAria")} value={tab} onChange={setTab} tabs={[{ key: "overview", label: t("tabOverview") }, { key: "orders", label: t("tabOrders") }, { key: "catalog", label: t("tabCatalog") }, { key: "telegram", label: t("tabTelegram") }, { key: "web", label: t("tabWeb") }]} />

      <div role="tabpanel" id={`panel-${tab}`} aria-labelledby={`tab-${tab}`} className="pt-1">
        {tab === "overview" && (
          <div className="flex flex-col gap-4">
            <div>
              <h2 className="text-[22px]">{t("ovT")}</h2>
              <p className="mu mt-1">{anyOn ? t("allSet") : t("ovSub")}</p>
            </div>
            <div className="grid gap-4 sm:grid-cols-2">
              {channels.map((c) => (
                <div key={c.key} className="card flex flex-col gap-3 p-5">
                  <div className="flex items-center gap-3">
                    <span className="tile"><Icon name={c.icon} /></span>
                    <h3 className="hd flex-1 text-[19px]">{c.title}</h3>
                    <span className={`chip ${c.on ? "s-ok" : c.busy ? "s-warn" : "s-off"}`}>{c.on ? t("connected") : c.busy ? t("st_linking") : t("notSetUp")}</span>
                  </div>
                  <p className="mu text-[15px]">{c.body}</p>
                  <button type="button" className={c.on ? "btn3 self-start" : "btn self-start"} style={c.on ? undefined : { minHeight: 44, fontSize: 15 }} onClick={() => setTab(c.key)}>{c.on ? t("manage") : t("setUp")}</button>
                </div>
              ))}
            </div>
          </div>
        )}
        {tab === "orders" && <OrdersPanel botId={bot.id} />}
        {tab === "catalog" && <CatalogPanel botId={bot.id} />}
        {tab === "telegram" && <TelegramPanel bot={bot} onBot={setBot} refresh={refresh} />}
        {tab === "web" && <WebChatPanel botId={bot.id} botName={bot.name} onEnabled={() => { setWebOn(true); refresh(); }} />}
      </div>
    </div>
  );
}
