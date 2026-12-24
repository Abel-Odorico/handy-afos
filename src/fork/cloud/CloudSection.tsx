import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  AudioLines,
  FileText,
  MessageCircleQuestion,
  Sparkles,
} from "lucide-react";
import {
  commands,
  type IphoneConfig,
  type Place,
  type SyncConfig,
  type Task,
} from "@/bindings";
import { Button } from "@/components/ui/Button";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import "../insights/i18n";
import "./i18n";
import { AiSetup } from "../insights/AiSetup";
import { errorText, refreshAi, useAiStatus } from "../insights/stores";
import { navigate } from "../shared/navigation";
import { Destinations } from "../send/Destinations";
import { Account } from "./Account";
import { PlaceBadge } from "./PlaceBadge";
import { isBlocked, useCloud } from "./stores";

const ICONS: Record<Task, React.ComponentType<{ className?: string }>> = {
  transcription: AudioLines,
  dictation: Sparkles,
  summaries: FileText,
  questions: MessageCircleQuestion,
};
const PLACE_PROBLEMS = ["no_prompt", "no_voice_model"];

const PlaceRow: React.FC<{
  place: Place;
  auto: boolean;
  open: boolean;
  onSetUp: () => void;
}> = ({ place, auto, open, onSetUp }) => {
  const { t } = useTranslation();
  const { task, on, host, problem } = place;
  const Icon = ICONS[task];
  const who = [place.provider, place.model].filter(Boolean).join(" · ");
  const what = !on
    ? "off"
    : !host
      ? "stays"
      : task === "summaries" && auto
        ? "leavesAuto"
        : "leaves";
  return (
    <div className="flex gap-3 px-4 py-3">
      <Icon className="w-5 h-5 mt-0.5 shrink-0 text-ink-2" />
      <div className="flex-1 min-w-0 space-y-1">
        <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
          <h2 className="text-sm font-medium">
            {t(`fork.cloud.task.${task}.name`)}
          </h2>
          <PlaceBadge host={on ? host : undefined} />
        </div>
        {who && <p className="text-xs text-ink-3 break-words">{who}</p>}
        <div className="flex items-start justify-between gap-4">
          <div className="min-w-0 text-xs text-ink-2 space-y-1">
            {!isBlocked(place) && <p>{t(`fork.cloud.task.${task}.${what}`)}</p>}
            {problem === "needs_consent" && (
              <p className="font-medium text-text">{t("fork.cloud.waiting")}</p>
            )}
            {isBlocked(place) && problem && (
              <p className="inline-block rounded-md border border-warning bg-warning-wash px-2 py-1 text-text">
                {t("fork.cloud.blocked", {
                  problem: PLACE_PROBLEMS.includes(problem)
                    ? t(`fork.cloud.problem.${problem}`)
                    : errorText(t, problem),
                })}
              </p>
            )}
          </div>
          <Button
            size="sm"
            variant={isBlocked(place) ? "primary" : "secondary"}
            className="shrink-0"
            aria-expanded={
              task === "summaries" || task === "questions" ? open : undefined
            }
            onClick={onSetUp}
          >
            {t(open ? "fork.cloud.close" : "fork.cloud.setUp")}
          </Button>
        </div>
      </div>
    </div>
  );
};

/** The folders that get copies of conversations, which may be in a cloud. */
const Copies: React.FC = () => {
  const { t } = useTranslation();
  const [sync, setSync] = useState<SyncConfig | null>(null);
  const [iphone, setIphone] = useState<IphoneConfig | null>(null);
  useEffect(() => {
    commands.forkSyncStatus().then((r) => {
      if (r.status === "ok") setSync(r.data.config);
    });
    commands.forkIphoneStatus().then((r) => {
      if (r.status === "ok") setIphone(r.data.config);
    });
  }, []);
  // Never says that nothing is copied without having checked.
  if (!sync || !iphone) return null;

  const copies = [
    {
      id: "backup",
      on: sync.backup_enabled,
      folder: sync.backup_folder,
    },
    {
      id: sync.audio_enabled ? "syncAudio" : "sync",
      on: sync.sync_enabled && !sync.receive_only,
      folder: sync.sync_folder,
    },
    {
      id: "iphone",
      on: iphone.export_enabled,
      folder: iphone.export_folder,
    },
  ].filter((c) => c.on);

  return (
    <SettingsGroup title={t("fork.cloud.copies.title")}>
      {copies.map(({ id, folder }) => (
        <div key={id} className="px-4 py-2">
          <p className="text-sm">{t(`fork.cloud.copies.${id}`)}</p>
          <p className="text-xs text-ink-3 break-all">{folder}</p>
        </div>
      ))}
      <div className="flex items-center justify-between gap-4 px-4 py-3">
        <p className="text-xs text-ink-2">
          {t(`fork.cloud.copies.${copies.length ? "hint" : "none"}`)}
        </p>
        <Button
          size="sm"
          variant="secondary"
          className="shrink-0"
          onClick={() => navigate("dashboard")}
        >
          {t("fork.cloud.copies.open")}
        </Button>
      </div>
    </SettingsGroup>
  );
};

/** What runs on this computer, what goes to a service, and the accounts. */
export const CloudSection: React.FC = () => {
  const { t } = useTranslation();
  const { places } = useCloud();
  const status = useAiStatus();
  const [open, setOpen] = useState<Task | null>(null);
  if (!places || !status) return null;
  // One that can't work yet, or wasn't allowed to, sends nothing.
  const away = places.filter((p) => p.host && !p.problem).length;
  const verdict = places.some((p) => p.host) ? "paused" : "none";

  const setUp = (place: Place) => {
    if (place.task === "transcription") navigate("models");
    else if (place.task === "dictation")
      navigate(place.on ? "postprocessing" : "advanced");
    else setOpen(open === place.task ? null : place.task);
  };

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <div className="px-4">
        <h1 className="text-lg font-semibold">{t("fork.cloud.title")}</h1>
        <p className="text-sm text-ink-2">
          {away
            ? t("fork.cloud.verdict.some", { count: away })
            : t(`fork.cloud.verdict.${verdict}`)}{" "}
          {t("fork.cloud.audio")}
        </p>
      </div>

      <SettingsGroup>
        {places.map((place) => (
          <React.Fragment key={place.task}>
            <PlaceRow
              place={place}
              auto={status.auto}
              open={open === place.task}
              onSetUp={() => setUp(place)}
            />
            {open === place.task && (
              <div className="p-3 bg-wash">
                <AiSetup />
              </div>
            )}
          </React.Fragment>
        ))}
      </SettingsGroup>

      <SettingsGroup
        title={t("fork.cloud.accounts.title")}
        description={t("fork.cloud.accounts.description")}
      >
        {(["chatgpt", "openrouter"] as const).map((service) => (
          <Account key={service} service={service}>
            {status.provider?.id !== service && (
              <Button
                size="sm"
                onClick={async () => {
                  await commands.forkAiSetProvider(service);
                  await refreshAi();
                  // The consent, and the model, are asked there.
                  setOpen("summaries");
                }}
              >
                {t("fork.cloud.accounts.use")}
              </Button>
            )}
          </Account>
        ))}
        <div className="px-4 py-3">
          <p className="text-sm font-medium">
            {t("fork.cloud.accounts.others.name")}
          </p>
          <p className="text-xs text-ink-2">
            {t("fork.cloud.accounts.others.about")}
          </p>
        </div>
      </SettingsGroup>

      <Destinations />

      <Copies />

      <p className="px-4 text-xs text-ink-3">{t("fork.cloud.internet")}</p>
    </div>
  );
};
