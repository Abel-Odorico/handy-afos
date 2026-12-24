import React, { useState } from "react";

export interface Bar {
  key: number;
  value: number;
  label: string;
  tooltip: string;
}

/** Single-series column chart; hovering a column shows its readout. */
export const BarChart: React.FC<{
  bars: Bar[];
  /** Show an axis label on every n-th bar. */
  labelEvery: number;
  idleReadout: string;
}> = ({ bars, labelEvery, idleReadout }) => {
  const [hovered, setHovered] = useState<number | null>(null);
  const max = Math.max(1, ...bars.map((b) => b.value));
  const active = bars.find((b) => b.key === hovered);

  return (
    <div>
      <p className="text-xs text-ink-3 h-4 mb-2 tabular-nums">
        {active ? active.tooltip : idleReadout}
      </p>
      <div
        className="flex items-end h-28 gap-0.5 border-b border-line"
        onMouseLeave={() => setHovered(null)}
      >
        {bars.map((bar) => (
          <div
            key={bar.key}
            className="flex-1 h-full flex items-end cursor-default"
            onMouseEnter={() => setHovered(bar.key)}
            aria-label={bar.tooltip}
          >
            <div
              className={`w-full rounded-t transition-opacity ${
                hovered === null || hovered === bar.key
                  ? "opacity-100"
                  : "opacity-50"
              } bg-logo-primary`}
              style={{
                height: bar.value > 0 ? `${(bar.value / max) * 100}%` : 0,
                minHeight: bar.value > 0 ? 2 : 0,
              }}
            />
          </div>
        ))}
      </div>
      <div className="flex gap-0.5 mt-1">
        {bars.map((bar, i) => (
          <p
            key={bar.key}
            className="flex-1 text-[10px] text-ink-3 text-center overflow-visible whitespace-nowrap"
          >
            {i % labelEvery === 0 ? bar.label : ""}
          </p>
        ))}
      </div>
    </div>
  );
};
