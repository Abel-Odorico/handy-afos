import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { Bot, Hash } from "lucide-react";
import { commands, type Destination } from "@/bindings";
import { Button } from "@/components/ui/Button";
import "./i18n";
import { navigate } from "../shared/navigation";
import { sendError, useDestinations } from "./stores";

/** A button for each connected place. One click sends `text`, once. */
export const SendTo: React.FC<{
  title: string;
  text: string;
  onStatus: (status: string) => void;
}> = ({ title, text, onStatus }) => {
  const { t } = useTranslation();
  const { destinations } = useDestinations();
  const [sending, setSending] = useState<string | null>(null);
  // What each place already got, so a second click doesn't repeat it.
  const [sent, setSent] = useState<Record<string, string>>({});
  if (!destinations) return null;

  if (!destinations.length) {
    return (
      <Button size="sm" variant="ghost" onClick={() => navigate("cloud")}>
        {t("fork.send.connect")}
      </Button>
    );
  }

  const send = async ({ id, name }: Destination) => {
    setSending(id);
    onStatus(t("fork.send.sending"));
    const r = await commands.forkSend(id, title, text);
    setSending(null);
    if (r.status === "ok") {
      setSent((all) => ({ ...all, [id]: text }));
      onStatus(t("fork.send.sent", { name }));
    } else {
      onStatus(sendError(t, r.error, name));
    }
  };

  return (
    <div
      role="group"
      aria-label={t("fork.send.to")}
      className="flex flex-wrap items-center gap-2"
    >
      <span className="text-xs text-ink-2">{t("fork.send.to")}</span>
      {destinations.map((destination) => {
        const { id, kind, name } = destination;
        const Icon = kind === "slack" ? Hash : Bot;
        return (
          <Button
            key={id}
            size="sm"
            variant="secondary"
            onClick={() => send(destination)}
            disabled={!text.trim() || sending !== null || sent[id] === text}
            title={t(`fork.send.kind.${kind}`)}
            className="flex items-center gap-1.5 max-w-48"
          >
            <Icon size={14} className="shrink-0" aria-hidden="true" />
            <span className="truncate">
              {kind === "slack" ? name.replace(/^#/, "") : name}
            </span>
          </Button>
        );
      })}
    </div>
  );
};
