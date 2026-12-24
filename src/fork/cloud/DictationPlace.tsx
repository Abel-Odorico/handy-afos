import React from "react";
import { useTranslation } from "react-i18next";
import "./i18n";
import { PlaceBadge } from "./PlaceBadge";
import { useCloud } from "./stores";

/** Where the chosen provider cleans the dictations, above its settings. */
export const DictationPlace: React.FC = () => {
  const { t } = useTranslation();
  const place = useCloud().places?.find((p) => p.task === "dictation");
  if (!place?.on) return null;
  return (
    <div className="flex items-center justify-between gap-4 px-4 py-3">
      <p className="text-xs text-ink-2">
        {t(`fork.cloud.task.dictation.${place.host ? "leaves" : "stays"}`)}
      </p>
      <PlaceBadge host={place.host} />
    </div>
  );
};
