import Image from "next/image";
import { DOWNLOAD, REPO } from "@/lib/links";
import { CopyCommand } from "./CopyCommand";

export function Install() {
  return (
    <section id="install">
      <div>
        <Image src="/icon.svg" alt="The dynmac app icon" width={168} height={168} unoptimized />
        <h2>How to install it.</h2>
        <p>You need a Mac with Apple silicon (M1 or later) and macOS 13 or later.</p>
        <a className="button main" href={DOWNLOAD}>Download for Mac</a>
      </div>
      <ol>
        <li>
          <h3>Drag it to Applications</h3>
          <p>Open dynmac.dmg and drag dynmac onto the Applications folder.</p>
        </li>
        <li>
          <h3>Allow it once</h3>
          <p>Open dynmac. macOS will say it cannot check the app, because it is not notarized by Apple. Close the message, go to System Settings &gt; Privacy &amp; Security, and click Open Anyway.</p>
          <p>Still blocked? If you trust your copy, paste this into Terminal and open dynmac again. It makes macOS skip that check for dynmac only.</p>
          <CopyCommand command="xattr -dr com.apple.quarantine /Applications/dynmac.app" />
        </li>
        <li>
          <h3>Look at the notch</h3>
          <p>There is no Dock icon and no window. Hover to open the panel, and allow music control when macOS asks.</p>
        </li>
        <li>
          <h3>Turn on &quot;needs you&quot; alerts</h3>
          <p>Optional, for Claude Code and Codex. The <a href={`${REPO}#needs-you-alerts`}>guide on GitHub</a> has the command and what it changes.</p>
        </li>
      </ol>
    </section>
  );
}
