import React, { useMemo, useState } from "react";

interface Props {
  grid: number[][];
  locale: string;
  idleReadout: string;
  tooltip: (day: string, hour: number, count: number) => string;
}

/** Weekday × hour grid; darker = more transcriptions. Monday first. */
export const WeekHeatmap: React.FC<Props> = ({
  grid,
  locale,
  idleReadout,
  tooltip,
}) => {
  const [hovered, setHovered] = useState<[number, number] | null>(null);
  const max = Math.max(1, ...grid.flat());
  const dayNames = useMemo(() => {
    const f = new Intl.DateTimeFormat(locale, { weekday: "short" });
    // 2024-01-07 was a Sunday.
    return Array.from({ length: 7 }, (_, i) =>
      f.format(new Date(2024, 0, 7 + i)),
    );
  }, [locale]);
  const order = [1, 2, 3, 4, 5, 6, 0];

  return (
    <div className="px-4 py-3">
      <p className="text-xs text-ink-3 h-4 mb-2 tabular-nums">
        {hovered
          ? tooltip(
              dayNames[hovered[0]],
              hovered[1],
              grid[hovered[0]][hovered[1]],
            )
          : idleReadout}
      </p>
      <div className="space-y-0.5" onMouseLeave={() => setHovered(null)}>
        {order.map((day) => (
          <div key={day} className="flex items-center gap-0.5">
            <span className="w-9 shrink-0 text-[10px] text-ink-3 capitalize">
              {dayNames[day]}
            </span>
            {grid[day].map((count, hour) => (
              <span
                key={hour}
                onMouseEnter={() => setHovered([day, hour])}
                aria-label={tooltip(dayNames[day], hour, count)}
                className="flex-1 h-4 rounded-[3px] bg-line"
              >
                <span
                  className="block w-full h-full rounded-[3px] bg-logo-primary"
                  style={{
                    opacity: count === 0 ? 0 : 0.2 + (count / max) * 0.8,
                    outline:
                      hovered?.[0] === day && hovered?.[1] === hour
                        ? "1.5px solid currentColor"
                        : undefined,
                  }}
                />
              </span>
            ))}
          </div>
        ))}
        <div className="flex gap-0.5 ps-9.5">
          {Array.from({ length: 24 }, (_, h) => (
            <span key={h} className="flex-1 text-[10px] text-ink-3 text-center">
              {h % 3 === 0 ? h : ""}
            </span>
          ))}
        </div>
      </div>
    </div>
  );
};
