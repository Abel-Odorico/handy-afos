import React, { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { save } from "@tauri-apps/plugin-dialog";
import { Search, Users } from "lucide-react";
import { commands, type DashboardEvent, type SpeakerResult } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { copyToClipboard } from "@/components/settings/history/clipboard";
import "../i18n";
import { useForkEvents } from "../shared/useForkEvents";
import { openParticipants, useForkSelection } from "../shared/navigation";
import {
  formatClock,
  formatDuration,
  linesOf,
  normalize,
  speakerColor,
  speakerName,
} from "../shared/format";
import { Player } from "./Player";
import {
  BULK_FORMATS,
  EXPORT_FORMATS,
  formatBulk,
  formatExport,
  type BulkFormat,
  type ExportFormat,
} from "./exportFormats";
import { summarize, usePeople } from "../shared/usePeople";
import { EntrySummary } from "../insights/EntrySummary";
import { EntryTags, TagChip, TagManager } from "../insights/Tags";
import { reportToMarkdown, useReports, useTags } from "../insights/stores";

type Kind = "all" | "dictation" | "file";
/** Days back; 0 = any time, 1 = today. */
const PERIODS = [0, 1, 7, 30, 90];
const LIST_LIMIT = 200;
/** Tag filter: no filter, or conversations without tags; else a tag id. */
const ANY_TAG = 0;
const UNTAGGED = -1;

/** `text` with every match of `query` (accent-insensitive) wrapped in <mark>. */
function highlight(text: string, query: string): React.ReactNode {
  const q = normalize(query.trim());
  if (!q) return text;
  const hay = normalize(text);
  const parts: React.ReactNode[] = [];
  let at = 0;
  for (let i = hay.indexOf(q); i !== -1; i = hay.indexOf(q, i + q.length)) {
    parts.push(text.slice(at, i));
    parts.push(
      <mark key={i} className="bg-logo-primary/40 text-inherit rounded-sm">
        {text.slice(i, i + q.length)}
      </mark>,
    );
    at = i + q.length;
  }
  parts.push(text.slice(at));
  return parts;
}

const fullText = (e: DashboardEvent) => e.text ?? e.preview ?? "";

export const TranscriptionsSection: React.FC = () => {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const { data, error } = useForkEvents(null);
  const { entryId, seekMs, select, tagId, selectTag } = useForkSelection();
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<Kind>("all");
  const [period, setPeriod] = useState(0);
  const [language, setLanguage] = useState("");
  const [person, setPerson] = useState("");
  const [withVoices, setWithVoices] = useState(false);
  const [tag, setTag] = useState(ANY_TAG);
  const [managingTags, setManagingTags] = useState(false);
  const { tags, tagsOf } = useTags();
  const reports = useReports();
  const [bulkFormat, setBulkFormat] = useState<BulkFormat>("csv");
  const people = usePeople();
  const peopleList = useMemo(() => summarize(people), [people]);
  const peopleByEntry = useMemo(() => {
    const m = new Map<number, string[]>();
    for (const a of people?.appearances ?? []) {
      m.set(a.entry_id, [...(m.get(a.entry_id) ?? []), a.name]);
    }
    return m;
  }, [people]);
  const languages = useMemo(
    () =>
      [...new Set((data ?? []).map((e) => e.language).filter(Boolean))].sort(
        (a, b) => String(a).localeCompare(String(b)),
      ) as string[],
    [data],
  );
  const [speakers, setSpeakers] = useState<SpeakerResult | null>(null);
  const [position, setPosition] = useState(0);
  const [seek, setSeek] = useState<{ ms: number; nonce: number } | null>(null);
  const [exportFormat, setExportFormat] = useState<ExportFormat>("txt");
  const [status, setStatus] = useState<string | null>(null);
  const detailRef = useRef<HTMLDivElement>(null);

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

  const results = useMemo(() => {
    if (!data) return [];
    const q = normalize(query.trim());
    let since = 0;
    if (period === 1) since = new Date().setHours(0, 0, 0, 0) / 1000;
    else if (period > 1) since = Date.now() / 1000 - period * 86400;
    return [...data]
      .reverse()
      .filter(
        (e) =>
          (kind === "all" || e.kind === kind) &&
          e.timestamp >= since &&
          (!language || e.language === language) &&
          (!withVoices || e.has_speakers) &&
          (!person || (peopleByEntry.get(e.entry_id) ?? []).includes(person)) &&
          (tag === ANY_TAG ||
            (tag === UNTAGGED
              ? tagsOf(e.entry_id).length === 0
              : tagsOf(e.entry_id).some((x) => x.id === tag))) &&
          (!q ||
            normalize(
              [
                fullText(e),
                e.source_name ?? "",
                ...(peopleByEntry.get(e.entry_id) ?? []),
                ...tagsOf(e.entry_id).map((x) => x.name),
              ].join(" "),
            ).includes(q)),
      );
  }, [
    data,
    query,
    kind,
    period,
    language,
    person,
    withVoices,
    peopleByEntry,
    tag,
    tagsOf,
  ]);

  const filtered =
    period !== 0 ||
    language !== "" ||
    person !== "" ||
    withVoices ||
    tag !== ANY_TAG;
  const clearFilters = () => {
    setPeriod(0);
    setLanguage("");
    setPerson("");
    setWithVoices(false);
    setTag(ANY_TAG);
  };
  const totals = useMemo(
    () => ({
      words: results.reduce((a, e) => a + e.words, 0),
      ms: results.reduce((a, e) => a + (e.duration_ms ?? 0), 0),
    }),
    [results],
  );

  const selected =
    data?.find((e) => e.entry_id === entryId) ?? results[0] ?? null;

  // Follow a selection made elsewhere (Dashboard, Participants).
  useEffect(() => {
    if (entryId !== null) {
      setSeek({ ms: seekMs, nonce: Date.now() });
      detailRef.current?.scrollIntoView({ block: "start", behavior: "smooth" });
    }
  }, [entryId, seekMs]);

  // Follow a tag opened from the Dashboard: only that filter counts.
  useEffect(() => {
    if (tagId === null) return;
    setKind("all");
    setQuery("");
    clearFilters();
    setTag(tagId);
    selectTag(null);
  }, [tagId, selectTag]);

  // The tag being filtered by was deleted.
  useEffect(() => {
    if (tag > 0 && tags.length > 0 && !tags.some((x) => x.id === tag)) {
      setTag(ANY_TAG);
    }
  }, [tag, tags]);

  useEffect(() => {
    setSpeakers(null);
    setPosition(0);
    setStatus(null);
    if (!selected?.has_speakers) return;
    let cancelled = false;
    commands.forkGetSpeakers(selected.entry_id).then((r) => {
      if (!cancelled && r.status === "ok") setSpeakers(r.data);
    });
    return () => {
      cancelled = true;
    };
  }, [selected?.entry_id, selected?.has_speakers]);

  const { lines, estimated } = useMemo(
    () =>
      selected ? linesOf(selected, speakers) : { lines: [], estimated: true },
    [selected, speakers],
  );

  const titleOf = (e: DashboardEvent) =>
    e.source_name ??
    t("fork.transcriptions.dictationOf", {
      date: dateTime.format(e.timestamp * 1000),
    });

  const nameOf = (speaker: number) =>
    speakerName(speakers, speaker, (n) => t("fork.participants.person", { n }));

  const exportText = (format: ExportFormat) =>
    selected
      ? formatExport(format, {
          title: titleOf(selected),
          timestamp: selected.timestamp,
          durationMs: selected.duration_ms,
          words: selected.words,
          language: selected.language,
          lines,
          estimated,
          speakerName: nameOf,
          dateLabel: fullDate.format(selected.timestamp * 1000),
          tags: tagsOf(selected.entry_id).map((x) => x.name),
          report: reports?.get(selected.entry_id) ?? null,
          reportText: (r) => reportToMarkdown(t, r),
          labels: {
            date: t("fork.transcriptions.export.date"),
            duration: t("fork.dashboard.recent.duration"),
            words: t("fork.dashboard.stats.words"),
            language: t("fork.dashboard.breakdown.languages"),
            tags: t("fork.insights.tags.title"),
            summary: t("fork.insights.summary.title"),
          },
        })
      : "";

  const copy = async () => {
    const ok = await copyToClipboard(exportText("txt"));
    setStatus(
      ok
        ? t("fork.transcriptions.copied")
        : t("fork.transcriptions.copyFailed"),
    );
  };

  const doExport = async () => {
    if (!selected) return;
    const stamp = new Date(selected.timestamp * 1000)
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

  const exportAll = async () => {
    const path = await save({
      defaultPath: `handy-transcricoes.${bulkFormat}`,
      filters: [{ name: bulkFormat.toUpperCase(), extensions: [bulkFormat] }],
    });
    if (!path) return;
    const content = formatBulk(
      bulkFormat,
      [...results].reverse().map((e) => ({
        title: titleOf(e),
        timestamp: e.timestamp,
        kind: e.kind,
        durationMs: e.duration_ms,
        words: e.words,
        language: e.language,
        people: peopleByEntry.get(e.entry_id) ?? [],
        tags: tagsOf(e.entry_id).map((x) => x.name),
        report: reports?.get(e.entry_id) ?? null,
        text: fullText(e),
      })),
      (ts) => fullDate.format(ts * 1000),
      (n) => t("fork.dashboard.stats.avgLengthValue", { value: number(n) }),
      (r) => reportToMarkdown(t, r),
    );
    const r = await commands.forkWriteTextFile(path, content);
    setStatus(
      r.status === "ok"
        ? t("fork.transcriptions.bulk.done", { count: results.length, path })
        : r.error,
    );
  };

  const selectClass =
    "text-xs bg-background border border-line rounded-md px-2 py-1";

  const hits = query.trim()
    ? lines.filter((l) => normalize(l.text).includes(normalize(query.trim())))
        .length
    : 0;

  return (
    <div className="max-w-3xl w-full mx-auto space-y-4">
      <div className="flex items-center justify-between px-4 gap-3 flex-wrap">
        <h1 className="text-lg font-semibold">
          {t("fork.transcriptions.title")}
        </h1>
        <div className="flex gap-1 bg-background border border-line rounded-lg p-0.5">
          {(["all", "dictation", "file"] as Kind[]).map((k) => (
            <button
              key={k}
              onClick={() => setKind(k)}
              className={`px-2.5 py-1 text-xs rounded-md cursor-pointer transition-colors ${
                kind === k
                  ? "bg-logo-primary/80 font-medium"
                  : "text-ink-2 hover:bg-line"
              }`}
            >
              {t(`fork.transcriptions.kind.${k}`)}
            </button>
          ))}
        </div>
      </div>

      <label className="flex items-center gap-2 mx-4 px-3 py-2 bg-background border border-line rounded-lg focus-within:border-logo-primary">
        <Search size={16} className="text-ink-3 shrink-0" />
        <input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={t("fork.transcriptions.searchPlaceholder")}
          aria-label={t("fork.transcriptions.search")}
          className="flex-1 bg-transparent outline-none text-sm"
        />
      </label>

      <div className="flex flex-wrap items-center gap-2 px-4">
        <select
          value={period}
          onChange={(e) => setPeriod(Number(e.target.value))}
          className={selectClass}
          aria-label={t("fork.transcriptions.filters.period")}
        >
          {PERIODS.map((d) => (
            <option key={d} value={d}>
              {d === 0
                ? t("fork.transcriptions.filters.anyTime")
                : d === 1
                  ? t("fork.transcriptions.filters.today")
                  : t("fork.transcriptions.filters.days", { count: d })}
            </option>
          ))}
        </select>
        {languages.length > 1 && (
          <select
            value={language}
            onChange={(e) => setLanguage(e.target.value)}
            className={selectClass}
            aria-label={t("fork.transcriptions.filters.language")}
          >
            <option value="">
              {t("fork.transcriptions.filters.anyLanguage")}
            </option>
            {languages.map((l) => (
              <option key={l} value={l}>
                {l}
              </option>
            ))}
          </select>
        )}
        {peopleList.length > 0 && (
          <select
            value={person}
            onChange={(e) => setPerson(e.target.value)}
            className={selectClass}
            aria-label={t("fork.transcriptions.filters.person")}
          >
            <option value="">{t("fork.transcriptions.filters.anyone")}</option>
            {peopleList.map((p) => (
              <option key={p.name} value={p.name}>
                {p.name}
              </option>
            ))}
          </select>
        )}
        {tags.length > 0 && (
          <select
            value={tag}
            onChange={(e) => setTag(Number(e.target.value))}
            className={selectClass}
            aria-label={t("fork.insights.tags.filter")}
          >
            <option value={ANY_TAG}>{t("fork.insights.tags.any")}</option>
            <option value={UNTAGGED}>{t("fork.insights.tags.untagged")}</option>
            {tags.map((x) => (
              <option key={x.id} value={x.id}>
                {x.name}
              </option>
            ))}
          </select>
        )}
        <label className="flex items-center gap-1.5 text-xs text-ink-2 cursor-pointer">
          <input
            type="checkbox"
            checked={withVoices}
            onChange={(e) => setWithVoices(e.target.checked)}
          />
          {t("fork.transcriptions.filters.withVoices")}
        </label>
        {filtered && (
          <button
            onClick={clearFilters}
            className="text-xs text-ink-3 underline cursor-pointer"
          >
            {t("fork.transcriptions.filters.clear")}
          </button>
        )}
        {tags.length > 0 && (
          <button
            onClick={() => setManagingTags(!managingTags)}
            aria-expanded={managingTags}
            className="text-xs text-ink-3 underline cursor-pointer"
          >
            {managingTags
              ? t("fork.insights.tags.done")
              : t("fork.insights.tags.manage")}
          </button>
        )}
      </div>

      {managingTags && tags.length > 0 && <TagManager events={data ?? []} />}

      {error && <p className="px-4 text-sm text-error">{error}</p>}

      <div className="space-y-2">
        <div className="px-4 flex flex-wrap items-center justify-between gap-2">
          <p className="text-xs text-ink-3">
            {t("fork.transcriptions.results", { count: results.length })}
            {results.length > 0 &&
              ` · ${t("fork.transcriptions.summary", {
                words: number(totals.words),
                duration: formatDuration(totals.ms),
              })}`}
          </p>
          {results.length > 0 && (
            <div
              className="flex items-center gap-1.5"
              title={t("fork.transcriptions.bulk.title", {
                count: results.length,
              })}
            >
              <select
                value={bulkFormat}
                onChange={(e) => setBulkFormat(e.target.value as BulkFormat)}
                className={selectClass}
                aria-label={t("fork.transcriptions.bulk.title", {
                  count: results.length,
                })}
              >
                {BULK_FORMATS.map((f) => (
                  <option key={f} value={f}>
                    {t(`fork.transcriptions.bulk.formats.${f}`)}
                  </option>
                ))}
              </select>
              <Button variant="secondary" size="sm" onClick={exportAll}>
                {t("fork.transcriptions.bulk.action")}
              </Button>
            </div>
          )}
        </div>
        <div className="bg-background border border-line rounded-lg max-h-72 overflow-y-auto divide-y divide-line">
          {results.length === 0 && (
            <p className="px-4 py-6 text-sm text-ink-3 text-center">
              {data && data.length === 0
                ? t("fork.dashboard.empty")
                : t("fork.transcriptions.nothingFound", { query })}
            </p>
          )}
          {results.slice(0, LIST_LIMIT).map((e) => {
            const text = fullText(e);
            const q = normalize(query.trim());
            const i = q ? normalize(text).indexOf(q) : -1;
            const snippet = i > 50 ? `…${text.slice(i - 40)}` : text;
            return (
              <button
                key={e.entry_id}
                onClick={() => select(e.entry_id)}
                className={`w-full text-start px-4 py-2 cursor-pointer transition-colors ${
                  selected?.entry_id === e.entry_id
                    ? "bg-logo-primary/20"
                    : "hover:bg-line/60"
                }`}
              >
                <p className="text-xs text-ink-3">
                  {dateTime.format(e.timestamp * 1000)} ·{" "}
                  {t(
                    `fork.transcriptions.kindOne.${e.kind === "file" ? "file" : "dictation"}`,
                  )}{" "}
                  ·{" "}
                  {t("fork.dashboard.stats.avgLengthValue", {
                    value: number(e.words),
                  })}
                  {e.has_speakers &&
                    ` · ${
                      peopleByEntry.get(e.entry_id)?.join(", ") ??
                      t("fork.transcriptions.voicesSeparated")
                    }`}
                </p>
                {e.source_name && (
                  <p className="text-sm font-medium truncate">
                    {highlight(e.source_name, query)}
                  </p>
                )}
                <p className="text-sm text-ink-2 line-clamp-2">
                  {text ? (
                    highlight(snippet, query)
                  ) : (
                    <span className="italic text-ink-3">
                      {t("fork.dashboard.recent.deleted")}
                    </span>
                  )}
                </p>
                {tagsOf(e.entry_id).length > 0 && (
                  <span className="flex flex-wrap gap-1 mt-1">
                    {tagsOf(e.entry_id).map((x) => (
                      <TagChip key={x.id} tag={x} />
                    ))}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </div>

      {selected && (
        <div
          ref={detailRef}
          className="bg-background border border-line rounded-lg scroll-mt-4"
        >
          <div className="px-4 py-3 space-y-3 border-b border-line">
            <h2 className="text-base font-semibold">{titleOf(selected)}</h2>
            <div className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-ink-3">
              <span>{fullDate.format(selected.timestamp * 1000)}</span>
              {selected.duration_ms !== null && (
                <span>{formatDuration(selected.duration_ms)}</span>
              )}
              <span>
                {t("fork.dashboard.stats.avgLengthValue", {
                  value: number(selected.words),
                })}
              </span>
              {selected.duration_ms ? (
                <span>
                  {t("fork.dashboard.stats.paceValue", {
                    value: number(
                      selected.words / (selected.duration_ms / 60000),
                    ),
                  })}
                </span>
              ) : null}
              {selected.language && <span>{selected.language}</span>}
              {selected.post_processed && (
                <span>{t("fork.dashboard.breakdown.postProcessed")}</span>
              )}
              {speakers && (
                <span>
                  {t("fork.participants.voices", {
                    count: speakers.num_speakers,
                  })}
                </span>
              )}
            </div>
            <EntryTags key={selected.entry_id} entryId={selected.entry_id} />
            <Player
              fileName={selected.file_name}
              durationMs={selected.duration_ms}
              seek={seek}
              onTime={setPosition}
            />
            <div className="flex flex-wrap items-center gap-2">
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
                className="text-sm bg-background border border-line rounded-md px-2 py-1"
                aria-label={t("fork.transcriptions.export.format")}
              >
                {EXPORT_FORMATS.map((f) => (
                  <option key={f} value={f}>
                    {t(`fork.transcriptions.export.formats.${f}`)}
                  </option>
                ))}
              </select>
              <Button
                variant="primary"
                size="sm"
                onClick={doExport}
                disabled={!lines.length}
              >
                {t("fork.transcriptions.export.action")}
              </Button>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => openParticipants(selected.entry_id)}
              >
                <span className="flex items-center gap-1">
                  <Users size={14} />
                  {selected.has_speakers
                    ? t("fork.transcriptions.seeParticipants")
                    : t("fork.transcriptions.separateVoices")}
                </span>
              </Button>
              {query.trim() && (
                <span className="text-xs text-ink-3">
                  {t("fork.transcriptions.hits", {
                    count: hits,
                    query: query.trim(),
                  })}
                </span>
              )}
            </div>
            {status && <p className="text-xs text-ink-2 break-all">{status}</p>}
          </div>

          {selected.text && (
            <div className="border-b border-line">
              <EntrySummary
                key={`${selected.entry_id}-${speakers?.created_at ?? 0}`}
                entryId={selected.entry_id}
                chars={selected.text.length}
              />
            </div>
          )}

          {estimated && lines.length > 1 && (
            <p className="px-4 pt-3 text-xs text-ink-3">
              {t("fork.transcriptions.estimatedTimes")}
            </p>
          )}
          <div className="divide-y divide-line">
            {lines.length === 0 && (
              <p className="px-4 py-6 text-sm text-ink-3 italic">
                {t("fork.dashboard.recent.deleted")}
              </p>
            )}
            {lines.map((l, i) => {
              const current = position >= l.startMs && position < l.endMs;
              return (
                <button
                  key={i}
                  onClick={() =>
                    setSeek({ ms: l.startMs + 10, nonce: Date.now() })
                  }
                  className={`w-full text-start px-4 py-2 flex gap-3 cursor-pointer transition-colors ${
                    current ? "bg-logo-primary/20" : "hover:bg-line/60"
                  }`}
                >
                  <span className="text-xs text-ink-3 tabular-nums w-12 shrink-0 pt-0.5">
                    {formatClock(l.startMs)}
                  </span>
                  <span className="flex-1">
                    {l.speaker !== null && (
                      <span className="flex items-center gap-1.5 text-xs font-medium">
                        <span
                          className="w-2 h-2 rounded-full"
                          style={{ background: speakerColor(l.speaker) }}
                        />
                        {nameOf(l.speaker)}
                      </span>
                    )}
                    <span className="text-sm">{highlight(l.text, query)}</span>
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
};
