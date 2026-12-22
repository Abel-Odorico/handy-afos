import React, { useEffect, useState } from "react";
import type { OverlayAnimation } from "./look";
import "./animations.css";
import "./colors.css";

/** Two periods of a sine, so that moving it by one loops without a seam. */
const sine = (width: number, middle: number, height: number) => {
  const half = width / 4;
  let path = `M0 ${middle}`;
  for (let i = 0; i < 8; i++) {
    const y = middle + (i % 2 ? height : -height);
    path += ` Q${half * (i + 0.5)} ${y} ${half * (i + 1)} ${middle}`;
  }
  return path;
};

/** A step between the two colors. Without color-mix(), the CSS uses the first. */
const blend = (i: number, count: number) =>
  `color-mix(in srgb, var(--fb) ${Math.round((i / (count - 1)) * 100)}%, var(--fa))`;

const SPECTRUM_BARS = 21;

interface ListeningProps {
  animation: OverlayAnimation;
  /** Microphone levels from 0 to 1, lowest frequencies first. */
  levels: number[];
  /** False until the microphone delivers its first samples. */
  ready: boolean;
}

/** What the overlay shows while it listens. */
export const ListeningAnimation: React.FC<ListeningProps> = ({
  animation,
  levels,
  ready,
}) => {
  const heard = levels.map((v) => Math.pow(Math.min(1, Math.max(0, v)), 0.7));
  const volume = ready
    ? heard.reduce((sum, v) => sum + v, 0) / Math.max(1, heard.length)
    : 0;
  const className = `fa fa-${animation} ${ready ? "ready" : "arming"}`;
  const style = { "--v": volume.toFixed(3) } as React.CSSProperties;

  switch (animation) {
    case "bars":
      return (
        <div className={className}>
          {heard.map((v, i) => (
            <i
              key={i}
              style={{
                height: ready ? 3 + v * 15 : 6,
                background: blend(i, heard.length),
              }}
            />
          ))}
        </div>
      );
    case "wave":
      return (
        <svg className={className} style={style} viewBox="0 0 84 20">
          {[1, 0.7, 0.45].map((height, i) => (
            <g key={i}>
              <path d={sine(84, 10, 17 * height)} />
            </g>
          ))}
        </svg>
      );
    case "spectrum":
      return (
        <div className={className}>
          {Array.from({ length: SPECTRUM_BARS }, (_, i) => {
            // Low frequencies, the strongest in speech, in the middle.
            const middle = (SPECTRUM_BARS - 1) / 2;
            const distance = Math.abs(i - middle) / middle;
            const at = distance * (heard.length - 1);
            const low = heard[Math.floor(at)] ?? 0;
            const high = heard[Math.ceil(at)] ?? 0;
            const v = low + (high - low) * (at % 1);
            const height = ready ? 2 + v * (1 - distance * 0.5) * 18 : 2;
            return (
              <i
                key={i}
                style={{ height, background: blend(i, SPECTRUM_BARS) }}
              />
            );
          })}
        </div>
      );
    case "orb":
      return (
        <div className={className} style={style}>
          <i />
          <i />
          <i />
        </div>
      );
    case "dots":
      return (
        <div className={className}>
          {[0, 1, 2, 3, 4].map((i) => (
            <i
              key={i}
              style={{
                background: blend(i, 5),
                transform: `scale(${ready ? 0.55 + (heard[Math.abs(i - 2) * 2] ?? 0) * 1.25 : 0.55})`,
              }}
            />
          ))}
        </div>
      );
    case "glow":
      return (
        <div className={className} style={style}>
          <span className="fa-halo" />
          <i />
        </div>
      );
  }
};

/** What the overlay shows beside the label while it works. */
export const WorkingAnimation: React.FC<{ animation: OverlayAnimation }> = ({
  animation,
}) => (
  <span className={`fw fw-${animation}`}>
    {animation === "wave" ? (
      <svg viewBox="0 0 20 14">
        <path d={sine(20, 7, 10)} />
      </svg>
    ) : (
      Array.from({ length: animation === "spectrum" ? 4 : 3 }, (_, i) => (
        <i key={i} />
      ))
    )}
  </span>
);

const WORD_MS = 2200;

/** Shows each word for a moment, over and over. All of them take up room, so
    nothing beside them moves when they change. */
export const Words: React.FC<{ words: string[] }> = ({ words }) => {
  const [turn, setTurn] = useState(0);
  const several = words.length > 1;

  useEffect(() => {
    if (!several) return;
    const timer = setInterval(() => setTurn((n) => n + 1), WORD_MS);
    return () => clearInterval(timer);
  }, [several]);

  return (
    <span className="fork-words">
      {words.map((word, i) => (
        <span key={i} className={i === turn % words.length ? "now" : ""}>
          {word}
        </span>
      ))}
    </span>
  );
};
