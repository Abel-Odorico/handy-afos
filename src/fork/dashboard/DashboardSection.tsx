import React, { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, events, type DashboardEvent } from "@/bindings";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import "../i18n";
import { openTranscription } from "../shared/navigation";
import { DataTransfer } from "./DataTransfer";
import {
  formatDuration,
  rangeStart,
  summarize,
  TYPING_WPM,
  type RangeKey,
} from "./stats";

const RANGES: RangeKey[] = ["7d", "30d", "90d", "all"];
const RECENT_ROWS = 15;

const StatTile: React.FC<{ label: string; value: string; hint?: string }> = ({
  label,
  value,
  hint,
}) => (
  <div className="bg-background border border-line rounded-lg p-3" title={hint}>
    <p className="text-xs text-ink-3">{label}</p>
    <p className="text-xl font-semibold mt-1 tabular-nums">{value}</p>
  </div>
);

interface Bar {
  key: number;
  value: number;
  label: string;
  tooltip: string;
}

/** Single-series column chart; hovering a column shows its readout. */
const BarChart: React.FC<{
  bars: Bar[];
  /** Show an axis label on every n-th bar. */
  labelEvery: number;
  idleReadout: string;
}> = ({ bars, labelEvery, idleReadout }) => {
  const [hovered, setHovered] = useState<number | null>(null);
  const max = Math.max(1, ...bars.map((b) => b.value));
  const active = bars.find((b) => b.key === hovered);

  return (
    <div className="px-4 py-3">
      <p className="text-xs text-ink-3 h-4 mb-2 tabular-nums">
        {active ? active.tooltip : idleReadout}
      </p>
      <div
        className="flex items-end h-32 gap-0.5 border-b border-line"
        onMouseLeave={() => setHovered(null)}
      >
        {bars.map((bar) => (
          <div
            key={bar.key}
            className="flex-1 h-full flex items-end cursor-default"
            onMouseEnter={() => setHovered(bar.key)}
            aria-label={bar.tooltip}
          >
            <div
              className={`w-full rounded-t transition-opacity ${
                hovered === null || hovered === bar.key
                  ? "opacity-100"
                  : "opacity-50"
              } bg-logo-primary`}
              style={{
                height: bar.value > 0 ? `${(bar.value / max) * 100}%` : 0,
                minHeight: bar.value > 0 ? 2 : 0,
              }}
            />
          </div>
        ))}
      </div>
      <div className="flex gap-0.5 mt-1">
        {bars.map((bar, i) => (
          <p
            key={bar.key}
            className="flex-1 text-[10px] text-ink-3 text-center overflow-visible whitespace-nowrap"
          >
            {i % labelEvery === 0 ? bar.label : ""}
          </p>
        ))}
      </div>
    </div>
  );
};

