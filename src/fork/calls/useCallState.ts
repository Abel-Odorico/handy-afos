import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { commands, type CallState } from "@/bindings";

/** What the call detector is doing, kept fresh. `null` until first read. */
export function useCallState(): CallState | null {
  const [state, setState] = useState<CallState | null>(null);
  useEffect(() => {
    let updated = false;
    const unlisten = listen<CallState>("fork-call-state", (e) => {
      updated = true;
      setState(e.payload);
    });
    // Listen first: an event during the read is newer than its answer.
    unlisten
      .then(() => commands.forkCallState())
      .then((s) => {
        if (!updated) setState(s);
      });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);
  return state;
}

/** Starts recording, naming the entry in the app's language. */
export function useStartCall() {
  const { t } = useTranslation();
  return (app: string | undefined) =>
    commands.forkCallStart(
      app ? t("fork.calls.entryTitleIn", { app }) : t("fork.calls.entryTitle"),
    );
}

/** Milliseconds since `startedAt`, ticking every second. */
export function useElapsed(startedAt: number | null): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (startedAt === null) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [startedAt]);
  return startedAt === null ? 0 : Math.max(0, now - startedAt);
}
