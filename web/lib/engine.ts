// Runs the island at the top of the page: springs, pointer and drawing.
import { ART, BUTTON, LINE, PAD, PANEL_W, clamp, drawIsland, metrics, size, type Note } from "./draw";
import { loadLogos } from "./logos";
import { NOTES, SONGS, sampleScene } from "./sample";
import * as store from "./store";

const WIDTH = PANEL_W + 24; // the panel and its shoulders
const NOTE_MS = 4500;

type Spring = { x: number; v: number };

function step(s: Spring, target: number, dt: number, calm: boolean) {
  if (calm) {
    s.x = target;
    s.v = 0;
    return;
  }
  for (let i = 0; i < 4; i++) {
    s.v += (260 * (target - s.x) - 27 * s.v) * (dt / 4);
    s.x += s.v * (dt / 4);
  }
}

/** Starts the island on `canvas`; the panel stays open while `hero` is in view. Returns the clean-up. */
export function runIsland(canvas: HTMLCanvasElement, hero: HTMLElement) {
  const ctx = canvas.getContext("2d");
  if (!ctx) return () => {};
  const scene = sampleScene();
  const calm = matchMedia("(prefers-reduced-motion: reduce)"), wide = matchMedia("(min-width: 1000px)");
  const open: Spring = { x: 0, v: 0 }, drop: Spring = { x: 0, v: 0 };
  let hovered = false, inHero = false, ready = false, noteUntil = 0, scale = 1, last = 0, raf = 0;
  let seen: Note | null = store.get().note;
  const off = new AbortController(), { signal } = off;

  function fit() {
    const h = metrics(scene).height, ratio = devicePixelRatio || 1, w = document.documentElement.clientWidth;
    const big = Math.max(1, w / 1920); // grows with the rem in globals.css
    // On wide screens the headline needs room under the open panel.
    const tall = wide.matches ? Math.max(0.6, (innerHeight - 200 * big) / h) : (innerHeight - 24) / h;
    scale = Math.min(big, (w - 8) / WIDTH, tall);
    canvas.style.width = `${WIDTH * scale}px`;
    canvas.style.height = `${h * scale}px`;
    canvas.width = WIDTH * scale * ratio;
    canvas.height = h * scale * ratio;
    document.documentElement.style.setProperty("--panel", `${h * scale}px`);
    document.documentElement.style.setProperty("--island", `${WIDTH * scale}px`);
  }

  function sync() {
    const { song, playing, note } = store.get();
    if (scene.song !== SONGS[song]) Object.assign(scene, { song: SONGS[song], position: 0 });
    scene.playing = playing;
    if (note && note !== seen) {
      seen = scene.note = note;
      noteUntil = performance.now() + NOTE_MS;
    }
  }

  function frame(ms: number) {
    const dt = Math.min(0.05, (ms - last) / 1000);
    last = ms;
    const showing = scene.note !== null && ms < noteUntil;
    step(drop, showing ? 1 : 0, dt, calm.matches);
    step(open, !showing && (hovered || (inHero && ready && wide.matches)) ? 1 : 0, dt, calm.matches);
    if (!showing && drop.x < 0.01) scene.note = null;
    if (scene.playing) {
      scene.position += dt;
      if (scene.position >= scene.song.length) store.play(store.get().song + 1, false);
      if (!calm.matches) scene.bars = [5.1, 7.3, 6.1, 8.2].map((f, i) => 0.55 + 0.4 * Math.sin((ms / 1000) * f + i * 1.7));
    } else scene.bars = [0.2, 0.2, 0.2, 0.2];

    const t = clamp(open.x, 0, 1.03), n = clamp(drop.x, 0, 1.05), k = canvas.width / WIDTH;
    ctx!.setTransform(k, 0, 0, k, 0, 0);
    ctx!.clearRect(0, 0, WIDTH, canvas.height / k);
    ctx!.translate(WIDTH / 2, 0);
    drawIsland(ctx!, scene, t, n);
    // Only the island itself takes the pointer; the page behind the rest stays clickable.
    const box = size(scene, t, n), side = Math.max(0, ((WIDTH - box.w) / 2) * scale);
    canvas.style.clipPath = `inset(0 ${side}px max(0px, calc(100% - ${box.h * scale}px)) ${side}px)`;
    raf = requestAnimationFrame(frame);
  }

  /** What the pointer is over in the open panel. */
  function target(e: MouseEvent) {
    const none = { button: null, seeking: false, day: null, at: 0 };
    if (open.x < 0.9) return none;
    const box = canvas.getBoundingClientRect(), m = metrics(scene);
    const x = (e.clientX - box.left) / scale - 12, y = (e.clientY - box.top) / scale;
    const top = m.top + ART - BUTTON + 3, button = Math.floor((x - PAD - ART - 7) / (BUTTON + 6));
    if (y >= top && y <= top + BUTTON && button >= 0 && button < 3) return { ...none, button };
    const at = (x - PAD - 42) / (PANEL_W - 2 * PAD - 84);
    if (Math.abs(y - m.progress - 2) < 9 && at >= 0 && at <= 1) return { ...none, seeking: true, at };
    const day = Math.floor((x - PAD + 14) / ((PANEL_W - 2 * PAD - 22) / 6));
    return y > m.chart + 12 && day >= 0 && day < 7 ? { ...none, day } : none;
  }

  canvas.addEventListener("pointermove", (e) => {
    if (e.pointerType === "mouse") hovered = true;
    const { button, seeking, day } = target(e);
    Object.assign(scene, { button, seeking, day });
    canvas.style.cursor = button !== null || seeking ? "pointer" : "default";
  }, { signal });
  canvas.addEventListener("pointerleave", (e) => {
    if (e.pointerType === "mouse") hovered = false;
    Object.assign(scene, { button: null, seeking: false, day: null });
  }, { signal });
  canvas.addEventListener("click", (e) => {
    const hit = target(e);
    if (hit.button === 1) store.toggle();
    else if (hit.button !== null) store.play(store.get().song + hit.button - 1, false);
    else if (hit.seeking) scene.position = hit.at * scene.song.length;
    else if (hit.day === null && (e as PointerEvent).pointerType !== "mouse") hovered = !hovered;
  }, { signal });
  document.addEventListener("pointerdown", (e) => {
    if (e.target !== canvas) hovered = false;
  }, { signal });
  addEventListener("resize", fit, { signal });

  const observer = new IntersectionObserver(([e]) => { inHero = e.intersectionRatio > 0.7; }, { threshold: [0.7] });
  observer.observe(hero);
  const unsubscribe = store.subscribe(sync);
  // The panel opens after a beat, so it is seen to come out of the notch. Small screens get an alert instead.
  const intro = setTimeout(() => {
    ready = true;
    if (!wide.matches) store.notify(NOTES.done);
  }, calm.matches ? 0 : 700);

  loadLogos();
  fit();
  sync();
  raf = requestAnimationFrame((ms) => {
    last = ms;
    frame(ms);
  });

  return () => {
    off.abort();
    observer.disconnect();
    unsubscribe();
    clearTimeout(intro);
    cancelAnimationFrame(raf);
  };
}

/** Where the numbers of the labelled picture go, from the panel's centre line. */
export function marks(scene: ReturnType<typeof sampleScene>) {
  const m = metrics(scene), x = PANEL_W / 2 + 28, row = m.rows[0], lines = LINE * scene.agents[0].tasks.length;
  return [[-x, m.top + ART / 2], [-x, row + LINE * 1.5], [-x, row + lines + 33], [x, row + 14], [-x, m.chart + 40]];
}
