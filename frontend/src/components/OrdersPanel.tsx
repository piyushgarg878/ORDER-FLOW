"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "./Icons";
import { usePrefs } from "./Prefs";
import { ErrorState, Skeleton } from "./ui";
import { api } from "@/lib/api/client";
import type { Order, OrdersPage, OrderStatus, OwnerChat } from "@/lib/api/types";
import { money, qty } from "@/lib/format";

const TONE: Record<OrderStatus, string> = { pending_owner: "s-warn", confirmed: "s-ok", rejected: "s-off" };
const POLL_MS = 15000;

/** Owner pairing: a one-time code the shop owner sends as `/owner CODE` from the chat that confirms orders (ADR 062). */
function OwnerPairing({ botId }: { botId: string }) {
  const { t, lang } = usePrefs();
  const [owners, setOwners] = useState<OwnerChat[] | null>(null);
  const [loadErr, setLoadErr] = useState(false);
  const [code, setCode] = useState<{ code: string; mins: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const load = useCallback(() => {
    setLoadErr(false);
    api.listOwners(botId).then(setOwners).catch(() => setLoadErr(true));
  }, [botId]);
  useEffect(load, [load]);
  // While a code is showing, check every few seconds so the card flips as soon as the chat is paired.
  useEffect(() => {
    if (!code) return;
    const timer = setInterval(load, 4000);
    return () => clearInterval(timer);
  }, [code, load]);
  const known = useRef(0);
  useEffect(() => {
    if (owners && owners.length > known.current && code) setCode(null);
    if (owners) known.current = owners.length;
  }, [owners, code]);

  async function create() {
    setBusy(true); setErr(null);
    try {
      const c = await api.createOwnerCode(botId);
      setCode({ code: c.code, mins: c.expiresInMinutes });
    } catch (e) {
      setErr(e instanceof Error ? e.message : t("ownCodeFail"));
    } finally {
      setBusy(false);
    }
  }

  if (owners === null && !loadErr) return <Skeleton style={{ height: 96 }} />;
  const none = !owners || owners.length === 0;
  return (
    <section className="card flex flex-col gap-3 p-5" aria-labelledby="own-h">
      <div className="flex items-center gap-3">
        <span className="tile"><Icon name="lock" /></span>
        <h3 id="own-h" className="hd flex-1 text-[18px]">{t("ownT")}</h3>
        <span className={`chip ${none ? "s-warn" : "s-ok"}`}>{none ? t("ownNone") : t("ownPaired", { n: owners!.length })}</span>
      </div>
      {loadErr ? <p className="mu text-[15px]">{t("ownLoadFail")} <button type="button" className="link bg-transparent" onClick={load}>{t("retry")}</button></p> : (
        <>
          <p className="mu text-[15px]">{none ? t("ownNoneB") : t("ownPairedB")}</p>
          {!none && (
            <ul className="m-0 flex list-none flex-wrap gap-2 p-0">
              {owners!.map((o, i) => (
                <li key={i} className="tag" style={{ paddingRight: 12 }}>{o.name || t("ownUnnamed")} · {o.channel === "telegram" ? t("chTg") : t("chWeb")} · {new Date(o.createdAt).toLocaleDateString(lang === "hi" ? "hi-IN" : "en-IN")}</li>
              ))}
            </ul>
          )}
          {code ? (
            <div className="flex flex-col gap-2" role="status">
              <p className="text-[15px]">{t("ownStep")}</p>
              <code className="code" tabIndex={0}>/owner {code.code}</code>
              <p className="mu text-sm">{t("ownExpires", { m: code.mins })}</p>
            </div>
          ) : (
            <button type="button" className={none ? "btn self-start" : "btn3 self-start"} disabled={busy} onClick={create}>
              {busy ? t("ownCreating") : none ? t("ownCreate") : t("ownAnother")}
            </button>
          )}
          {err && <div className="alert" role="alert"><Icon name="alert" size={20} /><span>{err}</span></div>}
        </>
      )}
    </section>
  );
}

function OrderCard({ o }: { o: Order }) {
  const { t, lang } = usePrefs();
  const when = new Date(o.createdAt).toLocaleString(lang === "hi" ? "hi-IN" : "en-IN", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });
  return (
    <li className="card flex flex-col gap-3 p-5">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <h3 className="hd text-[18px]">#{o.number}</h3>
        <span className={`chip ${TONE[o.status]}`}>{t(`os_${o.status}` as const)}</span>
        <span className="mu ml-auto text-sm">{when}</span>
      </div>
      <p className="mu text-[15px]">{(o.customerName || t("ordCustomer"))} · {o.channel === "telegram" ? t("chTg") : o.channel === "web" ? t("chWeb") : o.channel}</p>
      <ul className="m-0 flex list-none flex-col gap-1 p-0 text-[15px]">
        {o.items.map((l) => (
          <li key={l.product_id} className="flex justify-between gap-3">
            <span className="min-w-0 truncate">{qty(l.qty_milli)} {l.unit} {l.name}</span>
            <span className="flex-none">{money(l.line_minor, o.currency)}</span>
          </li>
        ))}
      </ul>
      <div className="flex justify-between border-t pt-2 font-semibold" style={{ borderColor: "var(--bd)" }}>
        <span>{t("ordTotal")}</span><span>{money(o.totalMinor, o.currency)}</span>
      </div>
      {o.status === "pending_owner" && <p className="mu text-sm">{t("ordPendingHint", { n: o.number })}</p>}
    </li>
  );
}

