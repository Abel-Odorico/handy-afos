// What the user chose for the recording overlay. Kept in localStorage, which
// the overlay's webview shares with the settings window, like the theme.

/** `bars` is upstream's own. */
export const ANIMATIONS = [
  "bars",
  "wave",
  "spectrum",
  "orb",
  "dots",
  "glow",
] as const;
export type OverlayAnimation = (typeof ANIMATIONS)[number];

/** Color pairs, defined in colors.css. `brand` is the app's own; it
 * replaced `pink`, so a saved "pink" reads as the default below. */
export const COLORS = ["brand", "ocean", "sunset", "aurora"] as const;
export type OverlayColors = (typeof COLORS)[number];

export interface OverlayLook {
  animation: OverlayAnimation;
  colors: OverlayColors;
  /** Words to show while listening, separated by commas. Empty: none. */
  listening: string;
  /** Words to show while processing. Empty: Handy's own label. */
  working: string;
}

const KEYS: Record<keyof OverlayLook, string> = {
  animation: "fork-overlay-animation",
  colors: "fork-overlay-colors",
  listening: "fork-overlay-words-listening",
  working: "fork-overlay-words-working",
};

export const readLook = (): OverlayLook => {
  const read = (key: keyof OverlayLook) => localStorage.getItem(KEYS[key]);
  return {
    animation: ANIMATIONS.find((a) => a === read("animation")) ?? "bars",
    colors: COLORS.find((c) => c === read("colors")) ?? "brand",
    listening: read("listening") ?? "",
    working: read("working") ?? "",
  };
};

export const saveLook = (look: OverlayLook) => {
  for (const key of Object.keys(KEYS) as (keyof OverlayLook)[]) {
    localStorage.setItem(KEYS[key], look[key]);
  }
};

export const splitWords = (text: string) =>
  text
    .split(",")
    .map((word) => word.trim())
    .filter(Boolean);
