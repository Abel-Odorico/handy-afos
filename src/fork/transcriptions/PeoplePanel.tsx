import React, { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type DashboardEvent, type SpeakerResult } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import {
  formatClock,
  formatDuration,
  speakerColor,
  voiceStats,
} from "../shared/format";
import { openParticipants } from "../shared/navigation";
import { refreshPeople, summarize, usePeople } from "../shared/usePeople";
import { SeparationProgress } from "../participants/SeparationProgress";
import { SuggestionStatus, VoiceRow } from "../suggest/Suggestion";
import { useAccepted, useSuggestions } from "../suggest/store";
import { LOST_TEXT, useSeparations } from "../participants/separations";

const VOICE_CHOICES = [0, 2, 3, 4, 5, 6, 7, 8]; // 0 = as many as there are
/** Other conversations listed for each person. */
const OTHERS_SHOWN = 3;

interface PeoplePanelProps {
  event: DashboardEvent;
  title: string;
  speakers: SpeakerResult | null;
  nameOf: (speaker: number) => string;
  titleById: (entryId: number) => string;
  /** Read the names again after one changed. */
  onRenamed: () => Promise<void>;
  /** Show only what this voice said. */
  onRead: (speaker: number) => void;
  onSeek: (ms: number) => void;
  onOpen: (entryId: number) => void;
}

