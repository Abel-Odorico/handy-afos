import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { SettingContainer } from "@/components/ui/SettingContainer";
import { Button } from "@/components/ui/Button";
import { copyToClipboard } from "@/components/settings/history/clipboard";
import { PIX } from "./author";
import "./i18n";

/** The author's Pix key, with who receives it, so it can be checked in the bank. */
export const Contribute: React.FC = () => {
  const { t } = useTranslation();
  const [copied, setCopied] = useState<boolean | null>(null);

  useEffect(() => {
    if (copied === null) return;
    const timer = setTimeout(() => setCopied(null), 2500);
    return () => clearTimeout(timer);
  }, [copied]);

  const label =
    copied === null ? "copy" : copied ? "copied" : ("copyFailed" as const);

  return (
    <SettingContainer
      title={t("fork.brand.pix.title")}
      description={t("fork.brand.pix.description")}
      grouped={true}
      layout="stacked"
    >
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0">
          <p className="text-sm font-mono break-all select-text">{PIX.key}</p>
          <p className="text-sm text-ink-2 select-text">
            {t("fork.brand.pix.receiver", {
              holder: PIX.holder,
              bank: PIX.bank,
            })}
          </p>
        </div>
        <Button
          variant="secondary"
          size="md"
          className="shrink-0"
          aria-live="polite"
          onClick={async () => setCopied(await copyToClipboard(PIX.key))}
        >
          {t(`fork.brand.pix.${label}`)}
        </Button>
      </div>
    </SettingContainer>
  );
};
