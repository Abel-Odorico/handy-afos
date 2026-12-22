import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { CalendarDays, Pencil, User, X } from "lucide-react";
import type { ItemEdit, MeetingItem } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { openTranscription } from "../shared/navigation";
import { TagChip } from "../insights/Tags";
import { useTags } from "../insights/stores";
import { dateOf, groupOf, isDate } from "./items";

/** Names offered when assigning a task. */
export const PEOPLE_LIST = "fork-task-people";

interface ItemRowProps {
  item: MeetingItem;
  /** The conversation it came from. */
  title: string;
  onSave: (change: Partial<ItemEdit>) => Promise<string | null>;
  onHide: () => void;
}

const Editor: React.FC<{
  item: MeetingItem;
  onSave: ItemRowProps["onSave"];
  onClose: () => void;
}> = ({ item, onSave, onClose }) => {
  const { t } = useTranslation();
  const [text, setText] = useState(item.text);
  const [owner, setOwner] = useState(item.owner ?? "");
  const [due, setDue] = useState(isDate(item.due) ? item.due : "");
  const isTask = item.kind === "task";
  const said = item.due !== null && !isDate(item.due) ? item.due : null;
  const field = "flex flex-col gap-1 text-xs text-ink-2";

  return (
    <form
      className="flex-1 min-w-0 space-y-3"
      onSubmit={async (e) => {
        e.preventDefault();
        const failed = await onSave({
          text,
          owner: owner.trim() || null,
          // Words that name no date stay until a date replaces them.
          due: due || said,
        });
        if (!failed) onClose();
      }}
      onKeyDown={(e) => e.key === "Escape" && onClose()}
    >
      <label className={field}>
        {t("fork.tasks.text")}
        <textarea
          autoFocus
          rows={2}
          value={text}
          onChange={(e) => setText(e.target.value)}
          className="w-full text-sm text-text bg-background border border-line-strong rounded-md px-2 py-1 outline-none focus:border-logo-primary"
        />
      </label>
      {isTask && (
        <div className="flex flex-wrap gap-3">
          <label className={field}>
            {t("fork.tasks.owner")}
            <Input
              variant="compact"
              className="w-44"
              list={PEOPLE_LIST}
              value={owner}
              onChange={(e) => setOwner(e.target.value)}
            />
          </label>
          <label className={field}>
            {t("fork.tasks.due")}
            <Input
              variant="compact"
              type="date"
              className="w-40"
              value={due}
              onChange={(e) => setDue(e.target.value)}
            />
          </label>
        </div>
      )}
      {said && (
        <p className="text-xs text-ink-2">
          {t("fork.tasks.dueSaid", { said })}
        </p>
      )}
      <div className="flex gap-2">
        <Button size="sm" type="submit" disabled={!text.trim()}>
          {t("fork.tasks.save")}
        </Button>
        <Button size="sm" type="button" variant="ghost" onClick={onClose}>
          {t("fork.tasks.cancel")}
        </Button>
      </div>
    </form>
  );
};

export const ItemRow: React.FC<ItemRowProps> = ({
  item,
  title,
  onSave,
  onHide,
}) => {
  const { t, i18n } = useTranslation();
  const { tagsOf } = useTags();
  const [editing, setEditing] = useState(false);
  const isTask = item.kind === "task";
  const done = item.done_at !== null;
  const late = !done && groupOf(item, new Date()) === "overdue";
  const day = new Intl.DateTimeFormat(i18n.language, {
    weekday: "short",
    day: "numeric",
    month: "short",
  });
  const chip =
    "inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 cursor-pointer hover:bg-line";
  const icon =
    "p-1 rounded-md cursor-pointer text-ink-3 hover:text-text hover:bg-line";

  return (
    <li className="px-4 py-3 flex items-start gap-3">
      {isTask && (
        <input
          type="checkbox"
          checked={done}
          onChange={(e) => onSave({ done: e.target.checked })}
          aria-label={t(done ? "fork.tasks.markOpen" : "fork.tasks.markDone", {
            text: item.text,
          })}
          className="mt-0.5 w-4 h-4 shrink-0 cursor-pointer accent-logo-primary"
        />
      )}
      {editing ? (
        <Editor item={item} onSave={onSave} onClose={() => setEditing(false)} />
      ) : (
        <>
          <div className="flex-1 min-w-0 space-y-1">
            <p
              className={`text-sm break-words select-text ${done ? "line-through text-ink-3" : ""}`}
            >
              {item.text}
            </p>
            <div className="flex flex-wrap items-center gap-x-1 gap-y-1 -ms-1.5 text-xs text-ink-2">
              {isTask && (
                <>
                  <button
                    className={`${chip} ${item.owner ? "font-medium text-text" : "text-ink-3"}`}
                    onClick={() => setEditing(true)}
                  >
                    <User size={13} className="shrink-0" />
                    {item.owner ?? t("fork.tasks.addOwner")}
                  </button>
                  <button
                    className={`${chip} ${late ? "font-medium text-error" : item.due ? "text-text" : "text-ink-3"}`}
                    onClick={() => setEditing(true)}
                  >
                    <CalendarDays size={13} className="shrink-0" />
                    {isDate(item.due)
                      ? day.format(dateOf(item.due))
                      : (item.due ?? t("fork.tasks.addDue"))}
                  </button>
                </>
              )}
              <button
                className={`${chip} min-w-0 max-w-full underline decoration-line-strong`}
                title={t("fork.tasks.openConversation")}
                onClick={() => openTranscription(item.entry_id)}
              >
                <span className="truncate">{title}</span>
              </button>
              {tagsOf(item.entry_id).map((tag) => (
                <TagChip key={tag.id} tag={tag} />
              ))}
            </div>
          </div>
          <button
            className={icon}
            onClick={() => setEditing(true)}
            title={t("fork.tasks.edit")}
            aria-label={t("fork.tasks.editItem", { text: item.text })}
          >
            <Pencil size={14} />
          </button>
          <button
            className={icon}
            onClick={onHide}
            title={t("fork.tasks.hide")}
            aria-label={t("fork.tasks.hideItem", { text: item.text })}
          >
            <X size={14} />
          </button>
        </>
      )}
    </li>
  );
};
