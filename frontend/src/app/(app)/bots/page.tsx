"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { Icon } from "@/components/Icons";
import { usePrefs } from "@/components/Prefs";
import { StatusBadge } from "@/components/StatusBadge";
import { api } from "@/lib/api/client";
import type { Bot } from "@/lib/api/types";

function botTypeLabel(botType: string, t: ReturnType<typeof usePrefs>["t"]) {
  return botType === "order_flow" ? t("typeOrder") : botType;
}

export default function BotsPage() {
  const { t } = usePrefs();
  const [bots, setBots] = useState<Bot[] | null>(null);
  const [name, setName] = useState("");
  useEffect(() => {
    api.listBots().then(setBots);
    api.me().then((u) => u && setName(u.email.split("@")[0].replace(/^./, (c) => c.toUpperCase())));
  }, []);

  const count = (s: Bot["status"][]) => (bots ?? []).filter((b) => s.includes(b.status)).length;
  const needs = (bots ?? []).filter((b) => b.status === "draft" || b.status === "error");
  const kpis = [
    { key: "k1", v: bots?.length ?? 0, ink: true, icon: "bot" },
    { key: "k2", v: count(["active"]), icon: "check" },
    { key: "k3", v: needs.length, icon: "alert" },
    { key: "k4", v: count(["paused"]), icon: "db" },
  ] as const;

  return (
    <div className="mx-auto flex max-w-[1100px] flex-col gap-7">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[30px] leading-[1.1] md:text-[38px]">{t("greet")}{name && `, ${name}`}</h1>
          <p className="mu mt-1.5 text-[17px]">{t("greetSub")}</p>
        </div>
        <Link href="/bots/new" className="btn" style={{ minHeight: 52 }}>
          <Icon name="plus" />
          <span>{t("createBot")}</span>
        </Link>
      </div>

      {bots === null ? (
        <p className="mu text-sm">{t("loading")}</p>
      ) : (
        <>
          <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
            {kpis.map((k) => (
              <div key={k.key} className={`${"ink" in k ? "ink" : "card"} flex flex-col gap-2.5 rounded-[20px] p-[18px]`}>
                <span className="flex items-center gap-2.5 text-sm font-semibold" style={{ color: "ink" in k ? "var(--muink)" : "var(--mu)" }}>
                  <span className="tile" style={{ width: 36, height: 36, borderRadius: 11, ...("ink" in k ? { background: "var(--ac)", color: "var(--onac)" } : {}) }}>
                    <Icon name={k.icon} size={20} />
                  </span>
                  {t(k.key)}
                </span>
                <span className="hd text-[38px] leading-none">{k.v}</span>
                <span className="text-[13px]" style={{ color: "ink" in k ? "var(--muink)" : "var(--mu)" }}>{t(`${k.key}s` as const)}</span>
              </div>
            ))}
          </div>

          <div className="flex flex-col items-start gap-6 lg:flex-row">
            <div className="flex w-full min-w-0 flex-1 flex-col gap-3.5">
              <div className="flex items-baseline justify-between">
                <h2 className="text-2xl">{t("yourBots")}</h2>
                <span className="mu text-sm">{bots.length === 1 ? t("botCountOne") : t("botCount", { n: bots.length })}</span>
              </div>
              {bots.length === 0 ? (
                <div className="card flex flex-col items-center gap-3 px-6 py-10 text-center">
                  <span className="tile" style={{ width: 72, height: 72, borderRadius: 36 }}><Icon name="bot" size={32} /></span>
                  <h2 className="text-[22px]">{t("emptyT")}</h2>
                  <p className="mu max-w-[320px]">{t("emptyB")}</p>
                  <Link href="/bots/new" className="btn"><Icon name="plus" /><span>{t("createBot")}</span></Link>
                </div>
              ) : (
                bots.map((b) => (
                  <Link key={b.id} href={`/bots/${b.id}`} className="card flex flex-col gap-4 p-[18px] no-underline" style={{ color: "inherit" }}>
                    <div className="flex items-center gap-3.5">
                      <span className="tile" style={{ width: 48, height: 48 }}><Icon name="shop" /></span>
                      <span className="min-w-0 flex-1">
                        <span className="hd block truncate text-[19px] leading-tight">{b.name}</span>
                        <span className="mu block truncate text-sm">
                          {botTypeLabel(b.botType, t)}
                          {b.telegramUsername && ` · @${b.telegramUsername}`}
                        </span>
                      </span>
                      <StatusBadge status={b.status} />
                    </div>
                    {b.status === "draft" && (
                      <div className="flex flex-col gap-2.5">
                        <div className="flex gap-1">
                          <span className="h-1.5 flex-1 rounded-sm" style={{ background: "var(--ac)" }} />
                          <span className="h-1.5 flex-1 rounded-sm" style={{ background: "var(--sf2)" }} />
                        </div>
                        <div className="flex flex-wrap items-center justify-between gap-3">
                          <span className="mu text-[15px]">{t("setupStep")}</span>
                          <span className="btn" style={{ minHeight: 44, fontSize: 15 }}>{t("finish")}</span>
                        </div>
                      </div>
                    )}
                    {b.status === "paused" && <span className="mu text-[15px]">{t("pausedS")}</span>}
                  </Link>
                ))
              )}
            </div>

            <section className="card w-full flex-none px-[18px] pb-1 pt-[18px] lg:w-[340px]">
              <div className="flex items-center justify-between pb-3">
                <h2 className="text-[19px]">{t("needT")}</h2>
                {needs.length > 0 && <span className="chip s-err" style={{ fontSize: 12, padding: "2px 10px" }}>{needs.length}</span>}
              </div>
              {needs.length === 0 ? (
                <p className="mu py-3.5 text-sm" style={{ borderTop: "1px solid var(--bd)" }}>{t("needNone")}</p>
              ) : (
                needs.map((b) => {
                  const err = b.status === "error";
                  return (
                    <div key={b.id} className="flex items-start gap-3 py-3.5" style={{ borderTop: "1px solid var(--bd)" }}>
                      <span className="tile" style={{ width: 40, height: 40, borderRadius: 12, background: err ? "var(--erb)" : "var(--wnb)", color: err ? "var(--ert)" : "var(--wnt)" }}>
                        <Icon name={err ? "alert" : "shop"} size={20} />
                      </span>
                      <span className="min-w-0 flex-1">
                        <span className="block text-[15px] font-semibold">{t(err ? "needErr" : "needSetup")}</span>
                        <span className="mu block text-sm">{t(err ? "needErrB" : "needSetupB", { name: b.name })}</span>
                      </span>
                      <Link href={`/bots/${b.id}`} className="link text-[15px]">{t("open")}</Link>
                    </div>
                  );
                })
              )}
            </section>
          </div>
        </>
      )}
    </div>
  );
}
