// Fork: this app's own artwork.
import { BARS, LINES } from "@/fork/brand/Mark";

/** The tray icon, the same shapes as src-tauri/resources/tray_*.png; uses currentColor like a macOS template image. */
type TrayIconState = "idle" | "recording" | "transcribing";

const PATHS: Record<TrayIconState, string> = {
  idle: BARS + LINES,
  recording:
    "M1 32a31 31 0 1 0 62 0a31 31 0 1 0 -62 0zM19 22h0a3.5 3.5 0 0 1 3.5 3.5v13a3.5 3.5 0 0 1 -3.5 3.5h0a3.5 3.5 0 0 1 -3.5 -3.5v-13a3.5 3.5 0 0 1 3.5 -3.5zM32 13h0a3.5 3.5 0 0 1 3.5 3.5v31a3.5 3.5 0 0 1 -3.5 3.5h0a3.5 3.5 0 0 1 -3.5 -3.5v-31a3.5 3.5 0 0 1 3.5 -3.5zM45 24h0a3.5 3.5 0 0 1 3.5 3.5v9a3.5 3.5 0 0 1 -3.5 3.5h0a3.5 3.5 0 0 1 -3.5 -3.5v-9a3.5 3.5 0 0 1 3.5 -3.5z",
  transcribing:
    "M1 32a31 31 0 1 0 62 0a31 31 0 1 0 -62 0zM20.25 17.25h23.5a3.25 3.25 0 0 1 3.25 3.25v0a3.25 3.25 0 0 1 -3.25 3.25h-23.5a3.25 3.25 0 0 1 -3.25 -3.25v0a3.25 3.25 0 0 1 3.25 -3.25zM20.25 28.75h23.5a3.25 3.25 0 0 1 3.25 3.25v0a3.25 3.25 0 0 1 -3.25 3.25h-23.5a3.25 3.25 0 0 1 -3.25 -3.25v0a3.25 3.25 0 0 1 3.25 -3.25zM20.25 40.25h12.5a3.25 3.25 0 0 1 3.25 3.25v0a3.25 3.25 0 0 1 -3.25 3.25h-12.5a3.25 3.25 0 0 1 -3.25 -3.25v0a3.25 3.25 0 0 1 3.25 -3.25z",
};

const TrayIcon = ({
  state,
  size,
}: {
  state: TrayIconState;
  size: number | string;
}) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 64 64"
    className="fill-current"
    xmlns="http://www.w3.org/2000/svg"
  >
    <path fillRule="evenodd" d={PATHS[state]} />
  </svg>
);

export default TrayIcon;
