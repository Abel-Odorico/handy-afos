import React, { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import {
  AArrowDown,
  AArrowUp,
  ChevronDown,
  ChevronUp,
  Search,
} from "lucide-react";
import { formatClock, speakerColor, type Line } from "../shared/format";
import { blocksOf, type Block } from "./blocks";
import { highlight } from "./highlight";
import { IconButton } from "./IconButton";

/** Text sizes, in px. */
const SIZES = [15, 17, 20, 24];
const SIZE_KEY = "fork.transcriptions.textSize";

const savedSize = () => {
  const i = SIZES.indexOf(Number(localStorage.getItem(SIZE_KEY)));
  return i === -1 ? 1 : i;
};

const Paragraph = React.memo<{
  block: Block;
  name: string | null;
  query: string;
  /** Start of the line being played, when it's in this paragraph. */
  playing: number | null;
  onSeek: (ms: number) => void;
}>(({ block, name, query, playing, onSeek }) => {
  const { t } = useTranslation();
  const time = formatClock(block.startMs);
  return (
    <div
      data-start={block.startMs}
      className={`flex gap-3 ${name ? "pt-5 first:pt-0" : "pt-3 first:pt-0"}`}
    >
      <button
        onClick={() => onSeek(block.startMs)}
        className="w-12 shrink-0 self-start pt-0.5 text-start text-xs text-ink-3 tabular-nums cursor-pointer hover:underline"
        aria-label={t("fork.transcriptions.reader.playFrom", { time })}
      >
        {time}
      </button>
      <div className="flex-1 min-w-0">
        {name && block.speaker !== null && (
          <p className="flex items-center gap-2 text-sm font-semibold mb-0.5">
            <span
              className="w-2.5 h-2.5 rounded-full shrink-0"
              style={{ background: speakerColor(block.speaker) }}
            />
            {name}
          </p>
        )}
        <p className="select-text cursor-text break-words">
          {block.lines.map((line, i) => (
            <span
              key={i}
              // The time beside the paragraph does this from the keyboard.
              onClick={() => {
                if (window.getSelection()?.isCollapsed !== false)
                  onSeek(line.startMs);
              }}
              className={`rounded-sm ${
                playing === line.startMs
                  ? "bg-logo-primary/25"
                  : "hover:bg-line/60"
              }`}
            >
              {highlight(line.text, query)}{" "}
            </span>
          ))}
        </p>
      </div>
    </div>
  );
});

interface ReadingTextProps {
  lines: Line[];
  /** Whether line times are only estimated. */
  estimated: boolean;
  nameOf: (speaker: number) => string;
  /** Only this voice, or everyone. */
  focus: number | null;
  /** Where the audio is, in milliseconds. */
  position: number;
  onSeek: (ms: number) => void;
  /** Bring the paragraph at this time into view; `null` for the top. */
  openAt: number | null;
  query: string;
  onQuery: (query: string) => void;
  /** Holds the search and text size, where they stay in view. */
  toolbar: HTMLElement | null;
}

/** A transcription to be read: paragraphs, search inside it, text size. */
export const ReadingText: React.FC<ReadingTextProps> = ({
  lines,
  estimated,
  nameOf,
  focus,
  position,
  onSeek,
  openAt,
  query,
  onQuery,
  toolbar,
}) => {
  const { t } = useTranslation();
  const [size, setSize] = useState(savedSize);
  const [hits, setHits] = useState(0);
  const [hit, setHit] = useState(0);
  const body = useRef<HTMLDivElement>(null);
  const blocks = useMemo(() => blocksOf(lines), [lines]);
  const shown = useMemo(
    () => blocks.filter((b) => focus === null || b.speaker === focus),
    [blocks, focus],
  );

  const resize = (to: number) => {
    setSize(to);
    localStorage.setItem(SIZE_KEY, String(SIZES[to]));
  };

  // Once: names and voices can change later, while it's being read.
  const opened = useRef(false);
  useEffect(() => {
    if (openAt === null || opened.current) return;
    opened.current = true;
    const at = [...blocks].reverse().find((b) => b.startMs <= openAt);
    body.current
      ?.querySelector(`[data-start="${at?.startMs}"]`)
      ?.scrollIntoView({ block: "center" });
  }, [blocks, openAt]);

  const goTo = (index: number) => {
    const marks = body.current?.querySelectorAll("mark") ?? [];
    marks.forEach((m) => m.removeAttribute("data-current"));
    if (marks.length === 0) return;
    const next = (index + marks.length) % marks.length;
    marks[next].setAttribute("data-current", "");
    marks[next].scrollIntoView({ block: "center" });
    setHit(next);
  };

  // Count the matches, and show the first one.
  useEffect(() => {
    setHits(body.current?.querySelectorAll("mark").length ?? 0);
    setHit(0);
    if (query.trim() && openAt === null) goTo(0);
  }, [query, shown]);

  const tools = (
    <div className="flex items-center gap-1">
      <label className="flex-1 min-w-0 flex items-center gap-2 px-2.5 py-1.5 bg-background border border-line rounded-lg focus-within:border-logo-primary">
        <Search size={14} className="text-ink-3 shrink-0" />
        <input
          type="search"
          value={query}
          onChange={(e) => onQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") goTo(hit + (e.shiftKey ? -1 : 1));
          }}
          placeholder={t("fork.transcriptions.reader.searchHere")}
          aria-label={t("fork.transcriptions.reader.searchHere")}
          className="flex-1 min-w-0 bg-transparent outline-none text-sm"
        />
        {query.trim() && (
          <span
            className="text-xs text-ink-3 tabular-nums whitespace-nowrap"
            role="status"
          >
            {hits === 0
              ? t("fork.transcriptions.reader.noHits")
              : t("fork.transcriptions.reader.hitOf", { n: hit + 1, hits })}
          </span>
        )}
      </label>
      {hits > 0 && query.trim() && (
        <>
          <IconButton
            label={t("fork.transcriptions.reader.previousHit")}
            onClick={() => goTo(hit - 1)}
          >
            <ChevronUp size={18} />
          </IconButton>
          <IconButton
            label={t("fork.transcriptions.reader.nextHit")}
            onClick={() => goTo(hit + 1)}
          >
            <ChevronDown size={18} />
          </IconButton>
        </>
      )}
      <IconButton
        label={t("fork.transcriptions.reader.smaller")}
        onClick={() => resize(size - 1)}
        disabled={size === 0}
      >
        <AArrowDown size={18} />
      </IconButton>
      <IconButton
        label={t("fork.transcriptions.reader.larger")}
        onClick={() => resize(size + 1)}
        disabled={size === SIZES.length - 1}
      >
        <AArrowUp size={18} />
      </IconButton>
    </div>
  );

  return (
    <>
      {toolbar && createPortal(tools, toolbar)}
      <div
        ref={body}
        style={{ fontSize: SIZES[size], lineHeight: 1.65 }}
        className="pb-6"
      >
        {shown.map((b, i) => (
          <Paragraph
            key={i}
            block={b}
            name={b.newVoice && b.speaker !== null ? nameOf(b.speaker) : null}
            query={query}
            playing={
              position >= b.startMs && position < b.endMs
                ? (b.lines.find(
                    (l) => position >= l.startMs && position < l.endMs,
                  )?.startMs ?? null)
                : null
            }
            onSeek={onSeek}
          />
        ))}
        {lines.length === 0 && (
          <p className="text-sm text-ink-3 italic">
            {t("fork.dashboard.recent.deleted")}
          </p>
        )}
      </div>
      {estimated && lines.length > 1 && (
        <p className="text-xs text-ink-3">
          {t("fork.transcriptions.estimatedTimes")}
        </p>
      )}
    </>
  );
};
