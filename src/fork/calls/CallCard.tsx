// The card in the corner of the screen. Its heights are set in Rust
// (`card_height` in src-tauri/src/fork/calls/mod.rs).
import React from "react";
import { useTranslation } from "react-i18next";
import { Minus, Phone, X } from "lucide-react";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { formatClock } from "../shared/format";
import { VoiceLine } from "./VoiceLine";
import { useCallState, useElapsed, useStartCall } from "./useCallState";

export const CallCard: React.FC = () => {
  const { t } = useTranslation();
  const state = useCallState();
  const start = useStartCall();
  const elapsed = useElapsed(state?.started_at ?? null);
  if (!state || state.phase === "idle") return null;
  const app = state.app;
  const failure =
    state.error === "too_short"
      ? t("fork.calls.tooShort")
      : state.error !== "no_speech"
        ? state.error
        : t(
            state.voice_lost
              ? "fork.calls.voiceLost"
              : "fork.calls.noSpeechHint",
          );
  const accept = () =>
    state.example ? commands.forkCallDismiss() : start(app?.name);

  const close = (
    <button
      onClick={() => commands.forkCallDismiss()}
      aria-label={t("fork.calls.close")}
      title={t("fork.calls.close")}
      className="p-1 rounded text-ink-3 hover:text-ink hover:bg-line cursor-pointer"
    >
      <X size={14} />
    </button>
  );
  const minimize = state.can_minimize && (
    <button
      onClick={() =>
        state.example ? commands.forkCallDismiss() : commands.forkCallMinimize()
      }
      aria-label={t("fork.calls.minimize")}
      title={t("fork.calls.minimize")}
      className="p-1 rounded text-ink-3 hover:text-ink hover:bg-line cursor-pointer"
    >
      <Minus size={14} />
    </button>
  );

  return (
    <div
      role="status"
      className={`h-full flex flex-col justify-center gap-2 px-4 rounded-xl border bg-background text-ink select-none ${
        state.phase === "offer"
          ? "border-2 border-logo-primary animate-rise"
          : "border-line"
      }`}
    >
      {state.phase === "offer" && (
        <>
          <div className="flex items-start gap-3">
            <span className="flex items-center justify-center w-9 h-9 rounded-full bg-logo-primary/20 shrink-0">
              <Phone size={18} />
            </span>
            <div className="flex-1 min-w-0">
              <p className="text-sm font-semibold">
                {t("fork.calls.offerTitle")}
              </p>
              <p className="text-sm text-ink-2">
                {state.example
                  ? t("fork.calls.exampleText")
                  : t("fork.calls.offerText", { app: app?.name })}
              </p>
            </div>
            <div className="flex shrink-0 -mr-2">
              {minimize}
              {close}
            </div>
          </div>
          <p className="text-xs text-ink-3">
            {t("fork.calls.consent")} {t("fork.calls.micNote")}
          </p>
          <div className="flex gap-2">
            <Button size="sm" onClick={accept}>
              {t("fork.calls.accept")}
            </Button>
            <Button
              size="sm"
              variant="secondary"
              onClick={() => commands.forkCallDismiss()}
            >
              {t("fork.calls.decline")}
            </Button>
          </div>
          {app && (
            <button
              onClick={() => commands.forkCallSetIgnored(app.id, true)}
              className="self-start text-xs text-ink-3 underline hover:text-ink cursor-pointer"
            >
              {t("fork.calls.neverFor", { app: app.name })}
            </button>
          )}
        </>
      )}

      {state.phase === "recording" && (
        <>
          <div className="flex items-center gap-3">
            <span className="w-2.5 h-2.5 rounded-full bg-error animate-pulse shrink-0" />
            <p className="flex-1 min-w-0 truncate text-sm font-medium">
              {app
                ? t("fork.calls.recordingIn", { app: app.name })
                : t("fork.calls.recording")}
            </p>
            <span className="text-sm tabular-nums text-ink-2">
              {formatClock(elapsed)}
            </span>
            {minimize}
          </div>
          <div className="flex gap-2">
            <Button
              size="sm"
              variant="secondary"
              onClick={() => commands.forkLiveShow(true)}
            >
              {t("fork.live.see")}
            </Button>
            <Button size="sm" onClick={() => commands.forkCallStop()}>
              {t("fork.calls.stop")}
            </Button>
          </div>
          {state.voice && <VoiceLine voice={state.voice} />}
        </>
      )}

      {state.phase === "processing" && (
        <div className="flex items-center gap-3">
          <p className="flex-1 text-sm font-medium">
            {t("fork.calls.processing")}
          </p>
          {close}
        </div>
      )}

      {(state.phase === "done" || state.phase === "failed") && (
        <>
          <div className="flex items-start gap-2">
            <div className="flex-1 min-w-0">
              <p className="text-sm font-semibold">
                {t(
                  state.phase === "done"
                    ? "fork.calls.done"
                    : state.error === "no_speech"
                      ? state.voice_lost
                        ? "fork.calls.voiceLostTitle"
                        : "fork.calls.noSpeech"
                      : "fork.calls.failed",
                )}
              </p>
              <p className="text-xs text-ink-3 line-clamp-3">
                {state.phase === "failed"
                  ? failure
                  : t(
                      state.voice_lost
                        ? "fork.calls.voiceLost"
                        : state.mic_only
                          ? "fork.calls.micOnly"
                          : state.separated
                            ? "fork.calls.doneHint"
                            : "fork.calls.doneTextOnly",
                    )}
              </p>
            </div>
            {close}
          </div>
          {state.entry_id !== null && (
            <Button
              size="sm"
              className="self-start"
              onClick={() => commands.forkCallOpen()}
            >
              {t("fork.calls.open")}
            </Button>
          )}
        </>
      )}
    </div>
  );
};
