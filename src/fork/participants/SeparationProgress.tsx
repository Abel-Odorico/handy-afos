import React from "react";
import { useTranslation } from "react-i18next";
import type { SpeakerProgress } from "@/bindings";
import { Button } from "@/components/ui/Button";

/** The two parts every separation goes through. */
const STEPS = ["separating", "transcribing"] as const;

/** The separation under way: which part, how far, how long to go. */
export const SeparationProgress: React.FC<{
  title: string;
  progress: SpeakerProgress;
  waiting: number;
  cancelling: boolean;
  onCancel: () => void;
}> = ({ title, progress, waiting, cancelling, onCancel }) => {
  const { t } = useTranslation();
  const { stage, percent, seconds_left: left, waiting: paused } = progress;
  const at = STEPS.findIndex((s) => s === stage);

  const status = [
    t(`fork.participants.stage.${stage}`, { percent }),
    paused
      ? t("fork.participants.pausedByDictation")
      : left === null
        ? null
        : left < 60
          ? t("fork.participants.underAMinute")
          : t("fork.participants.minutesLeft", { count: Math.ceil(left / 60) }),
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <div className="border border-logo-primary/50 bg-logo-primary/10 rounded-lg p-4 space-y-3">
      <div className="flex items-start gap-3">
        <div className="flex-1 min-w-0">
          <p className="text-sm font-medium truncate">{title}</p>
          <p className="text-xs text-ink-2 tabular-nums" role="status">
            {status}
          </p>
        </div>
        <Button
          size="sm"
          variant="secondary"
          onClick={onCancel}
          disabled={cancelling}
        >
          {t(`fork.participants.${cancelling ? "cancelling" : "cancel"}`)}
        </Button>
      </div>
      <div
        className="flex gap-1.5"
        role="progressbar"
        aria-label={title}
        aria-valuetext={status}
      >
        {STEPS.map((step, i) => {
          const share = i < at ? 100 : i === at ? percent : 0;
          const busy = at === -1 && i === 0;
          return (
            <div
              key={step}
              // Transcribing takes most of the time.
              className={`h-1.5 rounded-full bg-line overflow-hidden ${i === 0 ? "flex-1" : "flex-[3]"}`}
            >
              <div
                className={`h-full rounded-full bg-logo-primary transition-[width] duration-500 ${busy ? "animate-pulse" : ""}`}
                style={{
                  width: `${busy ? (stage === "downloading" ? percent : 100) : share}%`,
                }}
              />
            </div>
          );
        })}
      </div>
      <p className="text-xs text-ink-3">
        {stage === "downloading"
          ? t("fork.participants.downloadHint")
          : t("fork.participants.takesAWhile")}
        {waiting > 0 &&
          ` ${t("fork.participants.waiting", { count: waiting })}`}
      </p>
    </div>
  );
};
