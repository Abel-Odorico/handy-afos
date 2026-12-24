import React, { useCallback, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type Summary } from "@/bindings";
import "./i18n";
import { useItems } from "../tasks/items";
import type { Subject } from "./share";
import { SummaryCard } from "./SummaryCard";
import { useSummariesChanged } from "./stores";

/**
 * A conversation's summary. Give it a `key` that changes with the
 * conversation and its voices, so that it reloads with them.
 */
export const EntrySummary: React.FC<{
  entryId: number;
  chars: number;
  subject: Subject;
}> = ({ entryId, chars, subject }) => {
  const { t } = useTranslation();
  const [summary, setSummary] = useState<Summary | null>(null);
  const latest = useRef(0);
  // The list in Tasks: what was corrected there shows, and is shared, here.
  const { items: all, save } = useItems();
  const items = useMemo(
    () => all?.filter((i) => i.entry_id === entryId) ?? null,
    [all, entryId],
  );

  const reload = useCallback(async () => {
    const request = ++latest.current;
    const r = await commands.forkGetSummary(entryId);
    if (request === latest.current && r.status === "ok") setSummary(r.data);
  }, [entryId]);
  useSummariesChanged(reload);

  return (
    <section aria-label={t("fork.insights.summary.title")}>
      <SummaryCard
        summary={summary}
        entryId={entryId}
        subject={subject}
        items={items}
        onDone={(item, done) => save(item, { done })}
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
