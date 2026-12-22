"use client";

import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { api } from "@/lib/api/client";
import type { BotType, BotTypeKey } from "@/lib/api/types";

export default function NewBotPage() {
  const router = useRouter();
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
      setError(err instanceof Error ? err.message : "Could not create bot");
      setBusy(false);
    }
  }

  return (
    <form onSubmit={submit} className="max-w-xl space-y-6">
      <h1 className="text-xl font-semibold">Create a bot</h1>
      <fieldset className="space-y-3">
        <legend className="mb-2 text-sm font-medium">Bot type</legend>
        {types.map((t) => {
          const disabled = t.status !== "available";
          return (
            <label key={t.key} className={`card flex cursor-pointer gap-3 ${disabled ? "opacity-50" : ""} ${botType === t.key ? "ring-2 ring-slate-900" : ""}`}>
              <input type="radio" name="type" className="mt-1" disabled={disabled} checked={botType === t.key} onChange={() => setBotType(t.key)} />
              <span>
                <span className="block font-medium">{t.name}{disabled && <em className="ml-2 text-xs font-normal">coming soon</em>}</span>
                <span className="block text-sm text-slate-600">{t.description}</span>
              </span>
            </label>
          );
        })}
      </fieldset>
      <label className="block text-sm font-medium">
        Bot name
        <input className="input mt-1 font-normal" required maxLength={40} placeholder="e.g. Sharma Store Orders" value={name} onChange={(e) => setName(e.target.value)} />
      </label>
      {error && <p role="alert" className="text-sm text-red-600">{error}</p>}
      <button className="btn" disabled={busy || !name.trim()}>{busy ? "Creating…" : "Create bot"}</button>
    </form>
  );
}
