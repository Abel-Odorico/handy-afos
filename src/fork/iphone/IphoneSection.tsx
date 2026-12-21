import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  commands,
  type IphoneConfig,
  type IphoneFile,
  type IphoneStatus,
} from "@/bindings";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import { Button } from "@/components/ui/Button";
import { openTranscription } from "../shared/navigation";

/** Problems the backend names; anything else is a system error, shown as is. */
const KNOWN_PROBLEMS = [
  "folder_missing",
  "no_model",
  "no_icloud",
  "interrupted",
];

/** "…/com~apple~CloudDocs/Handy/Gravações" as "iCloud Drive › Handy › Gravações". */
const folderLabel = (path: string) => {
  const inICloud = path.split("/com~apple~CloudDocs/")[1];
  return inICloud ? ["iCloud Drive", ...inICloud.split("/")].join(" › ") : path;
};

const Folder: React.FC<{
  path: string | null;
  onChange: () => void;
}> = ({ path, onChange }) => {
  const { t } = useTranslation();
  if (!path) return null;
  return (
    <div className="px-4 py-2 flex items-center justify-between gap-3">
      <p className="text-xs text-ink-2 break-all" title={path}>
        {folderLabel(path)}
      </p>
      <Button variant="secondary" size="sm" onClick={onChange}>
        {t("fork.iphone.changeFolder")}
      </Button>
    </div>
  );
};

/** iPhone recordings in, transcriptions out, through iCloud Drive folders. */
export const IphoneSection: React.FC = () => {
  const { t } = useTranslation();
  const [status, setStatus] = useState<IphoneStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    const r = await commands.forkIphoneStatus();
    if (r.status === "ok") setStatus(r.data);
    else setError(r.error);
  }, []);

  useEffect(() => {
    reload();
    const unlisten = listen("fork-iphone-changed", reload);
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [reload]);

  if (!status) return null;
  const { config } = status;

  const configure = async (change: Partial<IphoneConfig>) => {
    const r = await commands.forkIphoneConfigure({ ...config, ...change });
    if (r.status === "ok") {
      setStatus(r.data);
      setError(null);
    } else {
      setError(r.error);
    }
  };

  const pick = async (key: "watch_folder" | "export_folder") => {
    const folder = await open({
      directory: true,
      title: t(`fork.iphone.pick.${key}`),
      defaultPath: config[key] ?? undefined,
    });
    if (typeof folder === "string") await configure({ [key]: folder });
  };

  /** Without iCloud Drive there is no folder to suggest, so ask for one. */
  const turnOn = async (
    enabled: "watch_enabled" | "export_enabled",
    key: "watch_folder" | "export_folder",
    on: boolean,
  ) => {
    if (on && !config[key] && !status.icloud_available) {
      const folder = await open({
        directory: true,
        title: t(`fork.iphone.pick.${key}`),
      });
      if (typeof folder !== "string") return;
      await configure({ [enabled]: true, [key]: folder });
      return;
    }
    await configure({ [enabled]: on });
  };

  const retry = async (file: IphoneFile) => {
    const r = await commands.forkIphoneRetry(file.id);
    if (r.status === "ok") setStatus(r.data);
    else setError(r.error);
  };

  const explain = (problem: string) =>
    KNOWN_PROBLEMS.includes(problem)
      ? t(`fork.iphone.problem.${problem}`)
      : problem;

  const problems = [error, status.watch_problem, status.export_problem].filter(
    (p, i, all): p is string => !!p && all.indexOf(p) === i,
  );

  return (
    <SettingsGroup
      title={t("fork.iphone.title")}
      description={t("fork.iphone.description")}
    >
      <ToggleSwitch
        checked={config.watch_enabled}
        onChange={(on) => turnOn("watch_enabled", "watch_folder", on)}
        label={t("fork.iphone.watch")}
        description={t("fork.iphone.watchHint")}
        descriptionMode="inline"
        grouped
      />
      {config.watch_enabled && (
        <Folder
          path={config.watch_folder}
          onChange={() => pick("watch_folder")}
        />
      )}
      <ToggleSwitch
        checked={config.export_enabled}
        onChange={(on) => turnOn("export_enabled", "export_folder", on)}
        label={t("fork.iphone.export")}
        description={t("fork.iphone.exportHint")}
        descriptionMode="inline"
        grouped
      />
      {config.export_enabled && (
        <>
          <Folder
            path={config.export_folder}
            onChange={() => pick("export_folder")}
          />
          <ToggleSwitch
            checked={config.export_dictations}
            onChange={(on) => configure({ export_dictations: on })}
            label={t("fork.iphone.dictations")}
            description={t("fork.iphone.dictationsHint")}
            descriptionMode="inline"
            grouped
          />
        </>
      )}
      <div className="px-4 py-3 space-y-2">
        {problems.map((p) => (
          <p key={p} className="text-xs text-error break-words">
            {explain(p)}
          </p>
        ))}
        {status.waiting > 0 && (
          <p className="text-xs text-ink-2">
            {t("fork.iphone.waiting", { count: status.waiting })}
          </p>
        )}
        {config.export_enabled && status.exported > 0 && (
          <p className="text-xs text-ink-2">
            {t("fork.iphone.exported", { count: status.exported })}
          </p>
        )}
        {status.files.length > 0 && (
          <ul className="space-y-1.5" aria-label={t("fork.iphone.latest")}>
            {status.files.map((file) => (
              <li key={file.id} className="text-xs">
                <div className="flex items-center justify-between gap-3">
                  <span className="truncate" title={file.name}>
                    {file.name}
                  </span>
                  <span className="flex items-center gap-2 shrink-0 text-ink-3">
                    {t(`fork.iphone.status.${file.status}`)}
                    {file.status === "done" && file.entry_id !== null && (
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => openTranscription(file.entry_id!)}
                      >
                        {t("fork.iphone.open")}
                      </Button>
                    )}
                    {(file.status === "failed" ||
                      file.status === "cancelled") && (
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => retry(file)}
                      >
                        {t("fork.iphone.retry")}
                      </Button>
                    )}
                  </span>
                </div>
                {file.error && (
                  <p className="text-ink-3 break-words">
                    {file.status === "done"
                      ? t("fork.iphone.noVoices", {
                          reason: explain(file.error),
                        })
                      : explain(file.error)}
                  </p>
                )}
              </li>
            ))}
          </ul>
        )}
        <p className="text-xs text-ink-3">{t("fork.iphone.howTo")}</p>
      </div>
    </SettingsGroup>
  );
};
