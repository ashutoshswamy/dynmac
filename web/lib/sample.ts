// Made-up songs, projects and numbers for the page.
import type { Note, Scene, Song } from "./draw";

export const SONGS: Song[] = [
  {
    title: "Orange Hour", artist: "Halden Pier", accent: "#f0a05a", length: 214,
    art(c) {
      c.fillStyle = "#f08448"; c.fillRect(0, 0, 100, 100);
      c.fillStyle = "#f8dcae"; c.beginPath(); c.arc(50, 56, 27, 0, 7); c.fill();
      c.fillStyle = "#b34a22"; [[60, 3], [69, 4], [78, 6], [88, 12]].forEach(([y, h]) => c.fillRect(0, y, 100, h));
    },
  },
  {
    title: "Slow Harbour", artist: "Ines Varga", accent: "#5fd0c5", length: 187,
    art(c) {
      ["#0f4f4a", "#178f84", "#2ec4b6", "#a9ebe2"].forEach((color, i) => {
        c.fillStyle = color; c.beginPath(); c.arc(100, 100, 150 - i * 34, 0, 7); c.fill();
      });
    },
  },
  {
    title: "Paper Kites", artist: "Tomo and the Lanes", accent: "#ffcf4d", length: 241,
    art(c) {
      c.fillStyle = "#ffc72c"; c.fillRect(0, 0, 100, 100);
      const kite = (x: number, y: number, r: number, color: string) => {
        c.fillStyle = color; c.beginPath(); c.moveTo(x, y - r); c.lineTo(x + r * 0.7, y); c.lineTo(x, y + r * 1.5); c.lineTo(x - r * 0.7, y); c.fill();
      };
      kite(36, 38, 25, "#0b0b0c"); kite(73, 58, 17, "#ff7a2f");
    },
  },
];

export const NOTES: Record<"done" | "ask" | "limit", Note> = {
  done: { topic: "done", agent: 1, title: "Codex is done", detail: "Took 4m in mobile-app" },
  ask: { topic: "ask", agent: 0, title: "Claude Code needs you", detail: "Asked to use Bash in landing-page" },
  limit: { topic: "ask", agent: 0, title: "Claude Code session limit 82% used", detail: "Resets 4:10 PM" },
};

const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/** Call it in the browser: the chart ends on the visitor's today. */
export function sampleScene(): Scene {
  const today = new Date().getDay();
  return {
    song: SONGS[0],
    position: 80,
    playing: true,
    bars: [0.5, 0.9, 0.6, 0.8],
    note: null,
    day: null,
    button: null,
    seeking: false,
    agents: [
      {
        kind: 0,
        used: 6.1e6,
        tasks: [{ state: "ask", project: "landing-page" }, { state: "run", s: 430, project: "checkout-api" }],
        limits: [{ percent: 82, resets: "resets 4:10 PM" }, { percent: 41, resets: "resets Tue" }],
      },
      {
        kind: 1,
        used: 1.2e6,
        tasks: [{ state: "run", s: 42, project: "mobile-app" }],
        limits: [{ percent: 40, resets: "resets 5:30 PM" }, { percent: 12, resets: "resets Fri" }],
      },
      { kind: 2, used: 45e3, tasks: [{ state: "done", s: 600, project: "shop-theme" }] },
      { kind: 3, used: 310e3, tasks: [] },
    ],
    week: [2.4e6, 5.2e6, 1.1e6, 3.9e6, 8.3e6, 6.7e6, 7.655e6].map((used, i) => [DAYS[(today + 1 + i) % 7], used]),
  };
}
