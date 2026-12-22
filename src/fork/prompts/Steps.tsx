// Fork: what transcribing and post-processing each do, at the top of the
// post-processing screen.
import React from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "@/components/ui";
import { Button } from "@/components/ui/Button";
import { navigate } from "@/fork/shared/navigation";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { formatKeyCombination } from "@/lib/utils/keyboard";
import "./i18n";

const STEPS = [
  { id: "transcribe", binding: "transcribe" },
  { id: "rewrite", binding: "transcribe_with_post_process" },
] as const;

export const Steps: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const osType = useOsType();
  const bindings = getSetting("bindings");

  return (
    <SettingsGroup title={t("fork.prompts.steps.title")}>
      <ol className="divide-y divide-line">
        {STEPS.map(({ id, binding }, index) => {
          const keys = bindings?.[binding]?.current_binding;
          return (
            <li key={id} className="flex gap-3 px-4 py-3">
              <span
                aria-hidden="true"
                className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full border border-line text-xs font-semibold"
              >
                {index + 1}
              </span>
              <div className="min-w-0 space-y-1">
                <p className="text-sm font-medium">
                  {t(`fork.prompts.steps.${id}.name`)}
                </p>
                <p className="text-sm text-ink-2">
                  {t(`fork.prompts.steps.${id}.about`)}
                </p>
                {keys && (
                  <p className="text-xs text-ink-3">
                    {t(`fork.prompts.steps.${id}.shortcut`, {
                      keys: formatKeyCombination(keys, osType),
                    })}
                  </p>
                )}
              </div>
            </li>
          );
        })}
      </ol>
      <div className="flex items-center justify-between gap-4 px-4 py-3">
        <div className="min-w-0 space-y-1">
          <p className="text-sm font-medium">
            {t("fork.prompts.steps.meetings.name")}
          </p>
          <p className="text-sm text-ink-2">
            {t("fork.prompts.steps.meetings.about")}
          </p>
        </div>
        <Button
          variant="secondary"
          size="sm"
          className="shrink-0"
          onClick={() => navigate("transcriptions")}
        >
          {t("fork.prompts.steps.meetings.open")}
        </Button>
      </div>
    </SettingsGroup>
  );
};
