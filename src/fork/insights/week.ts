export interface Week {
  /** Its Monday, as "2026-12-21". */
  key: string;
  /** Unix seconds; `end` is the next Monday. */
  start: number;
  end: number;
}

/** The week `back` weeks before the one `now` is in, Monday to Sunday. */
export function weekAt(now: Date, back: number): Week {
  // Built from calendar days, so a clock change doesn't shift it.
  const monday = (offset: number) =>
    new Date(
      now.getFullYear(),
      now.getMonth(),
      now.getDate() - ((now.getDay() + 6) % 7) + offset * 7,
    );
  const start = monday(-back);
  const pad = (n: number) => String(n).padStart(2, "0");
  return {
    key: `${start.getFullYear()}-${pad(start.getMonth() + 1)}-${pad(start.getDate())}`,
    start: start.getTime() / 1000,
    end: monday(1 - back).getTime() / 1000,
  };
}
