import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import type { Summary } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { copyToClipboard } from "@/components/settings/history/clipboard";
import "./i18n";
import { AiSetup } from "./AiSetup";
import { LongCallAdvice, SummaryProgress, UnreadParts } from "./LongCall";
import {
  errorText,
  estimateTokens,
  refreshAi,
  reportToMarkdown,
  useAiStatus,
} from "./stores";

const Items: React.FC<{ title: string; items: string[] }> = ({
  title,
  items,
}) =>
  items.length === 0 ? null : (
    <div>
      <p className="text-xs font-medium text-ink-3">{title}</p>
      <ul className="list-disc ps-5 text-sm space-y-0.5">
        {items.map((item) => (
          <li key={item}>{item}</li>
        ))}
      </ul>
    </div>
  );

interface SummaryCardProps {
  summary: Summary | null;
  /** The conversation it's about, unless it's about a week. */
  entryId?: number;
  /** Characters a new summary would read. */
  chars: number;
  /** Writes it; resolves to an error, or `null` if it went well. */
  onMake: () => Promise<string | null>;
  onRemove?: () => void;
  makeLabel: string;
  emptyText: string;
  outdatedText: string;
}

/** A summary, or the way to get one, for a conversation or a week. */
export const SummaryCard: React.FC<SummaryCardProps> = ({
  summary,
  entryId,
  chars,
  onMake,
  onRemove,
  makeLabel,
  emptyText,
  outdatedText,
}) => {
  const { t, i18n } = useTranslation();
  const status = useAiStatus();
  const [writing, setWriting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [setup, setSetup] = useState(false);
  const [copied, setCopied] = useState<boolean | null>(null);
  const host = status?.provider?.external_host;
  const report = summary?.report;

  const make = async () => {
    if (!status || status.problem) {
      setSetup(true);
      return;
    }
    setWriting(true);
    setError(null);
    setCopied(null);
    const failure = await onMake();
    setWriting(false);
    setError(failure);
    // Settings may have changed behind this screen, such as the address.
    if (failure) refreshAi();
  };

  const tokens = new Intl.NumberFormat(i18n.language).format(
    estimateTokens(chars),
  );

  return (
    <div className="px-4 py-3 space-y-3">
      {!summary && !writing && (
        <p className="text-sm text-ink-3">{emptyText}</p>
      )}
      {report && (
        <>
          {summary.outdated && (
            <p className="text-xs text-ink-2">{outdatedText}</p>
          )}
          <UnreadParts report={report} />
          {report.summary && <p className="text-sm">{report.summary}</p>}
          {report.topics.length > 0 && (
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-xs font-medium text-ink-3">
                {t("fork.insights.summary.topics")}
              </span>
              {report.topics.map((topic) => (
                <span
                  key={topic}
                  className="text-xs bg-wash border border-line rounded-full px-2 py-0.5"
                >
                  {topic}
                </span>
              ))}
            </div>
          )}
          <Items
            title={t("fork.insights.summary.decisions")}
            items={report.decisions}
          />
          <Items
            title={t("fork.insights.summary.tasks")}
            items={report.tasks}
          />
          <p className="text-[11px] text-ink-3">
            {summary.author} ·{" "}
            {summary.sent_to
              ? t("fork.insights.summary.sentTo", { host: summary.sent_to })
              : t("fork.insights.summary.stayed")}
            {". "}
            {t("fork.insights.summary.check")}
          </p>
        </>
      )}
      {writing && <SummaryProgress entryId={entryId} />}
      {error && (
        <p className="text-xs text-error break-words" role="alert">
          {errorText(t, error)}
        </p>
      )}
      {!report && !writing && (
        <LongCallAdvice chars={chars} onSetup={() => setSetup(true)} />
      )}
      <div className="flex flex-wrap items-center gap-2">
        <Button
          size="sm"
          variant={summary && !summary.outdated ? "secondary" : "primary"}
          onClick={make}
          disabled={writing || !status || chars === 0}
        >
          {summary ? t("fork.insights.summary.remake") : makeLabel}
        </Button>
        {report && (
          <Button
            size="sm"
            variant="secondary"
            onClick={async () =>
              setCopied(await copyToClipboard(reportToMarkdown(t, report)))
            }
          >
            {t("fork.insights.summary.copy")}
          </Button>
        )}
        {summary && onRemove && (
          <Button size="sm" variant="ghost" onClick={onRemove}>
            {t("fork.insights.summary.remove")}
          </Button>
        )}
        <Button
          size="sm"
          variant="ghost"
          onClick={() => setSetup(!setup)}
          aria-expanded={setup}
        >
          {t("fork.insights.ai.change")}
        </Button>
        <span className="text-[11px] text-ink-3">
          {copied !== null
            ? t(
                copied
                  ? "fork.insights.summary.copied"
                  : "fork.insights.summary.copyFailed",
              )
            : status && !status.problem && chars > 0
              ? host
                ? t("fork.insights.summary.costSent", { tokens, host })
                : t("fork.insights.summary.cost", { tokens })
              : null}
        </span>
      </div>
      {setup && <AiSetup />}
    </div>
  );
};
