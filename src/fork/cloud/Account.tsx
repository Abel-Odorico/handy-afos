import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { useSettings } from "@/hooks/useSettings";
import "../insights/i18n";
import "./i18n";
import { errorText } from "../insights/stores";
import { refreshAll, useCloud } from "./stores";

export type Service = "chatgpt" | "openrouter";

const MANAGE: Record<Service, string> = {
  chatgpt: "https://chatgpt.com/settings/usage",
  openrouter: "https://openrouter.ai/settings/keys",
};
const CONNECT_ERRORS = [
  "denied",
  "sign_in_timeout",
  "no_browser",
  "chatgpt_other_account",
  "chatgpt_plan_not_allowed",
];

/** One service's account: connect it, or see and undo the connection. */
export const Account: React.FC<{
  service: Service;
  /** Offered once connected. */
  children?: React.ReactNode;
}> = ({ service, children }) => {
  const { t } = useTranslation();
  const { connections } = useCloud();
  const { fetchPostProcessModels } = useSettings();
  const [waiting, setWaiting] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  if (!connections) return null;

  const chatgpt = service === "chatgpt";
  const { email } = connections.chatgpt;
  const connected = chatgpt
    ? connections.chatgpt.connected
    : connections.openrouter;
  const text = (key: string) => t(`fork.cloud.accounts.${key}`);

  const connect = async (another = false) => {
    setWaiting(true);
    setMessage(null);
    const r = await commands.forkConnect(service, another);
    setWaiting(false);
    if (r.status === "error") {
      if (r.error !== "cancelled") {
        setMessage(
          CONNECT_ERRORS.includes(r.error)
            ? text(`error.${r.error}`)
            : errorText(t, r.error),
        );
      }
      return;
    }
    await refreshAll();
    fetchPostProcessModels(service);
  };
  const disconnect = async () => {
    const r = await commands.forkDisconnect(service);
    if (r.status === "error") setMessage(r.error);
    else setMessage(r.data ? null : text(`notConfirmed.${service}`));
    await refreshAll();
  };

  return (
    <div className="px-4 py-3 space-y-2">
      <div className="flex items-start justify-between gap-4">
        <div className="min-w-0">
          <p className="text-sm font-medium">{text(`${service}.name`)}</p>
          <p className="text-xs text-ink-2 break-words">
            {!connected
              ? text(`${service}.about`)
              : chatgpt
                ? text("using")
                : text("connected")}
            {connected && chatgpt && email && (
              <span className="block text-ink-3">
                {t("fork.cloud.accounts.connectedAs", { email })}
              </span>
            )}
          </p>
        </div>
        {!connected && !waiting && (
          <Button size="sm" className="shrink-0" onClick={() => connect()}>
            {text(`${service}.connect`)}
          </Button>
        )}
        {connected && (
          <Button
            size="sm"
            variant="ghost"
            className="shrink-0"
            onClick={disconnect}
          >
            {text("disconnect")}
          </Button>
        )}
      </div>
      {waiting && (
        <p className="flex items-center gap-2 text-xs" role="status">
          {text("browser")}
          <Button
            size="sm"
            variant="secondary"
            onClick={() => commands.forkConnectCancel()}
          >
            {text("cancel")}
          </Button>
        </p>
      )}
      {connected && (
        <div className="flex flex-wrap items-center gap-2">
          {children}
          <Button
            size="sm"
            variant="secondary"
            onClick={() => openUrl(MANAGE[service])}
          >
            {text(chatgpt ? "manage" : "manageKeys")}
          </Button>
        </div>
      )}
      {chatgpt && !connected && !waiting && email && (
        <button
          type="button"
          onClick={() => connect(true)}
          className="text-xs underline cursor-pointer"
        >
          {text("another")}
        </button>
      )}
      {message && (
        <p className="text-xs text-ink-2 break-words" role="alert">
          {message}
        </p>
      )}
    </div>
  );
};
