import type { DashboardEvent, SpeakerResult } from "@/bindings";

/** "1h 05m", "4m 12s", "38s". */
export function formatDuration(ms: number): string {
  const total = Math.round(ms / 1000);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) return `${h}h ${String(m).padStart(2, "0")}m`;
  if (m > 0) return `${m}m ${String(s).padStart(2, "0")}s`;
  return `${s}s`;
}

/** Player clock: "4:07", "1:02:09". */
export function formatClock(ms: number): string {
  const total = Math.max(0, Math.round(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = String(total % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

export const countWords = (text: string) =>
  text.trim().split(/\s+/).filter(Boolean).length;

/** How many times a voice took the floor: its lines in a row are one turn. */
export const turnsOf = (segments: SpeakerResult["segments"], speaker: number) =>
  segments.filter(
    (s, i) => s.speaker === speaker && segments[i - 1]?.speaker !== speaker,
  ).length;

/** How much each voice spoke, and everyone's total (never 0). */
export function voiceStats(result: SpeakerResult | null) {
  const stats = Array.from({ length: result?.num_speakers ?? 0 }, (_, n) => {
    const segments = result?.segments ?? [];
    const mine = segments.filter((s) => s.speaker === n);
    return {
      speaker: n,
      ms: mine.reduce((a, s) => a + (s.end_ms - s.start_ms), 0),
      words: mine.reduce((a, s) => a + countWords(s.text), 0),
      turns: turnsOf(segments, n),
    };
  });
  return { stats, spokenMs: stats.reduce((a, s) => a + s.ms, 0) || 1 };
}

/** The month of a time in Unix seconds, on this computer's clock: "2026-12". */
export function monthOf(timestamp: number): string {
  const d = new Date(timestamp * 1000);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

/** The first moment of a month from `monthOf`. */
export function monthStart(month: string): Date {
  const [year, number] = month.split("-").map(Number);
  return new Date(year, number - 1, 1);
}

/** Lowercase without accents, for search. */
export const normalize = (text: string) =>
  text
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();

/** Voice colors, fixed order (categorical palette). */
export const SPEAKER_COLORS = [
  "#257de0",
  "#f47230",
  "#00b894",
  "#f2a600",
  "#ee7fac",
  "#008a17",
  "#6a4ce2",
  "#ec4647",
];

export const speakerColor = (speaker: number) =>
  SPEAKER_COLORS[speaker % SPEAKER_COLORS.length];

/** The name of a voice: the one the user gave, else "Pessoa N". */
export function speakerName(
  result: SpeakerResult | null | undefined,
  speaker: number,
  fallback: (n: number) => string,
): string {
  return (
    result?.names.find((n) => n.speaker === speaker)?.name ??
    fallback(speaker + 1)
  );
}

/** One line of a transcription, with its time span and voice. */
export interface Line {
  startMs: number;
  endMs: number;
  /** `null` when voices weren't separated. */
  speaker: number | null;
  text: string;
}

/**
 * A transcription as lines. Separated voices give real times; otherwise the
 * text is split into sentences with times estimated from their length.
 */
export function linesOf(
  event: DashboardEvent,
  speakers: SpeakerResult | null,
): { lines: Line[]; estimated: boolean } {
  if (speakers && speakers.segments.length > 0) {
    return {
      estimated: false,
      lines: speakers.segments.map((s) => ({
        startMs: s.start_ms,
        endMs: s.end_ms,
        speaker: s.speaker,
        text: s.text,
      })),
    };
  }
  const text = event.text ?? event.preview ?? "";
  const sentences = (text.match(/[^.!?…]+[.!?…]*/g) ?? [text])
    .map((s) => s.trim())
    .filter(Boolean);
  const total = event.duration_ms ?? 0;
  const words = Math.max(1, countWords(text));
  let at = 0;
  return {
    estimated: true,
    lines: sentences.map((sentence) => {
      const span = (countWords(sentence) / words) * total;
      const line = {
        startMs: at,
        endMs: at + span,
        speaker: null,
        text: sentence,
      };
      at += span;
      return line;
    }),
  };
}
