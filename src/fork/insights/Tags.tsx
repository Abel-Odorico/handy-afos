import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import { commands, type DashboardEvent, type Tag } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { Fold } from "../shared/Fold";
import { formatDuration, SPEAKER_COLORS } from "../shared/format";
import { openTag } from "../shared/navigation";
import "./i18n";
import { refreshTags, useTags } from "./stores";

const tagColor = (tag: Tag) =>
  SPEAKER_COLORS[tag.color % SPEAKER_COLORS.length];

const Dot: React.FC<{ tag: Tag }> = ({ tag }) => (
  <span
    className="w-2 h-2 rounded-full shrink-0"
    style={{ background: tagColor(tag) }}
  />
);

export const TagChip: React.FC<{ tag: Tag; onRemove?: () => void }> = ({
  tag,
  onRemove,
}) => {
  const { t } = useTranslation();
  return (
    <span className="inline-flex items-center gap-1.5 text-xs bg-wash border border-line rounded-full px-2 py-0.5">
      <Dot tag={tag} />
      {tag.name}
      {onRemove && (
        <button
          onClick={onRemove}
          className="cursor-pointer text-ink-3 hover:text-text"
          aria-label={t("fork.insights.tags.remove", { name: tag.name })}
        >
          <X size={12} />
        </button>
      )}
    </span>
  );
};

/** A conversation's tags, with a field to add one. */
export const EntryTags: React.FC<{ entryId: number }> = ({ entryId }) => {
  const { t } = useTranslation();
  const { tags, tagsOf } = useTags();
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const mine = tagsOf(entryId);

  const run = async (
    action: Promise<{ status: "ok" } | { status: "error"; error: string }>,
  ) => {
    const r = await action;
    setError(r.status === "error" ? r.error : null);
    await refreshTags();
  };
  const add = async (value: string) => {
    if (!value.trim()) return;
    setName("");
    await run(commands.forkTagEntry(entryId, value));
  };

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      {mine.map((tag) => (
        <TagChip
          key={tag.id}
          tag={tag}
          onRemove={() => run(commands.forkUntagEntry(entryId, tag.id))}
        />
      ))}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          add(name);
        }}
      >
        <input
          value={name}
          onChange={(e) => setName(e.target.value)}
          onBlur={() => add(name)}
          list="fork-tag-names"
          placeholder={t("fork.insights.tags.add")}
          aria-label={t("fork.insights.tags.addLabel")}
          className="text-xs bg-transparent border border-dashed border-line-strong rounded-full px-2 py-0.5 w-32 outline-none focus:border-logo-primary"
        />
        <datalist id="fork-tag-names">
          {tags
            .filter((tag) => !mine.includes(tag))
            .map((tag) => (
              <option key={tag.id} value={tag.name} />
            ))}
        </datalist>
      </form>
      {error && <span className="text-xs text-error">{error}</span>}
    </div>
  );
};

const TagRow: React.FC<{ tag: Tag; uses: number }> = ({ tag, uses }) => {
  const { t } = useTranslation();
  const [name, setName] = useState(tag.name);
  const [taken, setTaken] = useState(false);
  const [confirming, setConfirming] = useState(false);
  useEffect(() => setName(tag.name), [tag.name]);

  const rename = async () => {
    setTaken(false);
    if (!name.trim() || name.trim() === tag.name) {
      setName(tag.name);
      return;
    }
    const r = await commands.forkRenameTag(tag.id, name);
    if (r.status === "error") {
      setName(tag.name);
      setTaken(true);
    }
    await refreshTags();
  };

  return (
    <div className="px-4 py-2 flex items-center gap-3">
      <Dot tag={tag} />
      <Input
        variant="compact"
        className="w-48"
        value={name}
        onChange={(e) => setName(e.target.value)}
        onBlur={rename}
        onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
        aria-label={t("fork.insights.tags.rename", { name: tag.name })}
      />
      <span className="flex-1 text-xs text-ink-3">
        {taken
          ? t("fork.insights.tags.taken")
          : t("fork.insights.tags.uses", { count: uses })}
      </span>
      <Button
        size="sm"
        variant={confirming ? "danger" : "danger-ghost"}
        onBlur={() => setConfirming(false)}
        onClick={async () => {
          if (!confirming) return setConfirming(true);
          await commands.forkDeleteTag(tag.id);
          await refreshTags();
        }}
      >
        {confirming
          ? t("fork.insights.tags.deleteConfirm")
          : t("fork.insights.tags.delete")}
      </Button>
    </div>
  );
};

/** Rename and delete tags. */
export const TagManager: React.FC<{ events: DashboardEvent[] }> = ({
  events,
}) => {
  const { t } = useTranslation();
  const { tags, tagsOf } = useTags();
  return (
    <SettingsGroup title={t("fork.insights.tags.title")}>
      {tags.map((tag) => (
        <TagRow
          key={tag.id}
          tag={tag}
          uses={events.filter((e) => tagsOf(e.entry_id).includes(tag)).length}
        />
      ))}
    </SettingsGroup>
  );
};

/** The Dashboard's time and conversations per tag in the period. */
export const TagBreakdown: React.FC<{ events: DashboardEvent[] }> = ({
  events,
}) => {
  const { t } = useTranslation();
  const { tags, tagsOf } = useTags();
  const rows = tags
    .map((tag) => {
      const mine = events.filter((e) => tagsOf(e.entry_id).includes(tag));
      return {
        tag,
        count: mine.length,
        ms: mine.reduce((sum, e) => sum + (e.duration_ms ?? 0), 0),
      };
    })
    .filter((r) => r.count > 0)
    .sort((a, b) => b.ms - a.ms || b.count - a.count);
  if (rows.length === 0) return null;
  const max = Math.max(1, ...rows.map((r) => r.ms));

  return (
    <Fold
      id="tags"
      title={t("fork.insights.tags.breakdown")}
      description={t("fork.insights.tags.breakdownHint")}
    >
      <div className="space-y-2">
        {rows.map(({ tag, count, ms }) => (
          <button
            key={tag.id}
            onClick={() => openTag(tag.id)}
            className="w-full flex items-center gap-3 text-start cursor-pointer group"
          >
            <span className="w-32 shrink-0 text-sm truncate group-hover:underline">
              {tag.name}
            </span>
            <span className="flex-1 h-2 rounded-full bg-line overflow-hidden">
              <span
                className="block h-full rounded-full"
                style={{
                  width: `${(ms / max) * 100}%`,
                  background: tagColor(tag),
                }}
              />
            </span>
            <span className="w-40 shrink-0 text-end text-xs text-ink-2 tabular-nums">
              {formatDuration(ms)} · {t("fork.insights.tags.uses", { count })}
            </span>
          </button>
        ))}
      </div>
    </Fold>
  );
};
