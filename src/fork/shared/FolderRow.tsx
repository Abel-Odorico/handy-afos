import React from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";

/** "…/com~apple~CloudDocs/Handy/Gravações" as "iCloud Drive › Handy › Gravações". */
const folderLabel = (path: string) => {
  const inICloud = path.split("/com~apple~CloudDocs/")[1];
  return inICloud ? ["iCloud Drive", ...inICloud.split("/")].join(" › ") : path;
};

/** A chosen folder, with a button to change it. */
export const FolderRow: React.FC<{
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
