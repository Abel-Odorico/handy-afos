import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { FileText, History, Users } from "lucide-react";
import { commands } from "@/bindings";
import "../i18n";
import {
  openHistory,
  openParticipants,
  openTranscription,
  type ForkSection,
} from "./navigation";

type Place = Extract<
  ForkSection,
  "history" | "transcriptions" | "participants"
>;

const PLACES = [
  { place: "history", icon: History },
  { place: "transcriptions", icon: FileText },
  { place: "participants", icon: Users },
] as const;

/** Whether Handy's history still holds an entry; it drops the oldest ones. */
async function inHistory(entryId: number) {
  // The page before the next id starts with this one, if it's there.
  const r = await commands.getHistoryEntries(entryId + 1, 1);
  return r.status === "ok" && r.data.entries[0]?.id === entryId;
}

/** Opens the same conversation in the other tabs that show it. */
export const ConversationLinks: React.FC<{
  entryId: number;
  /** Unix seconds. */
  timestamp: number;
  /** The tab these links are in. */
  here: Place;
}> = ({ entryId, timestamp, here }) => {
  const { t } = useTranslation();
  const [kept, setKept] = useState(false);
  useEffect(() => {
    if (here === "history") return;
    let cancelled = false;
    setKept(false);
    inHistory(entryId)
      .then((found) => !cancelled && setKept(found))
      .catch((e) => console.error("Failed to look in the history:", e));
    return () => {
      cancelled = true;
    };
  }, [entryId, here]);

  const open: Record<Place, () => void> = {
    history: () => openHistory(entryId, timestamp),
    transcriptions: () => openTranscription(entryId),
    participants: () => openParticipants(entryId),
  };

  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs">
      <span className="text-ink-3">{t("fork.links.seeIn")}</span>
      {PLACES.filter(
        ({ place }) => place !== here && (place !== "history" || kept),
      ).map(({ place, icon: Icon }) => (
        <button
          key={place}
          type="button"
          onClick={open[place]}
          className="flex items-center gap-1 font-medium text-ink-2 hover:text-logo-primary cursor-pointer"
        >
          <Icon size={13} className="shrink-0" />
          {t(`sidebar.${place}`)}
        </button>
      ))}
    </div>
  );
};
