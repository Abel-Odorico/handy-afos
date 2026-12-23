// What long conversations need while they're summarized: how far it is, a
// better model when the chosen one falls short, and what couldn't be read.
import React, { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import type { Report } from "@/bindings";
import { Button } from "@/components/ui/Button";
import "./i18n";
import { APPLE, useAiStatus } from "./stores";

/** Sent by src-tauri/src/fork/summaries.rs: conversation, steps done, steps. */
const PROGRESS_EVENT = "fork-summary-progress";
type Progress = [entryId: number, done: number, steps: number];

/** From about a quarter of an hour of talk on, Apple Intelligence reads a
 * conversation in several parts. Measured in scripts/fork-summary-bench. */
const LONG_CHARS = 12_000;

/** What the model is doing, part by part when there are several. */
export const SummaryProgress: React.FC<{ entryId?: number }> = ({
  entryId,
}) => {
  const { t } = useTranslation();
  const [progress, setProgress] = useState<Progress | null>(null);
  useEffect(() => {
    const unlisten = listen<Progress>(PROGRESS_EVENT, ({ payload }) => {
      if (payload[0] === entryId) setProgress(payload);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [entryId]);

  const [, done, steps] = progress ?? [0, 0, 0];
  // The last step is the opening, written from the notes on every part.
  const parts = steps - 1;
  return (
    <div className="space-y-1.5" role="status">
      <p className="text-sm text-ink-2">
        {done < parts
          ? t("fork.insights.long.part", { part: done + 1, parts })
          : t("fork.insights.summary.writing")}{" "}
        <span className="text-xs text-ink-3">
          {t("fork.insights.summary.writingHint")}
        </span>
      </p>
      {steps > 0 && (
        <div className="h-1 rounded-full bg-wash overflow-hidden" aria-hidden>
          <div
            className="h-full rounded-full bg-background-ui transition-[width] duration-500"
            style={{ width: `${(100 * (done + 0.5)) / steps}%` }}
          />
        </div>
      )}
    </div>
  );
};

/** Suggests another model before a long conversation goes to Apple's. */
export const LongCallAdvice: React.FC<{
  chars: number;
  onSetup: () => void;
}> = ({ chars, onSetup }) => {
  const { t } = useTranslation();
  const provider = useAiStatus()?.provider;
  if (provider?.id !== APPLE || chars < LONG_CHARS) return null;
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-lg bg-wash px-3 py-2 text-xs text-ink-2">
      <span className="flex-1 min-w-48">{t("fork.insights.long.advice")}</span>
      <Button size="sm" variant="secondary" onClick={onSetup}>
        {t("fork.insights.long.choose")}
      </Button>
    </div>
  );
};

/** Says when some of the conversation is missing from its summary. */
export const UnreadParts: React.FC<{ report: Report }> = ({ report }) => {
  const { t } = useTranslation();
  const count = report.unread_parts ?? 0;
  if (count === 0) return null;
  return (
    <p className="text-xs text-ink-2">
      {t("fork.insights.long.unread", { count })}
    </p>
  );
};
