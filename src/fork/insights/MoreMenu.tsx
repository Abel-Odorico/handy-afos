import React, { useEffect, useRef, useState } from "react";
import { MoreHorizontal } from "lucide-react";

export interface MenuItem {
  label: string;
  /** A smaller line below, such as what it costs. */
  hint?: string | null;
  onClick: () => void;
  danger?: boolean;
  disabled?: boolean;
}

/** The actions used now and then, behind a "⋯". */
export const MoreMenu: React.FC<{ label: string; items: MenuItem[] }> = ({
  label,
  items,
}) => {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      // So the page behind doesn't close too.
      e.preventDefault();
      setOpen(false);
      button.current?.focus();
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div ref={root} className="relative">
      <button
        ref={button}
        onClick={() => setOpen(!open)}
        aria-expanded={open}
        aria-label={label}
        title={label}
        className="w-8 h-8 rounded-md flex items-center justify-center text-ink-2 hover:bg-line cursor-pointer"
      >
        <MoreHorizontal size={18} />
      </button>
      {open && (
        <div className="absolute end-0 top-full mt-1 z-20 min-w-44 p-1 rounded-lg border border-line bg-background shadow-lg">
          {items.map((item) => (
            <button
              key={item.label}
              disabled={item.disabled}
              onClick={() => {
                setOpen(false);
                item.onClick();
              }}
              className={`block w-full px-2.5 py-1.5 rounded-md text-sm text-start whitespace-nowrap cursor-pointer hover:bg-wash disabled:opacity-40 disabled:cursor-default ${item.danger ? "text-error" : ""}`}
            >
              {item.label}
              {item.hint && (
                <span className="block text-xs text-ink-3">{item.hint}</span>
              )}
            </button>
          ))}
        </div>
      )}
    </div>
  );
};
