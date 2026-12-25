// What the page's buttons and the island share: the song, play or pause, and the last alert.
// `drops` counts the alerts, so each one can start its own ring.
import { useSyncExternalStore } from "react";
import type { Note } from "./draw";
import { SONGS } from "./sample";

type State = { song: number; playing: boolean; note: Note | null; drops: number };

const initial: State = { song: 0, playing: true, note: null, drops: 0 };
let state = initial;
const listeners = new Set<() => void>();

function set(change: Partial<State>) {
  state = { ...state, ...change };
  listeners.forEach((listener) => listener());
}

export const get = () => state;

export function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export const useStore = () => useSyncExternalStore(subscribe, get, () => initial);

/** Always a new object, so the same alert can drop twice in a row. */
export const notify = (note: Note) => set({ note: { ...note }, drops: state.drops + 1 });

export function play(song: number, announce = true) {
  song = (song + SONGS.length) % SONGS.length;
  set({ song, playing: true });
  if (announce) notify({ topic: "song", title: SONGS[song].title, detail: SONGS[song].artist });
}

export const toggle = () => set({ playing: !state.playing });
