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
  labels: {
    date: string;
    duration: string;
    words: string;
    language: string;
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
      ].filter(Boolean);
      const body = hasVoices
        ? input.lines
            .map((l) => `**${who(l)}** (${formatClock(l.startMs)}): ${l.text}`)
            .join("\n\n")
        : input.lines.map((l) => l.text).join(" ");
      return `# ${input.title}\n\n${meta.join("\n")}\n\n${body}\n`;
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
