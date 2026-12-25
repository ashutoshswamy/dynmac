import { Agents } from "@/components/Agents";
import { Alerts } from "@/components/Alerts";
import { Developer } from "@/components/Developer";
import { Footer } from "@/components/Footer";
import { Hero } from "@/components/Hero";
import { Install } from "@/components/Install";
import { Island } from "@/components/Island";
import { Music } from "@/components/Music";
import { Questions } from "@/components/Questions";
import { Settings } from "@/components/Settings";
import { Panel, Rest } from "@/components/Tour";
import { DEVELOPER, DOWNLOAD, REPO, SITE } from "@/lib/links";

const APP = {
  "@context": "https://schema.org",
  "@type": "SoftwareApplication",
  name: "dynmac",
  url: SITE,
  description: "A Dynamic Island for the MacBook notch. It shows Claude Code, Codex, OpenCode and Antigravity with their tasks, tokens and limits, and controls Spotify and Apple Music.",
  applicationCategory: "DeveloperApplication",
  operatingSystem: "macOS 13 or later",
  processorRequirements: "Apple silicon",
  downloadUrl: DOWNLOAD,
  image: `${SITE}/opengraph-image.png`,
  screenshot: `${SITE}/settings.png`,
  license: `${REPO}/blob/main/LICENSE`,
  sameAs: REPO,
  isAccessibleForFree: true,
  offers: { "@type": "Offer", price: 0, priceCurrency: "USD" },
  author: { "@type": "Person", name: DEVELOPER.name, url: DEVELOPER.links[0][1], sameAs: DEVELOPER.links.slice(1).map(([, url]) => url) },
};

export default function Page() {
  return (
    <>
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(APP).replace(/</g, "\\u003c") }} />
      <Island />
      <Hero />
      <main>
        <Rest />
        <Alerts />
        <Panel />
        <Agents />
        <Music />
        <Settings />
        <Install />
        <Questions />
        <Developer />
      </main>
      <Footer />
    </>
  );
}
