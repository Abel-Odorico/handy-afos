import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { Share } from "lucide-react";
import type { MeetingItem, Summary } from "@/bindings";
import { Button } from "@/components/ui/Button";
import "./i18n";
import { PlaceBadge } from "../cloud/PlaceBadge";
import { AiSetup } from "./AiSetup";
import { LongCallAdvice, SummaryProgress, UnreadParts } from "./LongCall";
import { MoreMenu } from "./MoreMenu";
import { ReportView } from "./ReportView";
import { ShareDialog } from "./ShareDialog";
import { shareText, type Subject } from "./share";
import { errorText, estimateTokens, refreshAi, useAiStatus } from "./stores";

interface SummaryCardProps {
  summary: Summary | null;
  /** The conversation it's about, unless it's about a week. */
  entryId?: number;
  /** What it's about, to head what is shared. */
  subject: Subject;
  /** Its tasks and decisions as the user left them; see `ReportView`. */
  items?: MeetingItem[] | null;
  onDone?: (item: MeetingItem, done: boolean) => void;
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
  subject,
  items = null,
  onDone,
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
  const [sharing, setSharing] = useState(false);
  const host = status?.provider?.external_host;
  const report = summary?.report;

  const make = async () => {
    if (!status || status.problem) {
      setSetup(true);
      return;
    }
    setWriting(true);
    setError(null);
    const failure = await onMake();
    setWriting(false);
    setError(failure);
    // Settings may have changed behind this screen, such as the address.
    if (failure) refreshAi();
  };

  const tokens = new Intl.NumberFormat(i18n.language).format(
    estimateTokens(chars),
  );

  const cost =
    status && !status.problem && chars > 0
      ? host
        ? t("fork.insights.summary.costSent", { tokens, host })
        : t("fork.insights.summary.cost", { tokens })
      : null;
  const makeButton = (label: string) => (
    <Button size="sm" onClick={make} disabled={writing || !status || !chars}>
      {label}
    </Button>
  );

  // Above a report, so that they show without scrolling.
  const notes = (
    <>
      {writing && <SummaryProgress entryId={entryId} />}
      {error && (
        <p className="text-xs text-error break-words" role="alert">
          {errorText(t, error)}
        </p>
      )}
      {setup && <AiSetup />}
    </>
  );

  return (
    <div className="space-y-4">
      {report && (
        <>
          <div className="flex items-center gap-2">
            <p className="flex flex-1 flex-wrap items-center gap-x-2 gap-y-1 min-w-0 text-xs text-ink-3">
              <PlaceBadge host={summary.sent_to} />
              {summary.author}
            </p>
            <Button
              size="sm"
              onClick={() => setSharing(true)}
              className="flex items-center gap-1.5"
            >
              <Share size={14} />
              {t("fork.insights.share.action")}
            </Button>
            <MoreMenu
              label={t("fork.insights.summary.more")}
              items={[
                {
                  label: t("fork.insights.summary.remake"),
                  hint: cost,
                  onClick: make,
                  disabled: writing || !status || !chars,
                },
                {
                  label: t("fork.insights.ai.change"),
                  onClick: () => setSetup(!setup),
                },
                ...(onRemove
                  ? [
                      {
                        label: t("fork.insights.summary.remove"),
                        onClick: onRemove,
                        danger: true,
                      },
                    ]
                  : []),
              ]}
            />
          </div>
          {notes}
          {summary.outdated && !writing && (
            <div className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-lg bg-wash px-3 py-2 text-xs text-ink-2">
              <span className="flex-1 min-w-48">
                {outdatedText}
                {cost && <span className="block text-ink-3">{cost}</span>}
              </span>
              {makeButton(t("fork.insights.summary.remake"))}
            </div>
          )}
          <UnreadParts report={report} />
          <ReportView report={report} items={items} onDone={onDone} />
          <p className="text-xs text-ink-3">
            {t("fork.insights.summary.check")}
          </p>
        </>
      )}
      {!report && !writing && (
        <div className="space-y-3">
          <p className="text-sm text-ink-2">{emptyText}</p>
          {!setup && (
            <LongCallAdvice chars={chars} onSetup={() => setSetup(true)} />
          )}
          {chars > 0 && (
            <div className="flex flex-wrap items-center gap-2">
              {makeButton(makeLabel)}
              <Button
                size="sm"
                variant="ghost"
                onClick={() => setSetup(!setup)}
                aria-expanded={setup}
              >
                {t("fork.insights.ai.change")}
              </Button>
              {cost && <span className="text-xs text-ink-3">{cost}</span>}
            </div>
          )}
        </div>
      )}
      {!report && notes}
      {sharing && report && (
        <ShareDialog
          subject={t("fork.insights.share.subject", { title: subject.title })}
          text={shareText(t, i18n.language, subject, report, items)}
          onClose={() => setSharing(false)}
        />
      )}
    </div>
  );
};
