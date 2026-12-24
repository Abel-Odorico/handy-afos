import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { commands, type SyncConfig, type SyncStatus } from "@/bindings";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import { Button } from "@/components/ui/Button";
import { Fold } from "../shared/Fold";
import { FolderRow } from "../shared/FolderRow";
import "./i18n";

/** Problems the backend names; anything else is a system error, shown as is. */
const KNOWN_PROBLEMS = [
  "folder_missing",
  "newer_version",
  "unreadable_file",
  "damaged_copy",
  "no_icloud",
  "bad_folder",
];

type FolderKey = "sync_folder" | "backup_folder";

/** Daily backups, and the same conversations on all of the user's computers. */
export const SyncSection: React.FC = () => {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<SyncStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  /** Turning sync on asks first what this computer may send. */
  const [starting, setStarting] = useState(false);
  const [asked, setAsked] = useState(false);

  const reload = useCallback(async () => {
    const r = await commands.forkSyncStatus();
    if (r.status === "ok") setStatus(r.data);
    else setError(r.error);
  }, []);

  useEffect(() => {
    reload();
    const unlisten = listen("fork-sync-changed", () => {
      setAsked(false);
      reload();
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [reload]);

  if (!status) return null;
  const { config } = status;

  const configure = async (change: Partial<SyncConfig>) => {
    const r = await commands.forkSyncConfigure({ ...config, ...change });
    if (r.status === "ok") {
      setStatus(r.data);
      setError(null);
    } else {
      setError(r.error);
    }
  };

  const pick = async (key: FolderKey) => {
    const folder = await open({
      directory: true,
      title: t(`fork.sync.pick.${key}`),
      defaultPath: config[key] ?? undefined,
    });
    return typeof folder === "string" ? folder : null;
  };
  const change = async (key: FolderKey) => {
    const folder = await pick(key);
    if (folder) await configure({ [key]: folder });
  };

  /** Without iCloud Drive there is no folder to suggest, so ask for one. */
  const turnOn = async (key: FolderKey, on: Partial<SyncConfig>) => {
    if (!config[key] && !status.icloud_available) {
      const folder = await pick(key);
      if (!folder) return;
      on = { ...on, [key]: folder };
    }
    await configure(on);
  };
  const startSync = async (receiveOnly: boolean) => {
    setStarting(false);
    await turnOn("sync_folder", {
      sync_enabled: true,
      receive_only: receiveOnly,
    });
  };

  const explain = (problem: string) =>
    KNOWN_PROBLEMS.includes(problem)
      ? t(`fork.sync.problem.${problem}`)
      : problem;
  const when = (seconds: number) =>
    new Intl.DateTimeFormat(i18n.language, {
      dateStyle: "short",
      timeStyle: "short",
    }).format(seconds * 1000);
  const size = (bytes: number) =>
    new Intl.NumberFormat(i18n.language, {
      style: "unit",
      unit: bytes >= 1e9 ? "gigabyte" : "megabyte",
      maximumFractionDigits: 1,
    }).format(bytes / (bytes >= 1e9 ? 1e9 : 1e6));

  const problems = [error, status.sync_problem, status.backup_problem].filter(
    (p, i, all): p is string => !!p && all.indexOf(p) === i,
  );
  const others = status.computers.filter((c) => !c.this_one);

  return (
    <Fold
      id="sync"
      title={t("fork.sync.title")}
      description={t("fork.sync.description")}
      note={t(
        problems.length
          ? "fork.dashboard.fold.problem"
          : config.backup_enabled || config.sync_enabled
            ? "fork.dashboard.fold.on"
            : "fork.dashboard.fold.off",
      )}
      alert={problems.length > 0}
      boxed
    >
      <ToggleSwitch
        checked={config.backup_enabled}
        onChange={(on) =>
          on
            ? turnOn("backup_folder", { backup_enabled: true })
            : configure({ backup_enabled: false })
        }
        label={t("fork.sync.backup")}
        description={t("fork.sync.backupHint")}
        descriptionMode="inline"
        grouped
      />
      {config.backup_enabled && (
        <FolderRow
          path={config.backup_folder}
          onChange={() => change("backup_folder")}
        />
      )}
      <ToggleSwitch
        checked={config.sync_enabled || starting}
        onChange={(on) => {
          if (on) return setStarting(true);
          setStarting(false);
          if (config.sync_enabled) configure({ sync_enabled: false });
        }}
        label={t("fork.sync.sync")}
        description={t("fork.sync.syncHint")}
        descriptionMode="inline"
        grouped
      />
      {config.paused_by_import && !config.sync_enabled && (
        <p className="px-4 py-2 text-xs text-ink-2">
          {t("fork.sync.pausedByImport")}
        </p>
      )}
      {starting && !config.sync_enabled && (
        <div className="px-4 py-3 space-y-2">
          <p className="text-sm font-medium">{t("fork.sync.start.question")}</p>
          <p className="text-xs text-ink-2">{t("fork.sync.start.explain")}</p>
          <div className="flex flex-wrap gap-2">
            <Button size="sm" onClick={() => startSync(false)}>
              {t("fork.sync.start.both")}
            </Button>
            <Button
              size="sm"
              variant="secondary"
              onClick={() => startSync(true)}
            >
              {t("fork.sync.start.receive")}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => setStarting(false)}
            >
              {t("fork.data.cancel")}
            </Button>
          </div>
        </div>
      )}
      {config.sync_enabled && (
        <>
          <FolderRow
            path={config.sync_folder}
            onChange={() => change("sync_folder")}
          />
          <ToggleSwitch
            checked={config.receive_only}
            onChange={(on) => configure({ receive_only: on })}
            label={t("fork.sync.receiveOnly")}
            description={t("fork.sync.receiveOnlyHint")}
            descriptionMode="inline"
            grouped
          />
          <ToggleSwitch
            checked={config.audio_enabled}
            onChange={(on) => configure({ audio_enabled: on })}
            label={t("fork.sync.audio")}
            description={
              config.receive_only
                ? t("fork.sync.audioHintReceive")
                : t("fork.sync.audioHint", { size: size(status.audio_bytes) })
            }
            descriptionMode="inline"
            grouped
          />
        </>
      )}
      <div className="px-4 py-3 space-y-2">
        {problems.map((p) => (
          <p key={p} className="text-xs text-error break-words" role="alert">
            {explain(p)}
          </p>
        ))}
        {config.backup_enabled && (
          <p className="text-xs text-ink-2">
            {status.last_backup
              ? t("fork.sync.lastBackup", { when: when(status.last_backup) })
              : t("fork.sync.noBackup")}
          </p>
        )}
        {config.sync_enabled && (
          <>
            <p className="text-xs text-ink-2">
              {status.last_sync
                ? t("fork.sync.lastSync", { when: when(status.last_sync) })
                : t("fork.sync.noSync")}
              {status.received > 0 &&
                ` ${t("fork.sync.received", { count: status.received })}`}
            </p>
            {status.waiting > 0 && (
              <p className="text-xs text-ink-2">
                {t("fork.sync.waiting", { count: status.waiting })}
              </p>
            )}
            {status.last_sync && others.length === 0 && (
              <p className="text-xs text-ink-2">{t("fork.sync.alone")}</p>
            )}
            {others.map((c) => (
              <p key={c.name + c.last_change} className="text-xs text-ink-2">
                {t("fork.sync.other", {
                  name: c.name,
                  when: when(c.last_change),
                })}
              </p>
            ))}
          </>
        )}
        {(config.sync_enabled || config.backup_enabled) && (
          <Button
            variant="secondary"
            size="sm"
            disabled={asked}
            onClick={() => {
              setAsked(true);
              commands.forkSyncNow();
            }}
          >
            {t(asked ? "fork.data.working" : "fork.sync.now")}
          </Button>
        )}
        <p className="text-xs text-ink-3">{t("fork.sync.howTo")}</p>
      </div>
    </Fold>
  );
};
