import { countWords, type Line } from "../shared/format";

/** Words after which a long stretch by one voice starts a new paragraph. */
const PARAGRAPH_WORDS = 70;

/** A paragraph of the reading view: lines in a row by the same voice. */
export interface Block {
  startMs: number;
  endMs: number;
  speaker: number | null;
  /** The voice changed here, so its name goes on top. */
  newVoice: boolean;
  lines: Line[];
}

export function blocksOf(lines: Line[]): Block[] {
  const blocks: Block[] = [];
  let words = 0;
  for (const line of lines) {
    if (!line.text) continue;
    const last = blocks[blocks.length - 1];
    const newVoice = !last || last.speaker !== line.speaker;
    if (newVoice || words >= PARAGRAPH_WORDS) {
      blocks.push({
        startMs: line.startMs,
        endMs: line.endMs,
        speaker: line.speaker,
        newVoice,
        lines: [line],
      });
      words = 0;
    } else {
      last.lines.push(line);
      last.endMs = line.endMs;
    }
    words += countWords(line.text);
  }
  return blocks;
}
