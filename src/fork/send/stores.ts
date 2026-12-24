// The Slack channels and agents connected on this computer.
import { useEffect } from "react";
import type { TFunction } from "i18next";
import { create } from "zustand";
import { commands, type Destination } from "@/bindings";

interface DestinationStore {
  destinations: Destination[] | null;
  error: string | null;
  load: () => Promise<void>;
}

const useStore = create<DestinationStore>((set) => ({
  destinations: null,
  error: null,
  load: async () => {
    const r = await commands.forkDestinations();
    set(
      r.status === "ok"
        ? { destinations: r.data, error: null }
        : { error: r.error },
    );
  },
}));

export const refreshDestinations = () => useStore.getState().load();

export function useDestinations() {
  useEffect(() => {
    refreshDestinations();
  }, []);
  return useStore();
}

const ERRORS = [
  "bad_url",
  "bad_slack_url",
  "no_name",
  "no_text",
  "gone",
  "archived",
  "prohibited",
  "too_long",
  "too_many",
  "offline",
  "unsure",
];

/** A code from src-tauri/src/fork/send.rs in words. */
export const sendError = (t: TFunction, error: string, name: string) =>
  t(`fork.send.error.${ERRORS.includes(error) ? error : "other"}`, {
    name,
    error,
  });
