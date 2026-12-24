import React, {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import {
  ArrowLeft,
  Check,
  ChevronDown,
  ChevronUp,
  Maximize2,
  Minimize2,
} from "lucide-react";
import { commands, type DashboardEvent, type SpeakerResult } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { copyToClipboard } from "@/components/settings/history/clipboard";
import {
  formatDuration,
  linesOf,
  speakerColor,
  speakerName,
  voiceStats,
} from "../shared/format";
import { ConversationLinks } from "../shared/ConversationLinks";
import { DATA_CHANGED_EVENT } from "../shared/useForkEvents";
import { useSeparations } from "../participants/separations";
import { EntrySummary } from "../insights/EntrySummary";
import { EntryTags } from "../insights/Tags";
import { reportToMarkdown, useReports, useTags } from "../insights/stores";
import {
  EXPORT_FORMATS,
  formatExport,
  type ExportFormat,
} from "./exportFormats";
import { IconButton } from "./IconButton";
import { PeoplePanel } from "./PeoplePanel";
import { Player } from "./Player";
import { ReadingText } from "./ReadingText";
import "../sync/i18n";

const STEPS = ["text", "people", "summary"] as const;
type Step = (typeof STEPS)[number];

interface ReaderProps {
  event: DashboardEvent;
  title: string;
  titleById: (entryId: number) => string;
  /** Where to start, in milliseconds. */
  seekMs: number;
  /** What was searched in the list. */
  query: string;
  /** Its place in the list, from 0, or -1 when a filter hides it. */
  place: number;
  count: number;
  /** Fills the whole window. */
  expanded: boolean;
  onExpand: (expanded: boolean) => void;
  onMove: (by: 1 | -1) => void;
  onOpen: (entryId: number) => void;
  onBack: () => void;
}

/**
 * One transcription, to read, with its three steps: the text, who spoke, and
 * the summary. Give it the entry's id as `key`.
 */
export const Reader: React.FC<ReaderProps> = ({
  event,
  title,
  titleById,
  seekMs,
  query: listQuery,
  place,
  count,
  expanded,
  onExpand,
  onMove,
  onOpen,
  onBack,
}) => {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [step, setStep] = useState<Step>("text");
  const [speakers, setSpeakers] = useState<SpeakerResult | null>(null);
  const [focus, setFocus] = useState<number | null>(null);
  const [query, setQuery] = useState(listQuery);
  const [position, setPosition] = useState(0);
  const [seek, setSeek] = useState<{ ms: number; nonce: number } | null>(
    seekMs > 0 ? { ms: seekMs, nonce: 0 } : null,
  );
  const [exportFormat, setExportFormat] = useState<ExportFormat>("txt");
  const [status, setStatus] = useState<string | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [toolbar, setToolbar] = useState<HTMLDivElement | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const { tagsOf } = useTags();
  const reports = useReports();
  const { progress, queue, finished } = useSeparations();
  const id = event.entry_id;
  const underWay = progress?.entry_id === id;
  const waiting = !underWay && queue.some((r) => r.entryId === id);

  const loadSpeakers = useCallback(async () => {
    const r = await commands.forkGetSpeakers(id);
    if (r.status === "ok") setSpeakers(r.data);
  }, [id]);
  useEffect(() => {
    if (event.has_speakers) loadSpeakers();
    const unlisten = listen(DATA_CHANGED_EVENT, loadSpeakers);
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [event.has_speakers, finished, loadSpeakers]);

  // Each step keeps its place; a new transcription starts from the top.
  const places = useRef<Partial<Record<Step, number>>>({});
  const scroller = () => root.current?.closest(".overflow-y-auto");
  const goToStep = (to: Step) => {
    places.current[step] = scroller()?.scrollTop;
    setStep(to);
  };
  useLayoutEffect(() => {
    scroller()?.scrollTo({ top: places.current[step] ?? 0 });
  }, [step]);

  // Expanding and shrinking keep the paragraph being read in view.
  const reading = useRef<Element | undefined>(undefined);
  const expand = useCallback(
    (to: boolean) => {
      const paragraphs = root.current?.querySelectorAll("[data-start]") ?? [];
      const middle = window.innerHeight / 2;
      reading.current = scroller()?.scrollTop
        ? [...paragraphs].find((p) => p.getBoundingClientRect().bottom > middle)
        : undefined;
      onExpand(to);
    },
    [onExpand],
  );
  useLayoutEffect(() => {
    reading.current?.scrollIntoView({ block: "center" });
  }, [expanded]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      if (e.target instanceof HTMLInputElement) return e.target.blur();
      if (expanded) expand(false);
      else onBack();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [expanded, expand, onBack]);

  const { lines, estimated } = useMemo(
    () => linesOf(event, speakers),
    [event, speakers],
  );
  const { stats, spokenMs } = useMemo(() => voiceStats(speakers), [speakers]);
  const voices = speakers?.num_speakers ?? 0;
  const unnamed = stats.filter(
    (s) => !speakers?.names.some((n) => n.speaker === s.speaker),
  ).length;
  // Separating again can leave fewer voices than the one being shown.
  const shownVoice = focus !== null && focus < voices ? focus : null;

  const fullDate = useMemo(
    () =>
      new Intl.DateTimeFormat(locale, {
        weekday: "long",
        day: "numeric",
        month: "long",
        year: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      }),
    [locale],
  );
  const number = (n: number) =>
    new Intl.NumberFormat(locale, { maximumFractionDigits: 0 }).format(n);
  const date = fullDate.format(event.timestamp * 1000);
  const words = t("fork.dashboard.stats.avgLengthValue", {
    value: number(event.words),
  });

  const nameOf = (speaker: number) =>
    speakerName(speakers, speaker, (n) => t("fork.participants.person", { n }));

  const playFrom = useCallback(
    (ms: number) => setSeek({ ms: ms + 10, nonce: Date.now() }),
    [],
  );

  const exportText = (format: ExportFormat) =>
    formatExport(format, {
      title,
      timestamp: event.timestamp,
      durationMs: event.duration_ms,
      words: event.words,
      language: event.language,
      lines,
      estimated,
      speakerName: nameOf,
      dateLabel: date,
      tags: tagsOf(id).map((x) => x.name),
      report: reports?.get(id) ?? null,
      reportText: (r) => reportToMarkdown(t, r),
      labels: {
        date: t("fork.transcriptions.export.date"),
        duration: t("fork.dashboard.recent.duration"),
        words: t("fork.dashboard.stats.words"),
        language: t("fork.dashboard.breakdown.languages"),
        tags: t("fork.insights.tags.title"),
        summary: t("fork.insights.summary.title"),
      },
    });

  const copy = async () => {
    const ok = await copyToClipboard(exportText("txt"));
    setStatus(
      ok
        ? t("fork.transcriptions.copied")
        : t("fork.transcriptions.copyFailed"),
    );
  };

  const doExport = async () => {
    const stamp = new Date(event.timestamp * 1000)
      .toISOString()
      .slice(0, 16)
      .replace(/[:T]/g, "-");
    const path = await save({
      defaultPath: `handy-${stamp}.${exportFormat}`,
      filters: [
        { name: exportFormat.toUpperCase(), extensions: [exportFormat] },
      ],
    });
    if (!path) return;
    const r = await commands.forkWriteTextFile(path, exportText(exportFormat));
    setStatus(
      r.status === "ok" ? t("fork.transcriptions.exported", { path }) : r.error,
    );
  };

  const remove = async () => {
    if (!deleting) return setDeleting(true);
    const r = await commands.forkDeleteEntry(id);
    if (r.status === "ok") onBack();
    else setStatus(r.error);
  };

  const steps: Record<Step, { done: boolean; note: string }> = {
    text: { done: lines.length > 0, note: words },
    people: {
      done: voices > 0 && unnamed === 0 && !underWay,
      note: underWay
        ? t("fork.transcriptions.reader.separating")
        : waiting
          ? t("fork.transcriptions.reader.queued")
          : voices === 0
            ? t("fork.transcriptions.reader.toSeparate")
            : unnamed > 0
              ? t("fork.transcriptions.reader.namesMissing", { count: unnamed })
              : t("fork.transcriptions.reader.peopleCount", { count: voices }),
    },
    summary: reports?.has(id)
      ? { done: true, note: t("fork.transcriptions.reader.done") }
      : { done: false, note: t("fork.transcriptions.reader.toSummarize") },
  };

  return (
    <div
      ref={root}
      className={
        expanded
          ? "fixed inset-0 z-40 bg-background overflow-y-auto"
          : "w-full max-w-3xl mx-auto"
      }
    >
      <div
        className={`space-y-4 ${expanded ? "max-w-4xl mx-auto px-8 pt-3 pb-8" : ""}`}
      >
        <div className="flex items-center gap-1">
          <Button
            variant="ghost"
            size="sm"
            onClick={onBack}
            className="-ms-2 flex items-center gap-1.5"
          >
            <ArrowLeft size={16} />
            <span className="text-sm">
              {t("fork.transcriptions.reader.back")}
            </span>
          </Button>
          <span className="flex-1" />
          {place >= 0 && (
            <>
              <span className="text-xs text-ink-3 tabular-nums">
                {t("fork.transcriptions.reader.place", { n: place + 1, count })}
              </span>
              <IconButton
                label={t("fork.transcriptions.reader.previous")}
                onClick={() => onMove(-1)}
                disabled={place === 0}
              >
                <ChevronUp size={18} />
              </IconButton>
              <IconButton
                label={t("fork.transcriptions.reader.next")}
                onClick={() => onMove(1)}
                disabled={place === count - 1}
              >
                <ChevronDown size={18} />
              </IconButton>
            </>
          )}
          <Button
            variant="secondary"
            size="sm"
            onClick={() => expand(!expanded)}
            className="flex items-center gap-1.5"
          >
            {expanded ? <Minimize2 size={14} /> : <Maximize2 size={14} />}
            {t(
              expanded
                ? "fork.transcriptions.reader.shrink"
                : "fork.transcriptions.reader.expand",
            )}
          </Button>
        </div>

        <div className="space-y-2">
          <h1 className="text-xl font-semibold break-words select-text">
            {title}
          </h1>
          <p className="text-sm text-ink-2">
            {[
              date,
              event.duration_ms !== null && formatDuration(event.duration_ms),
              event.language,
              event.post_processed &&
                t("fork.dashboard.breakdown.postProcessed"),
            ]
              .filter(Boolean)
              .join(" · ")}
          </p>
          <ConversationLinks
            entryId={id}
            timestamp={event.timestamp}
            here="transcriptions"
          />
          <div className="flex flex-wrap items-center gap-2">
            <EntryTags entryId={id} />
            {/* These act on the text; the summary has its own. */}
            {step !== "summary" && (
              <>
                <span className="flex-1" />
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={copy}
                  disabled={!lines.length}
                >
                  {t("fork.transcriptions.copy")}
                </Button>
                <select
                  value={exportFormat}
                  onChange={(e) =>
                    setExportFormat(e.target.value as ExportFormat)
                  }
                  className="text-xs bg-background border border-line rounded-md px-2 py-1"
                  aria-label={t("fork.transcriptions.export.format")}
                >
                  {EXPORT_FORMATS.map((f) => (
                    <option key={f} value={f}>
                      {t(`fork.transcriptions.export.formats.${f}`)}
                    </option>
                  ))}
                </select>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={doExport}
                  disabled={!lines.length}
                >
                  {t("fork.transcriptions.export.action")}
                </Button>
                {event.preview !== null && (
                  <Button
                    variant={deleting ? "danger" : "danger-ghost"}
                    size="sm"
                    onBlur={() => setDeleting(false)}
                    onClick={remove}
                  >
                    {t(
                      deleting
                        ? "fork.sync.delete.confirm"
                        : "fork.sync.delete.action",
                    )}
                  </Button>
                )}
              </>
            )}
          </div>
          {deleting && (
            <p className="text-sm text-ink-2" role="status">
              {t("fork.sync.delete.explain")}
            </p>
          )}
          {status && (
            <p className="text-sm text-ink-2 break-all" role="status">
              {status}
            </p>
          )}
        </div>

        {/* Always in view: the steps, the player and the text's search. */}
        <div className="sticky top-0 z-10 bg-background border-b border-line py-2 space-y-2">
          <div
            className="grid grid-cols-3 gap-2"
            role="tablist"
            aria-label={t("fork.transcriptions.reader.steps")}
          >
            {STEPS.map((s, i) => (
              <button
                key={s}
                role="tab"
                aria-selected={step === s}
                onClick={() => goToStep(s)}
                className={`flex items-center gap-2.5 px-3 py-1.5 rounded-lg border text-start cursor-pointer transition-colors min-w-0 ${
                  step === s
                    ? "border-logo-primary bg-logo-primary/20"
                    : "border-line hover:bg-line/60"
                }`}
              >
                <span
                  className={`w-6 h-6 shrink-0 rounded-full flex items-center justify-center text-xs font-semibold ${
                    steps[s].done
                      ? "bg-background-ui text-white"
                      : "border border-line-strong text-ink-2"
                  }`}
                >
                  {steps[s].done ? <Check size={14} /> : i + 1}
                </span>
                <span className="min-w-0">
                  <span className="block text-sm font-semibold leading-tight">
                    {t(`fork.transcriptions.reader.${s}`)}
                  </span>
                  <span className="block text-xs text-ink-2 leading-tight truncate">
                    {steps[s].note}
                  </span>
                </span>
              </button>
            ))}
          </div>
          <Player
            fileName={event.file_name}
            durationMs={event.duration_ms}
            seek={seek}
            onTime={setPosition}
            quiet={step === "summary"}
          />
          <div ref={setToolbar} hidden={step !== "text"} />
        </div>
        {step === "text" && voices > 0 && (
          <div className="flex flex-wrap items-center gap-2">
            {stats.map((s) => (
              <button
                key={s.speaker}
                onClick={() =>
                  setFocus(shownVoice === s.speaker ? null : s.speaker)
                }
                aria-pressed={shownVoice === s.speaker}
                title={t("fork.transcriptions.reader.onlyVoice", {
                  name: nameOf(s.speaker),
                })}
                className={`flex items-center gap-2 px-3 py-1 rounded-full border text-sm cursor-pointer transition-colors ${
                  shownVoice === s.speaker
                    ? "border-logo-primary bg-logo-primary/20"
                    : "border-line hover:bg-line/60"
                }`}
              >
                <span
                  className="w-2.5 h-2.5 rounded-full"
                  style={{ background: speakerColor(s.speaker) }}
                />
                <span className="font-medium">{nameOf(s.speaker)}</span>
                <span className="text-ink-2 tabular-nums">
                  {new Intl.NumberFormat(locale, {
                    style: "percent",
                  }).format(s.ms / spokenMs)}
                </span>
              </button>
            ))}
            {shownVoice !== null && (
              <button
                onClick={() => setFocus(null)}
                className="text-sm underline text-ink-2 cursor-pointer"
              >
                {t("fork.transcriptions.reader.everyone")}
              </button>
            )}
          </div>
        )}
        {step === "text" &&
          voices === 0 &&
          event.kind === "file" &&
          !underWay &&
          !waiting && (
            <p className="flex flex-wrap items-center gap-2 text-sm text-ink-2">
              {t("fork.transcriptions.reader.whoHint")}
              <Button
                variant="primary-soft"
                size="sm"
                onClick={() => goToStep("people")}
              >
                {t("fork.transcriptions.reader.whoAction")}
              </Button>
            </p>
          )}
        {/* Stays loaded, so it keeps its place and search. */}
        <div hidden={step !== "text"}>
          <ReadingText
            lines={lines}
            estimated={estimated}
            nameOf={nameOf}
            focus={shownVoice}
            position={position}
            onSeek={playFrom}
            openAt={
              seekMs > 0 && (speakers || !event.has_speakers) ? seekMs : null
            }
            query={query}
            onQuery={setQuery}
            toolbar={toolbar}
          />
        </div>
        {step === "people" && (
          <PeoplePanel
            event={event}
            title={title}
            speakers={speakers}
            nameOf={nameOf}
            titleById={titleById}
            onRenamed={loadSpeakers}
            onRead={(speaker) => {
              setFocus(speaker);
              goToStep("text");
              places.current.text = 0;
            }}
            onSeek={playFrom}
            onOpen={onOpen}
          />
        )}
        {step === "summary" &&
          (event.text ? (
            <EntrySummary
              key={speakers?.created_at ?? 0}
              entryId={id}
              chars={event.text.length}
              subject={{
                // A file's name, without the extension.
                title: event.source_name
                  ? title.replace(/\.[a-z0-9]{2,4}$/i, "")
                  : title,
                detail: [
                  date,
                  event.duration_ms !== null &&
                    formatDuration(event.duration_ms),
                ]
                  .filter(Boolean)
                  .join(" · "),
              }}
            />
          ) : (
            <p className="text-sm text-ink-2">
              {t("fork.transcriptions.reader.noText")}
            </p>
          ))}
      </div>
    </div>
  );
};
