import React, { useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { HistoryEntry } from "@/bindings";
import { monthOf } from "../shared/format";
import { MonthFilter, useMonthLabel } from "../shared/MonthFilter";
import { navigate, useForkSelection } from "../shared/navigation";
import { useForkEvents } from "../shared/useForkEvents";

/**
 * The History tab's month filter. History keeps only the latest entries, so it
 * also says how many of the month's conversations are only in Transcriptions.
 */
export const HistoryMonth: React.FC<{
  shown: HistoryEntry[];
  searching: boolean;
}> = ({ shown, searching }) => {
  const { t } = useTranslation();
  const month = useForkSelection((s) => s.month);
  const label = useMonthLabel();
  const { data } = useForkEvents(null);
  const timestamps = useMemo(
    () => [...(data ?? []), ...shown].map((e) => e.timestamp),
    [data, shown],
  );
  const elsewhere = useMemo(() => {
    if (!month || !data) return 0;
    const here = new Set(shown.map((e) => e.id));
    return data.filter(
      (e) =>
        e.preview !== null &&
        monthOf(e.timestamp) === month &&
        !here.has(e.entry_id),
    ).length;
  }, [data, month, shown]);

  return (
    <div className="px-4 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-ink-2">
      <MonthFilter timestamps={timestamps} />
      {month && !searching && (
        <span role="status">
          {shown.length === 0
            ? t("fork.months.historyNone", { month: label(month) })
            : t("fork.months.historyCount", { count: shown.length })}
          {elsewhere > 0 && (
            <>
              {" "}
              {t(
                shown.length === 0
                  ? "fork.months.onlyThere"
                  : "fork.months.elsewhere",
                { count: elsewhere },
              )}{" "}
              <button
                type="button"
                onClick={() => navigate("transcriptions")}
                className="underline cursor-pointer hover:text-logo-primary"
              >
                {t("fork.months.seeThere")}
              </button>
            </>
          )}
        </span>
      )}
    </div>
  );
};
