"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { api } from "@/lib/api/client";
import type { User } from "@/lib/api/types";

// Session guard for every screen under (app): no session means /login.
export default function AppLayout({ children }: { children: React.ReactNode }) {
  const router = useRouter();
  const [user, setUser] = useState<User | null>(null);

  useEffect(() => {
    api.me().then((u) => (u ? setUser(u) : router.replace("/login")));
  }, [router]);

  if (!user) return <p className="p-8 text-sm text-slate-500">Loading…</p>;

  return (
    <>
      <header className="border-b border-slate-200 bg-white">
        <div className="mx-auto flex max-w-4xl items-center justify-between px-4 py-3">
          <Link href="/bots" className="font-semibold">ORDER-FLOW</Link>
          <div className="flex items-center gap-4 text-sm">
            <span className="text-slate-600">{user.email}</span>
            <button
              className="btn-secondary"
              onClick={async () => {
                await api.logout();
                router.replace("/login");
              }}
            >
              Log out
            </button>
          </div>
        </div>
      </header>
      <main className="mx-auto max-w-4xl px-4 py-8">{children}</main>
    </>
  );
}
