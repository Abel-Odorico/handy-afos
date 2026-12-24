// Named people across separated recordings (voice memory), shared by the
// fork's tabs. Call `refreshPeople()` after anything that names a voice.
import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import {
  commands,
  type PeopleOverview,
  type PersonAppearance,
} from "@/bindings";

import { monthOf } from "./format";
import { DATA_CHANGED_EVENT } from "./useForkEvents";

interface PeopleStore {
  overview: PeopleOverview | null;
  load: () => Promise<void>;
}

const usePeopleStore = create<PeopleStore>((set) => ({
  overview: null,
  load: async () => {
    const r = await commands.forkPeopleOverview();
    if (r.status === "ok") set({ overview: r.data });
  },
}));

export const refreshPeople = () => usePeopleStore.getState().load();

export interface Person {
  name: string;
  talkMs: number;
  words: number;
  turns: number;
  recordings: number;
  lastSeen: number;
  /** Recognized by voice in new recordings. */
  remembered: boolean;
  appearances: PersonAppearance[];
}

/** People with their totals, at or after `since` and in `month` if given. */
export function summarize(
  overview: PeopleOverview | null,
  since: number | null = null,
  month = "",
): Person[] {
  if (!overview) return [];
  const byName = new Map<string, Person>();
  for (const a of overview.appearances) {
    if (since !== null && a.timestamp < since) continue;
    if (month && monthOf(a.timestamp) !== month) continue;
    const p = byName.get(a.name) ?? {
      name: a.name,
      talkMs: 0,
      words: 0,
      turns: 0,
      recordings: 0,
      lastSeen: 0,
      remembered: overview.remembered.includes(a.name),
      appearances: [],
    };
    p.talkMs += a.talk_ms;
    p.words += a.words;
    p.turns += a.turns;
    p.recordings += 1;
    p.lastSeen = Math.max(p.lastSeen, a.timestamp);
    p.appearances.push(a);
    byName.set(a.name, p);
  }
  return [...byName.values()].sort((a, b) => b.talkMs - a.talkMs);
}

export function usePeople() {
  const overview = usePeopleStore((s) => s.overview);
  useEffect(() => {
    refreshPeople();
    const unlisten = listen(DATA_CHANGED_EVENT, refreshPeople);
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);
  return overview;
}
