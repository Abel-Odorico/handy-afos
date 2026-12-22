import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import "../i18n";
import { formatClock } from "../shared/format";
import { VoiceLine } from "./VoiceLine";
import { useCallState, useElapsed, useStartCall } from "./useCallState";

/** Call detection in the Participants tab: on or off, and by hand. */
export const CallsPanel: React.FC = () => {
  const { t, i18n } = useTranslation();
  const state = useCallState();
  const start = useStartCall();
  const elapsed = useElapsed(state?.started_at ?? null);
  const [error, setError] = useState<string | null>(null);
  if (!state) return null;

  const run = async (
    action: Promise<{ status: "ok" } | { status: "error"; error: string }>,
  ) => {
    const result = await action;
    setError(result.status === "error" ? result.error : null);
  };
  const recording = state.phase === "recording";
  const app = state.app?.name;

  return (
    <SettingsGroup
      title={t("fork.calls.title")}
      description={t("fork.calls.hint")}
    >
      {!state.supported ? (
        <p className="px-4 py-3 text-sm text-ink-3">
          {t("fork.calls.unavailable")}
        </p>
      ) : (
        <>
          <ToggleSwitch
            checked={state.enabled}
            onChange={(on) => run(commands.forkCallSetEnabled(on))}
            label={t("fork.calls.ask")}
            description={t("fork.calls.askHint")}
            grouped
          />
          {state.enabled && (
            <ToggleSwitch
              checked={state.sound}
              onChange={(on) => run(commands.forkCallSetSound(on))}
              label={t("fork.calls.sound")}
              description={t("fork.calls.soundHint")}
              grouped
            />
          )}
          <div className="px-4 py-3 flex items-center gap-3">
            <p className="flex-1 text-sm">{t("fork.calls.exampleHint")}</p>
            <Button
              size="sm"
              variant="secondary"
              disabled={!["idle", "done", "failed"].includes(state.phase)}
              onClick={() => commands.forkCallExample()}
            >
              {t("fork.calls.example")}
            </Button>
          </div>
          <div className="px-4 py-3 space-y-2">
            <div className="flex items-center gap-3">
              <p className="flex-1 text-sm">
                {recording
                  ? `${
                      app
                        ? t("fork.calls.recordingIn", { app })
                        : t("fork.calls.recording")
                    } · ${formatClock(elapsed)}`
                  : state.phase === "processing"
                    ? t("fork.calls.processing")
                    : state.current
                      ? t("fork.calls.inCall", { app: state.current.name })
                      : t("fork.calls.noCall")}
              </p>
              {recording ? (
                <Button size="sm" onClick={() => commands.forkCallStop()}>
                  {t("fork.calls.stop")}
                </Button>
              ) : (
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => run(start(state.current?.name))}
                >
                  {t(state.current ? "fork.calls.accept" : "fork.calls.manual")}
                </Button>
              )}
            </div>
            {recording && state.voice && <VoiceLine voice={state.voice} />}
            <p className="text-xs text-ink-3">
              {t("fork.calls.consent")} {t("fork.calls.micNote")}
            </p>
            {error && <p className="text-xs text-error">{error}</p>}
          </div>
          {state.notices.length > 0 && (
            <div className="px-4 py-3 space-y-1">
              <p className="text-sm">{t("fork.calls.latest")}</p>
              <ul className="text-xs text-ink-3 space-y-0.5">
                {state.notices.map((n) => (
                  <li key={`${n.at}-${n.app}`} className="flex gap-2">
                    <span className="tabular-nums shrink-0">
                      {new Date(n.at).toLocaleString(i18n.language, {
                        day: "2-digit",
                        month: "2-digit",
                        hour: "2-digit",
                        minute: "2-digit",
                      })}
                    </span>
                    <span className="min-w-0 truncate text-ink-2">{n.app}</span>
                    <span className="flex-1 min-w-0">
                      {t(`fork.calls.outcome.${n.outcome}`)}
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          )}
          {state.ignored.length > 0 && (
            <div className="px-4 py-3 flex flex-wrap items-center gap-2 text-sm">
              {t("fork.calls.ignored")}
              {state.ignored.map((a) => (
                <button
                  key={a.id}
                  onClick={() => run(commands.forkCallSetIgnored(a.id, false))}
                  title={t("fork.calls.askAgain", { app: a.name })}
                  aria-label={t("fork.calls.askAgain", { app: a.name })}
                  className="px-2 py-0.5 rounded-md border border-line text-xs hover:bg-line cursor-pointer"
                >
                  {a.name} ×
                </button>
              ))}
            </div>
          )}
        </>
      )}
    </SettingsGroup>
  );
};
