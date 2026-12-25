import { DOWNLOAD, REPO } from "@/lib/links";
import { Lockup } from "./Lockup";

export function Hero() {
  return (
    <header id="top">
      <div className="rings" aria-hidden="true"><i /><i /><i /></div>
      <nav aria-label="Main">
        <a href="#top" aria-label="dynmac, top of the page"><Lockup dot="#fff" /></a>
        <div><a href="#rest">Tour</a><a href="#install">Install</a><a href={REPO}>GitHub</a></div>
      </nav>
      <p className="try">This is how it looks, with sample data. Try the buttons.</p>
      <div className="pitch">
        <p>dynmac is a free Dynamic Island for your Mac. It tells you when an agent is done, needs you or nears a limit. It controls your music too.</p>
        <div className="buttons">
          <a className="button main" href={DOWNLOAD}>Download for Mac</a>
          <a className="button" href="#rest">See how it works</a>
        </div>
        <p className="needs">Apple silicon, macOS 13 or later</p>
      </div>
      <h1>See your AI agents in the MacBook notch.</h1>
    </header>
  );
}
