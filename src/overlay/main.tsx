import { invoke } from "@tauri-apps/api/core";
import React from "react";
import ReactDOM from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import RecordingOverlay from "./RecordingOverlay";
import {
  applyTheme,
  getStoredTheme,
  syncThemeFromSettings,
} from "@/lib/utils/theme";
import type { Theme } from "@/bindings";
import "@/i18n";

// A separate webview from the settings window, so the overlay has to set
// `data-theme` on its own document: last-known theme before render (shared
// localStorage) to avoid a flash, reconcile with the persisted setting in case
// the overlay booted first, then follow live changes.
applyTheme(getStoredTheme());
syncThemeFromSettings();
listen<Theme>("theme-changed", (event) => applyTheme(event.payload));

// The overlay floats over other apps, so a stray right-click must not open the
// webview's default menu (Reload, Save as, Print, ...). Kept in dev for Inspect.
if (import.meta.env.PROD) {
  window.addEventListener("contextmenu", (e) => e.preventDefault());
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <RecordingOverlay />
  </React.StrictMode>,
);

// TEMPTEST
{
  let frames = 0;
  const tick = () => {
    frames++;
    requestAnimationFrame(tick);
  };
  tick();
  setInterval(() => {
    const bars = [...document.querySelectorAll<HTMLElement>(".swave i")]
      .map((e) => Math.round(e.getBoundingClientRect().height))
      .join(",");
    const anims = document
      .getAnimations()
      .map(
        (a) =>
          `${(a as CSSAnimation).animationName ?? "tr"}:${a.playState}:${Math.round(Number(a.currentTime))}`,
      )
      .slice(0, 3)
      .join(" ");
    const spin = document.querySelector(".sspinner");
    const text = `${document.visibilityState} frames=${frames} class=${document.querySelector(".swave")?.className ?? "-"} bars=${bars} spin=${spin ? getComputedStyle(spin).transform : "-"} anims=${anims} reduced=${matchMedia("(prefers-reduced-motion: reduce)").matches}`;
    frames = 0;
    void invoke("fork_tmp_probe", { text });
  }, 500);
  void listen("tmp-drag", async () => {
    await invoke("fork_overlay_drag_start");
    for (let i = 0; i < 60; i++) {
      await invoke("fork_overlay_drag_move");
      await new Promise((r) => setTimeout(r, 16));
    }
    await invoke("fork_overlay_drag_end");
  });
}
