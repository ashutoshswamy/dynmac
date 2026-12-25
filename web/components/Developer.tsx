import { DEVELOPER } from "@/lib/links";

export function Developer() {
  return (
    <section id="developer">
      <h2>Made by {DEVELOPER.name}.</h2>
      <div className="buttons">
        {DEVELOPER.links.map(([label, url]) => <a key={label} className="button" href={url} rel="me">{label}</a>)}
      </div>
    </section>
  );
}
