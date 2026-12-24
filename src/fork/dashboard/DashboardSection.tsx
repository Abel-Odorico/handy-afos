import React, { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, events, type DashboardEvent } from "@/bindings";
import "../i18n";
import {
  navigate,
  openParticipants,
  openTranscription,
  useForkSelection,
} from "../shared/navigation";
import { Fold } from "../shared/Fold";
import { SPEAKER_COLORS } from "../shared/format";
import { summarize as summarizePeople, usePeople } from "../shared/usePeople";
import { IphoneSection } from "../iphone/IphoneSection";
import { TagBreakdown } from "../insights/Tags";
import { WeekSummary } from "../insights/WeekSummary";
import { SuggestionsFold } from "../suggest/SuggestionsFold";
import { SyncSection } from "../sync/SyncSection";
import { BarChart } from "./BarChart";
import { DataTransfer } from "./DataTransfer";
import { WeekHeatmap } from "./WeekHeatmap";
import {
  change,
  formatDuration,
  previousRangeStart,
  RANGE_DAYS,
  rangeStart,
  streaks,
  summarize,
  TYPING_WPM,
  weekHourGrid,
  type RangeKey,
} from "./stats";

const RANGES: RangeKey[] = ["7d", "30d", "90d", "all"];
const RECENT_ROWS = 5;

/** Relative change vs the previous period: "▲ 12%". */
const Delta: React.FC<{ value: number | null; hint?: string }> = ({
  value,
  hint,
}) => {
  if (value === null) return null;
  const percent = Math.round(Math.abs(value) * 100);
  return (
    <span className="text-xs text-ink-2 tabular-nums" title={hint}>
      <span aria-hidden>{percent === 0 ? "=" : value > 0 ? "▲" : "▼"}</span>{" "}
      <span className="sr-only">{value < 0 && percent > 0 ? "-" : ""}</span>
      {percent}%
    </span>
  );
};

const Figure: React.FC<{
  label: string;
  value: string;
  hint?: string;
  delta?: number | null;
  deltaHint?: string;
}> = ({ label, value, hint, delta = null, deltaHint }) => (
  <div title={hint}>
    <p className="text-xs text-ink-3">{label}</p>
    <p className="mt-0.5 text-lg font-semibold tabular-nums">{value}</p>
    <Delta value={delta} hint={deltaHint} />
  </div>
);

