import React from "react";
import { useTranslation } from "react-i18next";
import "./i18n";
import "../tasks/i18n";
import { Fold } from "../shared/Fold";
import { OwnerRow, SuggestionStatus, VoiceRow, WordRow } from "./Suggestion";
import { useSuggestions, useSuggestionStatus } from "./store";

/** Of each kind; answering them brings the next ones. */
const SHOWN = 4;

/** Every suggestion, on the dashboard. Nothing at all when there are none. */
export const SuggestionsFold: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { voices, owners, words } = useSuggestions();
  const { refused } = useSuggestionStatus();
  const count = voices.length + owners.length + words.length;
  if (count === 0 && !refused) return null;

  const day = new Intl.DateTimeFormat(i18n.language, {
    day: "numeric",
    month: "short",
  });
  const titleOf = (e: { timestamp: number; source_name: string | null }) => {
    const date = day.format(e.timestamp * 1000);
    return e.source_name
      ? `${e.source_name} · ${date}`
      : t("fork.tasks.dictationOf", { date });
  };
  const groups = [
    {
      title: t("fork.suggest.voices"),
      rows: voices.map((s) => (
        <VoiceRow
          key={`${s.entry_id}/${s.key}`}
          suggestion={s}
          about={titleOf(s)}
        />
      )),
    },
    {
      title: t("fork.suggest.owners"),
      rows: owners.map((s) => (
        <OwnerRow
          key={`${s.task.entry_id}/${s.key}`}
          suggestion={s}
          about={s.task.text}
        />
      )),
    },
    {
      title: t("fork.suggest.words"),
      rows: words.map((s) => <WordRow key={s.key} suggestion={s} />),
    },
  ].filter((g) => g.rows.length > 0);

  return (
    <div className="border-y border-line">
      <Fold
        id="suggestions"
        title={t("fork.suggest.title")}
        note={String(count)}
        description={t("fork.suggest.hint")}
      >
        <div className="space-y-5">
          {groups.map((g) => (
            <section key={g.title} className="space-y-3">
              <h3 className="text-xs font-medium text-ink-2">{g.title}</h3>
              {g.rows.slice(0, SHOWN)}
              {g.rows.length > SHOWN && (
                <p className="text-xs text-ink-3">
                  {t("fork.suggest.more", { count: g.rows.length - SHOWN })}
                </p>
              )}
            </section>
          ))}
          <SuggestionStatus />
        </div>
      </Fold>
    </div>
  );
};
