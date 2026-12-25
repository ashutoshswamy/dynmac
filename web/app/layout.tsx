import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import { DEVELOPER, SITE } from "@/lib/links";
import "./globals.css";

const hostGrotesk = localFont({
  src: [
    { path: "../fonts/hg500.woff2", weight: "500" },
    { path: "../fonts/hg800.woff2", weight: "800" },
  ],
  variable: "--font",
});

const title = "dynmac: Dynamic Island for Mac with AI agents and music";
const description =
  "Free Dynamic Island for the MacBook notch. See when Claude Code, Codex, OpenCode or Antigravity is done or nears a limit, and control your music.";

export const metadata: Metadata = {
  metadataBase: new URL(SITE),
  title,
  description,
  applicationName: "dynmac",
  alternates: { canonical: "/" },
  authors: [{ name: DEVELOPER.name, url: DEVELOPER.links[0][1] }],
  openGraph: { title, description, type: "website", siteName: "dynmac", url: "/", locale: "en_US" },
  robots: { index: true, follow: true, "max-image-preview": "large" },
  twitter: { card: "summary_large_image" },
};

export const viewport: Viewport = { themeColor: "#ff7a2f", colorScheme: "light" };

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={hostGrotesk.variable}>
      <body>{children}</body>
    </html>
  );
}
