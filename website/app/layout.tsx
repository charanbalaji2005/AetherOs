import type { Metadata, Viewport } from "next";
import type { ReactNode } from "react";
import { CommandMenu } from "@/components/site/command";
import { Footer } from "@/components/site/footer";
import { Header } from "@/components/site/header";
import "./globals.css";

export const metadata: Metadata = {
  metadataBase: new URL(process.env.SITE_URL ?? "http://localhost:3000"),
  title: { default: "BlackBox OS", template: "%s | BlackBox OS" },
  openGraph: { siteName: "BlackBox OS", type: "website", images: [`${process.env.NEXT_PUBLIC_BASE_PATH ?? ""}/img/mountain-sm.webp`] },
};
export const viewport: Viewport = { themeColor: "#080808", colorScheme: "dark" };

export default function Layout({ children }: { children: ReactNode }) {
  return (
    <html lang="en">
      <body>
        <a href="#main" className="fixed left-4 top-3 z-[90] -translate-y-20 rounded-md bg-white px-4 py-2 font-semibold text-black focus:translate-y-0">Skip to content</a>
        <Header />
        <main id="main">{children}</main>
        <Footer />
        <CommandMenu />
      </body>
    </html>
  );
}
