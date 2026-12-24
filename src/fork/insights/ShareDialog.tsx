import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Copy, FileDown, Mail } from "lucide-react";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import "./i18n";
import { SendTo } from "../send/SendTo";
import { copyShare, mailLink, toPlain } from "./share";

/**
 * The text as it will be shared, to check and change first. Nothing leaves
 * without a click: copy, open a draft, save a file or send to a place the user
 * connected.
 */
export const ShareDialog: React.FC<{
  /** The dialog's own title; about a summary unless said otherwise. */
  heading?: string;
  /** Names the e-mail, the file and the message. */
  subject: string;
  text: string;
  onClose: () => void;
}> = ({ heading, subject, text: initial, onClose }) => {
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
      await openUrl(mailLink(subject, text));
      setStatus(t("fork.insights.share.mailOpened"));
    } catch (error) {
      console.error("Failed to open a mail draft:", error);
      setStatus(t("fork.insights.share.mailFailed"));
    }
  };

  const saveFile = async () => {
    const name = subject
      .replace(/:/g, " -")
      .replace(/[\\/*?"<>|]/g, "-")
      .slice(0, 90);
    const path = await save({
      defaultPath: `${name}.txt`,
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
      title={heading ?? t("fork.insights.share.title")}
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
          rows={13}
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
        <SendTo title={subject} text={text} onStatus={setStatus} />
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
