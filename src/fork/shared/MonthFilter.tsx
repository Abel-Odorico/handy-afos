import React, { useMemo } from "react";
import { useTranslation } from "react-i18next";
import "../i18n";
import { monthOf, monthStart } from "./format";
import { useForkSelection } from "./navigation";

export const selectClass =
  "text-xs bg-background border border-line rounded-md px-2 py-1";

/** Names a month: "dezembro de 2026". */
export function useMonthLabel() {
  const { i18n } = useTranslation();
  return useMemo(() => {
    const format = new Intl.DateTimeFormat(i18n.language, {
      month: "long",
      year: "numeric",
    });
    return (month: string) => format.format(monthStart(month));
  }, [i18n.language]);
}

/** The months with something in them, newest first, as a select's options. */
export const MonthOptions: React.FC<{ timestamps: number[] }> = ({
  timestamps,
}) => {
  const { t } = useTranslation();
  const label = useMonthLabel();
  const chosen = useForkSelection((s) => s.month);
  const months = useMemo(() => {
    const found = new Set(timestamps.map(monthOf));
    // The chosen one stays listed even after its last conversation is gone.
    if (chosen) found.add(chosen);
    return [...found].sort().reverse();
  }, [timestamps, chosen]);
  if (months.length === 0) return null;
  return (
    <optgroup label={t("fork.months.group")}>
      {months.map((m) => (
        <option key={m} value={m}>
          {label(m)}
        </option>
      ))}
    </optgroup>
  );
};

/** Picks the month that History, Transcriptions and Participants all show. */
export const MonthFilter: React.FC<{ timestamps: number[] }> = ({
  timestamps,
}) => {
  const { t } = useTranslation();
  const { month, setMonth } = useForkSelection();
  return (
    <select
      value={month}
      onChange={(e) => setMonth(e.target.value)}
      className={selectClass}
      aria-label={t("fork.months.filter")}
    >
      <option value="">{t("fork.transcriptions.filters.anyTime")}</option>
      <MonthOptions timestamps={timestamps} />
    </select>
  );
};
