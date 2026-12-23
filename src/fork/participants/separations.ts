// Separations of voices: the one under way, whoever started it (you, a call
// or the iPhone folder), and the ones you queued. Kept outside the tab, so
// leaving it loses nothing.
import { create } from "zustand";
import { listen } from "@tauri-apps/api/event";
import { commands, type SpeakerProgress, type SpeakerResult } from "@/bindings";
import { refreshPeople } from "../shared/usePeople";

/** The error of a separation the user stopped. */
const CANCELLED = "cancelled";
/** The error of one that would have replaced the text with much less. */
export const LOST_TEXT = "lost_text";

interface Request {
  entryId: number;
  /** 0 = as many as there are. */
  maxVoices: number;
}

interface Separations {
  /** The one under way, or `null`. */
  progress: SpeakerProgress | null;
  /** You stopped it, and it's finishing the piece it was on. */
  cancelling: boolean;
  /** Its conversation so far; lines not transcribed yet have no text. */
  live: SpeakerResult | null;
  /** Yours, in order; the first one is under way or about to be. */
  queue: Request[];
  /** Why each recording's last separation failed. */
  errors: Record<number, string>;
  /** Goes up whenever a separation ends, to read the results again. */
  finished: number;
  separate: (entryId: number, maxVoices: number) => void;
  /** Stops it if it's under way, or takes it out of the queue. */
  cancel: (entryId: number) => void;
}

export const useSeparations = create<Separations>((set, get) => {
  const work = async () => {
    const next = get().queue[0];
    if (!next) return;
    let error: string | null = null;
    try {
      const r = await commands.forkSeparateSpeakers(
        next.entryId,
        next.maxVoices > 0 ? next.maxVoices : null,
      );
      if (r.status === "error" && r.error !== CANCELLED) error = r.error;
    } catch (e) {
      error = String(e);
    }
    set((s) => ({
      queue: s.queue.slice(1),
      errors: error ? { ...s.errors, [next.entryId]: error } : s.errors,
    }));
    work();
  };

  return {
    progress: null,
    cancelling: false,
    live: null,
    queue: [],
    errors: {},
    finished: 0,
    separate: (entryId, maxVoices) => {
      if (get().queue.some((r) => r.entryId === entryId)) return;
      const idle = get().queue.length === 0;
      set((s) => {
        const { [entryId]: _, ...errors } = s.errors;
        return { queue: [...s.queue, { entryId, maxVoices }], errors };
      });
      if (idle) work();
    },
    cancel: (entryId) => {
      if (get().progress?.entry_id === entryId) {
        set({ cancelling: true });
        commands.forkCancelSpeakers(entryId);
      } else {
        // The first one is already asked for and starts any moment.
        set((s) => ({
          queue: s.queue.filter((r, i) => i === 0 || r.entryId !== entryId),
        }));
      }
    },
  };
});

const follow = (progress: SpeakerProgress | null) => {
  if (progress?.stage === "finished") {
    useSeparations.setState((s) => ({
      progress: null,
      cancelling: false,
      live: null,
      finished: s.finished + 1,
    }));
    refreshPeople();
  } else {
    useSeparations.setState({ progress });
  }
};

let heard = false;
listen<SpeakerProgress>("fork-speakers-progress", (e) => {
  heard = true;
  follow(e.payload);
})
  // Listen first: an event during the read is newer than its answer.
  .then(() => commands.forkSpeakersProgress())
  .then((p) => {
    if (!heard) follow(p);
  })
  .catch(() => {});
listen<SpeakerResult>("fork-speakers-live", (e) =>
  useSeparations.setState({ live: e.payload }),
).catch(() => {});
