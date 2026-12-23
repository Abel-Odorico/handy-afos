import React from "react";
import { normalize } from "../shared/format";

/** `text` with every match of `query` (accent-insensitive) wrapped in <mark>. */
export function highlight(text: string, query: string): React.ReactNode {
  const q = normalize(query.trim());
  if (!q) return text;
  const hay = normalize(text);
  const parts: React.ReactNode[] = [];
  let at = 0;
  for (let i = hay.indexOf(q); i !== -1; i = hay.indexOf(q, i + q.length)) {
    parts.push(text.slice(at, i));
    parts.push(
      <mark
        key={i}
        className="bg-logo-primary/30 text-inherit rounded-sm data-current:bg-background-ui data-current:text-white data-current:outline-2 data-current:outline-plum"
      >
        {text.slice(i, i + q.length)}
      </mark>,
    );
    at = i + q.length;
  }
  parts.push(text.slice(at));
  return parts;
}