/** Orders for one shop: owner pairing, status filter, list newest first (ADR 076). Refreshes every 15 s. */
export function OrdersPanel({ botId }: { botId: string }) {
  const { t } = usePrefs();
  const [filter, setFilter] = useState<OrderStatus | "all">("all");
  const [page, setPage] = useState<OrdersPage | null>(null);
  const [more, setMore] = useState<Order[]>([]);
  const [loadErr, setLoadErr] = useState<string | null>(null);
  const [moreHas, setMoreHas] = useState(false);
  const [moreBusy, setMoreBusy] = useState(false);

  const load = useCallback((silent = false) => {
    if (!silent) { setLoadErr(null); setPage(null); setMore([]); setMoreHas(false); }
    api.listOrders(botId, filter === "all" ? undefined : { status: filter })
      .then((p) => { setPage(p); setLoadErr(null); })
      .catch((e) => { if (!silent) setLoadErr(e instanceof Error ? e.message : ""); });
  }, [botId, filter]);
  useEffect(() => { load(); }, [load]);
  useEffect(() => {
    const timer = setInterval(() => { if (!document.hidden && more.length === 0) load(true); }, POLL_MS);
    return () => clearInterval(timer);
  }, [load, more.length]);

  const all = page ? [...page.orders, ...more] : [];
  const hasMore = more.length ? moreHas : page?.hasMore;
  async function loadMore() {
    const last = all[all.length - 1];
    if (!last) return;
    setMoreBusy(true);
    try {
      const p = await api.listOrders(botId, { status: filter === "all" ? undefined : filter, before: last.number });
      setMoreHas(p.hasMore);
      setMore((cur) => [...cur, ...p.orders]);
    } catch { /* keep what is shown; the button stays for another try */ }
    finally { setMoreBusy(false); }
  }

  const filters: { key: OrderStatus | "all"; label: string; n?: number }[] = [
    { key: "all", label: t("ordAll"), n: page ? page.counts.pending_owner + page.counts.confirmed + page.counts.rejected : undefined },
    { key: "pending_owner", label: t("os_pending_owner"), n: page?.counts.pending_owner },
    { key: "confirmed", label: t("os_confirmed"), n: page?.counts.confirmed },
    { key: "rejected", label: t("os_rejected"), n: page?.counts.rejected },
  ];

  return (
    <div className="flex flex-col gap-5">
      <OwnerPairing botId={botId} />
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="text-[22px]">{t("ordT")}</h2>
        <button type="button" className="btn3" onClick={() => load()}><Icon name="refresh" size={18} />{t("ordRefresh")}</button>
      </div>
      <div className="flex flex-wrap gap-2" role="group" aria-label={t("ordFilter")}>
        {filters.map((f) => (
          <button key={f.key} type="button" aria-pressed={filter === f.key} className={filter === f.key ? "btn" : "btn3"} style={{ minHeight: 40, fontSize: 14 }} onClick={() => setFilter(f.key)}>
            {f.label}{f.n !== undefined ? ` (${f.n})` : ""}
          </button>
        ))}
      </div>
      {loadErr !== null ? <ErrorState message={loadErr || undefined} onRetry={() => load()} /> : page === null ? (
        <div className="flex flex-col gap-3" aria-busy="true" aria-label={t("loading")}><Skeleton style={{ height: 150 }} /><Skeleton style={{ height: 150 }} /></div>
      ) : all.length === 0 ? (
        <div className="card flex flex-col items-center gap-3 px-6 py-10 text-center">
          <span className="tile" style={{ width: 56, height: 56, borderRadius: 28 }}><Icon name="receipt" size={26} /></span>
          <h3 className="text-[20px]">{filter === "all" ? t("ordEmptyT") : t("ordEmptyFilterT")}</h3>
          <p className="mu max-w-[420px]">{filter === "all" ? t("ordEmptyB") : t("ordEmptyFilterB")}</p>
        </div>
      ) : (
        <>
          <ul className="m-0 flex list-none flex-col gap-3 p-0">{all.map((o) => <OrderCard key={o.id} o={o} />)}</ul>
          {hasMore && <button type="button" className="btn2 self-center" disabled={moreBusy} onClick={loadMore}>{moreBusy ? t("loading") : t("ordMore")}</button>}
        </>
      )}
    </div>
  );
}
