import React, {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { save } from "@tauri-apps/plugin-dialog";
import { ChevronRight, FilePlus, Search, Users } from "lucide-react";
import { commands, type DashboardEvent } from "@/bindings";
import { Button } from "@/components/ui/Button";
import {
  pickAndTranscribeFiles,
  useFileReadsStore,
} from "@/components/settings/history/transcribeFiles";
import { useTranscriptionJobsStore } from "@/stores/transcriptionJobsStore";
import "../i18n";
import { useForkEvents } from "../shared/useForkEvents";
import { navigate, useForkSelection } from "../shared/navigation";
import { formatDuration, monthOf, normalize } from "../shared/format";
import {
  MonthOptions,
  selectClass,
  useMonthLabel,
} from "../shared/MonthFilter";
import { useSeparations } from "../participants/separations";
import { BULK_FORMATS, formatBulk, type BulkFormat } from "./exportFormats";
import { highlight } from "./highlight";
import { Reader } from "./Reader";
import { summarize, usePeople } from "../shared/usePeople";
import { TagChip, TagManager } from "../insights/Tags";
import { reportToMarkdown, useReports, useTags } from "../insights/stores";

type Kind = "all" | "dictation" | "file";
/** Days back; 0 = any time, 1 = today. */
const PERIODS = [0, 1, 7, 30, 90];
/** Tells a period from a month in the date filter. */
const DAYS = "days:";
/** Rows shown at first, and added by "Show more". */
const PAGE = 50;
/** More than fits in a row's two lines. */
const SNIPPET_CHARS = 400;
/** Tag filter: no filter, or conversations without tags; else a tag id. */
const ANY_TAG = 0;
const UNTAGGED = -1;

const fullText = (e: DashboardEvent) => e.text ?? e.preview ?? "";

export const TranscriptionsSection: React.FC = () => {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const { data, error, reload } = useForkEvents(null);
  const { entryId, seekMs, select, close, tagId, selectTag, month, setMonth } =
    useForkSelection();
  const monthLabel = useMonthLabel();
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
  const timestamps = useMemo(
    () => (data ?? []).map((e) => e.timestamp),
    [data],
  );
  const [limit, setLimit] = useState(PAGE);
  const [expanded, setExpanded] = useState(false);
  const jobs = useTranscriptionJobsStore((s) => Object.keys(s.jobs).length);
  const reads = useFileReadsStore((s) => s.reads.length);
  const { finished } = useSeparations();
  const [status, setStatus] = useState<string | null>(null);
  const list = useRef<HTMLDivElement>(null);
  /** Where the list was scrolled to when a transcription was opened. */
  const scrolled = useRef(0);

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
          (!month || monthOf(e.timestamp) === month) &&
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
    month,
    language,
    person,
    withVoices,
    peopleByEntry,
    tag,
    tagsOf,
  ]);

  const filtered =
    period !== 0 ||
    month !== "" ||
    language !== "" ||
    person !== "" ||
    withVoices ||
    tag !== ANY_TAG;
  const clearFilters = () => {
    setPeriod(0);
    setMonth("");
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
    entryId === null
      ? null
      : (data?.find((e) => e.entry_id === entryId) ?? null);
  const place = results.findIndex((e) => e.entry_id === entryId);

  // Voices were separated here or in another tab.
  const seen = useRef(finished);
  useEffect(() => {
    if (seen.current === finished) return;
    seen.current = finished;
    reload();
  }, [finished, reload]);

  const scroller = () => list.current?.closest(".overflow-y-auto");
  const open = (id: number) => {
    scrolled.current = scroller()?.scrollTop ?? 0;
    setStatus(null);
    select(id);
  };
  const back = useCallback(() => {
    setExpanded(false);
    close();
  }, [close]);
  const isOpen = selected !== null;
  useLayoutEffect(() => {
    if (!isOpen) scroller()?.scrollTo({ top: scrolled.current });
  }, [isOpen]);

  // A new search or filter starts from the first results.
  useEffect(
    () => setLimit(PAGE),
    [query, kind, period, month, language, person, withVoices, tag],
  );

  const pickFile = async () => {
    try {
      await pickAndTranscribeFiles();
    } catch (e) {
      console.error("Failed to pick a file to transcribe:", e);
      setStatus(t("fork.transcriptions.transcribeFailed"));
    }
  };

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

  const titleOf = (e: DashboardEvent) =>
    e.source_name ??
    t("fork.transcriptions.dictationOf", {
      date: dateTime.format(e.timestamp * 1000),
    });

  const titleById = (id: number) => {
    const e = data?.find((d) => d.entry_id === id);
    return e ? titleOf(e) : `#${id}`;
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

  if (selected) {
    return (
      <Reader
        key={selected.entry_id}
        event={selected}
        title={titleOf(selected)}
        titleById={titleById}
        seekMs={seekMs}
        query={query}
        place={place}
        count={results.length}
        expanded={expanded}
        onExpand={setExpanded}
        onMove={(by) => {
          const to = results[place + by];
          if (to) select(to.entry_id);
        }}
        onOpen={select}
        onBack={back}
      />
    );
  }

  const working = jobs + reads;

  return (
    <div ref={list} className="max-w-3xl w-full mx-auto space-y-4">
      <div className="flex items-center justify-between px-4 gap-3 flex-wrap">
        <h1 className="text-lg font-semibold">
          {t("fork.transcriptions.title")}
        </h1>
        <Button
          size="sm"
          onClick={pickFile}
          className="flex items-center gap-2 me-auto"
        >
          <FilePlus size={16} />
          {t("fork.transcriptions.transcribeFile")}
        </Button>
        <div className="flex gap-1 bg-background border border-line rounded-lg p-0.5">
          {(["all", "dictation", "file"] as Kind[]).map((k) => (
            <button
              key={k}
              onClick={() => setKind(k)}
              className={`px-2.5 py-1 text-xs rounded-md cursor-pointer transition-colors ${
                kind === k
                  ? "bg-background-ui text-white font-medium"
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
          value={month || `${DAYS}${period}`}
          onChange={(e) => {
            const { value } = e.target;
            const days = value.startsWith(DAYS);
            setPeriod(days ? Number(value.slice(DAYS.length)) : 0);
            setMonth(days ? "" : value);
          }}
          className={selectClass}
          aria-label={t("fork.transcriptions.filters.period")}
        >
          {PERIODS.map((d) => (
            <option key={d} value={`${DAYS}${d}`}>
              {d === 0
                ? t("fork.transcriptions.filters.anyTime")
                : d === 1
                  ? t("fork.transcriptions.filters.today")
                  : t("fork.transcriptions.filters.days", { count: d })}
            </option>
          ))}
          <MonthOptions timestamps={timestamps} />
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
      {working > 0 && (
        <p
          className="mx-4 px-3 py-2 rounded-lg bg-logo-primary/15 text-sm flex flex-wrap items-center gap-2"
          role="status"
        >
          {t("fork.transcriptions.working", { count: working })}
          <button
            onClick={() => navigate("history")}
            className="underline cursor-pointer"
          >
            {t("fork.transcriptions.seeProgress")}
          </button>
        </p>
      )}
      {status && (
        <p className="px-4 text-sm text-ink-2 break-all" role="status">
          {status}
        </p>
      )}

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
        <div className="bg-background border border-line rounded-lg divide-y divide-line">
          {results.length === 0 &&
            data &&
            (data.length === 0 ? (
              <div className="px-4 py-8 text-center space-y-1">
                <p className="text-base font-medium">
                  {t("fork.transcriptions.emptyTitle")}
                </p>
                <p className="text-sm text-ink-2">
                  {t("fork.transcriptions.emptyHint")}
                </p>
              </div>
            ) : (
              <p className="px-4 py-6 text-sm text-ink-2 text-center">
                {query.trim()
                  ? t("fork.transcriptions.nothingFound", { query })
                  : month
                    ? t("fork.months.none", { month: monthLabel(month) })
                    : t("fork.transcriptions.nothingMatches")}
              </p>
            ))}
          {results.slice(0, limit).map((e) => {
            const text = fullText(e);
            const q = normalize(query.trim());
            const i = q ? normalize(text).indexOf(q) : -1;
            const snippet = i > 50 ? `…${text.slice(i - 40)}` : text;
            const names = peopleByEntry.get(e.entry_id);
            return (
              <button
                key={e.entry_id}
                onClick={() => open(e.entry_id)}
                className="group w-full text-start px-4 py-3 flex items-center gap-3 cursor-pointer transition-colors hover:bg-line/60"
              >
                <span className="flex-1 min-w-0 space-y-1">
                  {e.source_name && (
                    <span className="block text-base font-semibold truncate">
                      {highlight(e.source_name, query)}
                    </span>
                  )}
                  <span
                    className={`line-clamp-2 ${
                      e.source_name ? "text-sm text-ink-2" : "text-base"
                    }`}
                  >
                    {text ? (
                      highlight(snippet.slice(0, SNIPPET_CHARS), query)
                    ) : (
                      <span className="italic text-ink-3">
                        {t("fork.dashboard.recent.deleted")}
                      </span>
                    )}
                  </span>
                  <span className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-ink-2">
                    <span>
                      {[
                        dateTime.format(e.timestamp * 1000),
                        t(
                          `fork.transcriptions.kindOne.${e.kind === "file" ? "file" : "dictation"}`,
                        ),
                        e.duration_ms !== null && formatDuration(e.duration_ms),
                        t("fork.dashboard.stats.avgLengthValue", {
                          value: number(e.words),
                        }),
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                    </span>
                    {e.has_speakers && (
                      <span className="flex items-center gap-1 font-medium text-text">
                        <Users size={13} className="shrink-0" />
                        {names?.join(", ") ??
                          t("fork.transcriptions.voicesSeparated")}
                      </span>
                    )}
                    {tagsOf(e.entry_id).map((x) => (
                      <TagChip key={x.id} tag={x} />
                    ))}
                  </span>
                </span>
                <span className="shrink-0 flex items-center gap-0.5 text-xs text-ink-3 group-hover:text-text">
                  {t("fork.transcriptions.open")}
                  <ChevronRight size={16} />
                </span>
              </button>
            );
          })}
        </div>
        {results.length > limit && (
          <div className="text-center">
            <Button
              variant="secondary"
              size="sm"
              onClick={() => setLimit(limit + PAGE)}
            >
              {t("fork.transcriptions.more", { count: results.length - limit })}
            </Button>
          </div>
        )}
      </div>
    </div>
  );
};
