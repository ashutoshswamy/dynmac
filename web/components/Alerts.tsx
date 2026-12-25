"use client";

import { useEffect, useRef } from "react";
import { NOTES, SONGS } from "@/lib/sample";
import { notify, play, useStore } from "@/lib/store";
import { Still } from "./Still";

const ALERTS = [
  { tone: 1, note: NOTES.done, title: "A task is done", text: "Which agent, which project and how long it took. Click the alert to go to the task." },
  { tone: 0, note: NOTES.ask, title: "An agent needs you", text: "Claude Code or Codex waits for your permission." },
  { tone: 2, note: NOTES.limit, title: "A limit is near", text: "At 80% and 95% of a session or weekly limit, and when it resets." },
];
const SONG_NOTES = SONGS.map(({ title, artist }) => ({ topic: "song" as const, title, detail: artist }));

export function Alerts() {
  const list = useRef<HTMLUListElement>(null);
  const next = (useStore().song + 1) % SONGS.length;

  // The first alert drops by itself when the list reaches the middle of the window.
  useEffect(() => {
    if (!list.current) return;
    const observer = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) return;
      observer.disconnect();
      notify(NOTES.done);
    }, { rootMargin: "-50% 0px" });
    observer.observe(list.current);
    return () => observer.disconnect();
  }, []);

  return (
    <section id="alerts">
      <h2>When something happens, it drops down.</h2>
      <p>The alert stays for a few seconds, then the notch closes again. Press one and watch the top of this page.</p>
      <ul ref={list}>
        {ALERTS.map(({ tone, note, title, text }) => (
          <li key={title}>
            <button type="button" className="tone" data-song={tone} onClick={() => notify(note)}><Still note={note} /><b>{title}</b><span>{text}</span></button>
          </li>
        ))}
        <li>
          <button type="button" className="tone" data-song={next} onClick={() => play(next)}><Still note={SONG_NOTES[next]} song={next} /><b>A new song starts</b><span>The cover, title and artist.</span></button>
        </li>
      </ul>
    </section>
  );
}
