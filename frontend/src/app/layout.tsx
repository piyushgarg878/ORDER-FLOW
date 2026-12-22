import "./globals.css";
import type { Metadata } from "next";
import { PrefsProvider } from "@/components/Prefs";

export const metadata: Metadata = {
  title: "Order Flow",
  description: "Order Flow: chat bots that take and confirm your shop's orders.",
};

// Sets the theme before first paint so dark mode doesn't flash.
const THEME_INIT = `try{var t=localStorage.getItem("of.theme");if(!t)t=matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light";document.documentElement.dataset.theme=t}catch(e){}`;

const FONTS =
  "https://fonts.googleapis.com/css2?family=Bricolage+Grotesque:opsz,wght@12..96,500;12..96,700&family=Inter:wght@400;500;600;700&family=Noto+Sans+Devanagari:wght@400;500;600;700&display=swap";

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" suppressHydrationWarning style={{ ["--font-head" as string]: "'Bricolage Grotesque'", ["--font-body" as string]: "'Inter'" }}>
      <head>
        <script dangerouslySetInnerHTML={{ __html: THEME_INIT }} />
        <link rel="preconnect" href="https://fonts.googleapis.com" />
        <link rel="preconnect" href="https://fonts.gstatic.com" crossOrigin="" />
        <link rel="stylesheet" href={FONTS} />
      </head>
      <body>
        <PrefsProvider>{children}</PrefsProvider>
      </body>
    </html>
  );
}
