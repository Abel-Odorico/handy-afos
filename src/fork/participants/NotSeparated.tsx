import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type DashboardEvent } from "@/bindings";
import { Button } from "@/components/ui/Button";

/** A conversation opened from another tab before its voices were separated. */
export const NotSeparated: React.FC<{
  event: DashboardEvent;
  /** Being separated, or waiting its turn. */
  busy: boolean;
  /** Whether this computer can separate voices. */
  available: boolean;
  error: string | null;
  onSeparate: () => void;
}> = ({ event, busy, available, error, onSeparate }) => {
  const { t } = useTranslation();
  const [hasRecording, setHasRecording] = useState<boolean | null>(null);
  useEffect(() => {
    if (!event.file_name) return setHasRecording(false);
    let cancelled = false;
    commands
      .forkRecordingPath(event.file_name)
      .then((path) => !cancelled && setHasRecording(path !== null));
    return () => {
      cancelled = true;
    };
  }, [event.file_name]);

  return (
    <div className="bg-background border border-line rounded-lg px-4 py-4 space-y-3">
      <p className="text-sm text-ink-2">
        {hasRecording === false
          ? t("fork.transcriptions.people.noRecording")
          : t("fork.participants.notSeparated")}
      </p>
      {hasRecording !== false && (
        // Holds its place until the recording is found, so the page can scroll here.
        <Button
          size="sm"
          disabled={!available || busy}
          onClick={onSeparate}
          className={hasRecording ? "" : "invisible"}
        >
          {busy
            ? t("fork.participants.inProgress")
            : t("fork.transcriptions.people.separate")}
        </Button>
      )}
      {error && <p className="text-xs text-error break-words">{error}</p>}
    </div>
  );
};
