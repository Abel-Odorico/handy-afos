import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { convertFileSrc } from "@tauri-apps/api/core";
import { readFile } from "@tauri-apps/plugin-fs";
import { Pause, Play, RotateCcw, RotateCw } from "lucide-react";
import { commands } from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import { formatClock } from "../shared/format";
import { IconButton } from "./IconButton";

const SPEEDS = [1, 1.25, 1.5, 2];
const SKIP_MS = 10_000;

interface PlayerProps {
  fileName: string | null;
  /** Length to show before the audio loads. */
  durationMs: number | null;
  /** A seek request; changes of `nonce` repeat the same position. */
  seek: { ms: number; nonce: number } | null;
  onTime: (ms: number) => void;
  /** Shows only while playing, so that it can still be paused. */
  quiet?: boolean;
}

/** Plays a transcription's recording, while Handy still has it. */
export const Player: React.FC<PlayerProps> = ({
  fileName,
  durationMs,
  seek,
  onTime,
  quiet = false,
}) => {
  const { t } = useTranslation();
  const osType = useOsType();
  const audio = useRef<HTMLAudioElement>(null);
  const [src, setSrc] = useState<string | null | undefined>(undefined);
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState(1);
  const [position, setPosition] = useState(0);
  const [length, setLength] = useState(durationMs ?? 0);

  useEffect(() => {
    let cancelled = false;
    let objectUrl: string | null = null;
    setSrc(undefined);
    setPlaying(false);
    setPosition(0);
    setLength(durationMs ?? 0);
    (async () => {
      const path = fileName ? await commands.forkRecordingPath(fileName) : null;
      if (cancelled) return;
      if (!path) return setSrc(null);
      if (osType === "linux") {
        const data = await readFile(path);
        objectUrl = URL.createObjectURL(new Blob([data]));
        if (!cancelled) setSrc(objectUrl);
      } else {
        setSrc(convertFileSrc(path, "asset"));
      }
    })().catch(() => !cancelled && setSrc(null));
    return () => {
      cancelled = true;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [fileName, durationMs, osType]);

  useEffect(() => {
    if (seek && audio.current && src) {
      audio.current.currentTime = seek.ms / 1000;
      setPosition(seek.ms);
      onTime(seek.ms);
    }
    // Only a new seek (or newly loaded audio) should move the audio.
  }, [seek, src]);

  if (src === null) {
    return quiet ? null : (
      <p className="text-xs text-ink-3 italic">
        {t("fork.transcriptions.reader.noAudio")}
      </p>
    );
  }

  const toggle = () => {
    const el = audio.current;
    if (!el) return;
    if (el.paused) el.play().catch(() => setPlaying(false));
    else el.pause();
  };

  const goTo = (to: number) => {
    const el = audio.current;
    if (!el || !length) return;
    const ms = Math.min(length, Math.max(0, to));
    el.currentTime = ms / 1000;
    setPosition(ms);
    onTime(ms);
  };

  const seekTo = (e: React.MouseEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    goTo(((e.clientX - rect.left) / rect.width) * length);
  };

  const nextSpeed = () => {
    const next = SPEEDS[(SPEEDS.indexOf(speed) + 1) % SPEEDS.length];
    setSpeed(next);
    if (audio.current) audio.current.playbackRate = next;
  };

  return (
    <div
      className={`items-center gap-2 ${quiet && !playing ? "hidden" : "flex"}`}
    >
      {src && (
        <audio
          ref={audio}
          src={src}
          preload="metadata"
          onPlay={() => setPlaying(true)}
          onPause={() => setPlaying(false)}
          onEnded={() => setPlaying(false)}
          onLoadedMetadata={(e) => {
            const d = e.currentTarget.duration;
            if (Number.isFinite(d) && d > 0) setLength(d * 1000);
            e.currentTarget.playbackRate = speed;
          }}
          onTimeUpdate={(e) => {
            const ms = e.currentTarget.currentTime * 1000;
            setPosition(ms);
            onTime(ms);
          }}
        />
      )}
      <button
        onClick={toggle}
        disabled={!src}
        className="w-8 h-8 shrink-0 rounded-full bg-background-ui text-white hover:bg-background-ui/80 flex items-center justify-center cursor-pointer disabled:opacity-50"
        aria-label={
          playing
            ? t("fork.transcriptions.pause")
            : t("fork.transcriptions.play")
        }
      >
        {playing ? <Pause size={14} /> : <Play size={14} />}
      </button>
      <IconButton
        label={t("fork.transcriptions.reader.back10")}
        onClick={() => goTo(position - SKIP_MS)}
        disabled={!src}
      >
        <RotateCcw size={16} />
      </IconButton>
      <IconButton
        label={t("fork.transcriptions.reader.forward10")}
        onClick={() => goTo(position + SKIP_MS)}
        disabled={!src}
      >
        <RotateCw size={16} />
      </IconButton>
      <div
        className="flex-1 h-2 rounded-full bg-line cursor-pointer relative"
        onClick={seekTo}
        role="slider"
        tabIndex={0}
        onKeyDown={(e) => {
          if (e.key === "ArrowLeft") goTo(position - SKIP_MS);
          else if (e.key === "ArrowRight") goTo(position + SKIP_MS);
          else return;
          e.preventDefault();
        }}
        aria-valuemin={0}
        aria-valuemax={Math.round(length / 1000)}
        aria-valuenow={Math.round(position / 1000)}
        aria-label={t("fork.transcriptions.position")}
      >
        <div
          className="absolute inset-y-0 left-0 rounded-full bg-logo-primary"
          style={{
            width: length ? `${Math.min(100, (position / length) * 100)}%` : 0,
          }}
        />
      </div>
      <span className="text-xs text-ink-3 tabular-nums whitespace-nowrap">
        {formatClock(position)} / {formatClock(length)}
      </span>
      <button
        onClick={nextSpeed}
        title={t("fork.transcriptions.reader.speed")}
        aria-label={`${t("fork.transcriptions.reader.speed")}: ${speed}`}
        className="w-12 h-8 shrink-0 rounded-md text-xs font-medium tabular-nums hover:bg-line cursor-pointer"
      >
        {t("fork.transcriptions.reader.speedValue", { speed })}
      </button>
    </div>
  );
};
