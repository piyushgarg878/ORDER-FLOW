"use client";

import type { BotStatus } from "@/lib/api/types";
import { usePrefs } from "./Prefs";

const TONE: Record<BotStatus, string> = {
  draft: "s-warn",
  linking: "s-warn",
  active: "s-ok",
  paused: "s-off",
  error: "s-err",
};

export function StatusBadge({ status }: { status: BotStatus }) {
  const { t } = usePrefs();
  return <span className={`chip ${TONE[status]}`}>{t(`st_${status}` as const)}</span>;
}
