// The island on the web page. Sizes and drawing follow src/island.rs and src/draw.rs; units are points.
export type Topic = "done" | "ask" | "run" | "song";
export type Song = {
  title: string;
  artist: string;
  accent: string;
  /** Seconds */
  length: number;
  /** Draws the cover into a 100 x 100 square. */
  art: (c: CanvasRenderingContext2D) => void;
};
export type Note = { topic: Topic; agent?: number; title: string; detail: string };
type Limit = { percent: number; resets: string };
type Agent = {
  kind: number;
  used: number;
  tasks: { state: Topic; s?: number; project: string; hot?: boolean }[];
  limits?: [Limit, Limit];
};
export type Scene = {
  song: Song;
  position: number;
  playing: boolean;
  bars: number[];
  note: Note | null;
  agents: Agent[];
  week: [day: string, used: number][];
  /** What the pointer is on */
  day: number | null;
  button: number | null;
  seeking: boolean;
};
type Metrics = ReturnType<typeof metrics>;

export const NOTCH = { w: 179, h: 32 };
export const WING = 86, PAD = 20, ART = 76, BUTTON = 32, LINE = 17;
const ART_COMPACT = 20, LOGO = 26, CHART_H = 82;
export const NOTICE_H = 54;
export const PANEL_W = 372;
const SECONDARY = 0.62, TRACK = 0.2;
const GREEN = "48,209,88", ORANGE = "255,146,48", RED = "255,66,69";
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const shoulder = (t: number) => Math.round(lerp(6, 12, t));
const compactness = (t: number) => clamp(1 - t * 3);
const reveal = (t: number) => clamp((t - 0.45) / 0.55);
const rise = (f: number) => (1 - f) * -8;
const white = (a: number) => `rgba(255,255,255,${a})`;
const human = (n: number) => (n < 1000 ? `${Math.round(n)}` : n < 999950 ? `${(n / 1e3).toFixed(1)}K` : `${(n / 1e6).toFixed(1)}M`);
const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
const span = (s: number) => (s < 60 ? `${Math.floor(s)}s` : `${Math.floor(s / 60)}m`);

export const IMG: Record<string, HTMLImageElement> = {};
const NAMES = ["Claude Code", "Codex", "OpenCode", "Antigravity"];
const LOGOS = ["claude", "codex", "opencode", "antigravity"];

export function metrics(s: Scene) {
  const top = NOTCH.h + 10, progress = top + ART + 15;
  let y = progress + 25;
  const rows: number[] = [];
  for (const a of s.agents) {
    rows.push(y);
    y += LINE * (Math.max(1, a.tasks.length) + 1) + (a.limits ? 21 : 0) + 26;
  }
  return { top, progress, rows, chart: y, height: y + CHART_H };
}

export function size(s: Scene, t: number, n: number) {
  const m = metrics(s), ear = shoulder(t);
  return {
    m, ear,
    w: lerp(NOTCH.w + 2 * WING + 16 * n, PANEL_W, t) + 2 * ear,
    h: Math.max(NOTCH.h, lerp(NOTCH.h + NOTICE_H * n, m.height, t)),
  };
}

function islandPath(c: CanvasRenderingContext2D, w: number, h: number, ear: number, radius: number) {
  const r = Math.min(radius, h - ear), e = ear * 0.45, k = r * 0.4;
  c.beginPath();
  c.moveTo(0, 0);
  c.bezierCurveTo(ear - e, 0, ear, e, ear, ear);
  c.lineTo(ear, h - r);
  c.bezierCurveTo(ear, h - k, ear + k, h, ear + r, h);
  c.lineTo(w - ear - r, h);
  c.bezierCurveTo(w - ear - k, h, w - ear, h - k, w - ear, h - r);
  c.lineTo(w - ear, ear);
  c.bezierCurveTo(w - ear, e, w - ear + e, 0, w, 0);
  c.closePath();
}

export function pill(c: CanvasRenderingContext2D, x: number, y: number, w: number, h: number) {
  c.beginPath();
  c.roundRect(x, y, w, h, Math.min(w, h) / 2);
  c.fill();
}

