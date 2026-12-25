"use client";

import { useEffect, useRef } from "react";
import type { Song } from "@/lib/draw";
import { SONGS } from "@/lib/sample";
import { play, toggle, useStore } from "@/lib/store";

function Cover({ song }: { song: Song }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = canvas.current?.getContext("2d");
    if (!c) return;
    c.setTransform(6, 0, 0, 6, 0, 0);
    song.art(c);
  }, [song]);
  return <canvas ref={canvas} width={600} height={600} aria-hidden="true" />;
}

export function Music() {
  const { song, playing } = useStore();
  return (
    <section id="music">
      <div>
        <h2>It takes the color of your music.</h2>
        <p>dynmac works with Spotify and Apple Music, and picks its color from the album cover. Choose a song, then open the notch at the top of this page.</p>
      </div>
      <button type="button" id="play" className="button" onClick={toggle}>{playing ? "Pause" : "Play"}</button>
      <div className="covers">
        {SONGS.map((s, i) => (
          <button type="button" key={s.title} aria-pressed={i === song} onClick={() => play(i)}>
            <b>{s.title}</b>{s.artist}<Cover song={s} />
          </button>
        ))}
      </div>
    </section>
  );
}