export const DashboardSection: React.FC = () => {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [range, setRange] = useState<RangeKey>("30d");
  const [all, setAll] = useState<DashboardEvent[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const people = usePeople();

  const start = useMemo(() => rangeStart(range), [range]);
  const prevStart = useMemo(() => previousRangeStart(range), [range]);
  const data = useMemo(
    () =>
      all ? all.filter((e) => start === null || e.timestamp >= start) : null,
    [all, start],
  );
  const previous = useMemo(
    () =>
      all && prevStart !== null && start !== null
        ? summarize(
            all.filter((e) => e.timestamp >= prevStart && e.timestamp < start),
            prevStart,
          )
        : null,
    [all, prevStart, start],
  );
  const streak = useMemo(() => (all ? streaks(all) : null), [all]);
  const grid = useMemo(() => (data ? weekHourGrid(data) : null), [data]);
  const topPeople = useMemo(
    () => summarizePeople(people, start).slice(0, 6),
    [people, start],
  );

  const load = useCallback(async () => {
    // Everything: the period, the one before it, and the streak.
    const result = await commands.getDashboardEvents(null);
    if (result.status === "ok") {
      setAll(result.data);
      setError(null);
    } else {
      setError(result.error);
    }
  }, []);

  useEffect(() => {
    load();
    // The log is written from the same history events; give it a moment.
    let timer: ReturnType<typeof setTimeout> | undefined;
    const unlisten = events.historyUpdatePayload.listen(() => {
      clearTimeout(timer);
      timer = setTimeout(load, 300);
    });
    return () => {
      clearTimeout(timer);
      unlisten.then((fn) => fn());
    };
  }, [load]);

  const summary = useMemo(
    () => (data ? summarize(data, start) : null),
    [data, start],
  );

  const deltaHint =
    RANGE_DAYS[range] !== null
      ? t("fork.dashboard.vsPrevious", { days: RANGE_DAYS[range] })
      : undefined;
  const delta = (pick: (s: NonNullable<typeof previous>) => number) =>
    summary && previous ? change(pick(summary), pick(previous)) : null;

  const number = (n: number, digits = 0) =>
    new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(n);

  const dayFormat = new Intl.DateTimeFormat(locale, {
    day: "numeric",
    month: "short",
  });
  const dateTimeFormat = new Intl.DateTimeFormat(locale, {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  });

  const wordsDelta = delta((s) => s.words);
  const details: [string, string][] = summary
    ? [
        [
          t("fork.dashboard.stats.pace"),
          summary.pace !== null
            ? t("fork.dashboard.stats.paceValue", {
                value: number(summary.pace),
              })
            : "–",
        ],
        [
          t("fork.dashboard.stats.avgLength"),
          t("fork.dashboard.stats.avgLengthValue", {
            value: number(summary.avgWords),
          }),
        ],
        [t("fork.dashboard.stats.activeDays"), number(summary.activeDays)],
        [
          t("fork.dashboard.streak.record"),
          t("fork.dashboard.streak.value", { count: streak?.best ?? 0 }),
        ],
        [t("fork.dashboard.breakdown.dictation"), number(summary.dictations)],
        [t("fork.dashboard.breakdown.file"), number(summary.files)],
        [
          t("fork.dashboard.breakdown.postProcessed"),
          number(summary.postProcessed),
        ],
        [
          t("fork.dashboard.breakdown.languages"),
          summary.languages
            .slice(0, 5)
            .map(
              (l) =>
                `${l.language ?? t("fork.dashboard.breakdown.unknownLanguage")} ${number(l.count)}`,
            )
            .join(", "),
        ],
      ]
    : [];

  const recent = useMemo(
    () => (data ? [...data].reverse().slice(0, RECENT_ROWS) : []),
    [data],
  );

  return (
    <div className="max-w-3xl w-full mx-auto px-4 space-y-8">
      <div className="flex items-center justify-between">
        <h1 className="text-xl font-semibold">{t("fork.dashboard.title")}</h1>
        <div className="flex gap-1">
          {RANGES.map((r) => (
            <button
              key={r}
              onClick={() => setRange(r)}
              aria-pressed={range === r}
              className={`px-2.5 py-1 text-xs rounded-full cursor-pointer transition-colors ${
                range === r
                  ? "bg-line text-text font-medium"
                  : "text-ink-3 hover:text-text"
              }`}
            >
              {t(`fork.dashboard.range.${r}`)}
            </button>
          ))}
        </div>
      </div>

      {error && (
        <p className="text-sm text-error">
          {t("fork.dashboard.loadError", { error })}
        </p>
      )}

      {summary && summary.count === 0 && (
        <p className="text-sm text-ink-3">{t("fork.dashboard.empty")}</p>
      )}

      {summary && summary.count > 0 && (
        <>
          <section className="space-y-5">
            <div>
              <p className="text-xs text-ink-3">
                {t("fork.dashboard.stats.words")}
              </p>
              <p className="flex flex-wrap items-baseline gap-x-3">
                <span className="font-display text-4xl font-semibold tracking-tight">
                  {number(summary.words)}
                </span>
                {deltaHint && wordsDelta !== null && (
                  <span className="text-xs text-ink-3">
                    <Delta value={wordsDelta} /> {deltaHint}
                  </span>
                )}
              </p>
            </div>
            <BarChart
              bars={summary.perDay.map((d) => ({
                key: d.date,
                value: d.words,
                label: dayFormat.format(d.date),
                tooltip: t("fork.dashboard.charts.dayTooltip", {
                  date: dayFormat.format(d.date),
                  words: number(d.words),
                  count: d.count,
                }),
              }))}
              labelEvery={Math.max(1, Math.ceil(summary.perDay.length / 5))}
              idleReadout={t("fork.dashboard.charts.perDay")}
            />
            <div className="grid grid-cols-2 sm:grid-cols-4 gap-4">
              <Figure
                label={t("fork.dashboard.stats.transcriptions")}
                value={number(summary.count)}
                delta={delta((s) => s.count)}
                deltaHint={deltaHint}
              />
              <Figure
                label={t("fork.dashboard.stats.audio")}
                value={formatDuration(summary.audioMs)}
                delta={delta((s) => s.audioMs)}
                deltaHint={deltaHint}
              />
              <Figure
                label={t("fork.dashboard.stats.saved")}
                value={formatDuration(summary.savedMs)}
                hint={t("fork.dashboard.stats.savedHint", { wpm: TYPING_WPM })}
                delta={delta((s) => s.savedMs)}
                deltaHint={deltaHint}
              />
              <Figure
                label={t("fork.dashboard.streak.title")}
                value={t("fork.dashboard.streak.value", {
                  count: streak?.current ?? 0,
                })}
                hint={t("fork.dashboard.streak.best", {
                  best: t("fork.dashboard.streak.value", {
                    count: streak?.best ?? 0,
                  }),
                })}
              />
            </div>
          </section>

          <SuggestionsFold />

          <div className="border-t border-line pt-6">
            <WeekSummary revision={all} />
          </div>

          <section className="border-t border-line pt-6 space-y-1">
            <div className="flex items-baseline justify-between">
              <h2 className="text-base font-semibold">
                {t("fork.dashboard.recent.title")}
              </h2>
              <button
                onClick={() => {
                  useForkSelection.getState().close();
                  navigate("transcriptions");
                }}
                className="text-xs text-logo-primary hover:underline cursor-pointer"
              >
                {t("fork.dashboard.recent.all")}
              </button>
            </div>
            <ul className="divide-y divide-line">
              {recent.map((e) => (
                <li key={e.entry_id}>
                  <button
                    onClick={() => openTranscription(e.entry_id)}
                    className="w-full py-2.5 flex items-baseline gap-4 text-start cursor-pointer group"
                  >
                    <span className="flex-1 min-w-0 truncate text-sm group-hover:text-logo-primary transition-colors">
                      {e.source_name ?? e.preview ?? (
                        <span className="italic text-ink-3">
                          {t("fork.dashboard.recent.deleted")}
                        </span>
                      )}
                    </span>
                    <span className="shrink-0 text-xs text-ink-3 tabular-nums">
                      {e.duration_ms !== null &&
                        `${formatDuration(e.duration_ms)} · `}
                      {dateTimeFormat.format(e.timestamp * 1000)}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          </section>
        </>
      )}

      <div className="border-y border-line divide-y divide-line">
        {summary && data && summary.count > 0 && (
          <>
            <Fold id="when" title={t("fork.dashboard.heatmap.title")}>
              <BarChart
                bars={summary.perHour.map((h) => ({
                  key: h.hour,
                  value: h.count,
                  label: String(h.hour),
                  tooltip: t("fork.dashboard.charts.hourTooltip", {
                    hour: h.hour,
                    count: h.count,
                    words: number(h.words),
                  }),
                }))}
                labelEvery={3}
                idleReadout={t("fork.dashboard.charts.perHour")}
              />
              {grid && (
                <WeekHeatmap
                  grid={grid}
                  locale={locale}
                  idleReadout={t("fork.dashboard.heatmap.idle")}
                  tooltip={(day, hour, count) =>
                    t("fork.dashboard.heatmap.tooltip", { day, hour, count })
                  }
                />
              )}
            </Fold>
            {topPeople.length > 0 && (
              <Fold
                id="people"
                title={t("fork.dashboard.people.title")}
                description={t("fork.dashboard.people.hint")}
              >
                <div className="space-y-2">
                  {topPeople.map((p, i) => (
                    <button
                      key={p.name}
                      onClick={() =>
                        openParticipants(
                          [...p.appearances].sort(
                            (a, b) => b.timestamp - a.timestamp,
                          )[0].entry_id,
                        )
                      }
                      className="w-full flex items-center gap-3 text-start cursor-pointer group"
                    >
                      <span className="w-24 shrink-0 text-sm truncate group-hover:underline">
                        {p.name}
                      </span>
                      <span className="flex-1 h-2 rounded-full bg-line overflow-hidden">
                        <span
                          className="block h-full rounded-full"
                          style={{
                            width: `${(p.talkMs / topPeople[0].talkMs) * 100}%`,
                            background:
                              SPEAKER_COLORS[i % SPEAKER_COLORS.length],
                          }}
                        />
                      </span>
                      <span className="w-36 shrink-0 text-end text-xs text-ink-2 tabular-nums">
                        {formatDuration(p.talkMs)} ·{" "}
                        {t("fork.dashboard.people.recordings", {
                          count: p.recordings,
                        })}
                      </span>
                    </button>
                  ))}
                </div>
              </Fold>
            )}
            <TagBreakdown events={data} />
            <Fold
              id="numbers"
              title={t("fork.dashboard.breakdown.title")}
              description={t("fork.dashboard.note")}
            >
              <dl className="grid grid-cols-2 gap-x-8 text-sm">
                {details.map(([label, value]) => (
                  <div
                    key={label}
                    className="flex justify-between gap-3 py-1.5 border-b border-line"
                  >
                    <dt className="text-ink-2">{label}</dt>
                    <dd className="tabular-nums">{value}</dd>
                  </div>
                ))}
              </dl>
            </Fold>
          </>
        )}
        <IphoneSection />
        <SyncSection />
        <DataTransfer />
      </div>
    </div>
  );
};
