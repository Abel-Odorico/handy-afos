import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import "../i18n";

/** Advanced settings: transcribe recordings while they are being made. */
export const LiveToggle: React.FC = () => {
  const { t } = useTranslation();
  const [enabled, setEnabled] = useState<boolean | null>(null);

  useEffect(() => {
    commands.forkLiveState().then((s) => setEnabled(s.enabled));
  }, []);

  const change = async (next: boolean) => {
    const result = await commands.forkLiveSetEnabled(next);
    if (result.status === "ok") setEnabled(next);
  };

  return (
    <ToggleSwitch
      checked={enabled ?? true}
      onChange={change}
      isUpdating={enabled === null}
      label={t("fork.live.setting")}
      description={t("fork.live.settingDescription")}
      descriptionMode="tooltip"
      grouped
    />
  );
};
