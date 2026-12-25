"use client";

import { useEffect, useRef } from "react";
import { NOTCH, NOTICE_H, PANEL_W, WING, drawIsland, metrics, pill, type Note } from "@/lib/draw";
import { marks } from "@/lib/engine";
import { loadLogos } from "@/lib/logos";
import { SONGS, sampleScene } from "@/lib/sample";
import { useStore } from "@/lib/store";

type Props = { open?: boolean; note?: Note; song?: number; label?: string };

/** A still picture of the island: closed, with an alert, or open with numbers beside its parts. */
export function Still({ open = false, note, song, label }: Props) {
  const { song: playing } = useStore();
  const index = song ?? playing;
  const k = open || note ? 3 : 7; // the closed island is shown the largest
  const width = (open ? PANEL_W + 104 : NOTCH.w + 2 * WING + (note ? 28 : 12)) * k;
  const height = (open ? metrics(sampleScene()).height + 24 : NOTCH.h + (note ? NOTICE_H : 0)) * k;
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    let gone = false, observer: IntersectionObserver | undefined;
    const font = getComputedStyle(document.body).fontFamily;
    // Draw only when it is near the screen, so loading stays fast on phones.
    const near = new Promise<void>((resolve) => {
      observer = new IntersectionObserver(([e]) => { if (e.isIntersecting) { observer?.disconnect(); resolve(); } }, { rootMargin: "50% 0px" });
      if (canvas.current) observer.observe(canvas.current);
    });
    near.then(() => Promise.allSettled([loadLogos(), document.fonts.load(`800 13px ${font}`)])).then(() => {
      const el = canvas.current, c = el?.getContext("2d");
      if (gone || !el || !c) return;
      const scene = { ...sampleScene(), song: SONGS[index], note: note ?? null };
      el.width = width; // also clears it
      c.scale(k, k);
      c.translate(el.width / (2 * k), 0);
      drawIsland(c, scene, open ? 1 : 0, note ? 1 : 0);
      if (!open) return;
      marks(scene).forEach(([x, y], i) => {
        c.fillStyle = "#0b0b0c";
        pill(c, x - 12, y - 12, 24, 24);
        c.fillStyle = "#fff";
        c.font = `800 13px ${font}`;
        c.textAlign = "center";
        c.fillText(String(i + 1), x, y + 4.5);
      });
    });
    return () => { gone = true; observer?.disconnect(); };
  }, [open, note, index, width, k]);

  return <canvas ref={canvas} width={width} height={height} {...(label ? { role: "img", "aria-label": label } : { "aria-hidden": true })} />;
}
