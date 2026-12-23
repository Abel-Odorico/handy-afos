import type { Report } from "@/bindings";
import type { Line } from "../shared/format";
import { formatClock } from "../shared/format";

export type ExportFormat = "txt" | "md" | "srt" | "json";

export const EXPORT_FORMATS: ExportFormat[] = ["txt", "md", "srt", "json"];

export interface ExportInput {
  title: string;
  /** Unix seconds. */
  timestamp: number;
  durationMs: number | null;
  words: number;
  language: string | null;
  lines: Line[];
  /** Whether line times are estimated (no voice separation). */
  estimated: boolean;
  speakerName: (speaker: number) => string;
  /** Formatted date for human-readable formats. */
  dateLabel: string;
  tags: string[];
  report: Report | null;
  /** The report as Markdown. */
  reportText: (report: Report) => string;
  labels: {
    date: string;
    duration: string;
    words: string;
    language: string;
    tags: string;
    summary: string;
  };
}

const srtTime = (ms: number) => {
  const t = Math.max(0, Math.round(ms));
  const h = Math.floor(t / 3_600_000);
  const m = Math.floor((t % 3_600_000) / 60_000);
  const s = Math.floor((t % 60_000) / 1000);
  const pad = (n: number, w = 2) => String(n).padStart(w, "0");
  return `${pad(h)}:${pad(m)}:${pad(s)},${pad(t % 1000, 3)}`;
};

export function formatExport(format: ExportFormat, input: ExportInput): string {
  const who = (l: Line) =>
    l.speaker === null ? null : input.speakerName(l.speaker);
  const hasVoices = input.lines.some((l) => l.speaker !== null);

  switch (format) {
    case "txt":
      return hasVoices
        ? input.lines.map((l) => `${who(l)}: ${l.text}`).join("\n\n")
        : input.lines.map((l) => l.text).join(" ");
    case "md": {
      const meta = [
        `- ${input.labels.date}: ${input.dateLabel}`,
        input.durationMs !== null
          ? `- ${input.labels.duration}: ${formatClock(input.durationMs)}`
          : null,
        `- ${input.labels.words}: ${input.words}`,
        input.language ? `- ${input.labels.language}: ${input.language}` : null,
        input.tags.length
          ? `- ${input.labels.tags}: ${input.tags.join(", ")}`
          : null,
      ].filter(Boolean);
      const report = input.report
        ? `## ${input.labels.summary}\n\n${input.reportText(input.report)}\n\n---\n\n`
        : "";
      const body = hasVoices
        ? input.lines
            .map((l) => `**${who(l)}** (${formatClock(l.startMs)}): ${l.text}`)
            .join("\n\n")
        : input.lines.map((l) => l.text).join(" ");
      return `# ${input.title}\n\n${meta.join("\n")}\n\n${report}${body}\n`;
    }
    case "srt":
      return (
        input.lines
          .map(
            (l, i) =>
              `${i + 1}\n${srtTime(l.startMs)} --> ${srtTime(l.endMs)}\n${
                hasVoices ? `${who(l)}: ` : ""
              }${l.text}`,
          )
          .join("\n\n") + "\n"
      );
    case "json":
      return JSON.stringify(
        {
          title: input.title,
          date: new Date(input.timestamp * 1000).toISOString(),
          duration_ms: input.durationMs,
          words: input.words,
          language: input.language,
          tags: input.tags,
          summary: input.report,
          estimated_times: input.estimated,
          lines: input.lines.map((l) => ({
            start_ms: Math.round(l.startMs),
            end_ms: Math.round(l.endMs),
            speaker: who(l),
            text: l.text,
          })),
        },
        null,
        2,
      );
  }
}

export type BulkFormat = "txt" | "md" | "csv" | "json";

export const BULK_FORMATS: BulkFormat[] = ["csv", "md", "txt", "json"];

export interface BulkItem {
  title: string;
  /** Unix seconds. */
  timestamp: number;
  kind: string;
  durationMs: number | null;
  words: number;
  language: string | null;
  /** Named people in it, if its voices were separated. */
  people: string[];
  tags: string[];
  report: Report | null;
  text: string;
}

const csvCell = (v: string | number | null) => {
  const s = v === null ? "" : String(v);
  return /[",\n\r;]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
};

/** Many transcriptions in one file, e.g. everything a search found. */
export function formatBulk(
  format: BulkFormat,
  items: BulkItem[],
  dateLabel: (timestamp: number) => string,
  wordsLabel: (words: number) => string,
  reportText: (report: Report) => string,
): string {
  switch (format) {
    case "csv": {
      const header = [
        "date",
        "kind",
        "title",
        "duration_s",
        "words",
        "language",
        "people",
        "tags",
        "summary",
        "text",
      ];
      const rows = items.map((i) =>
        [
          new Date(i.timestamp * 1000).toISOString(),
          i.kind,
          i.title,
          i.durationMs === null ? null : Math.round(i.durationMs / 1000),
          i.words,
          i.language,
          i.people.join(", "),
          i.tags.join(", "),
          i.report ? reportText(i.report) : null,
          i.text,
        ]
          .map(csvCell)
          .join(","),
      );
      // BOM so Excel and Numbers read accents correctly.
      return "\ufeff" + [header.join(","), ...rows].join("\r\n") + "\r\n";
    }
    case "md":
      return (
        items
          .map((i) => {
            const meta = [
              dateLabel(i.timestamp),
              i.durationMs !== null ? formatClock(i.durationMs) : null,
              wordsLabel(i.words),
              i.language,
              i.people.length ? i.people.join(", ") : null,
              i.tags.length ? i.tags.join(", ") : null,
            ]
              .filter(Boolean)
              .join(" · ");
            const report = i.report ? `${reportText(i.report)}\n\n` : "";
            return `## ${i.title}\n\n_${meta}_\n\n${report}${i.text}`;
          })
          .join("\n\n---\n\n") + "\n"
      );
    case "txt":
      return (
        items
          .map((i) => `${dateLabel(i.timestamp)} · ${i.title}\n\n${i.text}`)
          .join("\n\n----------\n\n") + "\n"
      );
    case "json":
      return JSON.stringify(
        items.map((i) => ({
          date: new Date(i.timestamp * 1000).toISOString(),
          kind: i.kind,
          title: i.title,
          duration_ms: i.durationMs,
          words: i.words,
          language: i.language,
          people: i.people,
          tags: i.tags,
          summary: i.report,
          text: i.text,
        })),
        null,
        2,
      );
  }
}