// monospacedDigitSystemFont: every digit takes the width of a zero.
function sf(c: CanvasRenderingContext2D, str: string, x: number, y: number, w: number, px: number, bold: boolean, color: string, align = "left") {
  c.font = `${bold ? 600 : 400} ${px}px -apple-system, BlinkMacSystemFont, system-ui`;
  c.fillStyle = color;
  c.textAlign = "left";
  c.textBaseline = "alphabetic";
  const zero = c.measureText("0").width;
  const parts = (s: string): string[] => s.match(/\d|\D+/g) || [];
  const width = (s: string) => parts(s).reduce((sum, p) => sum + (/\d/.test(p) ? zero : c.measureText(p).width), 0);
  let total = width(str);
  if (total > w + 0.5) {
    while (str.length && width(str + "…") > w) str = str.slice(0, -1);
    str = str.trimEnd() + "…";
    total = width(str);
  }
  let at = align === "right" ? x + w - total : align === "center" ? x + (w - total) / 2 : x;
  for (const p of parts(str)) {
    const digit = /\d/.test(p), own = c.measureText(p).width;
    c.fillText(p, digit ? at + (zero - own) / 2 : at, y + px * 0.967);
    at += digit ? zero : own;
  }
  return total;
}

function image(c: CanvasRenderingContext2D, img: HTMLImageElement | undefined, x: number, y: number, w: number, h: number, alpha = 1) {
  if (!img || alpha <= 0) return;
  c.save();
  c.globalAlpha *= alpha;
  c.drawImage(img, x, y, w, h);
  c.restore();
}

function sign(c: CanvasRenderingContext2D, kind: Topic, x: number, y: number, d: number, alpha: number) {
  c.save();
  c.globalAlpha *= alpha;
  c.translate(x, y);
  c.scale(d / 20, d / 20);
  c.fillStyle = `rgb(${kind === "ask" ? ORANGE : GREEN})`;
  pill(c, 0, 0, 20, 20);
  c.strokeStyle = "#000";
  c.lineWidth = 2.2;
  c.lineCap = c.lineJoin = "round";
  c.beginPath();
  if (kind === "ask") {
    c.moveTo(10, 5);
    c.lineTo(10, 10.6);
    c.moveTo(10, 14.6);
    c.lineTo(10, 14.7);
  } else {
    c.moveTo(6, 10.4);
    c.lineTo(8.9, 13.4);
    c.lineTo(14, 6.8);
  }
  c.stroke();
  c.restore();
}

function control(c: CanvasRenderingContext2D, name: string, cx: number, cy: number, alpha: number) {
  c.fillStyle = c.strokeStyle = white(alpha);
  c.lineWidth = 1.5;
  c.lineJoin = "round";
  if (name === "pause") {
    pill(c, cx - 7, cy - 9, 5, 18);
    pill(c, cx + 2, cy - 9, 5, 18);
    return;
  }
  const arrow = (x: number, w: number, h: number) => {
    c.beginPath();
    c.moveTo(x, cy - h);
    c.lineTo(x + w, cy);
    c.lineTo(x, cy + h);
    c.closePath();
    c.fill();
    c.stroke();
  };
  if (name === "play") return arrow(cx - 6, 15, 9);
  const d = name === "forward" ? 1 : -1;
  arrow(cx - 10 * d, 10 * d, 6);
  arrow(cx + d, 10 * d, 6);
}

function cover(c: CanvasRenderingContext2D, song: Song, x: number, y: number, side: number, radius: number, alpha: number) {
  c.save();
  c.globalAlpha *= alpha;
  c.beginPath();
  c.roundRect(x, y, side, side, radius);
  c.clip();
  c.save();
  c.translate(x, y);
  c.scale(side / 100, side / 100);
  song.art(c);
  c.restore();
  c.strokeStyle = white(0.14);
  c.lineWidth = 1;
  c.beginPath();
  c.roundRect(x, y, side, side, radius);
  c.stroke();
  c.restore();
}

