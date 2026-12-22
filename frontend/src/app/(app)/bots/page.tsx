"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { StatusBadge } from "@/components/StatusBadge";
import { api } from "@/lib/api/client";
import type { Bot } from "@/lib/api/types";

export default function BotsPage() {
  const [bots, setBots] = useState<Bot[] | null>(null);
  useEffect(() => {
    api.listBots().then(setBots);
  }, []);

  return (
    <>
      <div className="mb-6 flex items-center justify-between">
        <h1 className="text-xl font-semibold">Your bots</h1>
        <Link href="/bots/new" className="btn">Create bot</Link>
      </div>
      {bots === null ? (
        <p className="text-sm text-slate-500">Loading…</p>
      ) : bots.length === 0 ? (
        <div className="card text-center">
          <p className="mb-3 text-sm text-slate-600">No bots yet. Create your first bot to start taking orders.</p>
          <Link href="/bots/new" className="btn">Create bot</Link>
        </div>
      ) : (
        <ul className="space-y-3">
          {bots.map((b) => (
            <li key={b.id}>
              <Link href={`/bots/${b.id}`} className="card flex items-center justify-between hover:border-slate-400">
                <div>
                  <p className="font-medium">{b.name}</p>
                  <p className="text-xs text-slate-500">
                    {b.botType === "order_flow" ? "Order-flow bot" : b.botType}
                    {b.telegramUsername && ` · @${b.telegramUsername}`}
                  </p>
                </div>
                <StatusBadge status={b.status} />
              </Link>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