/** Who is in a transcription: separate the voices, name them, see their part. */
export const PeoplePanel: React.FC<PeoplePanelProps> = ({
  event,
  title,
  speakers,
  nameOf,
  titleById,
  onRenamed,
  onRead,
  onSeek,
  onOpen,
}) => {
  const { t, i18n } = useTranslation();
  const { progress, cancelling, queue, errors, separate, cancel } =
    useSeparations();
  const [maxVoices, setMaxVoices] = useState(0);
  const [available, setAvailable] = useState<boolean | null>(null);
  const [hasRecording, setHasRecording] = useState<boolean | null>(null);
  const overview = usePeople();
  const people = useMemo(() => summarize(overview), [overview]);
  const suggestions = useSuggestions();
  useAccepted(onRenamed);
  const id = event.entry_id;

  useEffect(() => {
    commands.forkSpeakersAvailable().then(setAvailable);
  }, []);
  useEffect(() => {
    if (!event.file_name) return setHasRecording(false);
    commands
      .forkRecordingPath(event.file_name)
      .then((path) => setHasRecording(path !== null));
  }, [event.file_name]);

  const underWay = progress?.entry_id === id;
  const waiting = !underWay && queue.some((r) => r.entryId === id);
  const canSeparate = available === true && hasRecording === true;
  const error = errors[id];

  const { stats, spokenMs } = useMemo(() => voiceStats(speakers), [speakers]);
  const percent = (ms: number) =>
    new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 0 }).format(
      (ms / spokenMs) * 100,
    );

  const rename = async (speaker: number, name: string) => {
    await commands.forkRenameSpeaker(id, speaker, name);
    await onRenamed();
    refreshPeople();
  };

  const separation = (
    <div className="space-y-3">
      {underWay && progress && (
        <SeparationProgress
          title={title}
          progress={progress}
          waiting={queue.filter((r) => r.entryId !== id).length}
          cancelling={cancelling}
          onCancel={() => cancel(id)}
        />
      )}
      {waiting && (
        <div className="flex items-center gap-3 text-sm">
          <span role="status">{t("fork.transcriptions.people.queued")}</span>
          <Button size="sm" variant="secondary" onClick={() => cancel(id)}>
            {t("fork.participants.leaveQueue")}
          </Button>
        </div>
      )}
      {!underWay && !waiting && canSeparate && (
        <div className="flex flex-wrap items-center gap-3">
          <label className="flex items-center gap-2 text-sm">
            {t("fork.participants.howMany")}
            <select
              value={maxVoices}
              onChange={(e) => setMaxVoices(Number(e.target.value))}
              className="bg-background border border-line rounded-md px-2 py-1"
            >
              {VOICE_CHOICES.map((n) => (
                <option key={n} value={n}>
                  {n === 0 ? t("fork.participants.auto") : n}
                </option>
              ))}
            </select>
          </label>
          <Button
            variant={speakers ? "secondary" : "primary"}
            size={speakers ? "sm" : "md"}
            onClick={() => separate(id, maxVoices)}
          >
            {speakers
              ? t("fork.participants.redo")
              : t("fork.transcriptions.people.separate")}
          </Button>
        </div>
      )}
      {available === false && (
        <p className="text-sm text-warning">
          {t("fork.participants.unavailable")}
        </p>
      )}
      {hasRecording === false && (
        <p className="text-sm text-ink-2">
          {t("fork.transcriptions.people.noRecording")}
        </p>
      )}
      {error && (
        <p className="text-sm text-error break-words">
          {error === LOST_TEXT ? t("fork.participants.lostText") : error}
        </p>
      )}
    </div>
  );

  if (!speakers) {
    return (
      <div className="space-y-4">
        <p className="text-base">{t("fork.transcriptions.people.intro")}</p>
        {separation}
      </div>
    );
  }

  return (
    <div className="space-y-5">
      {/* While it's being separated again, that comes first. */}
      {(underWay || waiting) && separation}

      <div>
        <div className="relative h-6 rounded-md overflow-hidden bg-line">
          {speakers.segments.map((s) => (
            <button
              key={s.start_ms}
              onClick={() => onSeek(s.start_ms)}
              title={`${nameOf(s.speaker)} · ${formatClock(s.start_ms)}`}
              aria-label={`${nameOf(s.speaker)} · ${formatClock(s.start_ms)}`}
              tabIndex={-1}
              className="absolute inset-y-0 cursor-pointer"
              style={{
                left: `${(s.start_ms / speakers.duration_ms) * 100}%`,
                width: `${((s.end_ms - s.start_ms) / speakers.duration_ms) * 100}%`,
                background: speakerColor(s.speaker),
              }}
            />
          ))}
        </div>
        <div className="flex justify-between text-xs text-ink-3 mt-1 tabular-nums">
          <span>{formatClock(0)}</span>
          <span>{formatClock(speakers.duration_ms)}</span>
        </div>
      </div>

      <p className="text-sm text-ink-2">
        {t("fork.transcriptions.people.nameHint")}
      </p>

      <ul className="space-y-3">
        {stats.map((s) => {
          const given = speakers.names.find((n) => n.speaker === s.speaker);
          const suggestion = suggestions.voices.find(
            (v) => v.entry_id === id && v.speaker === s.speaker,
          );
          const others = (
            people.find((p) => p.name === given?.name)?.appearances ?? []
          )
            .filter((a) => a.entry_id !== id)
            .sort((a, b) => b.timestamp - a.timestamp);
          return (
            <li
              key={s.speaker}
              className="border border-line rounded-lg p-4 space-y-3"
            >
              <div className="flex flex-wrap items-center gap-3">
                <span
                  className="w-4 h-4 rounded-full shrink-0"
                  style={{ background: speakerColor(s.speaker) }}
                />
                <Input
                  key={given?.name ?? ""}
                  list="fork-reader-people"
                  defaultValue={given?.name ?? ""}
                  placeholder={t("fork.transcriptions.people.whoIs", {
                    name: nameOf(s.speaker),
                  })}
                  onBlur={(e) => {
                    const name = e.target.value.trim();
                    if (name !== (given?.name ?? "")) rename(s.speaker, name);
                  }}
                  onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
                  aria-label={t("fork.participants.rename", {
                    n: s.speaker + 1,
                  })}
                  className="flex-1 min-w-40"
                />
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => onRead(s.speaker)}
                >
                  {t("fork.transcriptions.people.read")}
                </Button>
              </div>
              {suggestion && (
                <VoiceRow suggestion={suggestion} onListen={onSeek} />
              )}
              {given?.recognized && (
                <div className="flex items-center gap-2 text-sm">
                  <span className="text-ink-2">
                    {t("fork.transcriptions.people.recognized")}
                  </span>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => rename(s.speaker, given.name)}
                  >
                    {t("fork.participants.confirm")}
                  </Button>
                </div>
              )}
              <div className="h-2 rounded-full bg-line overflow-hidden">
                <div
                  className="h-full rounded-full"
                  style={{
                    width: `${(s.ms / spokenMs) * 100}%`,
                    background: speakerColor(s.speaker),
                  }}
                />
              </div>
              <p className="text-sm text-ink-2">
                <strong className="font-semibold text-text">
                  {formatDuration(s.ms)}
                </strong>{" "}
                {[
                  t("fork.participants.shareOfTime", {
                    percent: percent(s.ms),
                  }),
                  t("fork.participants.turns", { count: s.turns }),
                  t("fork.dashboard.stats.avgLengthValue", {
                    value: new Intl.NumberFormat(i18n.language).format(s.words),
                  }),
                ].join(" · ")}
              </p>
              {others.length > 0 && (
                <div className="text-sm">
                  <span className="text-ink-2">
                    {t("fork.transcriptions.people.alsoIn", {
                      count: others.length,
                    })}
                  </span>{" "}
                  {others.slice(0, OTHERS_SHOWN).map((a, i) => (
                    <React.Fragment key={a.entry_id}>
                      {i > 0 && ", "}
                      <button
                        onClick={() => onOpen(a.entry_id)}
                        className="underline cursor-pointer hover:text-plum text-start"
                      >
                        {titleById(a.entry_id)}
                      </button>
                    </React.Fragment>
                  ))}
                </div>
              )}
            </li>
          );
        })}
      </ul>
      <SuggestionStatus />
      <datalist id="fork-reader-people">
        {people.map((p) => (
          <option key={p.name} value={p.name} />
        ))}
      </datalist>

      <div className="border-t border-line pt-4 space-y-3">
        <p className="text-sm text-ink-2">
          {t("fork.transcriptions.people.wrong")}
        </p>
        {!underWay && !waiting && separation}
        <Button variant="ghost" size="sm" onClick={() => openParticipants(id)}>
          {t("fork.transcriptions.people.openTab")}
        </Button>
      </div>
    </div>
  );
};
