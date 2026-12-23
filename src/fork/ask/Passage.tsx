import React, { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight } from "lucide-react";
import type { AskPassage } from "@/bindings";
import { formatClock } from "../shared/format";
import { openTranscription } from "../shared/navigation";

/** A passage's conversation: its title and date. */
export function usePassageTitle() {
  const { t, i18n } = useTranslation();
  const date = useMemo(
    () =>
      new Intl.DateTimeFormat(i18n.language, {
        day: "numeric",
        month: "short",
        year: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      }),
    [i18n.language],
  );
  return (p: AskPassage) =>
    `${p.source_name ?? t("fork.ask.dictationOf")} · ${date.format(p.timestamp * 1000)}`;
}

export const openPassage = (p: AskPassage) =>
  openTranscription(p.entry_id, p.start_ms ?? 0);

/** What was said, with the way to the moment it was said. */
export const Passage: React.FC<{
  passage: AskPassage;
  /** Its number in the answer, when it was cited. */
  number?: number;
  /** Its lines that the answer relies on; the rest shows with a click. */
  quotes?: string[];
}> = ({ passage, number, quotes = [] }) => {
  const { t } = useTranslation();
  const titleOf = usePassageTitle();
  const [whole, setWhole] = useState(false);
  const { start_ms } = passage;
  return (
    <div className="flex gap-3 px-3 py-2.5">
      {number !== undefined && (
        <span className="w-5 h-5 mt-0.5 shrink-0 rounded-full bg-background-ui text-white flex items-center justify-center text-xs font-semibold">
          {number}
        </span>
      )}
      <div className="flex-1 min-w-0 space-y-1">
        <div className="flex items-start justify-between gap-3">
          <p className="text-sm font-semibold break-words min-w-0">
            {titleOf(passage)}
            {start_ms === null && (
              <span className="font-normal text-ink-3">
                {" "}
                · {t("fork.ask.fromSummary")}
              </span>
            )}
          </p>
          <button
            onClick={() => openPassage(passage)}
            className="shrink-0 flex items-center gap-0.5 text-xs text-ink-2 cursor-pointer hover:text-text hover:underline"
          >
            {start_ms
              ? t("fork.ask.openAt", { time: formatClock(start_ms) })
              : t("fork.ask.open")}
            <ChevronRight size={14} />
          </button>
        </div>
        <p
          onClick={() => {
            if (window.getSelection()?.isCollapsed !== false) setWhole(!whole);
          }}
          className={`text-sm text-ink-2 whitespace-pre-line break-words select-text cursor-pointer ${
            whole || quotes.length > 0 ? "" : "line-clamp-3"
          }`}
        >
          {quotes.length === 0
            ? passage.text
            : whole
              ? passage.text.split("\n").map((line, i) => (
                  <span
                    key={i}
                    className={
                      quotes.includes(line.trim())
                        ? "font-medium text-text"
                        : undefined
                    }
                  >
                    {line}
                    {"\n"}
                  </span>
                ))
              : quotes.join("\n")}
        </p>
      </div>
    </div>
  );
};
