import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type AiProviderOption } from "@/bindings";
import { Input } from "@/components/ui/Input";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { Switch } from "@/components/ui/Switch";
import { useSettings } from "@/hooks/useSettings";
import "./i18n";
import { Account } from "../cloud/Account";
import { PlaceBadge } from "../cloud/PlaceBadge";
import { errorText, refreshAi, useAiStatus } from "./stores";

const APPLE = "apple_intelligence";

const Row: React.FC<{
  label: string;
  hint?: string;
  children: React.ReactNode;
}> = ({ label, hint, children }) => (
  <label className="flex items-center justify-between gap-4 px-4 py-2">
    <span className="text-sm">
      {label}
      {hint && <span className="block text-xs text-ink-3">{hint}</span>}
    </span>
    {children}
  </label>
);

/** A field that saves when the user leaves it. */
const Field: React.FC<{
  value: string;
  onSave: (value: string) => Promise<void>;
  type?: string;
  list?: string;
}> = ({ value, onSave, ...props }) => {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  return (
    <Input
      variant="compact"
      className="w-64"
      value={draft}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => draft.trim() !== value && onSave(draft.trim())}
      {...props}
    />
  );
};

const ProviderFields: React.FC<{ provider: AiProviderOption }> = ({
  provider,
}) => {
  const { t } = useTranslation();
  const settings = useSettings();
  const id = provider.id;
  const models = settings.postProcessModelOptions[id] ?? [];
  const baseUrl =
    settings.settings?.post_process_providers?.find((p) => p.id === id)
      ?.base_url ?? "";
  const listId = `fork-models-${id}`;

  return (
    <>
      {id === "custom" && (
        <Row label={t("fork.insights.ai.url")}>
          <Field
            value={baseUrl}
            onSave={async (v) => {
              await settings.updatePostProcessBaseUrl(id, v);
              await refreshAi();
            }}
          />
        </Row>
      )}
      {id !== "chatgpt" && (
        <Row
          label={t("fork.insights.ai.key")}
          hint={t("fork.insights.ai.shared")}
        >
          <Field
            type="password"
            value={settings.settings?.post_process_api_keys?.[id] ?? ""}
            onSave={async (v) => {
              await settings.updatePostProcessApiKey(id, v);
              await refreshAi();
            }}
          />
        </Row>
      )}
      {(id === "chatgpt" || id === "openrouter") && <Account service={id} />}
      <Row label={t("fork.insights.ai.model")}>
        <span
          onFocus={() => {
            if (models.length === 0) settings.fetchPostProcessModels(id);
          }}
        >
          <Field
            list={listId}
            value={provider.model}
            onSave={async (v) => {
              await settings.updatePostProcessModel(id, v);
              await refreshAi();
            }}
          />
          <datalist id={listId}>
            {models.map((m) => (
              <option key={m} value={m} />
            ))}
          </datalist>
        </span>
      </Row>
    </>
  );
};

/** Choice of who writes summaries, and the consent to send text out. */
export const AiSetup: React.FC = () => {
  const { t } = useTranslation();
  const status = useAiStatus();
  if (!status) return null;
  const { provider, options, problem, auto } = status;
  const host = provider?.external_host ?? null;

  const act = async (run: Promise<unknown>) => {
    await run;
    await refreshAi();
  };
  const optionLabel = (o: AiProviderOption) =>
    o.external_host
      ? t("fork.insights.ai.goesTo", { name: o.label, host: o.external_host })
      : t("fork.insights.ai.onThisComputer", { name: o.label });
  // What stays on this computer comes first.
  const sorted = [...options].sort(
    (a, b) => Number(!!a.external_host) - Number(!!b.external_host),
  );

  return (
    <SettingsGroup
      title={t("fork.insights.ai.title")}
      description={t("fork.insights.ai.description")}
    >
      <Row label={t("fork.insights.ai.provider")}>
        <select
          value={provider?.id ?? ""}
          onChange={(e) =>
            act(commands.forkAiSetProvider(e.target.value || null))
          }
          className="text-sm bg-background border border-line rounded-md px-2 py-1 max-w-80"
        >
          <option value="">{t("fork.insights.ai.off")}</option>
          {sorted.map((o) => (
            <option key={o.id} value={o.id}>
              {optionLabel(o)}
            </option>
          ))}
        </select>
      </Row>
      {provider && provider.id !== APPLE && (
        <ProviderFields key={provider.id} provider={provider} />
      )}
      {provider && (
        <div className="px-4 py-3 space-y-2 text-sm">
          <PlaceBadge host={host} />
          {host ? (
            <>
              <p>{t("fork.insights.ai.leaves", { host })}</p>
              <label className="flex items-start gap-2 cursor-pointer font-medium">
                <input
                  type="checkbox"
                  className="mt-1"
                  checked={isAllowed(problem)}
                  disabled={problem !== null && problem !== "needs_consent"}
                  onChange={(e) =>
                    act(
                      commands.forkAiAllowHost(e.target.checked ? host : null),
                    )
                  }
                />
                {t("fork.insights.ai.allow", { host })}
              </label>
            </>
          ) : (
            <p className="text-ink-2">
              {t(
                provider.id === APPLE
                  ? "fork.insights.ai.apple"
                  : "fork.insights.ai.local",
              )}
            </p>
          )}
          {problem && problem !== "needs_consent" && (
            <p className="text-xs text-error">{errorText(t, problem)}</p>
          )}
        </div>
      )}
      {provider && !problem && (
        <Row
          label={t("fork.insights.ai.auto")}
          hint={
            host
              ? t("fork.insights.ai.autoSent", { host })
              : t("fork.insights.ai.autoLocal")
          }
        >
          <Switch
            checked={auto}
            onChange={(on) => act(commands.forkAiSetAuto(on))}
            ariaLabel={t("fork.insights.ai.auto")}
          />
        </Row>
      )}
      {auto && status.auto_error && (
        <p className="px-4 py-2 text-xs text-error break-words">
          {t("fork.insights.ai.autoFailed", {
            error: errorText(t, status.auto_error),
          })}
        </p>
      )}
    </SettingsGroup>
  );
};

/** With a model and key in place, only a missing consent stops an external
 * provider, so the box is ticked when nothing does. */
const isAllowed = (problem: string | null) => problem === null;
