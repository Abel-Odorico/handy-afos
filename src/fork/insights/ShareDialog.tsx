import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Copy, FileDown, Mail } from "lucide-react";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import "./i18n";
import { copyShare, mailLink, toPlain } from "./share";

/**
 * The summary as it will be shared, to check and change first. Handy sends
 * nothing by itself: it copies, opens a draft or saves a file.
 */
export const ShareDialog: React.FC<{
  title: string;
  text: string;
  onClose: () => void;
}> = ({ title, text: initial, onClose }) => {
  const { t } = useTranslation();
  const [text, setText] = useState(initial);
  const [status, setStatus] = useState<string | null>(null);
  const empty = !text.trim();

  const copy = async () =>
    setStatus(
      t(
        (await copyShare(text))
          ? "fork.insights.share.copied"
          : "fork.insights.summary.copyFailed",
      ),
    );

  const mail = async () => {
    try {
      await openUrl(
        mailLink(t("fork.insights.share.subject", { title }), text),
      );
      setStatus(t("fork.insights.share.mailOpened"));
    } catch (error) {
      console.error("Failed to open a mail draft:", error);
      setStatus(t("fork.insights.share.mailFailed"));
    }
  };

  const saveFile = async () => {
    const name = title.replace(/[\\/:*?"<>|]/g, "-").slice(0, 80);
    const path = await save({
      defaultPath: `${t("fork.insights.share.subject", { title: name }).replace(/:/g, " -")}.txt`,
      filters: [{ name: "TXT", extensions: ["txt"] }],
    });
    if (!path) return;
    const r = await commands.forkWriteTextFile(path, `${toPlain(text)}\n`);
    setStatus(
      r.status === "ok" ? t("fork.transcriptions.exported", { path }) : r.error,
    );
  };

  const action = "flex items-center gap-1.5";
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t("fork.insights.share.title")}
      description={t("fork.insights.share.hint")}
      closeLabel={t("fork.insights.share.close")}
      closeOnBackdrop={text === initial}
      contentFades={false}
    >
      <div className="space-y-3">
        <textarea
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setStatus(null);
          }}
          rows={15}
          aria-label={t("fork.insights.share.text")}
          className="block w-full resize-none rounded-lg border border-line-strong bg-background px-3 py-2.5 text-sm leading-relaxed outline-none focus:border-logo-primary"
        />
        <div className="flex flex-wrap items-center gap-2">
          <Button onClick={copy} disabled={empty} className={action}>
            <Copy size={14} />
            {t("fork.insights.share.copy")}
          </Button>
          <Button
            variant="secondary"
            onClick={mail}
            disabled={empty}
            className={action}
          >
            <Mail size={14} />
            {t("fork.insights.share.mail")}
          </Button>
          <Button
            variant="secondary"
            onClick={saveFile}
            disabled={empty}
            className={action}
          >
            <FileDown size={14} />
            {t("fork.insights.share.save")}
          </Button>
        </div>
        <p
          className="text-xs text-ink-2 min-h-4 break-words"
          role="status"
          aria-live="polite"
        >
          {status ?? t("fork.insights.share.marks")}
        </p>
      </div>
    </Dialog>
  );
};
