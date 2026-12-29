import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { commands } from "@/bindings";
import { useOsType } from "@/hooks/useOsType";

/** Whether the floating windows stay out of screen sharing; `null` until known. */
export function useScreenPrivacy() {
  const osType = useOsType();
  const [hidden, setHidden] = useState<boolean | null>(null);

  useEffect(() => {
    let updated = false;
    const unlisten = listen<boolean>("fork-screen-privacy", (e) => {
      updated = true;
      setHidden(e.payload);
    });
    // Listen first: an event during the read is newer than its answer.
    unlisten
      .then(() => commands.forkScreenPrivacy())
      .then((h) => {
        if (!updated) setHidden(h);
      });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  return {
    /** Linux has no way to keep a window out. */
    supported: osType === "macos" || osType === "windows",
    hidden,
    change: (next: boolean) => commands.forkSetScreenPrivacy(next),
  };
}
