import type { BotStatus } from "@/lib/api/types";

const STYLES: Record<BotStatus, string> = {
  draft: "bg-slate-100 text-slate-700",
  linking: "bg-amber-100 text-amber-800",
  active: "bg-green-100 text-green-800",
  paused: "bg-slate-200 text-slate-700",
  error: "bg-red-100 text-red-800",
};

export function StatusBadge({ status }: { status: BotStatus }) {
  return <span className={`rounded-full px-2 py-0.5 text-xs font-medium ${STYLES[status]}`}>{status}</span>;
}
