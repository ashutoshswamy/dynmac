import type { ReactNode } from "react";
import { REPO } from "@/lib/links";

const QUESTIONS: [string, ReactNode][] = [
  ["Does it send my code or chats anywhere?", "No. dynmac reads your agents' logs on your Mac. To get your limits, it asks the agents' own command-line tools, which contact their services with the login you already have."],
  ["Is it free?", <>Yes. It is open source under the MIT license, and the <a href={REPO}>code is on GitHub</a>.</>],
  ["Why does macOS block it the first time?", <>Apple has not checked this app: it is not notarized. That is why you have to allow it once. If you prefer, you can <a href={`${REPO}#build-it-yourself`}>build it yourself</a>.</>],
  ["Does it work without a notch?", "Yes. The island then hangs from the top edge of the screen. It does not run on Intel Macs."],
  ["Do I need all four agents?", "No. One is enough, and you can hide the others in Settings."],
  ["How do I remove it?", <>Right-click the island, choose Quit and drag dynmac to the Trash. If you turned on &quot;Start at login&quot; or &quot;needs you&quot; alerts, first follow the <a href={`${REPO}#uninstall`}>uninstall steps</a>.</>],
];

export function Questions() {
  return (
    <section id="questions">
      <h2>Questions</h2>
      <div>
        {QUESTIONS.map(([question, answer], i) => (
          <details key={question} open={i === 0}><summary>{question}</summary><p>{answer}</p></details>
        ))}
      </div>
    </section>
  );
}
