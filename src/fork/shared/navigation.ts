// Moving between the fork's tabs. The sidebar listens for NAVIGATE_EVENT and
// switches section; the selection travels in this small store.
import { create } from "zustand";
import { listen } from "@tauri-apps/api/event";

export const NAVIGATE_EVENT = "fork:navigate";

interface Selection {
  /** Transcription to show in the Transcriptions tab. */
  entryId: number | null;
  /** Where to start in it, in milliseconds. */
  seekMs: number;
  /** Transcription to show in the Participants tab. */
  participantsEntryId: number | null;
  select: (entryId: number, seekMs?: number) => void;
  selectForParticipants: (entryId: number) => void;
}

export const useForkSelection = create<Selection>((set) => ({
  entryId: null,
  seekMs: 0,
  participantsEntryId: null,
  select: (entryId, seekMs = 0) => set({ entryId, seekMs }),
  selectForParticipants: (entryId) => set({ participantsEntryId: entryId }),
}));

export type ForkSection = "dashboard" | "transcriptions" | "participants";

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
  navigate("participants");
}

// The call card (src/fork/calls), a window of its own, asks to show a finished
// call: [entry id, whether its voices were separated].
listen<[number, boolean]>("fork-open-entry", ({ payload: [id, separated] }) =>
  separated ? openParticipants(id) : openTranscription(id),
).catch(() => {});
