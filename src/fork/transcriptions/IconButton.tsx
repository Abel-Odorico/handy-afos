import React from "react";

/** A square button with only an icon; `label` says what it does. */
export const IconButton: React.FC<{
  label: string;
  onClick: () => void;
  disabled?: boolean;
  children: React.ReactNode;
}> = ({ label, onClick, disabled, children }) => (
  <button
    onClick={onClick}
    disabled={disabled}
    title={label}
    aria-label={label}
    className="w-8 h-8 shrink-0 rounded-md flex items-center justify-center text-ink-2 hover:bg-line cursor-pointer disabled:opacity-30 disabled:cursor-default"
  >
    {children}
  </button>
);
