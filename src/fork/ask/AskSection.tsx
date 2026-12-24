import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import "../i18n";
import "../insights/i18n";
import "./i18n";
import { PlaceBadge } from "../cloud/PlaceBadge";
import { AiSetup } from "../insights/AiSetup";
import { errorText, estimateTokens, useAiStatus } from "../insights/stores";
import { QuestionCard } from "./QuestionCard";
import { useQuestions } from "./questions";

/** The most a question sends to a service: MAX_CHARS in
 * src-tauri/src/fork/ask.rs, and the instructions. */
const MAX_CHARS = 21_500;
const EXAMPLES = ["decided", "week", "yesterday"] as const;

/** Questions about past conversations, answered with where it was said. */
export const AskSection: React.FC = () => {
  const { t, i18n } = useTranslation();
  const status = useAiStatus();
  const { list, ask } = useQuestions();
  const [draft, setDraft] = useState("");
  const [setup, setSetup] = useState(false);
  const ready = status !== null && status.problem === null;
  const host = status?.provider?.external_host ?? null;
  const running = list.some((q) => q.running);

  const send = (text: string) => {
    if (!text.trim() || running || !status) return;
    ask(text.trim(), ready);
    setDraft("");
  };

  return (
    <div className="max-w-3xl w-full mx-auto space-y-4">
      <div className="px-4">
        <h1 className="text-lg font-semibold">{t("fork.ask.title")}</h1>
        <p className="text-sm text-ink-2">{t("fork.ask.intro")}</p>
      </div>

      <form
        onSubmit={(e) => {
          e.preventDefault();
          send(draft);
        }}
        className="mx-4 space-y-2"
      >
        <div className="flex items-end gap-2 p-2 bg-background border border-line rounded-lg focus-within:border-logo-primary">
          <textarea
            rows={2}
            autoFocus
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (
                e.key === "Enter" &&
                !e.shiftKey &&
                !e.nativeEvent.isComposing
              ) {
                e.preventDefault();
                send(draft);
              }
            }}
            placeholder={t("fork.ask.placeholder")}
            aria-label={t("fork.ask.label")}
            className="flex-1 min-w-0 px-1 bg-transparent outline-none resize-none text-base"
          />
          <Button type="submit" disabled={!draft.trim() || running || !status}>
            {t("fork.ask.action")}
          </Button>
        </div>
        {status && (
          <p className="text-xs text-ink-2">
            {ready && (
              <span className="inline-flex align-middle me-2">
                <PlaceBadge host={host} />
              </span>
            )}
            {ready
              ? host
                ? t("fork.ask.sends", {
                    host,
                    tokens: new Intl.NumberFormat(i18n.language).format(
                      estimateTokens(MAX_CHARS),
                    ),
                  })
                : t("fork.ask.local")
              : status.problem === "not_configured"
                ? t("fork.ask.noModel")
                : t("fork.ask.notReady", {
                    problem: errorText(t, status.problem ?? ""),
                  })}{" "}
            <button
              type="button"
              onClick={() => setSetup(!setup)}
              aria-expanded={setup}
              className="underline cursor-pointer text-text"
            >
              {t("fork.ask.setup")}
            </button>
          </p>
        )}
      </form>
      {setup && (
        <div className="space-y-3">
          <p className="px-4 text-xs text-ink-2">{t("fork.ask.sameModel")}</p>
          <AiSetup />
        </div>
      )}

      {list.length === 0 ? (
        <div className="px-4 space-y-2">
          <p className="text-sm font-medium">{t("fork.ask.examplesTitle")}</p>
          <div className="flex flex-wrap gap-2">
            {EXAMPLES.map((e) => (
              <button
                key={e}
                onClick={() => send(t(`fork.ask.examples.${e}`))}
                className="px-3 py-1.5 text-sm text-start border border-line rounded-full cursor-pointer hover:bg-line/60"
              >
                {t(`fork.ask.examples.${e}`)}
              </button>
            ))}
          </div>
          <p className="text-xs text-ink-2">{t("fork.ask.tip")}</p>
        </div>
      ) : (
        <>
          {list.map((q) => (
            <QuestionCard
              key={q.id}
              question={q}
              onAgain={() => send(q.text)}
            />
          ))}
          <p className="px-4 text-xs text-ink-3">{t("fork.ask.kept")}</p>
        </>
      )}
    </div>
  );
};
