// Fork: offers each new version of this fork as soon as it is published,
// and installs it and restarts Handy when the user accepts. Uses Tauri's
// updater with the endpoint set in src-tauri/tauri.fork.conf.json (this
// fork's Releases), so it never "updates" to upstream Handy.
import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getVersion } from "@tauri-apps/api/app";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { useSettings } from "@/hooks/useSettings";
import "../i18n";

/** Checks again this often while Handy stays open. */
const CHECK_EVERY_MS = 4 * 60 * 60 * 1000;

export const UpdatePrompt: React.FC = () => {
  const { t } = useTranslation();
  const { settings, isLoading, updateChecksLocked } = useSettings();
  const [update, setUpdate] = useState<Update | null>(null);
  const [current, setCurrent] = useState("");
  const [open, setOpen] = useState(false);
  const [percent, setPercent] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const dismissed = useRef<string | null>(null);

  const enabled =
    !isLoading &&
    settings !== null &&
    (settings.update_checks_enabled ?? false) &&
    updateChecksLocked === false;

  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    const run = async () => {
      try {
        if (await commands.isPortable()) return;
        const found = await check();
        if (cancelled || !found) return;
        setCurrent(await getVersion());
        setUpdate(found);
        if (dismissed.current !== found.version) setOpen(true);
      } catch (e) {
        // No manifest yet, offline, or a build without updater keys.
        console.warn("Fork update check failed:", e);
      }
    };
    run();
    const timer = setInterval(run, CHECK_EVERY_MS);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [enabled]);

  const install = async () => {
    if (!update) return;
    setError(null);
    setPercent(0);
    let total = 0;
    let done = 0;
    try {
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") total = event.data.contentLength ?? 0;
        if (event.event === "Progress") {
          done += event.data.chunkLength;
          setPercent(total > 0 ? Math.min(100, (done / total) * 100) : 0);
        }
        if (event.event === "Finished") setPercent(100);
      });
      await relaunch();
    } catch (e) {
      setPercent(null);
      setError(String(e));
    }
  };

  const later = () => {
    dismissed.current = update?.version ?? null;
    setOpen(false);
  };

  if (!update) return null;
  const installing = percent !== null;

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => (o ? setOpen(true) : later())}
      title={t("fork.update.title")}
      description={t("fork.update.versions", {
        current,
        next: update.version,
      })}
      closeLabel={t("fork.update.later")}
      dismissible={!installing}
      closeOnBackdrop={!installing}
      footer={
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={later} disabled={installing}>
            {t("fork.update.later")}
          </Button>
          <Button variant="primary" onClick={install} disabled={installing}>
            {installing
              ? t("fork.update.installing", { percent: Math.round(percent) })
              : t("fork.update.install")}
          </Button>
        </div>
      }
    >
      <div className="space-y-3 text-sm">
        {update.body && (
          <div className="max-h-60 overflow-y-auto whitespace-pre-wrap text-ink-2 bg-line/40 rounded-md p-3">
            {update.body}
          </div>
        )}
        <p className="text-xs text-ink-3">{t("fork.update.hint")}</p>
        {installing && (
          <div className="h-1.5 rounded-full bg-line overflow-hidden">
            <div
              className="h-full bg-logo-primary transition-all"
              style={{ width: `${percent}%` }}
            />
          </div>
        )}
        {error && (
          <p className="text-xs text-error break-words">
            {t("fork.update.failed", { error })}
          </p>
        )}
      </div>
    </Dialog>
  );
};