export const DashboardSection: React.FC = () => {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [range, setRange] = useState<RangeKey>("30d");
  const [data, setData] = useState<DashboardEvent[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const start = useMemo(() => rangeStart(range), [range]);

  const load = useCallback(async () => {
    const result = await commands.getDashboardEvents(start);
    if (result.status === "ok") {
      setData(result.data);
      setError(null);
    } else {
      setError(result.error);
    }
  }, [start]);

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

  const recent = useMemo(
    () => (data ? [...data].reverse().slice(0, RECENT_ROWS) : []),
    [data],
  );

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <div className="flex items-center justify-between px-4">
        <h1 className="text-lg font-semibold">{t("fork.dashboard.title")}</h1>
        <div className="flex gap-1 bg-background border border-line rounded-lg p-0.5">
          {RANGES.map((r) => (
            <button
              key={r}
              onClick={() => setRange(r)}
              className={`px-2.5 py-1 text-xs rounded-md cursor-pointer transition-colors ${
                range === r
                  ? "bg-logo-primary/80 font-medium"
                  : "text-ink-2 hover:bg-line"
              }`}
            >
              {t(`fork.dashboard.range.${r}`)}
            </button>
          ))}
        </div>
      </div>

      {error && (
        <p className="px-4 text-sm text-error">
          {t("fork.dashboard.loadError", { error })}
        </p>
      )}

      {summary && summary.count === 0 && (
        <p className="px-4 text-sm text-ink-3">{t("fork.dashboard.empty")}</p>
      )}

      {summary && summary.count > 0 && (
        <>
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
            <StatTile
              label={t("fork.dashboard.stats.transcriptions")}
              value={number(summary.count)}
            />
            <StatTile
              label={t("fork.dashboard.stats.words")}
              value={number(summary.words)}
            />
            <StatTile
              label={t("fork.dashboard.stats.audio")}
              value={formatDuration(summary.audioMs)}
            />
            <StatTile
              label={t("fork.dashboard.stats.saved")}
              value={formatDuration(summary.savedMs)}
              hint={t("fork.dashboard.stats.savedHint", { wpm: TYPING_WPM })}
            />
            <StatTile
              label={t("fork.dashboard.stats.pace")}
              value={
                summary.pace !== null
                  ? t("fork.dashboard.stats.paceValue", {
                      value: number(summary.pace),
                    })
                  : "–"
              }
            />
            <StatTile
              label={t("fork.dashboard.stats.avgLength")}
              value={t("fork.dashboard.stats.avgLengthValue", {
                value: number(summary.avgWords),
              })}
            />
            <StatTile
              label={t("fork.dashboard.stats.activeDays")}
              value={number(summary.activeDays)}
            />
            <StatTile
              label={t("fork.dashboard.breakdown.postProcessed")}
              value={number(summary.postProcessed)}
            />
          </div>

          <SettingsGroup title={t("fork.dashboard.charts.perDay")}>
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
              labelEvery={Math.max(1, Math.ceil(summary.perDay.length / 7))}
              idleReadout={
                t("fork.dashboard.stats.words") + ": " + number(summary.words)
              }
            />
          </SettingsGroup>

          <SettingsGroup title={t("fork.dashboard.charts.perHour")}>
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
              idleReadout={
                t("fork.dashboard.stats.transcriptions") +
                ": " +
                number(summary.count)
              }
            />
          </SettingsGroup>

          <SettingsGroup title={t("fork.dashboard.breakdown.title")}>
            <div className="px-4 py-3 grid grid-cols-2 gap-4 text-sm">
              <div className="space-y-1">
                <div className="flex justify-between">
                  <span>{t("fork.dashboard.breakdown.dictation")}</span>
                  <span className="tabular-nums">
                    {number(summary.dictations)}
                  </span>
                </div>
                <div className="flex justify-between">
                  <span>{t("fork.dashboard.breakdown.file")}</span>
                  <span className="tabular-nums">{number(summary.files)}</span>
                </div>
              </div>
              <div className="space-y-1">
                <p className="text-xs text-ink-3">
                  {t("fork.dashboard.breakdown.languages")}
                </p>
                {summary.languages.slice(0, 5).map((l) => (
                  <div key={l.language ?? "?"} className="flex justify-between">
                    <span>
                      {l.language ??
                        t("fork.dashboard.breakdown.unknownLanguage")}
                    </span>
                    <span className="tabular-nums">{number(l.count)}</span>
                  </div>
                ))}
              </div>
            </div>
          </SettingsGroup>

          <SettingsGroup
            title={t("fork.dashboard.recent.title")}
            description={t("fork.dashboard.recent.hint")}
          >
            <div className="overflow-x-auto">
              <table className="w-full text-sm">
                <thead>
                  <tr className="text-xs text-ink-3 text-start">
                    <th className="px-4 py-2 text-start font-medium">
                      {t("fork.dashboard.recent.when")}
                    </th>
                    <th className="px-2 py-2 text-end font-medium">
                      {t("fork.dashboard.recent.duration")}
                    </th>
                    <th className="px-2 py-2 text-end font-medium">
                      {t("fork.dashboard.recent.words")}
                    </th>
                    <th className="px-2 py-2 text-end font-medium">
                      {t("fork.dashboard.recent.pace")}
                    </th>
                    <th className="px-4 py-2 text-start font-medium">
                      {t("fork.dashboard.recent.text")}
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {recent.map((e) => (
                    <tr
                      key={e.entry_id}
                      onClick={() => openTranscription(e.entry_id)}
                      className="border-t border-line align-top cursor-pointer hover:bg-line/60"
                    >
                      <td className="px-4 py-2 whitespace-nowrap text-ink-2">
                        {dateTimeFormat.format(e.timestamp * 1000)}
                        {e.kind === "file" && (
                          <span className="ms-1 text-xs text-ink-3">
                            ({t("fork.dashboard.breakdown.file")})
                          </span>
                        )}
                      </td>
                      <td className="px-2 py-2 text-end tabular-nums whitespace-nowrap">
                        {e.duration_ms !== null
                          ? formatDuration(e.duration_ms)
                          : "–"}
                      </td>
                      <td className="px-2 py-2 text-end tabular-nums">
                        {number(e.words)}
                      </td>
                      <td className="px-2 py-2 text-end tabular-nums">
                        {e.duration_ms
                          ? number(e.words / (e.duration_ms / 60000))
                          : "–"}
                      </td>
                      <td className="px-4 py-2 text-ink-2">
                        {e.preview ?? (
                          <span className="italic text-ink-3">
                            {t("fork.dashboard.recent.deleted")}
                          </span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </SettingsGroup>

          <p className="px-4 text-xs text-ink-3">{t("fork.dashboard.note")}</p>
        </>
      )}

      <DataTransfer />
    </div>
  );
};
