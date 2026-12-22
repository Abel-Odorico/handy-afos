// Fork: below Handy's prompt editor, ready-made prompts by purpose and a
// place to try the selected one.
import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { SettingsGroup, Textarea } from "@/components/ui";
import { Button } from "@/components/ui/Button";
import { useSettings } from "@/hooks/useSettings";
import { notify } from "@/stores/noticeStore";
import { PROMPT_TEMPLATES } from "./templates";
import "./i18n";

const TemplateList: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, refreshSettings } = useSettings();
  const [busy, setBusy] = useState(false);

  const prompts = getSetting("post_process_prompts") ?? [];
  const selectedId = getSetting("post_process_selected_prompt_id");

  const use = async (name: string, text: string, existingId?: string) => {
    setBusy(true);
    try {
      let id = existingId;
      if (!id) {
        const added = await commands.addPostProcessPrompt(name, text);
        if (added.status === "error") throw new Error(added.error);
        id = added.data.id;
        await refreshSettings();
      }
      await updateSetting("post_process_selected_prompt_id", id);
    } catch (e) {
      console.error("Failed to use a ready-made prompt:", e);
      notify({ title: t("fork.prompts.addFailed") });
    } finally {
      setBusy(false);
    }
  };

  return (
    <SettingsGroup
      title={t("fork.prompts.title")}
      description={t("fork.prompts.description")}
    >
      {PROMPT_TEMPLATES.map(({ id, text }) => {
        const name = t(`fork.prompts.items.${id}.name`);
        // By name too, so one the user has edited isn't added again.
        const existing =
          prompts.find((p) => p.prompt.trim() === text) ??
          prompts.find((p) => p.name === name);
        const inUse = !!existing && existing.id === selectedId;
        return (
          <div
            key={id}
            className="flex items-center justify-between gap-4 px-4 py-2.5"
          >
            <div className="min-w-0">
              <p className="text-sm font-medium">{name}</p>
              <p className="text-xs text-ink-3">
                {t(`fork.prompts.items.${id}.about`)}
              </p>
            </div>
            <Button
              variant="secondary"
              size="sm"
              className="shrink-0"
              disabled={busy || inUse}
              onClick={() => use(name, text, existing?.id)}
            >
              {inUse ? t("fork.prompts.inUse") : t("fork.prompts.use")}
            </Button>
          </div>
        );
      })}
    </SettingsGroup>
  );
};

interface Trial {
  text: string;
  prompt: string;
  seconds: string;
}

const PromptTrial: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { getSetting } = useSettings();
  const [input, setInput] = useState("");
  const [running, setRunning] = useState(false);
  const [trial, setTrial] = useState<Trial | null>(null);
  const [error, setError] = useState<string | null>(null);

  const selected = (getSetting("post_process_prompts") ?? []).find(
    (p) => p.id === getSetting("post_process_selected_prompt_id"),
  );

  const run = async () => {
    if (!selected) return;
    setRunning(true);
    setTrial(null);
    setError(null);
    const started = performance.now();
    try {
      const result = await commands.forkTryPrompt(input);
      if (result.status === "ok") {
        const seconds = (performance.now() - started) / 1000;
        setTrial({
          text: result.data,
          prompt: selected.name,
          seconds: seconds.toLocaleString(i18n.language, {
            maximumFractionDigits: 1,
          }),
        });
      } else {
        const reasons: Record<string, string> = {
          timeout: t("fork.prompts.try.timeout"),
          too_long: t("fork.prompts.try.tooLong"),
        };
        setError(reasons[result.error] ?? t("fork.prompts.try.failed"));
      }
    } catch (e) {
      console.error("Failed to try the prompt:", e);
      setError(t("fork.prompts.try.failed"));
    } finally {
      setRunning(false);
    }
  };

  return (
    <SettingsGroup
      title={t("fork.prompts.try.title")}
      description={t("fork.prompts.try.description")}
    >
      <div className="space-y-3 px-4 py-3">
        <label className="flex flex-col gap-2 text-sm font-semibold">
          {t("fork.prompts.try.before")}
          <Textarea
            value={input}
            onChange={(e) => setInput(e.target.value)}
            placeholder={t("fork.prompts.try.placeholder")}
          />
        </label>
        <Button
          variant="primary"
          size="md"
          disabled={running || !selected || !input.trim()}
          onClick={run}
        >
          {running ? t("fork.prompts.try.running") : t("fork.prompts.try.run")}
        </Button>
        <div aria-live="polite">
          {error && <p className="text-sm text-error">{error}</p>}
          {trial && (
            <div className="space-y-2">
              <p className="text-sm font-semibold">
                {t("fork.prompts.try.after")}
              </p>
              <p className="select-text whitespace-pre-wrap break-words rounded-md border border-line bg-wash p-3 text-sm">
                {trial.text}
              </p>
              <p className="text-xs text-ink-3">
                {t("fork.prompts.try.took", {
                  seconds: trial.seconds,
                  prompt: trial.prompt,
                })}
              </p>
            </div>
          )}
        </div>
      </div>
    </SettingsGroup>
  );
};

export const PromptTools: React.FC = () => {
  const { getSetting } = useSettings();
  const prompts = getSetting("post_process_prompts");
  const selectedId = getSetting("post_process_selected_prompt_id");

  // The menu of the Handy icon lists the prompts too.
  useEffect(() => {
    commands
      .forkPromptsChanged()
      .catch((e) => console.warn("Failed to refresh the tray menu:", e));
  }, [prompts, selectedId]);

  return (
    <>
      <TemplateList />
      <PromptTrial />
    </>
  );
};
