import React, { useId, useState } from "react";
import { ChevronRight } from "lucide-react";

interface FoldProps {
  /** Remembers whether it's open, on this computer. */
  id: string;
  title: string;
  description?: string;
  /** What to know without opening it, such as "On". */
  note?: string;
  /** Something in it needs the user: the note stands out. */
  alert?: boolean;
  /** Draws a box around the content, for rows of settings. */
  boxed?: boolean;
  children: React.ReactNode;
}

/** A line that opens to show more. Stack them in a `divide-y`. */
export const Fold: React.FC<FoldProps> = ({
  id,
  title,
  description,
  note,
  alert = false,
  boxed = false,
  children,
}) => {
  const key = `fork.fold.${id}`;
  const [open, setOpen] = useState(() => localStorage.getItem(key) === "open");
  const body = useId();

  const toggle = () => {
    localStorage.setItem(key, open ? "closed" : "open");
    setOpen(!open);
  };

  return (
    <section>
      <button
        onClick={toggle}
        aria-expanded={open}
        aria-controls={body}
        className="w-full py-3 flex items-center gap-2 text-start cursor-pointer group"
      >
        <span className="flex-1 text-sm font-medium group-hover:text-logo-primary transition-colors">
          {title}
        </span>
        {note && (
          <span className={`text-xs ${alert ? "text-error" : "text-ink-3"}`}>
            {note}
          </span>
        )}
        <ChevronRight
          size={16}
          className={`shrink-0 text-ink-3 transition-transform ${open ? "rotate-90" : "rtl:rotate-180"}`}
        />
      </button>
      {open && (
        <div id={body} className="pb-5 space-y-3">
          {description && <p className="text-xs text-ink-3">{description}</p>}
          {boxed ? (
            <div className="border border-line rounded-lg divide-y divide-line">
              {children}
            </div>
          ) : (
            children
          )}
        </div>
      )}
    </section>
  );
};
