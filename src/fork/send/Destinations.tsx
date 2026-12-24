import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Bot, Hash } from "lucide-react";
import { commands, type DestinationKind } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { APP_NAME } from "@/fork/brand/name";
import "./i18n";
import { refreshDestinations, sendError, useDestinations } from "./stores";

// Slack's page for a new app, filled in: it can only post to the channels the
// user picks, and reads nothing.
// https://docs.slack.dev/app-manifests/configuring-apps-with-app-manifests
const CREATE_SLACK_APP = `https://api.slack.com/apps?new_app=1&manifest_json=${encodeURIComponent(
  JSON.stringify({
    display_information: { name: APP_NAME },
    features: { bot_user: { display_name: APP_NAME } },
    oauth_config: { scopes: { bot: ["incoming-webhook"] } },
  }),
)}`;

const AddForm: React.FC<{ kind: DestinationKind; onClose: () => void }> = ({
  kind,
  onClose,
}) => {
  const { t } = useTranslation();
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [key, setKey] = useState("");
  const [error, setError] = useState<string | null>(null);
  const steps = t(`fork.send.${kind}.steps`, {
    returnObjects: true,
  }) as string[];

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    const r = await commands.forkDestinationAdd(kind, name, url, key || null);
    if (r.status === "error") {
      setError(sendError(t, r.error, name));
      return;
    }
    await refreshDestinations();
    onClose();
  };

  const field = (
    label: string,
    value: string,
    onChange: (value: string) => void,
    props: React.InputHTMLAttributes<HTMLInputElement>,
  ) => (
    <label className="block space-y-1">
      <span className="text-xs text-ink-2">{label}</span>
      <Input
        value={value}
        onChange={(e) => {
          onChange(e.target.value);
          setError(null);
        }}
        autoComplete="off"
        spellCheck={false}
        className="block w-full"
        {...props}
      />
    </label>
  );

  return (
    <form onSubmit={save} className="p-4 space-y-3 bg-wash">
      <ol className="list-decimal ps-4 space-y-1 text-xs text-ink-2">
        {steps.map((step) => (
          <li key={step}>{step}</li>
        ))}
      </ol>
      {kind === "slack" && (
        <Button
          type="button"
          size="sm"
          variant="secondary"
          onClick={() => openUrl(CREATE_SLACK_APP)}
        >
          {t("fork.send.slack.open")}
        </Button>
      )}
      {field(t(`fork.send.${kind}.name`), name, setName, {
        placeholder: t(`fork.send.${kind}.namePlaceholder`),
        maxLength: 60,
      })}
      {/* The address lets anyone post, so it's hidden like a password. */}
      {field(t(`fork.send.${kind}.url`), url, setUrl, { type: "password" })}
      {kind === "agent" &&
        field(t("fork.send.agent.key"), key, setKey, { type: "password" })}
      <p className="text-xs text-ink-3">{t("fork.send.secret")}</p>
      {error && (
        <p className="text-xs text-error break-words" role="alert">
          {error}
        </p>
      )}
      <div className="flex gap-2">
        <Button type="submit" size="sm" disabled={!name.trim() || !url.trim()}>
          {t("fork.send.save")}
        </Button>
        <Button type="button" size="sm" variant="ghost" onClick={onClose}>
          {t("fork.send.cancel")}
        </Button>
      </div>
    </form>
  );
};

/** The places summaries can be sent to: see, connect and remove them. */
export const Destinations: React.FC = () => {
  const { t } = useTranslation();
  const { destinations, error } = useDestinations();
  const [adding, setAdding] = useState<DestinationKind | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  const remove = async (id: string) => {
    const r = await commands.forkDestinationRemove(id);
    setStatus(r.status === "ok" ? t("fork.send.removed") : r.error);
    await refreshDestinations();
  };

  return (
    <SettingsGroup
      title={t("fork.send.title")}
      description={t("fork.send.description")}
    >
      {destinations?.map(({ id, kind, name, host }) => {
        const Icon = kind === "slack" ? Hash : Bot;
        return (
          <div key={id} className="flex items-center gap-3 px-4 py-2">
            <Icon className="w-4 h-4 shrink-0 text-ink-2" aria-hidden="true" />
            <div className="flex-1 min-w-0">
              <p className="text-sm truncate">{name}</p>
              <p className="text-xs text-ink-3 truncate">
                {t(`fork.send.kind.${kind}`)} · {host}
              </p>
            </div>
            <Button
              size="sm"
              variant="ghost"
              aria-label={t("fork.send.removeName", { name })}
              onClick={() => remove(id)}
            >
              {t("fork.send.remove")}
            </Button>
          </div>
        );
      })}
      {adding ? (
        <AddForm key={adding} kind={adding} onClose={() => setAdding(null)} />
      ) : (
        <div className="flex flex-wrap items-center gap-2 px-4 py-3">
          {destinations?.length === 0 && (
            <p className="flex-1 min-w-40 text-xs text-ink-2">
              {t("fork.send.none")}
            </p>
          )}
          {(["slack", "agent"] as const).map((kind) => (
            <Button
              key={kind}
              size="sm"
              variant="secondary"
              onClick={() => {
                setStatus(null);
                setAdding(kind);
              }}
            >
              {t(`fork.send.add.${kind}`)}
            </Button>
          ))}
        </div>
      )}
      {(error ?? status) && (
        <p className="px-4 py-2 text-xs text-ink-2 break-words" role="status">
          {error ?? status}
        </p>
      )}
    </SettingsGroup>
  );
};