function drawLimit(c: CanvasRenderingContext2D, name: string, l: Limit, x: number, y: number, w: number, a: number) {
  sf(c, `${name} ${Math.round(l.percent)}%`, x, y, 78, 11, false, white(0.9 * a));
  sf(c, l.resets, x + 72, y, w - 72, 11, false, white(SECONDARY * a), "right");
  c.fillStyle = white(TRACK * a);
  pill(c, x, y + 17, w, 4);
  const p = clamp(l.percent, 0, 100);
  if (p > 0) {
    c.fillStyle = p >= 95 ? `rgba(${RED},${a})` : p >= 80 ? `rgba(${ORANGE},${a})` : white(a);
    pill(c, x, y + 17, Math.max(4, (w * p) / 100), 4);
  }
}

function drawAgent(c: CanvasRenderingContext2D, a: Agent, y: number, al: number) {
  const x = PAD + LOGO + 10, right = PANEL_W - PAD, w = right - 84 - x;
  image(c, IMG[LOGOS[a.kind]], PAD, y + 3, LOGO, LOGO, al);
  sf(c, NAMES[a.kind], x, y, w, 13, true, white(al));
  sf(c, human(a.used), right - 80, y - 1, 80, 15, true, white(a.used ? al : SECONDARY * al), "right");
  sf(c, "tokens today", right - 80, y + 17, 80, 11, false, white(SECONDARY * al), "right");
  a.tasks.forEach((k, i) => {
    const tw = i === 0 ? w : right - x, ty = y + LINE * (i + 1);
    let indent = 15;
    if (k.state === "run") {
      c.fillStyle = `rgba(${GREEN},${al})`;
      pill(c, x + 1, ty + 4, 7, 7);
      indent = 13;
    } else sign(c, k.state, x, ty + 2, 11, al);
    const label = k.state === "run" ? `Working for ${span(k.s ?? 0)} in ${k.project}` : k.state === "ask" ? `Asked to use Bash in ${k.project}` : `Done ${span(k.s ?? 0)} ago in ${k.project}`;
    sf(c, label, x + indent, ty, tw - indent, 11, false, white((k.hot ? 1 : SECONDARY) * al));
  });
  if (!a.tasks.length) sf(c, "Idle", x, y + LINE, w, 11, false, white(SECONDARY * al));
  if (a.limits) {
    const ly = y + LINE * Math.max(1, a.tasks.length) + 21, lw = (right - PAD - 18) / 2;
    drawLimit(c, "Session", a.limits[0], PAD, ly, lw, al);
    drawLimit(c, "Week", a.limits[1], PAD + lw + 18, ly, lw, al);
  }
}

function drawChart(c: CanvasRenderingContext2D, s: Scene, y: number, al: number) {
  const PLOT = 36, BAR = 22, w = PANEL_W - 2 * PAD, days = s.week, most = Math.max(...days.map((d) => d[1]));
  sf(c, "Last 7 days", PAD, y, 120, 11, false, white(SECONDARY * al));
  const step = (w - BAR) / 6, base = y + 19 + PLOT;
  days.forEach(([day, used], i) => {
    const x = PAD + i * step, strong = s.day == null ? i === 6 : s.day === i;
    c.fillStyle = white(al * (strong ? 1 : 0.38));
    const h = Math.max(1, ((PLOT * used) / most)), r = Math.min(h / 2, 4);
    c.beginPath();
    c.roundRect(x, base - h, BAR, h, [r, r, 0, 0]);
    c.fill();
    sf(c, day.slice(0, 3), x - 10, base + 3, BAR + 20, 11, false, white(strong ? al : SECONDARY * al), "center");
  });
  const head = s.day == null ? `${human(days.reduce((t, d) => t + d[1], 0))} tokens` : `${human(days[s.day][1])} tokens on ${days[s.day][0]}`;
  sf(c, head, PAD + 100, y, w - 100, 11, true, white(al), "right");
}

