// The pieces every Settings section is built from: a card, a row (its name and explanation on the
// left, its control on the right) and an on/off switch.

import { type ReactNode } from "react";
import { SETTINGS, type SettingId } from "../../settingsindex";

/** A group of settings that belong together. */
export function Card({ title, note, children, id }: { title?: ReactNode; note?: ReactNode; children: ReactNode; id?: SettingId }) {
  return (
    <div className="panel set-card" id={id && `set-${id}`}>
      {(title || note) && (
        <div className="set-card-head">
          {title && <h3>{title}</h3>}
          {note && <p>{note}</p>}
        </div>
      )}
      {children}
    </div>
  );
}

type RowProps = {
  /** Its entry in settingsindex.ts: the name and explanation come from there. */
  id?: SettingId;
  title?: ReactNode;
  hint?: ReactNode;
  children?: ReactNode;
  /** Under the name, across the whole row. */
  below?: ReactNode;
  disabled?: boolean;
  /** Clicking the name reaches the control too (one checkbox or box). */
  label?: boolean;
};

export function Row({ id, title, hint, children, below, disabled, label }: RowProps) {
  const s = id && SETTINGS[id];
  const Tag = label ? "label" : "div";
  return (
    <Tag className={`set-row${disabled ? " off" : ""}${label ? " click" : ""}`} id={id && `set-${id}`}>
      <span className="set-main">
        <span className="set-what">
          <b>{title ?? s?.title}</b>
          <span>{hint ?? s?.hint}</span>
        </span>
        {children && <span className="set-control">{children}</span>}
      </span>
      {below && <span className="set-below">{below}</span>}
    </Tag>
  );
}

export function Toggle({ id, on, onChange, disabled, title, hint }: { id?: SettingId; on: boolean; onChange: (on: boolean) => void; disabled?: boolean; title?: ReactNode; hint?: ReactNode }) {
  return (
    <Row id={id} title={title} hint={hint} disabled={disabled} label>
      <input type="checkbox" role="switch" className="switch" checked={on} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
    </Row>
  );
}

export function Choice<T extends string>({ value, options, onChange, label }: { value: T; options: readonly (readonly [T, string])[]; onChange: (v: T) => void; label: string }) {
  return (
    <span className="seg" role="group" aria-label={label}>
      {options.map(([v, text]) => (
        <button key={v} className={value === v ? "active" : ""} aria-pressed={value === v} onClick={() => onChange(v)}>
          {text}
        </button>
      ))}
    </span>
  );
}
