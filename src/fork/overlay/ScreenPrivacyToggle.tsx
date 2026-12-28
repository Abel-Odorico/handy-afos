import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import { useScreenPrivacy } from "./useScreenPrivacy";
import "../i18n";

/** Advanced settings: keep the floating windows out of screen sharing. */
export const ScreenPrivacyToggle: React.FC = () => {
  const { t } = useTranslation();
  const { supported, hidden, change } = useScreenPrivacy();
  if (!supported) return null;

  return (
    <ToggleSwitch
      checked={hidden ?? true}
      onChange={change}
      isUpdating={hidden === null}
      label={t("fork.screenPrivacy.setting")}
      description={t("fork.screenPrivacy.description")}
      descriptionMode="tooltip"
      grouped
    />
  );
};
