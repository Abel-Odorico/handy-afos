import React from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { SettingContainer } from "@/components/ui/SettingContainer";
import { Button } from "@/components/ui/Button";
import { AUTHOR } from "./author";
import { Contribute } from "./Contribute";
import "./i18n";

const SOURCE_URL = "https://github.com/Abel-Odorico/handy-afos";
const HANDY_URL = "https://github.com/cjpais/Handy";
const HANDY_DONATE_URL = "https://handy.computer/donate";

const open = (url: string) =>
  openUrl(url).catch((e) => console.error("Failed to open link:", e));

/** Who makes this app and its code, then the project it is based on and how to support it. */
export const Credit: React.FC = () => {
  const { t } = useTranslation();
  return (
    <>
      <SettingContainer
        title={t("fork.brand.author.title")}
        description={t("fork.brand.author.description")}
        grouped={true}
      >
        <div className="flex items-center gap-3">
          <div className="text-end">
            <p className="text-sm font-medium">{AUTHOR.name}</p>
            <p className="text-xs text-ink-2">{AUTHOR.byline}</p>
          </div>
          <Button
            variant="secondary"
            size="md"
            onClick={() => open(AUTHOR.site)}
          >
            {t("fork.brand.author.site")}
          </Button>
          <Button
            variant="secondary"
            size="md"
            onClick={() => open(AUTHOR.github)}
          >
            {t("fork.brand.author.github")}
          </Button>
        </div>
      </SettingContainer>
      <Contribute />
      <SettingContainer
        title={t("fork.brand.source.title")}
        description={t("fork.brand.source.description")}
        grouped={true}
      >
        <Button variant="secondary" size="md" onClick={() => open(SOURCE_URL)}>
          {t("fork.brand.source.button")}
        </Button>
      </SettingContainer>
      <SettingContainer
        title={t("fork.brand.basedOn.title")}
        description={t("fork.brand.basedOn.description")}
        grouped={true}
        layout="stacked"
      >
        <p className="text-sm text-ink-2">{t("fork.brand.basedOn.details")}</p>
        <div className="flex gap-2 pt-2">
          <Button variant="secondary" size="md" onClick={() => open(HANDY_URL)}>
            {t("fork.brand.basedOn.project")}
          </Button>
          <Button
            variant="secondary"
            size="md"
            onClick={() => open(HANDY_DONATE_URL)}
          >
            {t("fork.brand.basedOn.donate")}
          </Button>
        </div>
      </SettingContainer>
    </>
  );
};
