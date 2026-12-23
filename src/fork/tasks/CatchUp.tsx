import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { create } from "zustand";
import { commands, type DashboardEvent } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { AiSetup } from "../insights/AiSetup";
import {
  errorText,
  estimateTokens,
  refreshAi,
  useAiStatus,
  useReports,
} from "../insights/stores";
import { useForkEvents } from "../shared/useForkEvents";

/** The same as automatic summaries (summaries.rs). */
const MIN_WORDS = 150;
const DAYS = 30;

interface Run {
  at: number;
  total: number;
  running: boolean;
  stopping: boolean;
  failed: { id: number; error: string } | null;
}

// Outside the tab, so that leaving it doesn't stop the work.
const useRun = create<Run>(() => ({
  at: 0,
  total: 0,
  running: false,
  stopping: false,
  failed: null,
}));

async function summarizeAll(ids: number[]) {
  if (useRun.getState().running) return;
  useRun.setState({
    total: ids.length,
    running: true,
    stopping: false,
    failed: null,
  });
  try {
    for (const [i, id] of ids.entries()) {
      if (useRun.getState().stopping) break;
      useRun.setState({ at: i + 1 });
      const r = await commands.forkSummarize(id);
      // One already being written, or deleted meanwhile, is no failure.
      if (r.status === "error" && !["busy", "no_text"].includes(r.error)) {
        useRun.setState({ failed: { id, error: r.error } });
        refreshAi();
        break;
      }
    }
  } finally {
    useRun.setState({ running: false });
  }
}

/** Offers to summarize the conversations whose tasks are missing. */
export const CatchUp: React.FC<{
  titleOf: (e: { timestamp: number; source_name: string | null }) => string;
}> = ({ titleOf }) => {
  const { t, i18n } = useTranslation();
  const { data } = useForkEvents(null);
  const reports = useReports();
  const status = useAiStatus();
  const run = useRun();
  const [setup, setSetup] = useState(false);
  if (!data || !reports || !status) return null;

  const since = Date.now() / 1000 - DAYS * 86400;
  const missing: DashboardEvent[] = data.filter(
    (e) =>
      e.text &&
      e.words >= MIN_WORDS &&
      e.timestamp >= since &&
      !reports.has(e.entry_id),
  );
  if (missing.length === 0 && !run.running) return null;

  const host = status.provider?.external_host;
  const tokens = new Intl.NumberFormat(i18n.language).format(
    estimateTokens(missing.reduce((n, e) => n + (e.text?.length ?? 0), 0)),
  );
  const failed = run.failed;
  const failedEvent = data.find((e) => e.entry_id === failed?.id);

  return (
    <div className="mx-4 px-3 py-3 rounded-lg bg-logo-primary/15 text-sm space-y-2">
      {run.running ? (
        <div className="flex flex-wrap items-center gap-3" role="status">
          <span>
            {t("fork.tasks.catchUp.running", { at: run.at, total: run.total })}
          </span>
          <Button
            size="sm"
            variant="secondary"
            disabled={run.stopping}
            onClick={() => useRun.setState({ stopping: true })}
          >
            {t(
              run.stopping
                ? "fork.tasks.catchUp.stopping"
                : "fork.tasks.catchUp.stop",
            )}
          </Button>
        </div>
      ) : (
        <>
          <p>{t("fork.tasks.catchUp.missing", { count: missing.length })}</p>
          <div className="flex flex-wrap items-center gap-2">
            {status.problem ? (
              <Button
                size="sm"
                aria-expanded={setup}
                onClick={() => setSetup(!setup)}
              >
                {t("fork.tasks.catchUp.setup")}
              </Button>
            ) : (
              <>
                <Button
                  size="sm"
                  onClick={() => {
                    setSetup(false);
                    summarizeAll(missing.map((e) => e.entry_id).reverse());
                  }}
                >
                  {t("fork.tasks.catchUp.start", { count: missing.length })}
                </Button>
                <span className="text-xs text-ink-2">
                  {host
                    ? t("fork.tasks.catchUp.costSent", { tokens, host })
                    : t("fork.tasks.catchUp.cost", { tokens })}
                </span>
              </>
            )}
          </div>
          {failed && (
            <p className="text-xs text-error break-words" role="alert">
              {t("fork.tasks.catchUp.failed", {
                title: failedEvent ? titleOf(failedEvent) : `#${failed.id}`,
                error: errorText(t, failed.error),
              })}
            </p>
          )}
        </>
      )}
      {setup && !run.running && <AiSetup />}
    </div>
  );
};
