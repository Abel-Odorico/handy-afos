import React, { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import type { AskFound, AskPassage } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { copyToClipboard } from "@/components/settings/history/clipboard";
import { errorText } from "../insights/stores";
import { IconButton } from "../transcriptions/IconButton";
import { openPassage, Passage, usePassageTitle } from "./Passage";
import { citedIn, piecesOf, useQuestions, type Question } from "./questions";

/** Says when only some days, or one meeting, were looked at. */
const ScopeNote: React.FC<{ found: AskFound }> = ({ found }) => {
  const { t, i18n } = useTranslation();
  const day = useMemo(
    () =>
      new Intl.DateTimeFormat(i18n.language, {
        day: "numeric",
        month: "short",
        timeZone: "UTC",
      }),
    [i18n.language],
  );
  const notes = [];
  if (found.days) {
    const [from, to] = found.days.map((d) => day.format(new Date(d)));
    notes.push(
      from === to
        ? t("fork.ask.onlyDay", { from })
        : t("fork.ask.onlyDays", { from, to }),
    );
  }
  if (found.last) notes.push(t("fork.ask.onlyLast"));
  return notes.length > 0 ? (
    <p className="text-xs text-ink-2">{notes.join(" · ")}</p>
  ) : null;
};

const Passages: React.FC<{ title: string; children: React.ReactNode }> = ({
  title,
  children,
}) => (
  <div className="space-y-1.5">
    <p className="text-xs font-medium text-ink-2">{title}</p>
    <div className="border border-line rounded-lg divide-y divide-line">
      {children}
    </div>
  </div>
);

export const QuestionCard: React.FC<{
  question: Question;
  onAgain: () => void;
}> = ({ question, onAgain }) => {
  const { t } = useTranslation();
  const titleOf = usePassageTitle();
  const remove = useQuestions((s) => s.remove);
  const [copied, setCopied] = useState<boolean | null>(null);
  const { answer, error, running } = question;
  const found = answer?.found ?? question.found;
  const passages = found?.passages ?? [];
  const text = answer?.text ?? null;

  const byNumber = new Map(passages.map((p) => [p.number, p]));
  const cited = (text ? citedIn(text) : [])
    .map((n) => byNumber.get(n))
    .filter((p): p is AskPassage => p !== undefined);
  /** Shown from 1 on, whatever numbers the model was given. */
  const numberOf = (p: AskPassage) => cited.indexOf(p) + 1;
  const others = passages.filter((p) => !cited.includes(p));

  const copy = async () => {
    const said = piecesOf(text ?? "")
      .map((piece) => {
        if (typeof piece === "string") return piece;
        const p = byNumber.get(piece);
        return p ? ` [${numberOf(p)}]` : "";
      })
      .join("");
    const sources = cited.map((p) => `[${numberOf(p)}] ${titleOf(p)}`);
    setCopied(
      await copyToClipboard(
        [question.text, said, sources.join("\n")].filter(Boolean).join("\n\n"),
      ),
    );
  };

  return (
    <article className="mx-4 px-4 py-3 bg-background border border-line rounded-lg space-y-3">
      <div className="flex items-start gap-2">
        <h2 className="flex-1 min-w-0 text-base font-semibold break-words select-text">
          {question.text}
        </h2>
        <IconButton
          label={t("fork.ask.remove")}
          onClick={() => remove(question.id)}
        >
          <X size={16} />
        </IconButton>
      </div>

      {found && <ScopeNote found={found} />}

      {running && (
        <p className="text-sm text-ink-2" role="status">
          {t(found ? "fork.ask.writing" : "fork.ask.searching")}
        </p>
      )}
      {error && (
        <p className="text-sm text-error break-words" role="alert">
          {errorText(t, error)}
        </p>
      )}

      {text && (
        <p className="text-base whitespace-pre-line break-words select-text">
          {piecesOf(text).map((piece, i) => {
            if (typeof piece === "string") return piece;
            const p = byNumber.get(piece);
            return p ? (
              <button
                key={i}
                onClick={() => openPassage(p)}
                title={titleOf(p)}
                aria-label={titleOf(p)}
                className="ms-1 px-1.5 rounded-full bg-logo-primary/20 text-xs font-semibold align-text-top cursor-pointer hover:bg-background-ui hover:text-white"
              >
                {numberOf(p)}
              </button>
            ) : null;
          })}
        </p>
      )}
      {text && answer && answer.found.missing.length > 0 && (
        <p className="text-xs text-ink-2">
          {t("fork.ask.missing", {
            words: answer.found.missing.join("”, “"),
          })}
        </p>
      )}
      {answer && !text && passages.length > 0 && (
        <div>
          <p className="text-base">{t("fork.ask.notFound")}</p>
          <p className="text-sm text-ink-2">{t("fork.ask.notFoundHint")}</p>
        </div>
      )}
      {!running && !error && found && passages.length === 0 && (
        <p className="text-base">{t("fork.ask.nothing")}</p>
      )}

      {cited.length > 0 && (
        <Passages title={t("fork.ask.sources")}>
          {cited.map((p) => (
            <Passage
              key={p.number}
              passage={p}
              number={numberOf(p)}
              quotes={answer?.quotes
                .filter((q) => q.number === p.number)
                .map((q) => q.text)}
            />
          ))}
        </Passages>
      )}
      {others.length > 0 &&
        (cited.length > 0 ? (
          <details>
            <summary className="text-xs text-ink-2 cursor-pointer">
              {t("fork.ask.others", { count: others.length })}
            </summary>
            <div className="mt-1.5 border border-line rounded-lg divide-y divide-line">
              {others.map((p) => (
                <Passage key={p.number} passage={p} />
              ))}
            </div>
          </details>
        ) : (
          <Passages
            title={t(text ? "fork.ask.uncited" : "fork.ask.passagesOnly")}
          >
            {others.map((p) => (
              <Passage key={p.number} passage={p} />
            ))}
          </Passages>
        ))}

      {answer?.author && (
        <p className="text-[11px] text-ink-3">
          {answer.author} ·{" "}
          {answer.sent_to
            ? t("fork.insights.summary.sentTo", { host: answer.sent_to })
            : t("fork.insights.summary.stayed")}
          {". "}
          {t("fork.ask.check")}
        </p>
      )}
      {!running && (
        <div className="flex items-center gap-2">
          {text && (
            <Button size="sm" variant="secondary" onClick={copy}>
              {t("fork.ask.copy")}
            </Button>
          )}
          <Button size="sm" variant="ghost" onClick={onAgain}>
            {t("fork.ask.retry")}
          </Button>
          {copied !== null && (
            <span className="text-xs text-ink-3" role="status">
              {t(copied ? "fork.ask.copied" : "fork.ask.copyFailed")}
            </span>
          )}
        </div>
      )}
    </article>
  );
};
