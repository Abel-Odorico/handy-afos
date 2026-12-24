import React, { useCallback, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { commands, type WeekOverview } from "@/bindings";
import "./i18n";
import { SummaryCard } from "./SummaryCard";
import { useSummariesChanged } from "./stores";
import { weekAt } from "./week";

/** The Dashboard's week in review, one week at a time. */
export const WeekSummary: React.FC<{
  /** Changes when the log does, to read the week again. */
  revision: unknown;
}> = ({ revision }) => {
  const { t, i18n } = useTranslation();
  const [back, setBack] = useState(0);
  const week = useMemo(() => weekAt(new Date(), back), [back]);
  const [overview, setOverview] = useState<WeekOverview | null>(null);
  const latest = useRef(0);

  const reload = useCallback(async () => {
    const request = ++latest.current;
    const r = await commands.forkGetWeek(week.key, week.start, week.end);
    if (request === latest.current && r.status === "ok") setOverview(r.data);
    // `revision` is what makes this run again.
  }, [week, revision]);
  useSummariesChanged(reload);

  const day = new Intl.DateTimeFormat(i18n.language, {
    day: "numeric",
    month: "short",
  });
  const move = (by: number) => {
    setOverview(null);
    setBack(back + by);
  };
  const arrow =
    "p-1 rounded-md cursor-pointer hover:bg-line disabled:opacity-30 disabled:cursor-default";
  const conversations = overview?.conversations ?? 0;

  const days = day.formatRange(week.start * 1000, week.end * 1000 - 1);

  return (
    <section className="space-y-3">
      <div className="flex items-center gap-1">
        <h2
          className="flex-1 text-base font-semibold"
          title={t("fork.insights.week.description")}
        >
          {t("fork.insights.week.title")}
        </h2>
        <button
          onClick={() => move(1)}
          className={arrow}
          aria-label={t("fork.insights.week.previous")}
        >
          <ChevronLeft size={16} />
        </button>
        <span className="text-xs text-ink-2 tabular-nums">{days}</span>
        <button
          onClick={() => move(-1)}
          disabled={back === 0}
          className={arrow}
          aria-label={t("fork.insights.week.next")}
        >
          <ChevronRight size={16} />
        </button>
      </div>
      {overview && (
        <SummaryCard
          key={week.key}
          summary={overview.summary}
          subject={{
            title: t("fork.insights.week.subject", { days }),
            detail: "",
          }}
          chars={overview.chars}
          onMake={async () => {
            const r = await commands.forkSummarizeWeek(
              week.key,
              week.start,
              week.end,
            );
            await reload();
            return r.status === "ok" ? null : r.error;
          }}
          makeLabel={t("fork.insights.week.make")}
          emptyText={
            conversations === 0
              ? t("fork.insights.week.empty")
              : t("fork.insights.week.none", { count: conversations })
          }
          outdatedText={t("fork.insights.week.outdated")}
        />
      )}
    </section>
  );
};
