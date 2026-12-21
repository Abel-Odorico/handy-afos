import React, { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { formatDuration, SPEAKER_COLORS } from "../shared/format";
import { refreshPeople, type Person } from "../shared/usePeople";

interface Props {
  people: Person[];
  titleOf: (entryId: number) => string;
  onOpen: (entryId: number) => void;
}

/** Everyone named across recordings, with talk time and where they appear. */
export const PeopleList: React.FC<Props> = ({ people, titleOf, onOpen }) => {
  const { t, i18n } = useTranslation();
  const [open, setOpen] = useState<string | null>(null);
  const [confirming, setConfirming] = useState<string | null>(null);
  const date = useMemo(
    () =>
      new Intl.DateTimeFormat(i18n.language, {
        day: "numeric",
        month: "short",
      }),
    [i18n.language],
  );
  const maxMs = Math.max(1, ...people.map((p) => p.talkMs));

  const forget = async (name: string) => {
    await commands.forkForgetVoice(name);
    setConfirming(null);
    refreshPeople();
  };

  return (
    <div className="divide-y divide-line">
      {people.map((p, i) => (
        <div key={p.name} className="px-4 py-2.5 space-y-1.5">
          <button
            onClick={() => setOpen(open === p.name ? null : p.name)}
            className="w-full flex items-center gap-3 text-start cursor-pointer"
            aria-expanded={open === p.name}
          >
            <span
              className="w-7 h-7 rounded-full shrink-0 flex items-center justify-center text-xs font-semibold text-white"
              style={{ background: SPEAKER_COLORS[i % SPEAKER_COLORS.length] }}
            >
              {p.name.slice(0, 1).toUpperCase()}
            </span>
            <span className="flex-1 min-w-0">
              <span className="flex items-center gap-2">
                <span className="text-sm font-medium truncate">{p.name}</span>
                {p.remembered && (
                  <span className="text-[10px] px-1.5 py-0.5 rounded bg-line text-ink-2">
                    {t("fork.participants.remembered")}
                  </span>
                )}
              </span>
              <span className="block text-xs text-ink-3">
                {t("fork.participants.recordingsCount", {
                  count: p.recordings,
                })}{" "}
                · {t("fork.participants.turns", { count: p.turns })} ·{" "}
                {t("fork.participants.lastSeen", {
                  date: date.format(p.lastSeen * 1000),
                })}
              </span>
            </span>
            <span className="w-28 shrink-0 space-y-1 text-end">
              <span className="block text-sm font-semibold tabular-nums">
                {formatDuration(p.talkMs)}
              </span>
              <span className="block h-1 rounded-full bg-line overflow-hidden">
                <span
                  className="block h-full rounded-full"
                  style={{
                    width: `${(p.talkMs / maxMs) * 100}%`,
                    background: SPEAKER_COLORS[i % SPEAKER_COLORS.length],
                  }}
                />
              </span>
            </span>
          </button>
          {open === p.name && (
            <div className="ps-10 space-y-1">
              {[...p.appearances]
                .sort((a, b) => b.timestamp - a.timestamp)
                .map((a) => (
                  <button
                    key={a.entry_id}
                    onClick={() => onOpen(a.entry_id)}
                    className="w-full flex justify-between gap-2 text-xs text-ink-2 hover:text-ink cursor-pointer"
                  >
                    <span className="truncate">
                      {titleOf(a.entry_id)} · {date.format(a.timestamp * 1000)}
                    </span>
                    <span className="tabular-nums shrink-0">
                      {formatDuration(a.talk_ms)}
                    </span>
                  </button>
                ))}
              {p.remembered &&
                (confirming === p.name ? (
                  <button
                    className="text-xs text-error underline cursor-pointer"
                    onClick={() => forget(p.name)}
                  >
                    {t("fork.participants.forgetConfirm")}
                  </button>
                ) : (
                  <button
                    className="text-xs text-ink-3 underline cursor-pointer"
                    onClick={() => setConfirming(p.name)}
                  >
                    {t("fork.participants.forget")}
                  </button>
                ))}
            </div>
          )}
        </div>
      ))}
    </div>
  );
};
