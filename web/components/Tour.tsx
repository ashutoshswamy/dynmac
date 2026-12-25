import { Still } from "./Still";

export function Rest() {
  return (
    <section id="rest">
      <h2>At rest, it sits around your notch.</h2>
      <p>dynmac makes the notch a little wider and uses the space on both sides. There is no window and no Dock icon.</p>
      <div className="screen">
        <Still label="The closed island: album cover and sound bars left of the notch, an agent logo and 7.7M right of it." />
        <div className="labels">
          <p><b>Left</b>The song that is playing</p>
          <p><b>Middle</b>Your notch</p>
          <p><b>Right</b>The agent at work and all tokens used today</p>
        </div>
      </div>
    </section>
  );
}

const PARTS = [
  ["Music", "Play, pause and skip. Drag the bar to seek. Click the cover to open Spotify or Music."],
  ["Tasks", "What each agent is doing, for how long and in which project. Click a task to go to it."],
  ["Limits", "How much of the 5-hour session and the week you have used, and when each resets."],
  ["Tokens today", "Counted for each agent."],
  ["Last 7 days", "Tokens per day. Point at a bar for its number."],
];

export function Panel() {
  return (
    <section id="panel">
      <div>
        <h2>Hover, and it opens.</h2>
        <ol>
          {PARTS.map(([name, text]) => <li key={name}><h3>{name}</h3><p>{text}</p></li>)}
        </ol>
        <p>Move the pointer away and it closes. Right-click it for Settings and Quit.</p>
      </div>
      <Still open label="The open panel with five numbers: 1 at the music player, 2 at the tasks, 3 at the limits, 4 at today's tokens, 5 at the chart of the last 7 days." />
    </section>
  );
}
