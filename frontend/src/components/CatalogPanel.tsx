"use client";

import { useCallback, useEffect, useState } from "react";
import { Icon } from "./Icons";
import { usePrefs } from "./Prefs";
import { ErrorState, Skeleton } from "./ui";
import { api } from "@/lib/api/client";
import type { Product } from "@/lib/api/types";
import { minorToInput, money, parsePriceToMinor } from "@/lib/format";

const UNITS = ["pc", "kg", "g", "l", "ml", "packet", "dozen"];

/** Catalog screen: products and prices that the order reader prices against (ADR 075, 076). */
export function CatalogPanel({ botId }: { botId: string }) {
  const { t } = usePrefs();
  const [items, setItems] = useState<Product[] | null>(null);
  const [loadErr, setLoadErr] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [unit, setUnit] = useState("pc");
  const [price, setPrice] = useState("");
  const [aliases, setAliases] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [editing, setEditing] = useState<{ id: string; value: string } | null>(null);
  const [rowErr, setRowErr] = useState<string | null>(null);

  const load = useCallback(() => {
    setLoadErr(null);
    setItems(null);
    api.listProducts(botId).then(setItems).catch((e) => setLoadErr(e instanceof Error ? e.message : ""));
  }, [botId]);
  useEffect(load, [load]);

  const minor = parsePriceToMinor(price);

  async function add(e: React.FormEvent) {
    e.preventDefault();
    if (!name.trim() || minor === null) return;
    setBusy(true); setErr(null);
    try {
      const p = await api.createProduct(botId, {
        name: name.trim(), unit, priceMinor: minor,
        aliases: aliases.split(",").map((a) => a.trim()).filter(Boolean),
      });
      setItems((cur) => [...(cur ?? []), p]);
      setName(""); setPrice(""); setAliases("");
    } catch (e2) {
      setErr(e2 instanceof Error ? e2.message : t("catSaveFail"));
    } finally {
      setBusy(false);
    }
  }

  async function patch(p: Product, change: { priceMinor?: number; active?: boolean }) {
    setRowErr(null);
    try {
      const upd = await api.updateProduct(botId, p.id, change);
      setItems((cur) => (cur ?? []).map((x) => (x.id === p.id ? upd : x)));
      setEditing(null);
    } catch (e) {
      setRowErr(e instanceof Error ? e.message : t("catSaveFail"));
    }
  }

  function savePrice(p: Product) {
    const m = editing ? parsePriceToMinor(editing.value) : null;
    if (m === null) return setRowErr(t("catPriceBad"));
    patch(p, { priceMinor: m });
  }

  return (
    <div className="flex flex-col gap-5">
      <div>
        <h2 className="text-[22px]">{t("catT")}</h2>
        <p className="mu mt-1">{t("catSub")}</p>
      </div>

      <form className="card flex flex-col gap-4 p-5" onSubmit={add}>
        <h3 className="hd text-[18px]">{t("catAdd")}</h3>
        <div className="grid gap-3 sm:grid-cols-[minmax(0,2fr)_110px_130px]">
          <div>
            <label className="lbl" htmlFor="pn">{t("catName")}</label>
            <input id="pn" className="input" maxLength={80} placeholder={t("catNamePh")} value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div>
            <label className="lbl" htmlFor="pu">{t("catUnit")}</label>
            <select id="pu" className="input" value={unit} onChange={(e) => setUnit(e.target.value)}>
              {UNITS.map((u) => <option key={u} value={u}>{u}</option>)}
            </select>
          </div>
          <div>
            <label className="lbl" htmlFor="pp">{t("catPrice")}</label>
            <input id="pp" className="input" inputMode="decimal" placeholder="45" value={price} onChange={(e) => setPrice(e.target.value)} aria-invalid={price !== "" && minor === null} />
          </div>
        </div>
        <div>
          <label className="lbl" htmlFor="pa">{t("catAliases")}</label>
          <input id="pa" className="input" maxLength={200} placeholder={t("catAliasesPh")} value={aliases} onChange={(e) => setAliases(e.target.value)} />
          <p className="mu mt-1 text-sm">{t("catAliasesHint")}</p>
        </div>
        {price !== "" && minor === null && <p role="alert" className="text-sm" style={{ color: "var(--ert)" }}>{t("catPriceBad")}</p>}
        {err && <div className="alert" role="alert"><Icon name="alert" size={20} /><span>{err}</span></div>}
        <button className="btn self-start" disabled={busy || !name.trim() || minor === null}><Icon name="plus" size={18} />{busy ? t("catAdding") : t("catAddBtn")}</button>
      </form>

      {loadErr !== null ? <ErrorState message={loadErr || undefined} onRetry={load} /> : items === null ? (
        <div className="flex flex-col gap-3" aria-busy="true" aria-label={t("loading")}><Skeleton style={{ height: 64 }} /><Skeleton style={{ height: 64 }} /></div>
      ) : items.length === 0 ? (
        <div className="card flex flex-col items-center gap-3 px-6 py-10 text-center">
          <span className="tile" style={{ width: 56, height: 56, borderRadius: 28 }}><Icon name="receipt" size={26} /></span>
          <h3 className="text-[20px]">{t("catEmptyT")}</h3>
          <p className="mu max-w-[420px]">{t("catEmptyB")}</p>
        </div>
      ) : (
        <div className="flex flex-col gap-3">
          {rowErr && <div className="alert" role="alert"><Icon name="alert" size={20} /><span>{rowErr}</span></div>}
          <ul className="m-0 flex list-none flex-col gap-3 p-0">
            {items.map((p) => (
              <li key={p.id} className="card flex flex-wrap items-center gap-3 p-4" style={p.active ? undefined : { opacity: 0.65 }}>
                <div className="min-w-0 flex-1">
                  <p className="flex items-center gap-2 font-semibold"><span className="truncate">{p.name}</span>{!p.active && <span className="chip s-off flex-none">{t("catHidden")}</span>}</p>
                  <p className="mu truncate text-sm">{p.aliases.length ? t("catAlso", { a: p.aliases.join(", ") }) : t("catNoAliases")}</p>
                </div>
                {editing?.id === p.id ? (
                  <form className="flex items-center gap-2" onSubmit={(e) => { e.preventDefault(); savePrice(p); }}>
                    <input className="input" style={{ width: 100, minHeight: 40 }} inputMode="decimal" aria-label={t("catPrice")} autoFocus value={editing.value} onChange={(e) => setEditing({ id: p.id, value: e.target.value })} />
                    <button className="btn" style={{ minHeight: 40 }}>{t("wSave")}</button>
                    <button type="button" className="btn3" style={{ minHeight: 40 }} onClick={() => { setEditing(null); setRowErr(null); }}>{t("cancel")}</button>
                  </form>
                ) : (
                  <>
                    <button type="button" className="btn3" style={{ minHeight: 40 }} onClick={() => { setRowErr(null); setEditing({ id: p.id, value: minorToInput(p.priceMinor) }); }} aria-label={t("catEditPrice", { n: p.name })}>
                      {money(p.priceMinor)}/{p.unit}
                    </button>
                    <button type="button" className="btn3" style={{ minHeight: 40 }} onClick={() => patch(p, { active: !p.active })}>
                      {p.active ? t("catHide") : t("catShow")}
                    </button>
                  </>
                )}
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
