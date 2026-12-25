import { DOWNLOAD, REPO } from "@/lib/links";
import { Lockup } from "./Lockup";

export function Footer() {
  return (
    <footer>
      <a className="button main" href={DOWNLOAD}>Download for Mac</a>
      <div>
        <p>dynmac shows your AI agents and your music in the MacBook notch.</p>
        <p><a href={REPO}>Source code</a>, <a href={`${REPO}/blob/main/LICENSE`}>MIT license</a>, <a href={`${REPO}/issues`}>report a problem</a></p>
        <p className="fine">Songs, projects and numbers on this page are made up. Agent and Spotify logos belong to their owners; dynmac is not affiliated with them. Set in <a href="/OFL.txt">Host Grotesk</a>.</p>
      </div>
      <a className="sign" href="#top" aria-label="dynmac, back to top"><Lockup dot="#fff" /></a>
    </footer>
  );
}
