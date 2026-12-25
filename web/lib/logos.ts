import { IMG } from "./draw";

const FILES = { claude: "claude-code.svg", codex: "codex.png", opencode: "opencode.svg", antigravity: "antigravity.png", spotify: "spotify.svg" };
let loaded: Promise<unknown> | undefined;

/** Loads the logos the canvas draws, once. */
export function loadLogos() {
  loaded ??= Promise.allSettled(
    Object.entries(FILES).map(([name, file]) => {
      IMG[name] = new Image();
      IMG[name].src = `/logos/${file}`;
      return IMG[name].decode();
    }),
  );
  return loaded;
}
