import "./globals.css";
import type { Metadata } from "next";

export const metadata: Metadata = {
  title: "ORDER-FLOW",
  description: "Create and manage your bots",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
