import React, { useCallback, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type Summary } from "@/bindings";
import "./i18n";
import { SummaryCard } from "./SummaryCard";
import { useSummariesChanged } from "./stores";

/**
 * A conversation's summary. Give it a `key` that changes with the
 * conversation and its voices, so that it reloads with them.
 */
export const EntrySummary: React.FC<{ entryId: number; chars: number }> = ({
  entryId,
  chars,
}) => {
  const { t } = useTranslation();
  const [summary, setSummary] = useState<Summary | null>(null);
  const latest = useRef(0);

  const reload = useCallback(async () => {
    const request = ++latest.current;
    const r = await commands.forkGetSummary(entryId);
    if (request === latest.current && r.status === "ok") setSummary(r.data);
  }, [entryId]);
  useSummariesChanged(reload);

  return (
    <section aria-label={t("fork.insights.summary.title")}>
      <h3 className="px-4 pt-3 text-xs font-medium text-ink-3 uppercase tracking-wide">
        {t("fork.insights.summary.title")}
      </h3>
      <SummaryCard
        summary={summary}
        entryId={entryId}
        chars={chars}
        onMake={async () => {
          const r = await commands.forkSummarize(entryId);
          await reload();
          return r.status === "ok" ? null : r.error;
        }}
        onRemove={() => commands.forkDeleteSummary(entryId)}
        makeLabel={t("fork.insights.summary.make")}
        emptyText={t("fork.insights.summary.none")}
        outdatedText={t("fork.insights.summary.outdated")}
      />
    </section>
  );
};
