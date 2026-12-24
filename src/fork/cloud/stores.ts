// Where each task runs and which accounts are connected, shared by the tab,
// its warning in the sidebar and the badges on other screens.
import { useEffect } from "react";
import { create } from "zustand";
import { commands, type Connections, type Place } from "@/bindings";
import { useSettingsStore } from "@/stores/settingsStore";
import { refreshAi, useAiStatus } from "../insights/stores";

interface CloudStore {
  places: Place[] | null;
  connections: Connections | null;
  load: () => Promise<void>;
}

const useCloudStore = create<CloudStore>((set) => ({
  places: null,
  connections: null,
  load: async () => {
    const [places, connections] = await Promise.all([
      commands.forkPlaces(),
      commands.forkConnections(),
    ]);
    set({ connections });
    if (places.status === "ok") set({ places: places.data });
  },
}));

/** Kept fresh as settings change, here or on any other screen. */
export function useCloud() {
  const settings = useSettingsStore((s) => s.settings);
  const status = useAiStatus();
  useEffect(() => {
    useCloudStore.getState().load();
  }, [settings, status]);
  return useCloudStore();
}

/** After an account or a provider changed in the backend. */
export async function refreshAll() {
  await useSettingsStore.getState().refreshSettings();
  await refreshAi();
}

/** Problems that stop a task; a consent not given yet is a choice. */
export const isBlocked = (place: Place) =>
  place.problem !== null && place.problem !== "needs_consent";
