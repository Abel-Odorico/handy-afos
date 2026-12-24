// The month filter and "open this one" in Handy's History tab, which loads its
// entries a page at a time.
import { useEffect, useMemo, useState } from "react";
import type { HistoryEntry } from "@/bindings";
import { monthOf } from "../shared/format";
import { useForkSelection } from "../shared/navigation";

const HIGHLIGHT_MS = 2500;

export const historyRowId = (entryId: number) => `history-entry-${entryId}`;

interface Paging {
  entries: HistoryEntry[];
  loading: boolean;
  hasMore: boolean;
  loadPage: (cursor?: number) => Promise<void>;
}

export function useHistoryMonth({
  entries,
  loading,
  hasMore,
  loadPage,
}: Paging) {
  const { month, historyEntryId, clearHistoryEntry } = useForkSelection();
  const [highlighted, setHighlighted] = useState<number | null>(null);
  const shown = useMemo(
    () =>
      month ? entries.filter((e) => monthOf(e.timestamp) === month) : entries,
    [entries, month],
  );

  // Entries come newest first: keep going until past what's asked for.
  const last = entries[entries.length - 1];
  const searching =
    hasMore &&
    last !== undefined &&
    ((month !== "" && monthOf(last.timestamp) >= month) ||
      (historyEntryId !== null && last.id > historyEntryId));
  useEffect(() => {
    if (!loading && searching) loadPage(last.id);
  }, [loading, searching, last?.id, loadPage]);

  useEffect(() => {
    if (historyEntryId === null || loading || searching) return;
    const row = document.getElementById(historyRowId(historyEntryId));
    if (row) {
      row.scrollIntoView({ block: "center" });
      setHighlighted(historyEntryId);
    }
    clearHistoryEntry();
  }, [historyEntryId, loading, searching, shown, clearHistoryEntry]);

  useEffect(() => {
    if (highlighted === null) return;
    const timer = setTimeout(() => setHighlighted(null), HIGHLIGHT_MS);
    return () => clearTimeout(timer);
  }, [highlighted]);

  return { month, shown, searching, highlighted };
}
