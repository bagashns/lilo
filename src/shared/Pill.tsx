import React from "react";

/** A round button that can stay pressed. */
export const Pill: React.FC<
  React.ButtonHTMLAttributes<HTMLButtonElement> & { on: boolean }
> = ({ on, className = "", ...props }) => (
  <button
    type="button"
    aria-pressed={on}
    className={`lpill ${on ? "on" : ""} ${className}`}
    {...props}
  />
);
