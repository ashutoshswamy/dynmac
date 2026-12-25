import Image from "next/image";

export function Settings() {
  return (
    <section id="settings">
      <div>
        <h2>Choose what it shows.</h2>
        <p>Right-click the island and pick Settings. Hide agents, switch off single alerts, change the width and choose the sounds.</p>
      </div>
      <Image
        src="/settings.png"
        width={837}
        height={971}
        sizes="(max-width: 999px) 90vw, (max-width: 1919px) 560px, 30vw"
        alt="The dynmac Settings window: start at login, which agents to show, panel width, when to drop down, how long to stay open, and two sounds."
      />
    </section>
  );
}
