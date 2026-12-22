import React from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import "./stopButton.css";

/**
 * Ends the recording and transcribes it. It takes the place of the recording
 * dot, and its look: gray until the microphone is ready, then pulsing. It is at
 * the other end from the X, which throws the recording away.
 */
export const StopButton: React.FC<{ ready: boolean }> = ({ ready }) => {
  const { t } = useTranslation();
  const label = t("fork.overlayStop");
  return (
    <button
      type="button"
      className={`fork-stop ${ready ? "ready" : ""}`}
      aria-label={label}
      title={label}
      onClick={() => commands.forkOverlayStop()}
    >
      <i />
    </button>
  );
};
