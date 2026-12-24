import React, {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { commands, type DashboardEvent, type SpeakerResult } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import "../i18n";
import { useForkEvents } from "../shared/useForkEvents";
import {
  openParticipants,
  openTranscription,
  useForkSelection,
} from "../shared/navigation";
import { ConversationLinks } from "../shared/ConversationLinks";
import { MonthFilter, useMonthLabel } from "../shared/MonthFilter";
import { SeparationProgress } from "./SeparationProgress";
import { LOST_TEXT, useSeparations } from "./separations";
import { refreshPeople, summarize, usePeople } from "../shared/usePeople";
import { NotSeparated } from "./NotSeparated";
import { PeopleList } from "./PeopleList";
import { SuggestionStatus, VoiceRow } from "../suggest/Suggestion";
import { useAccepted, useSuggestions } from "../suggest/store";
import { CallsPanel } from "../calls/CallsPanel";
import {
  formatClock,
  formatDuration,
  monthOf,
  speakerColor,
  speakerName,
  voiceStats,
} from "../shared/format";

const SPEAKER_CHOICES = [0, 2, 3, 4, 5, 6, 7, 8]; // 0 = as many as there are

export const ParticipantsSection: React.FC = () => {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const { data, reload } = useForkEvents(null);
  const {
    participantsEntryId,
    selectForParticipants,
    month,
    reveal,
    revealed,
  } = useForkSelection();
  const monthLabel = useMonthLabel();
  const detail = useRef<HTMLDivElement>(null);
  const [available, setAvailable] = useState<boolean | null>(null);
  const [saved, setSaved] = useState<SpeakerResult | null>(null);
  const [numSpeakers, setNumSpeakers] = useState(0);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [focus, setFocus] = useState<number | null>(null);
  const {
    progress,
    cancelling,
    live,
    queue,
    errors,
    finished,
    separate,
    cancel,
  } = useSeparations();
  const underWay = progress?.entry_id ?? queue[0]?.entryId ?? null;
  const isBusy = (id: number) =>
    id === underWay || queue.some((r) => r.entryId === id);
  const people = usePeople();
  const known = useMemo(() => summarize(people), [people]);
  const peopleList = useMemo(
    () => summarize(people, null, month),
    [people, month],
  );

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
  }, []);

  const seen = useRef(finished);
  useEffect(() => {
    if (seen.current === finished) return;
    seen.current = finished;
    reload();
  }, [finished, reload]);

  const timestamps = useMemo(
    () => (data ?? []).map((e) => e.timestamp),
    [data],
  );
  const inMonth = useMemo(
    () => (data ?? []).filter((e) => !month || monthOf(e.timestamp) === month),
    [data, month],
  );
  const separated = useMemo(
    () => inMonth.filter((e) => e.has_speakers).reverse(),
    [inMonth],
  );
  // Newest first, files first: what's most likely a conversation.
  const candidates = useMemo(
    () =>
      [...inMonth]
        .reverse()
        .filter((e) => !e.has_speakers && e.file_name)
        .sort((a, b) => Number(b.kind === "file") - Number(a.kind === "file"))
        .slice(0, 40),
    [inMonth],
  );

  const current: DashboardEvent | null =
    data?.find((e) => e.entry_id === participantsEntryId) ??
    separated[0] ??
    null;

  useEffect(() => {
    setSaved(null);
    setFocus(null);
  }, [current?.entry_id]);

  useEffect(() => {
    setLoadError(null);
    if (!current) return;
    let cancelled = false;
    commands.forkGetSpeakers(current.entry_id).then((r) => {
      if (cancelled) return;
      if (r.status === "ok") setSaved(r.data);
      else setLoadError(r.error);
    });
    return () => {
      cancelled = true;
    };
  }, [current?.entry_id, current?.has_speakers, finished]);

  // While it's being separated, the conversation as it takes shape.
  const isLive = live !== null && live.entry_id === current?.entry_id;
  const result = isLive ? live : saved;

  // Opened from another tab or a list above: it sits below them, out of view.
  const isReady =
    current !== null &&
    current.entry_id === participantsEntryId &&
    (result?.entry_id === current.entry_id || !current.has_speakers);
  useEffect(() => {
    if (!reveal || !isReady) return;
    detail.current?.scrollIntoView({ block: "start" });
    revealed();
  }, [reveal, isReady, revealed]);

  const start = (entryId: number) => {
    // Show the first one asked for; the others wait their turn.
    if (underWay === null) selectForParticipants(entryId);
    separate(entryId, numSpeakers);
  };
  const error =
    loadError ?? (current ? (errors[current.entry_id] ?? null) : null);

  const suggestions = useSuggestions();
  const reloadNames = useCallback(async () => {
    if (!current) return;
    const r = await commands.forkGetSpeakers(current.entry_id);
    if (r.status === "ok") setSaved(r.data);
  }, [current?.entry_id]);
  useAccepted(reloadNames);

  const rename = async (speaker: number, name: string) => {
    if (!result || isLive) return;
    await commands.forkRenameSpeaker(result.entry_id, speaker, name);
    await reloadNames();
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

  const { stats, spokenMs } = useMemo(() => voiceStats(result), [result]);
  const totalTurns = stats.reduce((a, s) => a + s.turns, 0) || 1;

  const lines = result?.segments.filter(
    (s) => s.text && (focus === null || s.speaker === focus),
  );

  const titleById = (id: number) => {
    const e = data?.find((d) => d.entry_id === id);
    return e ? titleOf(e) : `#${id}`;
  };

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <div className="px-4 space-y-1">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h1 className="text-lg font-semibold">
            {t("fork.participants.title")}
          </h1>
          <MonthFilter timestamps={timestamps} />
        </div>
        <p className="text-xs text-ink-3">{t("fork.participants.intro")}</p>
      </div>

      {available === false && (
        <p className="px-4 text-sm text-warning">
          {t("fork.participants.unavailable")}
        </p>
      )}

      {progress && (
        <SeparationProgress
          title={titleById(progress.entry_id)}
          progress={progress}
          waiting={queue.filter((r) => r.entryId !== underWay).length}
          cancelling={cancelling}
          onCancel={() => cancel(progress.entry_id)}
        />
      )}

      <CallsPanel />

      {peopleList.length > 0 && (
        <SettingsGroup
          title={t("fork.participants.people")}
          description={
            month
              ? t("fork.months.people", { month: monthLabel(month) })
              : t("fork.participants.peopleHint")
          }
        >
          <PeopleList
            people={peopleList}
            titleOf={titleById}
            onOpen={openParticipants}
          />
        </SettingsGroup>
      )}

      {month && data && separated.length === 0 && (
        <p className="px-4 text-sm text-ink-2" role="status">
          {t("fork.months.noVoices", { month: monthLabel(month) })}
        </p>
      )}

      {separated.length > 0 && (
        <SettingsGroup title={t("fork.participants.recordings")}>
          <div className="p-2 flex gap-2 overflow-x-auto">
            {separated.map((e) => (
              <button
                key={e.entry_id}
                onClick={() => openParticipants(e.entry_id)}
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
              {month
                ? t("fork.months.noRecordings", { month: monthLabel(month) })
                : t("fork.participants.noCandidates")}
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
                  disabled={available === false || e.entry_id === underWay}
                  onClick={() =>
                    isBusy(e.entry_id) ? cancel(e.entry_id) : start(e.entry_id)
                  }
                >
                  {e.entry_id === underWay
                    ? t("fork.participants.inProgress")
                    : isBusy(e.entry_id)
                      ? t("fork.participants.leaveQueue")
                      : t("fork.participants.separate")}
                </Button>
              </div>
            ))}
          </div>
          {error && (
            <p className="text-xs text-error break-words">
              {error === LOST_TEXT ? t("fork.participants.lostText") : error}
            </p>
          )}
        </div>
      </SettingsGroup>

      {current && (result || !current.has_speakers) && (
        <div
          ref={detail}
          className="px-4 flex items-center justify-between gap-2 flex-wrap scroll-mt-4"
        >
          <div className="space-y-1 min-w-0">
            <h2 className="text-base font-semibold break-words">
              {titleOf(current)}
            </h2>
            <ConversationLinks
              entryId={current.entry_id}
              timestamp={current.timestamp}
              here="participants"
            />
          </div>
          {result && (
            <Button
              size="sm"
              variant="ghost"
              disabled={available === false || isBusy(current.entry_id)}
              onClick={() => start(current.entry_id)}
            >
              {isBusy(current.entry_id)
                ? t("fork.participants.inProgress")
                : t("fork.participants.redo")}
            </Button>
          )}
        </div>
      )}
      {current && !result && !current.has_speakers && (
        <NotSeparated
          event={current}
          busy={isBusy(current.entry_id)}
          available={available === true}
          error={error === LOST_TEXT ? t("fork.participants.lostText") : error}
          onSeparate={() => start(current.entry_id)}
        />
      )}
      {current && result && (
        <>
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
                            focus !== null && focus !== s.speaker
                              ? 0.25
                              : s.text
                                ? 1
                                : 0.5,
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
                      disabled={isLive}
                      aria-label={t("fork.participants.rename", {
                        n: s.speaker + 1,
                      })}
                      className="flex-1 min-w-0 bg-transparent text-sm font-medium border-b border-transparent hover:border-line focus:border-logo-primary outline-none"
                    />
                  </div>
                  {!isLive &&
                    suggestions.voices
                      .filter(
                        (v) =>
                          v.entry_id === current.entry_id &&
                          v.speaker === s.speaker,
                      )
                      .map((v) => <VoiceRow key={v.key} suggestion={v} />)}
                  {recognized(s.speaker) && !isLive && (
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
            <SuggestionStatus className="px-4" />
            <datalist id="fork-known-people">
              {known.map((p) => (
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
              {lines?.map((s, i) => {
                // One name over everything a person says in a row.
                const sameVoice = lines[i - 1]?.speaker === s.speaker;
                return (
                  <button
                    key={s.start_ms}
                    onClick={() =>
                      openTranscription(current.entry_id, s.start_ms)
                    }
                    className="w-full text-start px-4 py-2 flex gap-3 cursor-pointer hover:bg-line/60"
                  >
                    <span className="text-xs text-ink-3 tabular-nums w-12 shrink-0 pt-0.5">
                      {formatClock(s.start_ms)}
                    </span>
                    <span className="flex-1">
                      {!sameVoice && (
                        <span className="flex items-center gap-1.5 text-xs font-medium">
                          <span
                            className="w-2 h-2 rounded-full"
                            style={{ background: speakerColor(s.speaker) }}
                          />
                          {nameOf(s.speaker)}
                        </span>
                      )}
                      <span className="text-sm">{s.text}</span>
                    </span>
                  </button>
                );
              })}
              {isLive && (
                <p className="px-4 py-3 text-xs text-ink-3 animate-pulse">
                  {t("fork.participants.moreComing")}
                </p>
              )}
            </div>
          </SettingsGroup>
        </>
      )}
    </div>
  );
};
