import type { DashboardEvent } from "@/bindings";

/** Typing speed the "time saved" figure compares against. */
export const TYPING_WPM = 40;

export type RangeKey = "7d" | "30d" | "90d" | "all";

export const RANGE_DAYS: Record<RangeKey, number | null> = {
  "7d": 7,
  "30d": 30,
  "90d": 90,
  all: null,
};

/** Local midnight `days - 1` days ago, in Unix seconds; `null` for all. */
export function rangeStart(range: RangeKey, now = new Date()): number | null {
  const days = RANGE_DAYS[range];
  if (days === null) return null;
  const start = new Date(now);
  start.setHours(0, 0, 0, 0);
  start.setDate(start.getDate() - (days - 1));
  return Math.floor(start.getTime() / 1000);
}

export interface DayBucket {
  /** Local midnight, ms. */
  date: number;
  words: number;
  count: number;
}

export interface HourBucket {
  hour: number;
  words: number;
  count: number;
}

export interface Summary {
  count: number;
  words: number;
  audioMs: number;
  /** Words per minute over entries whose duration is known. */
  pace: number | null;
  savedMs: number;
  activeDays: number;
  avgWords: number;
  dictations: number;
  files: number;
  postProcessed: number;
  languages: { language: string | null; count: number }[];
  perDay: DayBucket[];
  perHour: HourBucket[];
}

const dayKey = (tsSeconds: number) => {
  const d = new Date(tsSeconds * 1000);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
};

export function summarize(
  events: DashboardEvent[],
  start: number | null,
  now = new Date(),
): Summary {
  let words = 0;
  let audioMs = 0;
  let timedWords = 0;
  let timedMs = 0;
  let dictations = 0;
  let files = 0;
  let postProcessed = 0;
  const days = new Map<number, DayBucket>();
  const hours: HourBucket[] = Array.from({ length: 24 }, (_, hour) => ({
    hour,
    words: 0,
    count: 0,
  }));
  const languages = new Map<string | null, number>();

  for (const e of events) {
    words += e.words;
    if (e.duration_ms !== null && e.duration_ms > 0) {
      audioMs += e.duration_ms;
      timedWords += e.words;
      timedMs += e.duration_ms;
    }
    if (e.kind === "file") files++;
    else dictations++;
    if (e.post_processed) postProcessed++;

    const key = dayKey(e.timestamp);
    const day = days.get(key) ?? { date: key, words: 0, count: 0 };
    day.words += e.words;
    day.count++;
    days.set(key, day);

    const hour = hours[new Date(e.timestamp * 1000).getHours()];
    hour.words += e.words;
    hour.count++;

    languages.set(e.language, (languages.get(e.language) ?? 0) + 1);
  }

  // Every day in the range, empty ones included, so gaps show as gaps.
  const perDay: DayBucket[] = [];
  const first =
    start !== null
      ? dayKey(start)
      : events.length > 0
        ? dayKey(events[0].timestamp)
        : null;
  if (first !== null) {
    const cursor = new Date(first);
    const last = dayKey(now.getTime() / 1000);
    while (cursor.getTime() <= last) {
      const key = cursor.getTime();
      perDay.push(days.get(key) ?? { date: key, words: 0, count: 0 });
      cursor.setDate(cursor.getDate() + 1);
    }
  }

  const pace = timedMs > 0 ? timedWords / (timedMs / 60000) : null;
  // Time typing would have taken, minus the time spent speaking.
  const savedMs = Math.max(0, (words / TYPING_WPM) * 60000 - audioMs);

  return {
    count: events.length,
    words,
    audioMs,
    pace,
    savedMs,
    activeDays: days.size,
    avgWords: events.length > 0 ? words / events.length : 0,
    dictations,
    files,
    postProcessed,
    languages: [...languages.entries()]
      .map(([language, count]) => ({ language, count }))
      .sort((a, b) => b.count - a.count),
    perDay,
    perHour: hours,
  };
}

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

/** Start of the period just before the selected one, for comparisons. */
export function previousRangeStart(
  range: RangeKey,
  now = new Date(),
): number | null {
  const days = RANGE_DAYS[range];
  const start = rangeStart(range, now);
  if (days === null || start === null) return null;
  const d = new Date(start * 1000);
  d.setDate(d.getDate() - days);
  return Math.floor(d.getTime() / 1000);
}

/** Relative change, or `null` when there is nothing to compare with. */
export const change = (current: number, previous: number) =>
  previous > 0 ? (current - previous) / previous : null;

/** Days in a row with at least one transcription: the current run (ending
 * today or yesterday) and the longest ever. */
export function streaks(
  events: DashboardEvent[],
  now = new Date(),
): { current: number; best: number } {
  const days = new Set(events.map((e) => dayKey(e.timestamp)));
  const sorted = [...days].sort((a, b) => a - b);
  let best = 0;
  let run = 0;
  let prev: number | null = null;
  for (const d of sorted) {
    const next = prev === null ? null : new Date(prev);
    next?.setDate(next.getDate() + 1);
    run = next !== null && next.getTime() === d ? run + 1 : 1;
    best = Math.max(best, run);
    prev = d;
  }
  const cursor = new Date(dayKey(now.getTime() / 1000));
  if (!days.has(cursor.getTime())) cursor.setDate(cursor.getDate() - 1);
  let current = 0;
  while (days.has(cursor.getTime())) {
    current++;
    cursor.setDate(cursor.getDate() - 1);
  }
  return { current, best };
}

/** Transcriptions per weekday (0 = Sunday) and hour. */
export function weekHourGrid(events: DashboardEvent[]): number[][] {
  const grid = Array.from({ length: 7 }, () => Array<number>(24).fill(0));
  for (const e of events) {
    const d = new Date(e.timestamp * 1000);
    grid[d.getDay()][d.getHours()]++;
  }
  return grid;
}
