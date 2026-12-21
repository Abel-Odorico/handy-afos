import { useCallback, useEffect, useState } from "react";
import { commands, events, type DashboardEvent } from "@/bindings";

/**
 * The fork's log of transcriptions made at or after `since` (Unix seconds),
 * oldest first, kept fresh as Handy's history changes.
 */
export function useForkEvents(since: number | null = null) {
  const [data, setData] = useState<DashboardEvent[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    const result = await commands.getDashboardEvents(since);
    if (result.status === "ok") {
      setData(result.data);
      setError(null);
    } else {
      setError(result.error);
    }
  }, [since]);

  useEffect(() => {
    reload();
    // The log is written from the same history events; give it a moment.
    let timer: ReturnType<typeof setTimeout> | undefined;
    const unlisten = events.historyUpdatePayload.listen(() => {
      clearTimeout(timer);
      timer = setTimeout(reload, 300);
    });
    return () => {
      clearTimeout(timer);
      unlisten.then((fn) => fn());
    };
  }, [reload]);

  return { data, error, reload };
}
