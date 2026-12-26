"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useCallback, useEffect, useState } from "react";
import { Icon, Logo } from "@/components/Icons";
import { PrefToggles } from "@/components/PrefToggles";
import { usePrefs } from "@/components/Prefs";
import { ErrorState, Skeleton } from "@/components/ui";
import { api } from "@/lib/api/client";
import type { User } from "@/lib/api/types";

const SOON = [
  { icon: "receipt", label: "orders" },
  { icon: "db", label: "data" },
] as const;

// Session guard and app shell: ink sidebar on desktop, top bar on mobile.
export default function AppLayout({ children }: { children: React.ReactNode }) {
  const router = useRouter();
  const { t } = usePrefs();
  const [user, setUser] = useState<User | null>(null);
  const [failed, setFailed] = useState(false);

  const check = useCallback(() => {
    setFailed(false);
    api.me().then((u) => (u ? setUser(u) : router.replace("/login"))).catch(() => setFailed(true));
  }, [router]);
  useEffect(check, [check]);

  if (failed) return <div className="mx-auto max-w-md p-6 pt-24"><ErrorState onRetry={check} /></div>;
  if (!user) return (
    <div className="mx-auto flex max-w-[1000px] flex-col gap-4 p-6 md:p-11" aria-busy="true" role="status" aria-label={t("sessionChecking")}>
      <Skeleton style={{ height: 44, width: 260 }} /><Skeleton style={{ height: 132 }} />
    </div>
  );

  async function logout() {
    await api.logout();
    router.replace("/login");
  }
  const initial = user.email.charAt(0).toUpperCase();

  return (
    <div className="flex min-h-screen flex-col md:flex-row">
      <a href="#main" className="skip">{t("skipNav")}</a>
      {/* Mobile top bar */}
      <header className="ink oi flex items-center justify-between gap-3 px-4 py-3 md:hidden">
        <Link href="/bots" className="flex items-center gap-2 font-bold" style={{ color: "var(--onink)" }}>
          <Logo size={28} />
          {t("brand")}
        </Link>
        <div className="flex items-center gap-2">
          <PrefToggles onInk />
          <button type="button" className="tg" onClick={logout} aria-label={t("logout")} style={{ background: "rgba(255,255,255,.08)", borderColor: "rgba(255,255,255,.22)", color: "var(--onink)" }}>
            <Icon name="logout" size={20} />
          </button>
        </div>
      </header>

      {/* Desktop sidebar */}
      <aside className="ink oi hidden w-[248px] flex-none flex-col gap-7 px-4 py-6 md:flex">
        <Link href="/bots" className="flex items-center gap-2.5 px-1.5 text-xl font-bold" style={{ color: "var(--onink)" }}>
          <Logo />
          {t("brand")}
        </Link>
        <nav aria-label="Main" className="flex flex-col gap-1">
          <Link href="/bots" className="nav on" aria-current="page">
            <Icon name="bot" />
            <span>{t("bots")}</span>
          </Link>
          {SOON.map((s) => (
            <span key={s.label} className="nav" aria-disabled="true">
              <Icon name={s.icon} />
              <span>{t(s.label)}</span>
              <span className="ml-auto rounded-full px-2 py-0.5 text-[11px] font-bold" style={{ background: "rgba(255,255,255,.12)", color: "var(--onink)" }}>{t("soon")}</span>
            </span>
          ))}
        </nav>
        <div className="mt-auto flex flex-col gap-3.5">
          <PrefToggles onInk />
          <div className="flex items-center gap-2.5 rounded-2xl p-3" style={{ background: "rgba(255,255,255,.07)" }}>
            <span className="inline-flex h-[38px] w-[38px] flex-none items-center justify-center rounded-full font-bold" style={{ background: "var(--ac)", color: "var(--onac)" }}>{initial}</span>
            <span className="min-w-0 truncate text-sm" title={user.email}>{user.email}</span>
          </div>
          <button type="button" className="nav bg-transparent" onClick={logout}>
            <Icon name="logout" />
            <span>{t("logout")}</span>
          </button>
        </div>
      </aside>

      <main id="main" className="min-w-0 flex-1 px-4 py-6 md:px-11 md:py-9">{children}</main>
    </div>
  );
}
