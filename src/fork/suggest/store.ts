// The suggestions, shared by the screens that show them.
import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import {
  commands,
  events,
  type OwnerSuggestion,
  type Suggestions,
  type VoiceSuggestion,
  type WordSuggestion,
} from "@/bindings";
import { useSettingsStore } from "@/stores/settingsStore";
import { SUMMARIES_CHANGED_EVENT } from "../insights/stores";
import { DATA_CHANGED_EVENT } from "../shared/useForkEvents";
import { refreshPeople, usePeople } from "../shared/usePeople";

/** Sent in this window when a voice was named or a task changed here. */
const ACCEPTED_EVENT = "fork:suggestion-accepted";

interface Refused {
  entryId: number;
  key: string;
  /** What it said, to show next to "Undo". */
  what: string;
}

interface SuggestStore {
  data: Suggestions;
  error: string | null;
  refused: Refused | null;
  load: () => Promise<void>;
}

const NONE: Suggestions = { voices: [], owners: [], words: [] };

// One reading at a time: it goes through every conversation.
let reading = false;
let again = false;

const useStore = create<SuggestStore>((set, get) => ({
  data: NONE,
  error: null,
  refused: null,
  load: async () => {
    if (reading) {
      again = true;
      return;
    }
    reading = true;
    try {
      const r = await commands.forkSuggestions();
      if (r.status === "ok") set({ data: r.data, error: null });
      else set({ error: r.error });
    } finally {
      reading = false;
    }
    if (again) {
      again = false;
      await get().load();
    }
  },
}));

export const refreshSuggestions = () => useStore.getState().load();

export function useSuggestions() {
  const data = useStore((s) => s.data);
  const people = usePeople();
  const words = useSettingsStore((s) => s.settings?.custom_words);
  // Naming a voice may tell whose a task is.
  useEffect(() => {
    refreshSuggestions();
  }, [people, words]);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const soon = () => {
      clearTimeout(timer);
      timer = setTimeout(refreshSuggestions, 500);
    };
    const unlisten = [
      events.historyUpdatePayload.listen(soon),
      listen(SUMMARIES_CHANGED_EVENT, soon),
      listen(DATA_CHANGED_EVENT, soon),
    ];
    return () => {
      clearTimeout(timer);
      unlisten.forEach((u) => u.then((fn) => fn()));
    };
  }, []);
  return data;
}

/** What was just refused, and what went wrong. */
export function useSuggestionStatus() {
  const error = useStore((s) => s.error);
  const refused = useStore((s) => s.refused);
  return { error, refused };
}

/** Runs `reload` when a suggestion was accepted in another component. */
export function useAccepted(reload: () => void) {
  useEffect(() => {
    window.addEventListener(ACCEPTED_EVENT, reload);
    return () => window.removeEventListener(ACCEPTED_EVENT, reload);
  }, [reload]);
}

async function finish(
  r: { status: "ok" } | { status: "error"; error: string },
) {
  useStore.setState({ refused: null });
  await refreshSuggestions();
  // After reading again, which would clear it.
  if (r.status === "error") useStore.setState({ error: r.error });
  else window.dispatchEvent(new Event(ACCEPTED_EVENT));
}

export async function acceptVoice(s: VoiceSuggestion) {
  const r = await commands.forkRenameSpeaker(s.entry_id, s.speaker, s.name);
  await refreshPeople();
  await finish(r);
}

export async function acceptOwner({ task, owner }: OwnerSuggestion) {
  const r = await commands.forkSaveTask(task.entry_id, task.key, {
    text: task.text,
    owner,
    due: task.due,
    done: task.done_at !== null,
    hidden: false,
  });
  await finish(r);
}

export async function acceptWord(s: WordSuggestion) {
  const { settings, updateSetting } = useSettingsStore.getState();
  const words = settings?.custom_words ?? [];
  await updateSetting(
    "custom_words",
    s.remove
      ? words.filter((w) => w !== s.word)
      : [...words.filter((w) => w !== s.word), s.word],
  );
  await finish({ status: "ok" });
}

export async function refuse(entryId: number, key: string, what: string) {
  const r = await commands.forkRefuseSuggestion(entryId, key, true);
  await refreshSuggestions();
  useStore.setState(
    r.status === "ok"
      ? { refused: { entryId, key, what } }
      : { error: r.error },
  );
}

export async function undoRefusal() {
  const { refused } = useStore.getState();
  if (!refused) return;
  await commands.forkRefuseSuggestion(refused.entryId, refused.key, false);
  useStore.setState({ refused: null });
  await refreshSuggestions();
}
