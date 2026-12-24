import React, { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Search } from "lucide-react";
import type { ItemEdit, MeetingItem } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { copyToClipboard } from "@/components/settings/history/clipboard";
import "../i18n";
import "../insights/i18n";
import "./i18n";
import { useTags } from "../insights/stores";
import { normalize } from "../shared/format";
import { summarize, usePeople } from "../shared/usePeople";
import { ShareDialog } from "../insights/ShareDialog";
import { SuggestionStatus } from "../suggest/Suggestion";
import { useSuggestions } from "../suggest/store";
import { CatchUp } from "./CatchUp";
import { ItemRow, PEOPLE_LIST } from "./ItemRow";
import { dateOf, grouped, idOf, useItems } from "./items";

type Kind = "task" | "decision";
type State = "open" | "done" | "all";
/** Owner filter: no filter, or tasks without one; else `=` and a name. */
const ANYONE = "";
const NOBODY = "-";
const ANY_TAG = 0;

const selectClass =
  "text-xs bg-background border border-line rounded-md px-2 py-1 max-w-48";

/** Buttons of which one is on. */
function Choice<T extends string>({
  label,
  options,
  value,
  onChange,
}: {
  label: string;
  options: { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <div
      role="group"
      aria-label={label}
      className="flex gap-1 bg-background border border-line rounded-lg p-0.5"
    >
      {options.map((o) => (
        <button
          key={o.value}
          onClick={() => onChange(o.value)}
          aria-pressed={value === o.value}
          className={`px-2.5 py-1 text-xs rounded-md cursor-pointer transition-colors ${
            value === o.value
              ? "bg-background-ui text-white font-medium"
              : "text-ink-2 hover:bg-line"
          }`}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export const TasksSection: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { items, error, save } = useItems();
  const people = usePeople();
  const suggestions = useSuggestions();
  const { tags, tagsOf } = useTags();
  const [kind, setKind] = useState<Kind>("task");
  const [state, setState] = useState<State>("open");
  const [owner, setOwner] = useState(ANYONE);
  const [tag, setTag] = useState(ANY_TAG);
  const [query, setQuery] = useState("");
  const [hidden, setHidden] = useState<MeetingItem | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [sharing, setSharing] = useState(false);

  const day = useMemo(
    () =>
      new Intl.DateTimeFormat(i18n.language, {
        day: "numeric",
        month: "short",
      }),
    [i18n.language],
  );
  const titleOf = (e: { timestamp: number; source_name: string | null }) => {
    const date = day.format(e.timestamp * 1000);
    return e.source_name
      ? `${e.source_name} · ${date}`
      : t("fork.tasks.dictationOf", { date });
  };

  const owners = useMemo(
    () =>
      [
        ...new Set((items ?? []).flatMap((i) => (i.owner ? [i.owner] : []))),
      ].sort((a, b) => a.localeCompare(b)),
    [items],
  );
  const names = useMemo(
    () => [...new Set([...summarize(people).map((p) => p.name), ...owners])],
    [people, owners],
  );

  const ofKind = (items ?? []).filter((i) => i.kind === kind);
  const q = normalize(query.trim());
  const isTask = kind === "task";
  const shown = ofKind.filter(
    (i) =>
      (!isTask ||
        state === "all" ||
        (state === "done") === (i.done_at !== null)) &&
      (!isTask ||
        owner === ANYONE ||
        (owner === NOBODY ? i.owner === null : owner === `=${i.owner}`)) &&
      (tag === ANY_TAG || tagsOf(i.entry_id).some((x) => x.id === tag)) &&
      (!q ||
        normalize(
          [
            i.text,
            i.owner ?? "",
            i.source_name ?? "",
            ...tagsOf(i.entry_id).map((x) => x.name),
          ].join(" "),
        ).includes(q)),
  );
  const filtered = q !== "" || tag !== ANY_TAG || (isTask && owner !== ANYONE);

  const open = shown.filter((i) => i.done_at === null);
  const done = shown
    .filter((i) => i.done_at !== null)
    .sort((a, b) => (b.done_at ?? 0) - (a.done_at ?? 0));
  const sections: { title: string | null; items: MeetingItem[] }[] = isTask
    ? [
        ...grouped(open, new Date()).map((g) => ({
          title: t(`fork.tasks.group.${g.group}`),
          items: g.items,
        })),
        ...(done.length > 0
          ? [
              {
                title: state === "all" ? t("fork.tasks.state.done") : null,
                items: done,
              },
            ]
          : []),
      ]
    : shown.length > 0
      ? [{ title: null, items: shown }]
      : [];

  const change = async (item: MeetingItem, edit: Partial<ItemEdit>) => {
    const failed = await save(item, edit);
    setStatus(failed === "item_gone" ? t("fork.tasks.gone") : failed);
    return failed;
  };

  const copy = async () => {
    const line = (i: MeetingItem) => {
      const due = i.due && day.format(dateOf(i.due));
      const extra = [i.owner, due, titleOf(i)].filter(Boolean).join(" · ");
      const mark = isTask ? (i.done_at === null ? "- [ ]" : "- [x]") : "-";
      return `${mark} ${i.text} (${extra})`;
    };
    const text = sections
      .map((s) =>
        [...(s.title ? [`**${s.title}**`] : []), ...s.items.map(line)].join(
          "\n",
        ),
      )
      .join("\n\n");
    setStatus(
      t(
        (await copyToClipboard(text))
          ? "fork.tasks.copied"
          : "fork.tasks.copyFailed",
      ),
    );
  };

  /** The list in the marks chat apps read; see ../insights/share.ts. */
  const shared = () => {
    const line = (i: MeetingItem) => {
      const due = i.due && day.format(dateOf(i.due));
      const notes = [i.owner, due, titleOf(i)].filter(Boolean).join(", ");
      return `• ${i.text} (${notes})`;
    };
    return [
      `*${t(`fork.tasks.kind.${kind}`)}*`,
      ...sections.map((s) =>
        [...(s.title ? [`*${s.title}*`] : []), ...s.items.map(line)].join("\n"),
      ),
    ].join("\n\n");
  };

  const emptyText = filtered
    ? t("fork.tasks.empty.filtered")
    : !isTask
      ? t("fork.tasks.empty.decisions")
      : ofKind.length > 0 && state === "open"
        ? t("fork.tasks.empty.allDone")
        : t("fork.tasks.empty.filtered");

  return (
    <div className="max-w-3xl w-full mx-auto space-y-4">
      <div className="flex items-center justify-between px-4 gap-3 flex-wrap">
        <div>
          <h1 className="text-lg font-semibold">{t("fork.tasks.title")}</h1>
          <p className="text-xs text-ink-2">{t("fork.tasks.intro")}</p>
        </div>
        <Choice<Kind>
          label={t("fork.tasks.kind.label")}
          value={kind}
          onChange={setKind}
          options={(["task", "decision"] as const).map((value) => ({
            value,
            label: t(`fork.tasks.kind.${value}`),
          }))}
        />
      </div>

      <CatchUp titleOf={titleOf} />

      {items && items.length > 0 && (
        <>
          <label className="flex items-center gap-2 mx-4 px-3 py-2 bg-background border border-line rounded-lg focus-within:border-logo-primary">
            <Search size={16} className="text-ink-3 shrink-0" />
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t("fork.tasks.searchPlaceholder")}
              aria-label={t("fork.tasks.search")}
              className="flex-1 bg-transparent outline-none text-sm"
            />
          </label>
          <div className="flex flex-wrap items-center gap-2 px-4">
            {isTask && (
              <>
                <Choice<State>
                  label={t("fork.tasks.state.label")}
                  value={state}
                  onChange={setState}
                  options={(["open", "done", "all"] as const).map((value) => ({
                    value,
                    label: t(`fork.tasks.state.${value}`),
                  }))}
                />
                <select
                  value={owner}
                  onChange={(e) => setOwner(e.target.value)}
                  className={selectClass}
                  aria-label={t("fork.tasks.owner")}
                >
                  <option value={ANYONE}>{t("fork.tasks.anyone")}</option>
                  <option value={NOBODY}>{t("fork.tasks.nobody")}</option>
                  {/* The one chosen stays, even with no tasks left. */}
                  {[
                    ...new Set([
                      ...owners,
                      ...(owner.startsWith("=") ? [owner.slice(1)] : []),
                    ]),
                  ].map((name) => (
                    <option key={name} value={`=${name}`}>
                      {name}
                    </option>
                  ))}
                </select>
              </>
            )}
            {tags.length > 0 && (
              <select
                value={tag}
                onChange={(e) => setTag(Number(e.target.value))}
                className={selectClass}
                aria-label={t("fork.insights.tags.filter")}
              >
                <option value={ANY_TAG}>{t("fork.insights.tags.any")}</option>
                {tags.map((x) => (
                  <option key={x.id} value={x.id}>
                    {x.name}
                  </option>
                ))}
              </select>
            )}
            {filtered && (
              <button
                onClick={() => {
                  setOwner(ANYONE);
                  setTag(ANY_TAG);
                  setQuery("");
                }}
                className="text-xs text-ink-3 underline cursor-pointer"
              >
                {t("fork.tasks.clear")}
              </button>
            )}
            <span className="ms-auto flex items-center gap-2 text-xs text-ink-3">
              {t("fork.tasks.count", { count: shown.length })}
              <Button
                size="sm"
                variant="secondary"
                onClick={copy}
                disabled={shown.length === 0}
              >
                {t("fork.tasks.copy")}
              </Button>
              <Button
                size="sm"
                variant="secondary"
                onClick={() => setSharing(true)}
                disabled={shown.length === 0}
              >
                {t("fork.insights.share.action")}
              </Button>
            </span>
          </div>
        </>
      )}

      {error && <p className="px-4 text-sm text-error">{error}</p>}
      {status && (
        <p className="px-4 text-sm text-ink-2 break-words" role="status">
          {status}
        </p>
      )}
      {hidden && (
        <p
          className="px-4 text-sm text-ink-2 flex items-center gap-2"
          role="status"
        >
          <span className="truncate">
            {t("fork.tasks.hidden", { text: hidden.text })}
          </span>
          <button
            className="underline cursor-pointer shrink-0"
            onClick={async () => {
              if (!(await change(hidden, { hidden: false }))) setHidden(null);
            }}
          >
            {t("fork.tasks.undo")}
          </button>
        </p>
      )}

      <SuggestionStatus className="px-4" />

      <datalist id={PEOPLE_LIST}>
        {names.map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>

      {sections.map((s) => (
        <section key={s.title ?? "all"} className="space-y-1.5">
          {s.title && (
            <h2 className="px-4 text-xs font-medium text-ink-2">
              {s.title} · {s.items.length}
            </h2>
          )}
          <ul className="bg-background border border-line rounded-lg divide-y divide-line">
            {s.items.map((item) => (
              <ItemRow
                key={idOf(item)}
                item={item}
                title={titleOf(item)}
                suggestion={suggestions.owners.find(
                  (s) => idOf(s.task) === idOf(item),
                )}
                onSave={(edit) => change(item, edit)}
                onHide={async () => {
                  if (!(await change(item, { hidden: true }))) setHidden(item);
                }}
              />
            ))}
          </ul>
        </section>
      ))}

      {items && sections.length === 0 && (
        <div className="bg-background border border-line rounded-lg px-4 py-8 text-center space-y-1">
          {items.length === 0 ? (
            <>
              <p className="text-base font-medium">
                {t("fork.tasks.empty.title")}
              </p>
              <p className="text-sm text-ink-2">{t("fork.tasks.empty.hint")}</p>
            </>
          ) : (
            <p className="text-sm text-ink-2">{emptyText}</p>
          )}
        </div>
      )}
      {sharing && (
        <ShareDialog
          heading={t(`fork.tasks.share.${kind}`)}
          subject={t(`fork.tasks.kind.${kind}`)}
          text={shared()}
          onClose={() => setSharing(false)}
        />
      )}
    </div>
  );
};