function drawPlayer(c: CanvasRenderingContext2D, s: Scene, m: Metrics, al: number) {
  const right = PANEL_W - PAD, x = PAD + ART + 14, w = right - x, song = s.song;
  sf(c, song.title, x, m.top, w, 15, true, white(al));
  sf(c, song.artist, x, m.top + 20, w, 12, false, white(SECONDARY * al));
  const by = m.top + ART - BUTTON + 3;
  ["backward", s.playing ? "pause" : "play", "forward"].forEach((name, i) => {
    const bx = PAD + ART + 14 - 7 + i * (BUTTON + 6);
    if (s.button === i) {
      c.fillStyle = white(0.14 * al);
      pill(c, bx, by, BUTTON, BUTTON);
    }
    control(c, name, bx + BUTTON / 2, by + BUTTON / 2, al);
  });
  image(c, IMG.spotify, right - 18, by + 7, 18, 18, al);
  const y = m.progress - 5, grow = s.seeking ? 1.5 : 0;
  sf(c, clock(s.position), PAD, y, 38, 11, false, white(SECONDARY * al));
  sf(c, clock(song.length), right - 38, y, 38, 11, false, white(SECONDARY * al), "right");
  const bw = PANEL_W - 2 * PAD - 84, h = 5 + 2 * grow;
  c.fillStyle = white(TRACK * al);
  pill(c, PAD + 42, m.progress - grow, bw, h);
  c.fillStyle = song.accent + Math.round(255 * al).toString(16).padStart(2, "0");
  pill(c, PAD + 42, m.progress - grow, Math.max(h, (bw * s.position) / song.length), h);
}

// Origin: top centre of the notch. t opens the panel, n drops the notice.
export function drawIsland(c: CanvasRenderingContext2D, s: Scene, t: number, n: number) {
  const { m, ear, w: width, h } = size(s, t, n), w = width - 2 * ear;
  const compact = compactness(t), full = reveal(t);
  c.save();
  c.translate(-width / 2, 0);
  islandPath(c, width, h, ear, Math.max(0, lerp(lerp(10, 22, n), 28, t)));
  c.fillStyle = "#000";
  c.fill();
  c.clip();
  if (full > 0) {
    const g = c.createLinearGradient(0, NOTCH.h, 0, h);
    g.addColorStop(0, s.song.accent + "00");
    g.addColorStop(1, s.song.accent + Math.round(51 * full).toString(16).padStart(2, "0"));
    c.fillStyle = g;
    c.fillRect(0, NOTCH.h, width, h);
  }
  const side = lerp(ART_COMPACT, ART, t);
  cover(c, s.song, ear + lerp(12, PAD, t), lerp((NOTCH.h - ART_COMPACT) / 2, m.top, t), side, side * 0.16 + 1.8, s.playing ? 1 : 1 - 0.5 * compact);
  if (compact > 0) {
    c.fillStyle = s.song.accent + Math.round(255 * compact).toString(16).padStart(2, "0");
    s.bars.forEach((b, i) => {
      const bh = Math.max(2.5, 14 * b);
      pill(c, ear + 40 + i * 4, NOTCH.h / 2 - bh / 2, 2.5, bh);
    });
    const x = ear + w - WING, area = WING - 13, y = (NOTCH.h - 15) / 2;
    const tw = sf(c, human(s.agents.reduce((k, a) => k + a.used, 0)), x, y, area, 12, true, white(compact), "right");
    image(c, IMG.claude, x + area - tw - 20, y, 15, 15, compact);
  }
  const news = reveal(n) * compact, note = s.note;
  if (news > 0 && note) {
    const x = ear + PAD, y = NOTCH.h + 8 + rise(news), nw = w - 2 * PAD;
    if (note.topic === "song") cover(c, s.song, x, y + 3, 28, 6, news);
    else {
      image(c, IMG[LOGOS[note.agent ?? 0]], x, y + 3, 28, 28, news);
      sign(c, note.topic, x + nw - 22, y + 6, 22, news);
    }
    const tw = nw - 38 - (note.topic === "song" ? 0 : 30);
    sf(c, note.title, x + 38, y, tw, 14, true, white(news));
    sf(c, note.detail, x + 38, y + 18, tw, 12, false, white(SECONDARY * news));
  }
  if (full > 0) {
    c.translate(ear, rise(full));
    drawPlayer(c, s, m, full);
    s.agents.forEach((a, i) => drawAgent(c, a, m.rows[i], full));
    drawChart(c, s, m.chart, full);
  }
  c.restore();
}
