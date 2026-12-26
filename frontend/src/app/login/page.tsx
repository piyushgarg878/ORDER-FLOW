"use client";

import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { ChatPreview } from "@/components/ChatPreview";
import { Icon, Logo } from "@/components/Icons";
import { PrefToggles } from "@/components/PrefToggles";
import { usePrefs } from "@/components/Prefs";
import { api } from "@/lib/api/client";

export default function LoginPage() {
  const router = useRouter();
  const { t } = usePrefs();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [openMode, setOpenMode] = useState(false);

  useEffect(() => {
    api.authMode().then((m) => setOpenMode(m.open));
  }, []);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await api.login(email, password);
      router.replace("/bots");
    } catch (err) {
      setError(err instanceof Error ? err.message : t("loginFailed"));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex min-h-screen flex-col lg:flex-row">
      <section className="ink relative flex flex-col gap-7 overflow-hidden px-6 py-10 lg:w-[600px] lg:flex-none lg:px-16 lg:py-14">
        <div aria-hidden="true" className="absolute -bottom-36 -right-36 h-[420px] w-[420px] rounded-full" style={{ background: "var(--ac)" }} />
        <div aria-hidden="true" className="absolute -top-24 right-28 hidden h-[200px] w-[200px] rounded-full border-2 lg:block" style={{ borderColor: "rgba(255,255,255,.18)" }} />
        <div className="relative flex items-center gap-2.5 text-xl font-bold">
          <Logo />
          {t("brand")}
        </div>
        <div className="relative lg:mt-7">
          <span className="eyebrow" style={{ color: "var(--ac)" }}>{t("eyebrow")}</span>
          <h1 className="mt-2.5 max-w-[460px] text-[34px] leading-[1.06] lg:text-[56px]">{t("hero")}</h1>
        </div>
        <ul className="relative hidden max-w-[440px] flex-col gap-4 text-lg lg:flex">
          {(["b1", "b2", "b3"] as const).map((k, i) => (
            <li key={k} className="flex items-start gap-3.5">
              <span className="inline-flex h-8 w-8 flex-none items-center justify-center rounded-[10px]" style={{ background: "rgba(255,255,255,.1)", color: "var(--ac)" }}>
                <Icon name={(["chat", "check", "alert"] as const)[i]} size={18} />
              </span>
              <span>{t(k)}</span>
            </li>
          ))}
        </ul>
        <div className="relative mt-auto hidden max-w-[360px] rounded-[22px] p-[18px] lg:block" style={{ background: "rgba(10,30,26,.55)", border: "1px solid rgba(255,255,255,.14)" }}>
          <ChatPreview />
        </div>
      </section>

      <section className="flex flex-1 flex-col px-6 py-6 lg:px-14">
        <div className="self-end"><PrefToggles /></div>
        <main className="m-auto flex w-full max-w-[420px] flex-col gap-5 py-8">
          <div>
            <h2 className="text-[34px]">{t("welcome")}</h2>
            <p className="mu mt-1.5">{t("loginSub")}</p>
          </div>
          {openMode && (
            <div className="alert" role="status">
              <Icon name="alert" size={20} />
              <span>{t("openBanner")}</span>
            </div>
          )}
          <form onSubmit={submit} className="flex flex-col gap-4">
            <div>
              <label className="lbl" htmlFor="em">{t("email")}</label>
              <input id="em" className="input" type="email" required autoComplete="email" placeholder="you@yourshop.com" value={email} onChange={(e) => setEmail(e.target.value)} />
            </div>
            <div>
              <label className="lbl" htmlFor="pw">{t("password")}</label>
              <input id="pw" className="input" type="password" required minLength={openMode ? undefined : 8} autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} />
              <p className="mu mt-1.5 text-sm">{t("pwHint")}</p>
            </div>
            {error && (
              <div className="alert" role="alert">
                <Icon name="alert" size={20} />
                <span>{error}</span>
              </div>
            )}
            <button className="btn w-full" style={{ minHeight: 54 }} disabled={busy}>{busy ? t("loggingIn") : t("logIn")}</button>
            <p className="mu text-sm">{t("demoNote")}</p>
          </form>
          <p className="mu flex items-center gap-2 text-sm">
            <Icon name="lock" size={18} />
            <span>{t("safe")}</span>
          </p>
        </main>
      </section>
    </div>
  );
}
