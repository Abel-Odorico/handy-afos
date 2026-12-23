import React from "react";
import { useTranslation } from "react-i18next";
import { Check } from "lucide-react";
import type { MeetingItem, Report } from "@/bindings";
import { dateOf, groupOf } from "../tasks/items";
import "../tasks/i18n";

const Section: React.FC<{
  title: string;
  count: number;
  children: React.ReactNode;
}> = ({ title, count, children }) =>
  count === 0 ? null : (
    <section>
      <h3 className="font-display text-sm font-semibold">
        {title}
        <span className="ms-1.5 font-normal text-ink-3 tabular-nums">
          {count}
        </span>
      </h3>
      <ul className="mt-1 divide-y divide-line">{children}</ul>
    </section>
  );

const row = "flex items-start gap-3 py-2 text-sm leading-relaxed";

/** A report to read: what matters first, then decisions and tasks. */
export const ReportView: React.FC<{
  report: Report;
  /**
   * The tasks and decisions as the user left them in Tasks, when there's one
   * conversation behind the report. Without them, the report's own.
   */
  items: MeetingItem[] | null;
  onDone?: (item: MeetingItem, done: boolean) => void;
}> = ({ report, items, onDone }) => {
  const { t, i18n } = useTranslation();
  const now = new Date();
  const day = new Intl.DateTimeFormat(i18n.language, {
    weekday: "short",
    day: "numeric",
    month: "short",
  });
  const decisions = items
    ? items
        .filter((i) => i.kind === "decision")
        .map((i) => ({ key: i.key, text: i.text }))
    : report.decisions.map((text) => ({ key: text, text }));
  const tasks = items?.filter((i) => i.kind === "task");

  return (
    <div className="space-y-6 select-text">
      {report.summary && (
        <p className="text-base leading-relaxed">{report.summary}</p>
      )}
      {report.topics.length > 0 && (
        <ul
          className="flex flex-wrap gap-1.5"
          aria-label={t("fork.insights.summary.topics")}
        >
          {report.topics.map((topic) => (
            <li
              key={topic}
              className="text-xs text-ink-2 bg-wash rounded-full px-2.5 py-1"
            >
              {topic}
            </li>
          ))}
        </ul>
      )}
      <Section
        title={t("fork.insights.summary.decisions")}
        count={decisions.length}
      >
        {decisions.map((d) => (
          <li key={d.key} className={row}>
            <Check
              size={16}
              aria-hidden
              className="mt-1 shrink-0 text-logo-primary"
            />
            <span className="min-w-0 break-words">{d.text}</span>
          </li>
        ))}
      </Section>
      <Section
        title={t("fork.insights.summary.tasks")}
        count={tasks?.length ?? report.tasks.length}
      >
        {tasks
          ? tasks.map((task) => {
              const done = task.done_at !== null;
              const late = !done && groupOf(task, now) === "overdue";
              return (
                <li key={task.key} className={row}>
                  <input
                    type="checkbox"
                    checked={done}
                    onChange={(e) => onDone?.(task, e.target.checked)}
                    aria-label={t(
                      done ? "fork.tasks.markOpen" : "fork.tasks.markDone",
                      { text: task.text },
                    )}
                    className="mt-1 w-4 h-4 shrink-0 cursor-pointer accent-background-ui"
                  />
                  <span
                    className={`flex-1 min-w-0 break-words ${done ? "line-through text-ink-3" : ""}`}
                  >
                    {task.text}
                  </span>
                  {(task.owner || task.due) && (
                    <span className="shrink-0 max-w-40 text-end text-xs leading-relaxed text-ink-3 pt-0.5">
                      {task.owner && (
                        <span className="block truncate text-ink-2">
                          {task.owner}
                        </span>
                      )}
                      {task.due && (
                        <span className={`block ${late ? "text-error" : ""}`}>
                          {day.format(dateOf(task.due))}
                        </span>
                      )}
                    </span>
                  )}
                </li>
              );
            })
          : report.tasks.map((task) => (
              <li key={task} className={row}>
                <span
                  aria-hidden
                  className="mt-2.5 ms-1.5 me-0.5 w-1.5 h-1.5 shrink-0 rounded-full bg-line-strong"
                />
                <span className="min-w-0 break-words">{task}</span>
              </li>
            ))}
      </Section>
    </div>
  );
};
