/** The mark, bars (sound) next to lines (text), on a 64x64 grid. */
export const BARS =
  "M9 20.5h0a3 3 0 0 1 3 3v17a3 3 0 0 1 -3 3h0a3 3 0 0 1 -3 -3v-17a3 3 0 0 1 3 -3zM19 9h0a3 3 0 0 1 3 3v40a3 3 0 0 1 -3 3h0a3 3 0 0 1 -3 -3v-40a3 3 0 0 1 3 -3zM29 22.5h0a3 3 0 0 1 3 3v13a3 3 0 0 1 -3 3h0a3 3 0 0 1 -3 -3v-13a3 3 0 0 1 3 -3z";
export const LINES =
  "M40 17.5h18a3 3 0 0 1 3 3v0a3 3 0 0 1 -3 3h-18a3 3 0 0 1 -3 -3v0a3 3 0 0 1 3 -3zM40 29h18a3 3 0 0 1 3 3v0a3 3 0 0 1 -3 3h-18a3 3 0 0 1 -3 -3v0a3 3 0 0 1 3 -3zM40 40.5h18a3 3 0 0 1 3 3v0a3 3 0 0 1 -3 3h-18a3 3 0 0 1 -3 -3v0a3 3 0 0 1 3 -3z";

/** One color, `currentColor`: for the sidebar and other icon-sized places. */
export const Mark = ({
  width,
  height,
  className = "",
}: {
  width?: number | string;
  height?: number | string;
  className?: string;
}) => (
  <svg
    width={width || 64}
    height={height || 64}
    viewBox="0 0 64 64"
    className={`fill-current ${className}`}
    xmlns="http://www.w3.org/2000/svg"
    aria-hidden="true"
  >
    <path d={BARS + LINES} />
  </svg>
);

/** The app icon, drawn: the mark in brand colors on a rounded tile. */
export const AppTile = ({ className = "" }: { className?: string }) => (
  <svg
    viewBox="0 0 64 64"
    className={className}
    xmlns="http://www.w3.org/2000/svg"
    aria-hidden="true"
  >
    <rect
      x="0.5"
      y="0.5"
      width="63"
      height="63"
      rx="15"
      className="fill-background stroke-line-strong"
    />
    <g transform="translate(12 12) scale(0.625)">
      <path d={BARS} className="fill-wordmark" />
      <path d={LINES} className="fill-wordmark-stroke" />
    </g>
  </svg>
);
