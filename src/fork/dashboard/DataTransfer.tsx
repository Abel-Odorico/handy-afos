import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { commands } from "@/bindings";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { Button } from "@/components/ui/Button";

type Status =
  | { kind: "idle" }
  | { kind: "busy" }
  | { kind: "done"; text: string }
  | { kind: "error"; text: string };

/** Export and import of all of Handy's data, to move it to another computer. */
export const DataTransfer: React.FC = () => {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<Status>({ kind: "idle" });
  const busy = status.kind === "busy";

  const exportData = async () => {
    const destination = await open({
      directory: true,
      title: t("fork.data.pickExportFolder"),
    });
    if (typeof destination !== "string") return;
    setStatus({ kind: "busy" });
    const result = await commands.forkExportData(destination);
    if (result.status === "ok") {
      const size = new Intl.NumberFormat(i18n.language, {
        maximumFractionDigits: 1,
      }).format(result.data.bytes / 1024 / 1024);
      setStatus({
        kind: "done",
        text: t("fork.data.exported", {
          path: result.data.path,
          files: result.data.files,
          size,
        }),
      });
    } else {
      setStatus({ kind: "error", text: result.error });
    }
  };

  const importData = async () => {
    const source = await open({
      directory: true,
      title: t("fork.data.pickImportFolder"),
    });
    if (typeof source !== "string") return;
    const confirmed = await ask(t("fork.data.confirmImport"), {
      title: t("fork.data.import"),
      kind: "warning",
      okLabel: t("fork.data.importConfirm"),
      cancelLabel: t("fork.data.cancel"),
    });
    if (!confirmed) return;
    setStatus({ kind: "busy" });
    // On success the app restarts and this never returns.
    const result = await commands.forkImportData(source);
    if (result.status === "error") {
      setStatus({ kind: "error", text: result.error });
    }
  };

  return (
    <SettingsGroup
      title={t("fork.data.title")}
      description={t("fork.data.description")}
    >
      <div className="px-4 py-3 space-y-3">
        <div className="flex flex-wrap gap-2">
          <Button onClick={exportData} disabled={busy} variant="secondary">
            {t("fork.data.export")}
          </Button>
          <Button onClick={importData} disabled={busy} variant="secondary">
            {t("fork.data.import")}
          </Button>
        </div>
        {status.kind === "busy" && (
          <p className="text-xs text-ink-3">{t("fork.data.working")}</p>
        )}
        {status.kind === "done" && (
          <p className="text-xs text-ink-2 break-all">{status.text}</p>
        )}
        {status.kind === "error" && (
          <p className="text-xs text-error break-all">{status.text}</p>
        )}
        <p className="text-xs text-ink-3">{t("fork.data.howTo")}</p>
      </div>
    </SettingsGroup>
  );
};
