"use client";

import { useEffect, useRef } from "react";
import { runIsland } from "@/lib/engine";
import { useStore } from "@/lib/store";

/** The working island at the top edge of the page. */
export function Island() {
  const canvas = useRef<HTMLCanvasElement>(null);
  const { note, song, drops } = useStore();

  useEffect(() => {
    const hero = document.getElementById("top");
    if (canvas.current && hero) return runIsland(canvas.current, hero);
  }, []);

  // The page takes the color of the song, like the island does. globals.css has the colors.
  useEffect(() => { document.documentElement.dataset.song = String(song); }, [song]);

  return (
    <>
      {drops > 0 && <span key={drops} className="wave" aria-hidden="true" />}
      <canvas
        id="island"
        ref={canvas}
        role="img"
        aria-label="A working copy of the dynmac island with sample data: the song that is playing, then Claude Code, Codex, OpenCode and Antigravity with their tasks, tokens and limits, then tokens of the last 7 days."
      />
      <div className="unseen" role="status">{note && `${note.title}. ${note.detail}`}</div>
    </>
  );
}
