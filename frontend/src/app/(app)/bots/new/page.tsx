"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { ChatPreview } from "@/components/ChatPreview";
import { Icon } from "@/components/Icons";
import { usePrefs } from "@/components/Prefs";
import { api } from "@/lib/api/client";
import type { BotType, BotTypeKey } from "@/lib/api/types";

export default function NewBotPage() {
  const router = useRouter();
  const { t } = usePrefs();
  const [types, setTypes] = useState<BotType[]>([]);
  const [botType, setBotType] = useState<BotTypeKey>("order_flow");
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.listBotTypes().then(setTypes);
  }, []);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const bot = await api.createBot({ name: name.trim(), botType });
      router.push(`/bots/${bot.id}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : t("createFailed"));
      setBusy(false);
    }
  }

  return (
    <div className="mx-auto flex max-w-[1100px] flex-col gap-12 lg:flex-row">
      <form onSubmit={submit} className="flex w-full max-w-[640px] flex-1 flex-col gap-6">
        <Link href="/bots" className="link self-start"><Icon name="back" size={20} /><span>{t("back")}</span></Link>
        <div>
          <span className="eyebrow" style={{ color: "var(--act)" }}>{t("stepN")}</span>
          <h1 className="mt-1 text-[30px] leading-[1.1] md:text-[38px]">{t("createTitle")}</h1>
        </div>
        <fieldset className="flex flex-col gap-3">
          <legend className="lbl">{t("whatDo")}</legend>
          {types.map((ty) => {
            const disabled = ty.status !== "available";
            const on = botType === ty.key;
            return (
              <label key={ty.key} className="card flex gap-3.5 p-4" style={{ cursor: disabled ? "default" : "pointer", opacity: disabled ? 0.72 : 1, ...(on ? { border: "2px solid var(--ac)", background: "var(--acs)" } : {}) }}>
                <input type="radio" name="type" className="sr-only" disabled={disabled} checked={on} onChange={() => setBotType(ty.key)} />
                <span className="tile" style={{ width: 48, height: 48, ...(disabled ? { background: "var(--sf2)", color: "var(--mu)" } : {}) }}><Icon name="bot" /></span>
                <span className="flex-1">
                  <span className="flex flex-wrap items-center gap-2 text-[17px] font-semibold">
                    {ty.key === "order_flow" ? t("typeOrder") : ty.name}
                    {on && <span className="chip s-ok" style={{ fontSize: 12, padding: "2px 10px" }}>{t("selected")}</span>}
                    {disabled && <span className="chip s-off" style={{ fontSize: 12, padding: "2px 10px" }}>{t("comingSoon")}</span>}
                  </span>
                  <span className="mu block text-[15px]">{ty.description}</span>
                </span>
              </label>
            );
          })}
        </fieldset>
        <div>
          <label className="lbl" htmlFor="nm">{t("botName")}</label>
          <input id="nm" className="input" required maxLength={40} placeholder={t("namePh")} value={name} onChange={(e) => setName(e.target.value)} />
          <div className="mu mt-1.5 flex justify-between text-sm">
            <span>{t("nameHint")}</span>
            <span>{name.length}/40</span>
          </div>
        </div>
        {error && <div className="alert" role="alert"><Icon name="alert" size={20} /><span>{error}</span></div>}
        <div className="max-w-[260px]">
          <button className="btn w-full" disabled={busy || !name.trim()}>{busy ? t("creating") : t("createBot")}</button>
        </div>
      </form>
      <aside className="hidden w-[340px] flex-none lg:mt-[76px] lg:block">
        <p className="lbl mu">{t("prev")}</p>
        <div className="ink rounded-[22px] p-5"><ChatPreview /></div>
      </aside>
    </div>
  );
}
