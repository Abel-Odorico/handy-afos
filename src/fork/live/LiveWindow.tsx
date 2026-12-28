// The small window with the text of the recording under way. Its size is set in
// Rust (src-tauri/src/fork/live/window.rs).
import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import {
  ArrowDown,
  Check,
  Copy,
  Eye,
  EyeOff,
  Minus,
  Square,
  X,
} from "lucide-react";
import { commands, type LiveState } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { useElapsed } from "../calls/useCallState";
import { useScreenPrivacy } from "../overlay/useScreenPrivacy";
import { formatClock, formatDuration } from "../shared/format";

/** Within this many pixels of the end, the text keeps scrolling by itself. */
const NEAR_END = 24;
/** Only worth saying when the text is this far behind the recording. */
const BEHIND_MS = 90_000;

function useLiveState(): LiveState | null {
  const [state, setState] = useState<LiveState | null>(null);
  useEffect(() => {
    let updated = false;
    const unlisten = listen<LiveState>("fork-live-state", (e) => {
      updated = true;
      setState(e.payload);
    });
    // Listen first: an event during the read is newer than its answer.
    unlisten
      .then(() => commands.forkLiveState())
      .then((s) => {
        if (!updated) setState(s);
      });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);
  return state;
}

export const LiveWindow: React.FC = () => {
  const { t } = useTranslation();
  const state = useLiveState();
  const privacy = useScreenPrivacy();
  const recording = state?.phase === "recording";
  const elapsed = useElapsed(recording ? state.started_at : null);
  const [copied, setCopied] = useState(false);
  const [following, setFollowing] = useState(true);
  const textRef = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const el = textRef.current;
    if (el && following) el.scrollTop = el.scrollHeight;
  }, [state, following]);

  // Each recording starts out following its end.
  useEffect(() => setFollowing(true), [state?.started_at]);

  if (!state) return null;
  const { phase, lines, preview, own_preview: ownPreview } = state;
  const empty = lines.length === 0 && !preview && !ownPreview;
  // Alone in the recording, or with people around one computer, there is
  // nobody to tell the user from.
  const twoSides = !!preview || lines.some((line) => !line.own);
  const you = t("fork.live.you");
  const behind = state.recorded_ms - state.done_ms;

  const copy = async () => {
    if ((await commands.forkLiveCopy()).status !== "ok") return;
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  // Out of the way while there's more to come: the menu bar brings it back.
  const inProgress = recording || phase === "finishing";
  const closeLabel = t(inProgress ? "fork.live.minimize" : "fork.live.close");

  const privacyLabel = t(
    privacy.hidden ? "fork.screenPrivacy.hidden" : "fork.screenPrivacy.shown",
  );

  const emptyText = () => {
    if (!state.enabled) return t("fork.live.off");
    if (phase === "recording") return t("fork.live.waiting");
    if (phase === "finishing") return t("fork.live.finishing");
    return t("fork.live.nothing");
  };

  return (
    <div className="h-full flex flex-col rounded-xl border border-line bg-background text-ink select-none overflow-hidden">
      <header
        data-tauri-drag-region
        className="flex items-center gap-2 px-3 h-11 shrink-0 border-b border-line cursor-grab"
      >
        {recording && (
          <span className="pointer-events-none w-2.5 h-2.5 rounded-full bg-error animate-pulse shrink-0" />
        )}
        <p
          role="status"
          className="pointer-events-none flex-1 min-w-0 truncate text-sm font-semibold"
        >
          {t(`fork.live.phase.${phase}`)}
        </p>
        {recording && (
          <>
            <span className="pointer-events-none text-sm tabular-nums text-ink-2">
              {formatClock(elapsed)}
            </span>
            <Button
              size="sm"
              className="flex items-center gap-1.5"
              onClick={() => commands.forkLiveStop()}
            >
              <Square size={11} fill="currentColor" aria-hidden />
              {t("fork.live.stop")}
            </Button>
          </>
        )}
        {privacy.supported && privacy.hidden !== null && (
          <button
            onClick={() => privacy.change(!privacy.hidden)}
            aria-label={privacyLabel}
            title={privacyLabel}
            className={`p-1 rounded hover:bg-line cursor-pointer ${
              privacy.hidden ? "text-ink-3 hover:text-ink" : "text-error"
            }`}
          >
            {privacy.hidden ? <EyeOff size={16} /> : <Eye size={16} />}
          </button>
        )}
        <button
          onClick={() => commands.forkLiveShow(false)}
          aria-label={closeLabel}
          title={closeLabel}
          className="p-1 rounded text-ink-3 hover:text-ink hover:bg-line cursor-pointer"
        >
          {inProgress ? <Minus size={16} /> : <X size={16} />}
        </button>
      </header>

      <div className="relative flex-1 min-h-0">
        <div
          ref={textRef}
          onScroll={(e) => {
            const el = e.currentTarget;
            setFollowing(
              el.scrollHeight - el.scrollTop - el.clientHeight <= NEAR_END,
            );
          }}
          className="h-full overflow-y-auto px-4 py-3 space-y-3 text-[15px] leading-relaxed"
        >
          {empty && <p className="text-sm text-ink-3">{emptyText()}</p>}
          {lines.map((line) => (
            <p
              key={`${line.own}-${line.start_ms}`}
              className="select-text cursor-text"
            >
              <span className="block text-xs tabular-nums text-ink-3 select-none">
                {formatClock(line.start_ms)}
                {line.own && twoSides && ` · ${you}`}
              </span>
              {line.text}
            </p>
          ))}
          {preview && <p className="text-ink-3 italic">{preview}</p>}
          {ownPreview && (
            <p className="text-ink-3 italic">
              {twoSides && `${you}: `}
              {ownPreview}
            </p>
          )}
        </div>
        {!following && (
          <button
            onClick={() => setFollowing(true)}
            className="absolute bottom-3 left-1/2 -translate-x-1/2 flex items-center gap-1 rounded-full border border-line bg-background px-3 py-1 text-xs shadow cursor-pointer hover:bg-line"
          >
            <ArrowDown size={12} aria-hidden />
            {t("fork.live.toEnd")}
          </button>
        )}
      </div>

      <footer className="flex items-center gap-2 px-3 h-11 shrink-0 border-t border-line">
        <p className="flex-1 min-w-0 truncate text-xs text-ink-3">
          {phase === "finishing" && !empty
            ? t("fork.live.left", { time: formatDuration(Math.max(0, behind)) })
            : recording && !empty && behind > BEHIND_MS
              ? t("fork.live.behind", { time: formatDuration(behind) })
              : ""}
        </p>
        {!empty && (
          <Button
            size="sm"
            variant="secondary"
            className="flex items-center gap-1.5"
            onClick={copy}
          >
            {copied ? <Check size={12} /> : <Copy size={12} />}
            {t(copied ? "fork.live.copied" : "fork.live.copy")}
          </Button>
        )}
        {phase === "done" && state.entry_id !== null && (
          <Button size="sm" onClick={() => commands.forkLiveOpenEntry()}>
            {t("fork.live.open")}
          </Button>
        )}
      </footer>
    </div>
  );
};
