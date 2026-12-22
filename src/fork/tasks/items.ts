// How the Tasks tab reads, saves and groups its items.
import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { commands, type ItemEdit, type MeetingItem } from "@/bindings";
import { DATA_CHANGED_EVENT } from "../shared/useForkEvents";
import { useSummariesChanged } from "../insights/stores";

export const idOf = (item: MeetingItem) => `${item.entry_id}/${item.key}`;

export function useItems() {
  const [items, setItems] = useState<MeetingItem[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const latest = useRef(0);

  const reload = useCallback(async () => {
    const request = ++latest.current;
    const r = await commands.forkTasks();
    if (request !== latest.current) return;
    if (r.status === "ok") {
      setItems(r.data);
      setError(null);
    } else {
      setError(r.error);
    }
  }, []);
  useSummariesChanged(reload);
  // Another computer's data, such as a voice's name, came in.
  useEffect(() => {
    const unlisten = listen(DATA_CHANGED_EVENT, reload);
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [reload]);

  /** Saves a change; resolves to an error, or `null` if it went well. */
  const save = useCallback(
    async (item: MeetingItem, change: Partial<ItemEdit>) => {
      const r = await commands.forkSaveTask(item.entry_id, item.key, {
        text: item.text,
        owner: item.owner,
        due: item.due,
        done: item.done_at !== null,
        hidden: false,
        ...change,
      });
      await reload();
      return r.status === "ok" ? null : r.error;
    },
    [reload],
  );

  return { items, error, save };
}

/** `YYYY-MM-DD` in this computer's time zone, `ahead` days from `now`. */
export function isoDay(now: Date, ahead = 0): string {
  const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() + ahead);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

/** Whether a deadline is a date, not just the words that were said. */
export const isDate = (due: string | null): due is string =>
  due !== null && /^\d{4}-\d{2}-\d{2}$/.test(due);

/** A due date as a local `Date`; parsing it directly would read it as UTC. */
export const dateOf = (due: string) => new Date(`${due}T00:00:00`);

export const GROUPS = ["overdue", "today", "week", "later", "none"] as const;
export type Group = (typeof GROUPS)[number];

export function groupOf(item: MeetingItem, now: Date): Group {
  if (!isDate(item.due)) return "none";
  const today = isoDay(now);
  if (item.due < today) return "overdue";
  if (item.due === today) return "today";
  return item.due <= isoDay(now, 7) ? "week" : "later";
}

/** Items to do by deadline, the soonest first. */
export function grouped(items: MeetingItem[], now: Date) {
  return GROUPS.map((group) => ({
    group,
    items: items
      .filter((i) => groupOf(i, now) === group)
      .sort((a, b) =>
        group === "none" ? 0 : (a.due ?? "").localeCompare(b.due ?? ""),
      ),
  })).filter((g) => g.items.length > 0);
}
