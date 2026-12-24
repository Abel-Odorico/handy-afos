// Moving between the fork's tabs. The sidebar listens for NAVIGATE_EVENT and
// switches section; the selection travels in this small store.
import { create } from "zustand";
import { listen } from "@tauri-apps/api/event";
import { monthOf } from "./format";

export const NAVIGATE_EVENT = "fork:navigate";

interface Selection {
  /** Transcription to show in the Transcriptions tab. */
  entryId: number | null;
  /** Where to start in it, in milliseconds. */
  seekMs: number;
  /** Transcription to show in the Participants tab. */
  participantsEntryId: number | null;
  /** Tag to filter the Transcriptions tab by, until it picks it up. */
  tagId: number | null;
  /** Month shown in History, Transcriptions and Participants; "" for all. */
  month: string;
  /** Entry to show in the History tab, until it scrolls there. */
  historyEntryId: number | null;
  /** Bring the Participants tab's conversation into view, once. */
  reveal: boolean;
  select: (entryId: number, seekMs?: number) => void;
  /** Back to the list of transcriptions. */
  close: () => void;
  selectForParticipants: (entryId: number) => void;
  selectTag: (tagId: number | null) => void;
  setMonth: (month: string) => void;
  selectInHistory: (entryId: number, timestamp: number) => void;
  clearHistoryEntry: () => void;
  revealed: () => void;
}

export const useForkSelection = create<Selection>((set) => ({
  entryId: null,
  seekMs: 0,
  participantsEntryId: null,
  tagId: null,
  month: "",
  historyEntryId: null,
  reveal: false,
  select: (entryId, seekMs = 0) => set({ entryId, seekMs }),
  close: () => set({ entryId: null, seekMs: 0 }),
  selectForParticipants: (entryId) => set({ participantsEntryId: entryId }),
  selectTag: (tagId) => set({ tagId }),
  // Picking a month shows its conversations, not one left open from another.
  setMonth: (month) =>
    set(
      month
        ? { month, entryId: null, seekMs: 0, participantsEntryId: null }
        : { month },
    ),
  selectInHistory: (historyEntryId, timestamp) =>
    set((s) => ({
      historyEntryId,
      month: s.month === monthOf(timestamp) ? s.month : "",
    })),
  clearHistoryEntry: () => set({ historyEntryId: null }),
  revealed: () => set({ reveal: false }),
}));

export type ForkSection =
  | "dashboard"
  | "transcriptions"
  | "participants"
  | "history"
  | "models"
  | "postprocessing"
  | "advanced"
  | "cloud";

export function navigate(section: ForkSection) {
  window.dispatchEvent(new CustomEvent(NAVIGATE_EVENT, { detail: section }));
}

/** Open a transcription's detail, optionally at a time. */
export function openTranscription(entryId: number, seekMs = 0) {
  useForkSelection.getState().select(entryId, seekMs);
  navigate("transcriptions");
}

export function openParticipants(entryId: number) {
  useForkSelection.getState().selectForParticipants(entryId);
  useForkSelection.setState({ reveal: true });
  navigate("participants");
}

/** Show an entry in the History tab. */
export function openHistory(entryId: number, timestamp: number) {
  useForkSelection.getState().selectInHistory(entryId, timestamp);
  navigate("history");
}

// The call card (src/fork/calls), a window of its own, asks to show a finished
// call: [entry id, whether its voices were separated].
listen<[number, boolean]>("fork-open-entry", ({ payload: [id, separated] }) =>
  separated ? openParticipants(id) : openTranscription(id),
).catch(() => {});
/** Open the Transcriptions tab with one tag's conversations. */
export function openTag(tagId: number) {
  useForkSelection.getState().close();
  useForkSelection.getState().selectTag(tagId);
  navigate("transcriptions");
}
