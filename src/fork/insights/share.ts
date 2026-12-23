// The text of a summary to send to someone. It's written with the marks chat
// apps read (*bold*, "• "), and turned into rich or plain text for the rest.
import type { TFunction } from "i18next";
import type { MeetingItem, Report } from "@/bindings";
import { dateOf } from "../tasks/items";

/** What a summary is about, for its heading. */
export interface Subject {
  title: string;
  /** Date and length; may be empty. */
  detail: string;
}

/** `items` are the report's tasks and decisions as the user left them. */
export function shareText(
  t: TFunction,
  locale: string,
  subject: Subject,
  report: Report,
  items: MeetingItem[] | null,
): string {
  const day = new Intl.DateTimeFormat(locale, {
    day: "numeric",
    month: "short",
  });
  const decisions = items
    ? items.filter((i) => i.kind === "decision").map((i) => i.text)
    : report.decisions;
  const tasks = items
    ? items
        .filter((i) => i.kind === "task")
        .map((i) => {
          // "until Friday" says little to who reads it another day.
          const notes = [
            i.owner && !i.text.toLowerCase().includes(i.owner.toLowerCase())
              ? i.owner
              : null,
            i.due ? day.format(dateOf(i.due)) : null,
            i.done_at !== null ? t("fork.insights.share.done") : null,
          ].filter(Boolean);
          return notes.length ? `${i.text} (${notes.join(", ")})` : i.text;
        })
    : report.tasks;
  const list = (title: string, lines: string[]) =>
    lines.length
      ? `*${title}*\n${lines.map((line) => `• ${line}`).join("\n")}`
      : null;
  return [
    `*${subject.title.replace(/\*/g, "")}*${subject.detail && `\n${subject.detail}`}`,
    report.summary || null,
    list(t("fork.insights.summary.topics"), report.topics),
    list(t("fork.insights.summary.decisions"), decisions),
    list(t("fork.insights.summary.tasks"), tasks),
    report.unread_parts
      ? t("fork.insights.long.unread", { count: report.unread_parts })
      : null,
  ]
    .filter(Boolean)
    .join("\n\n");
}

// Only around whole words, so "2 * 3 * 4" stays as it is.
const BOLD = /(^|\s)\*(\S(?:[^*\n]*\S)?)\*(?=$|[\s.,:;!?])/gm;

/** For e-mail and files, where the asterisks would show. */
export const toPlain = (text: string) => text.replace(BOLD, "$1$2");

/** For what keeps formatting when pasting: Mail, Docs, Notes. */
export function toHtml(text: string): string {
  const inline = (line: string) =>
    line
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(BOLD, "$1<strong>$2</strong>");
  return text
    .split(/\n{2,}/)
    .map((block) => {
      let html = "";
      let lines: string[] = [];
      let bullets: string[] = [];
      const flush = () => {
        if (lines.length) html += `<p>${lines.join("<br>")}</p>`;
        if (bullets.length)
          html += `<ul>${bullets.map((b) => `<li>${b}</li>`).join("")}</ul>`;
        lines = [];
        bullets = [];
      };
      for (const line of block.split("\n")) {
        const bullet = /^\s*•\s*(.*)$/.exec(line);
        if (bullet ? lines.length : bullets.length) flush();
        if (bullet) bullets.push(inline(bullet[1]));
        else if (line.trim()) lines.push(inline(line));
      }
      flush();
      return html;
    })
    .join("");
}

/** A draft in the user's own mail app. */
export const mailLink = (title: string, text: string) =>
  `mailto:?subject=${encodeURIComponent(title)}&body=${encodeURIComponent(
    toPlain(text).replace(/\n/g, "\r\n"),
  )}`;

/** Copies with formatting; chat apps take the marked text instead. */
export async function copyShare(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.write([
      new ClipboardItem({
        "text/html": new Blob([toHtml(text)], { type: "text/html" }),
        "text/plain": new Blob([text], { type: "text/plain" }),
      }),
    ]);
    return true;
  } catch {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch (error) {
      console.error("Failed to copy the summary:", error);
      return false;
    }
  }
}
