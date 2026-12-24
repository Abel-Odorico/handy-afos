import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { Check, Lightbulb, Play, X } from "lucide-react";
import type {
  OwnerSuggestion,
  VoiceSuggestion,
  WordSuggestion,
} from "@/bindings";
import "./i18n";
import { formatClock } from "../shared/format";
import { openTranscription } from "../shared/navigation";
import {
  acceptOwner,
  acceptVoice,
  acceptWord,
  refuse,
  undoRefusal,
  useSuggestionStatus,
  useSuggestions,
} from "./store";

interface RowProps {
  what: string;
  why: string;
  /** What it's about: the conversation or the task. */
  about?: string;
  /** Where it was said, to hear it. */
  at?: { entryId: number; ms: number } | null;
  onListen?: (ms: number) => void;
  onAccept: () => Promise<void>;
  onRefuse: () => Promise<void>;
}

const Row: React.FC<RowProps> = ({
  what,
  why,
  about,
  at,
  onListen,
  onAccept,
  onRefuse,
}) => {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  const run = (action: () => Promise<void>) => async () => {
    setBusy(true);
    try {
      await action();
    } finally {
      setBusy(false);
    }
  };
  const button =
    "p-1.5 rounded-md cursor-pointer hover:bg-line disabled:opacity-50 shrink-0";
  return (
    <div className="flex items-start gap-2 text-sm">
      <Lightbulb size={14} className="mt-1 shrink-0 text-logo-primary" />
      <div className="flex-1 min-w-0">
        <p className="font-medium break-words">{what}</p>
        {about && <p className="text-xs text-ink-2 break-words">{about}</p>}
        <p className="text-xs text-ink-3 break-words select-text">
          {why}
          {at && (
            <>
              {" "}
              <button
                onClick={() =>
                  onListen
                    ? onListen(at.ms)
                    : openTranscription(at.entryId, at.ms)
                }
                className="inline-flex items-center gap-1 underline cursor-pointer hover:text-text"
              >
                <Play size={10} />
                {t("fork.suggest.listen", { time: formatClock(at.ms) })}
              </button>
            </>
          )}
        </p>
      </div>
      <button
        className={`${button} text-logo-primary`}
        disabled={busy}
        onClick={run(onAccept)}
        title={t("fork.suggest.accept")}
        aria-label={t("fork.suggest.acceptItem", { what })}
      >
        <Check size={16} />
      </button>
      <button
        className={`${button} text-ink-3`}
        disabled={busy}
        onClick={run(onRefuse)}
        title={t("fork.suggest.refuse")}
        aria-label={t("fork.suggest.refuseItem", { what })}
      >
        <X size={16} />
      </button>
    </div>
  );
};

const placeOf = (entryId: number, ms: number | null) =>
  ms === null ? null : { entryId, ms };

export const VoiceRow: React.FC<{
  suggestion: VoiceSuggestion;
  /** The conversation, where it isn't already on screen. */
  about?: string;
  onListen?: (ms: number) => void;
}> = ({ suggestion: s, about, onListen }) => {
  const { t } = useTranslation();
  const what = about
    ? t("fork.suggest.isIt", { n: s.speaker + 1, name: s.name })
    : t("fork.suggest.isItShort", { name: s.name });
  return (
    <Row
      what={what}
      about={about}
      why={t(`fork.suggest.reason.${s.reason}`, {
        name: s.name,
        quote: s.quote,
      })}
      at={placeOf(s.entry_id, s.start_ms)}
      onListen={onListen}
      onAccept={() => acceptVoice(s)}
      onRefuse={() => refuse(s.entry_id, s.key, what)}
    />
  );
};

export const OwnerRow: React.FC<{
  suggestion: OwnerSuggestion;
  /** The task, where it isn't already on screen. */
  about?: string;
}> = ({ suggestion: s, about }) => {
  const { t } = useTranslation();
  const what = t("fork.suggest.assign", { name: s.owner });
  return (
    <Row
      what={what}
      about={about}
      why={t(`fork.suggest.reason.${s.reason}`, {
        name: s.owner,
        quote: s.quote,
      })}
      at={placeOf(s.task.entry_id, s.start_ms)}
      onAccept={() => acceptOwner(s)}
      onRefuse={() => refuse(s.task.entry_id, s.key, what)}
    />
  );
};

const wordText = (t: TFunction, s: WordSuggestion) =>
  t(s.remove ? "fork.suggest.remove" : "fork.suggest.add", { word: s.word });

export const WordRow: React.FC<{ suggestion: WordSuggestion }> = ({
  suggestion: s,
}) => {
  const { t } = useTranslation();
  const what = wordText(t, s);
  return (
    <Row
      what={what}
      why={t(`fork.suggest.reason.${s.reason}`, {
        others: s.others.join(", "),
        count: s.times,
      })}
      onAccept={() => acceptWord(s)}
      onRefuse={() => refuse(0, s.key, what)}
    />
  );
};

/** What was just refused, with a way back, and what went wrong. */
export const SuggestionStatus: React.FC<{ className?: string }> = ({
  className = "",
}) => {
  const { t } = useTranslation();
  const { refused, error } = useSuggestionStatus();
  if (!refused && !error) return null;
  return (
    <p
      role="status"
      className={`text-xs text-ink-2 flex items-center gap-2 ${className}`}
    >
      {error ? (
        <span className="text-error break-words">{error}</span>
      ) : (
        <>
          <span className="truncate">
            {t("fork.suggest.refused", { what: refused?.what })}
          </span>
          <button className="underline cursor-pointer" onClick={undoRefusal}>
            {t("fork.suggest.undo")}
          </button>
        </>
      )}
    </p>
  );
};

/** Below the custom words, in Advanced. */
export const WordSuggestions: React.FC = () => {
  const { words } = useSuggestions();
  if (words.length === 0) return null;
  return (
    <div className="px-4 py-3 space-y-3">
      {words.map((s) => (
        <WordRow key={s.key} suggestion={s} />
      ))}
      <SuggestionStatus />
    </div>
  );
};
