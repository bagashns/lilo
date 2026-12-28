/** The lines that every settings page is made of. */
import React from "react";
import { type Settings } from "../shared/bindings";

export interface Shared {
  settings: Settings;
  change: (next: Partial<Settings>) => void;
}

export const Group: React.FC<React.PropsWithChildren<{ title: string }>> = ({
  title,
  children,
}) => (
  <section className="sgroup">
    <h3>{title}</h3>
    <div className="srows">{children}</div>
  </section>
);

export const Row: React.FC<
  React.PropsWithChildren<{ title: string; hint?: string }>
> = ({ title, hint, children }) => (
  <div className="srow">
    <div>
      <strong>{title}</strong>
      {hint && <p>{hint}</p>}
    </div>
    {children}
  </div>
);

export const Switch: React.FC<{
  title: string;
  hint?: string;
  on: boolean;
  onChange: (on: boolean) => void;
}> = ({ title, hint, on, onChange }) => (
  <Row title={title} hint={hint}>
    <button
      type="button"
      role="switch"
      className="lswitch"
      aria-checked={on}
      aria-label={title}
      onClick={() => onChange(!on)}
    />
  </Row>
);

export const Choice: React.FC<{
  title: string;
  hint?: string;
  value: string;
  options: [string, string][];
  onChange: (value: string) => void;
}> = ({ title, hint, value, options, onChange }) => (
  <Row title={title} hint={hint}>
    <select
      className="sselect"
      aria-label={title}
      value={value}
      onChange={(e) => onChange(e.target.value)}
    >
      {options.map(([id, name]) => (
        <option key={id} value={id}>
          {name}
        </option>
      ))}
    </select>
  </Row>
);
