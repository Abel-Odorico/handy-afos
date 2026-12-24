import React from "react";
import { useTranslation } from "react-i18next";
import "./i18n";
import { isBlocked, useCloud } from "./stores";

/** A dot in the sidebar while a task the user turned on can't work. */
export const CloudAlert: React.FC = () => {
  const { t } = useTranslation();
  const { places } = useCloud();
  if (!places?.some(isBlocked)) return null;
  return (
    <span
      role="img"
      aria-label={t("fork.cloud.alert")}
      title={t("fork.cloud.alert")}
      className="ms-auto h-2 w-2 shrink-0 rounded-full bg-warning"
    />
  );
};
