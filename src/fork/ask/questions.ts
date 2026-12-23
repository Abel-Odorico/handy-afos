// The questions asked since Handy opened. They live here and not in the
// screen, so an answer still arrives after moving to another tab.
import { create } from "zustand";
import { commands, type AskAnswer, type AskFound } from "@/bindings";
import { refreshAi } from "../insights/stores";

export interface Question {
  id: number;
  text: string;
  /** What the search on this computer found; `null` while it looks. */
  found: AskFound | null;
  answer: AskAnswer | null;
  error: string | null;
  running: boolean;
}

interface Questions {
  /** Newest first. */
  list: Question[];
  /** With `write`, a model writes an answer; without, only passages show. */
  ask: (text: string, write: boolean) => Promise<void>;
  remove: (id: number) => void;
}

let nextId = 1;

export const useQuestions = create<Questions>((set) => ({
  list: [],
  ask: async (text, write) => {
    const id = nextId++;
    const change = (to: Partial<Question>) =>
      set((s) => ({
        list: s.list.map((q) => (q.id === id ? { ...q, ...to } : q)),
      }));
    const asked: Question = {
      id,
      text,
      found: null,
      answer: null,
      error: null,
      running: true,
    };
    set((s) => ({ list: [asked, ...s.list] }));
    try {
      const found = await commands.forkAskFind(text);
      if (found.status === "error") return change({ error: found.error });
      change({ found: found.data });
      if (!write) return;
      const answer = await commands.forkAsk(text);
      if (answer.status === "ok") return change({ answer: answer.data });
      change({ error: answer.error });
      // Settings may have changed behind this screen, such as the address.
      refreshAi();
    } catch (e) {
      change({ error: String(e) });
    } finally {
      change({ running: false });
    }
  },
  remove: (id) => set((s) => ({ list: s.list.filter((q) => q.id !== id) })),
}));

/** An answer in pieces: text, and the numbers of the passages it cites. */
export function piecesOf(answer: string): (string | number)[] {
  return answer
    .split(/\s*(\[\d+\])/)
    .filter(Boolean)
    .map((piece) => {
      const cited = /^\[(\d+)\]$/.exec(piece);
      return cited ? Number(cited[1]) : piece;
    });
}

/** The passages an answer cites, in the order it cites them. */
export const citedIn = (answer: string): number[] => [
  ...new Set(
    piecesOf(answer).filter((p): p is number => typeof p === "number"),
  ),
];
