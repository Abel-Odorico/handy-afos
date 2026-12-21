import React, { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { commands, type DashboardEvent, type SpeakerResult } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import "../i18n";
import { useForkEvents } from "../shared/useForkEvents";
import { openTranscription, useForkSelection } from "../shared/navigation";
import { refreshPeople, summarize, usePeople } from "../shared/usePeople";
import { PeopleList } from "./PeopleList";
import { CallsPanel } from "../calls/CallsPanel";
import {
  countWords,
  formatClock,
  formatDuration,
  speakerColor,
  speakerName,
} from "../shared/format";

const PROGRESS_EVENT = "fork-speakers-progress";
const SPEAKER_CHOICES = [0, 2, 3, 4, 5, 6]; // 0 = guess

interface Progress {
  entry_id: number;
  stage: "separating" | "transcribing";
  percent: number;
}

export const ParticipantsSection: React.FC = () => {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const { data, reload } = useForkEvents(null);
  const { participantsEntryId, selectForParticipants } = useForkSelection();
  const [available, setAvailable] = useState<boolean | null>(null);
  const [result, setResult] = useState<SpeakerResult | null>(null);
  const [numSpeakers, setNumSpeakers] = useState(0);
  const [running, setRunning] = useState<number | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [focus, setFocus] = useState<number | null>(null);
  const people = usePeople();
  const peopleList = useMemo(() => summarize(people), [people]);

  const dateTime = useMemo(
    () =>
      new Intl.DateTimeFormat(locale, {
        day: "numeric",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
      }),
    [locale],
  );
  const number = (n: number, digits = 0) =>
    new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(n);

  useEffect(() => {
    commands.forkSpeakersAvailable().then(setAvailable);
    const unlisten = listen<Progress>(PROGRESS_EVENT, (e) =>
      setProgress(e.payload),
    );
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const separated = useMemo(
    () => (data ?? []).filter((e) => e.has_speakers).reverse(),
    [data],
  );
  // Newest first, files first: what's most likely a conversation.
  const candidates = useMemo(
    () =>
      [...(data ?? [])]
        .reverse()
        .filter((e) => !e.has_speakers && e.file_name)
        .sort((a, b) => Number(b.kind === "file") - Number(a.kind === "file"))
        .slice(0, 40),
    [data],
  );

  const current: DashboardEvent | null =
    data?.find((e) => e.entry_id === participantsEntryId) ??
    separated[0] ??
    null;

  useEffect(() => {
    setResult(null);
    setFocus(null);
    setError(null);
    if (!current) return;
    let cancelled = false;
    commands.forkGetSpeakers(current.entry_id).then((r) => {
      if (cancelled) return;
      if (r.status === "ok") setResult(r.data);
      else setError(r.error);
    });
    return () => {
      cancelled = true;
    };
  }, [current?.entry_id, current?.has_speakers]);

  const separate = async (entryId: number) => {
    selectForParticipants(entryId);
    setRunning(entryId);
    setProgress(null);
    setError(null);
    const r = await commands.forkSeparateSpeakers(
      entryId,
      numSpeakers > 0 ? numSpeakers : null,
    );
    setRunning(null);
    setProgress(null);
    if (r.status === "ok") {
      setResult(r.data);
      reload();
      refreshPeople();
    } else {
      setError(r.error);
    }
  };

  const rename = async (speaker: number, name: string) => {
    if (!result) return;
    await commands.forkRenameSpeaker(result.entry_id, speaker, name);
    const r = await commands.forkGetSpeakers(result.entry_id);
    if (r.status === "ok") setResult(r.data);
    refreshPeople();
  };

  const recognized = (speaker: number) =>
    result?.names.find((n) => n.speaker === speaker)?.recognized ?? false;

  const nameOf = (speaker: number) =>
    speakerName(result, speaker, (n) => t("fork.participants.person", { n }));

  const titleOf = (e: DashboardEvent) =>
    e.source_name ??
    t("fork.transcriptions.dictationOf", {
      date: dateTime.format(e.timestamp * 1000),
    });

  const stats = useMemo(() => {
    if (!result) return [];
    return Array.from({ length: result.num_speakers }, (_, speaker) => {
      const mine = result.segments.filter((s) => s.speaker === speaker);
      return {
        speaker,
        ms: mine.reduce((a, s) => a + (s.end_ms - s.start_ms), 0),
        words: mine.reduce((a, s) => a + countWords(s.text), 0),
        turns: mine.length,
      };
    });
  }, [result]);
  const spokenMs = stats.reduce((a, s) => a + s.ms, 0) || 1;
  const totalTurns = result?.segments.length || 1;

  const segments = result?.segments.filter(
    (s) => focus === null || s.speaker === focus,
  );

  const progressText = progress
    ? t(`fork.participants.stage.${progress.stage}`, {
        percent: progress.percent,
      })
    : t("fork.participants.stage.starting");

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <div className="px-4 space-y-1">
        <h1 className="text-lg font-semibold">
          {t("fork.participants.title")}
        </h1>
        <p className="text-xs text-ink-3">{t("fork.participants.intro")}</p>
      </div>

      {available === false && (
        <p className="px-4 text-sm text-warning">
          {t("fork.participants.unavailable")}
        </p>
      )}

      <CallsPanel />

      {peopleList.length > 0 && (
        <SettingsGroup
          title={t("fork.participants.people")}
          description={t("fork.participants.peopleHint")}
        >
          <PeopleList
            people={peopleList}
            titleOf={(id) => {
              const e = data?.find((d) => d.entry_id === id);
              return e ? titleOf(e) : `#${id}`;
            }}
            onOpen={(id) => selectForParticipants(id)}
          />
        </SettingsGroup>
      )}

      {separated.length > 0 && (
        <SettingsGroup title={t("fork.participants.recordings")}>
          <div className="p-2 flex gap-2 overflow-x-auto">
            {separated.map((e) => (
              <button
                key={e.entry_id}
                onClick={() => selectForParticipants(e.entry_id)}
                className={`text-start shrink-0 w-52 px-3 py-2 rounded-md border cursor-pointer transition-colors ${
                  current?.entry_id === e.entry_id
                    ? "border-logo-primary bg-logo-primary/15"
                    : "border-line hover:bg-line/60"
                }`}
              >
                <p className="text-sm font-medium truncate">{titleOf(e)}</p>
                <p className="text-xs text-ink-3">
                  {dateTime.format(e.timestamp * 1000)}
                  {e.duration_ms !== null &&
                    ` · ${formatDuration(e.duration_ms)}`}
                </p>
              </button>
            ))}
          </div>
        </SettingsGroup>
      )}

      <SettingsGroup
        title={t("fork.participants.separateTitle")}
        description={t("fork.participants.separateHint")}
      >
        <div className="px-4 py-3 space-y-3">
          <label className="flex items-center gap-2 text-sm">
            {t("fork.participants.howMany")}
            <select
              value={numSpeakers}
              onChange={(e) => setNumSpeakers(Number(e.target.value))}
              className="bg-background border border-line rounded-md px-2 py-1"
            >
              {SPEAKER_CHOICES.map((n) => (
                <option key={n} value={n}>
                  {n === 0 ? t("fork.participants.auto") : n}
                </option>
              ))}
            </select>
          </label>
          {candidates.length === 0 && (
            <p className="text-xs text-ink-3">
              {t("fork.participants.noCandidates")}
            </p>
          )}
          <div className="max-h-56 overflow-y-auto divide-y divide-line border border-line rounded-md">
            {candidates.map((e) => (
              <div
                key={e.entry_id}
                className="flex items-center gap-3 px-3 py-2"
              >
                <div className="flex-1 min-w-0">
                  <p className="text-sm truncate">{titleOf(e)}</p>
                  <p className="text-xs text-ink-3 truncate">
                    {dateTime.format(e.timestamp * 1000)}
                    {e.duration_ms !== null &&
                      ` · ${formatDuration(e.duration_ms)}`}
                    {e.preview && ` · ${e.preview}`}
                  </p>
                </div>
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={running !== null || available === false}
                  onClick={() => separate(e.entry_id)}
                >
                  {running === e.entry_id
                    ? progressText
                    : t("fork.participants.separate")}
                </Button>
              </div>
            ))}
          </div>
          {running !== null && (
            <p className="text-xs text-ink-2">
              {progressText} {t("fork.participants.takesAWhile")}
            </p>
          )}
          {error && <p className="text-xs text-error break-words">{error}</p>}
        </div>
      </SettingsGroup>

      {current && result && (
        <>
          <div className="px-4 flex items-center justify-between gap-2 flex-wrap">
            <h2 className="text-base font-semibold">{titleOf(current)}</h2>
            <div className="flex gap-2">
              <Button
                size="sm"
                variant="ghost"
                disabled={running !== null || available === false}
                onClick={() => separate(current.entry_id)}
              >
                {running === current.entry_id
                  ? progressText
                  : t("fork.participants.redo")}
              </Button>
              <Button
                size="sm"
                variant="secondary"
                onClick={() => openTranscription(current.entry_id)}
              >
                {t("fork.participants.openTranscription")}
              </Button>
            </div>
          </div>

          <SettingsGroup title={t("fork.participants.timeline")}>
            <div className="px-4 py-3">
              <div className="flex h-6 rounded-md overflow-hidden bg-line">
                {result.segments.map((s, i) => {
                  const prev = i === 0 ? 0 : result.segments[i - 1].end_ms;
                  return (
                    <React.Fragment key={i}>
                      {s.start_ms > prev && (
                        <span
                          style={{
                            width: `${((s.start_ms - prev) / result.duration_ms) * 100}%`,
                          }}
                        />
                      )}
                      <button
                        title={`${nameOf(s.speaker)} · ${formatClock(s.start_ms)}`}
                        aria-label={`${nameOf(s.speaker)} · ${formatClock(s.start_ms)}`}
                        onClick={() =>
                          openTranscription(current.entry_id, s.start_ms)
                        }
                        className="h-full cursor-pointer border-e-2 border-background last:border-e-0"
                        style={{
                          width: `${((s.end_ms - s.start_ms) / result.duration_ms) * 100}%`,
                          background: speakerColor(s.speaker),
                          opacity:
                            focus === null || focus === s.speaker ? 1 : 0.25,
                        }}
                      />
                    </React.Fragment>
                  );
                })}
              </div>
              <div className="flex justify-between text-[10px] text-ink-3 mt-1 tabular-nums">
                {[0, 0.25, 0.5, 0.75, 1].map((f) => (
                  <span key={f}>{formatClock(result.duration_ms * f)}</span>
                ))}
              </div>
            </div>
          </SettingsGroup>

          <div className="space-y-2">
            <h2 className="px-4 text-xs font-medium text-ink-3 uppercase tracking-wide">
              {t("fork.participants.whoSpoke")}
            </h2>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
              {stats.map((s) => (
                <div
                  key={s.speaker}
                  className={`bg-background border rounded-lg p-3 space-y-2 ${
                    focus === s.speaker ? "border-logo-primary" : "border-line"
                  }`}
                >
                  <div className="flex items-center gap-2">
                    <span
                      className="w-3 h-3 rounded-full shrink-0"
                      style={{ background: speakerColor(s.speaker) }}
                    />
                    <input
                      list="fork-known-people"
                      key={`${result.entry_id}-${s.speaker}-${nameOf(s.speaker)}`}
                      defaultValue={nameOf(s.speaker)}
                      onBlur={(e) => {
                        if (e.target.value.trim() !== nameOf(s.speaker))
                          rename(s.speaker, e.target.value);
                      }}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") e.currentTarget.blur();
                      }}
                      aria-label={t("fork.participants.rename", {
                        n: s.speaker + 1,
                      })}
                      className="flex-1 min-w-0 bg-transparent text-sm font-medium border-b border-transparent hover:border-line focus:border-logo-primary outline-none"
                    />
                  </div>
                  {recognized(s.speaker) && (
                    <div className="flex items-center gap-2 text-xs">
                      <span className="px-1.5 py-0.5 rounded bg-logo-primary/15 text-ink-2">
                        {t("fork.participants.recognized")}
                      </span>
                      <button
                        className="underline text-ink-2 hover:text-ink cursor-pointer"
                        onClick={() => rename(s.speaker, nameOf(s.speaker))}
                      >
                        {t("fork.participants.confirm")}
                      </button>
                    </div>
                  )}
                  <p className="text-xl font-semibold tabular-nums">
                    {formatDuration(s.ms)}{" "}
                    <span className="text-xs font-normal text-ink-3">
                      {t("fork.participants.shareOfTime", {
                        percent: number((s.ms / spokenMs) * 100),
                      })}
                    </span>
                  </p>
                  <div className="h-1.5 rounded-full bg-line overflow-hidden">
                    <div
                      className="h-full rounded-full"
                      style={{
                        width: `${(s.ms / spokenMs) * 100}%`,
                        background: speakerColor(s.speaker),
                      }}
                    />
                  </div>
                  <p className="text-xs text-ink-3">
                    {t("fork.participants.turns", { count: s.turns })} ·{" "}
                    {t("fork.participants.shareOfTurns", {
                      percent: number((s.turns / totalTurns) * 100),
                    })}{" "}
                    ·{" "}
                    {t("fork.dashboard.stats.avgLengthValue", {
                      value: number(s.words),
                    })}
                  </p>
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() =>
                      setFocus(focus === s.speaker ? null : s.speaker)
                    }
                  >
                    {focus === s.speaker
                      ? t("fork.participants.showAll")
                      : t("fork.participants.onlyThisVoice")}
                  </Button>
                </div>
              ))}
            </div>
            <p className="px-4 text-xs text-ink-3">
              {t("fork.participants.renameHintMemory")}
            </p>
            <datalist id="fork-known-people">
              {peopleList.map((p) => (
                <option key={p.name} value={p.name} />
              ))}
            </datalist>
          </div>

          <SettingsGroup
            title={
              focus === null
                ? t("fork.participants.lines")
                : t("fork.participants.linesOf", { name: nameOf(focus) })
            }
          >
            <div className="divide-y divide-line">
              {segments?.map((s, i) => (
                <button
                  key={i}
                  onClick={() =>
                    openTranscription(current.entry_id, s.start_ms)
                  }
                  className="w-full text-start px-4 py-2 flex gap-3 cursor-pointer hover:bg-line/60"
                >
                  <span className="text-xs text-ink-3 tabular-nums w-12 shrink-0 pt-0.5">
                    {formatClock(s.start_ms)}
                  </span>
                  <span className="flex-1">
                    <span className="flex items-center gap-1.5 text-xs font-medium">
                      <span
                        className="w-2 h-2 rounded-full"
                        style={{ background: speakerColor(s.speaker) }}
                      />
                      {nameOf(s.speaker)}
                    </span>
                    <span className="text-sm">{s.text}</span>
                  </span>
                </button>
              ))}
            </div>
          </SettingsGroup>
        </>
      )}
    </div>
  );
};
