import { useState, type CSSProperties, type ReactNode } from "react";
import type { DriveStatus } from "../lib/types";
import { ArrowUpRight, HealthyMark, NoDataMark, WarningMark } from "./icons";

export function Eyebrow({ children, style }: { children: ReactNode; style?: CSSProperties }) {
  return (
    <span className="eyebrow" style={style}>
      {children}
    </span>
  );
}

export function Card({
  bg,
  padding,
  gap,
  flex,
  children,
  className = "",
  label,
}: {
  bg: string;
  padding?: string;
  gap?: number;
  flex?: string;
  children: ReactNode;
  className?: string;
  label?: string;
}) {
  return (
    <section
      className={`card ${className}`}
      aria-label={label}
      style={{ background: bg, padding, gap, flex }}
    >
      {children}
    </section>
  );
}

export function Pill({ children, white }: { children: ReactNode; white?: boolean }) {
  return <span className={`pill${white ? " on-white" : ""}`}>{children}</span>;
}

export function Switch({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className="switch"
      onClick={() => onChange(!checked)}
    >
      <span className="knob" />
    </button>
  );
}

export function Setting({
  title,
  desc,
  children,
}: {
  title: string;
  desc?: string;
  children: ReactNode;
}) {
  return (
    <div className="setting">
      <div style={{ minWidth: 0 }}>
        <div className="setting-title">{title}</div>
        {desc && <div className="setting-desc">{desc}</div>}
      </div>
      {children}
    </div>
  );
}

export function SwitchSetting(props: {
  title: string;
  desc?: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <Setting title={props.title} desc={props.desc}>
      <Switch checked={props.checked} onChange={props.onChange} label={props.title} />
    </Setting>
  );
}

/** Round "open" link in a card corner. */
export function GoLink({
  label,
  color,
  onClick,
  small,
}: {
  label: string;
  color: string;
  onClick: () => void;
  small?: boolean;
}) {
  return (
    <button type="button" className={`go${small ? " small" : ""}`} aria-label={label} onClick={onClick}>
      <ArrowUpRight size={small ? 16 : 18} color={color} />
    </button>
  );
}

/** Charge meter with an alert marker. */
export function ChargeMeter({
  percent,
  marker,
  height = 14,
  track = "var(--ground)",
}: {
  percent: number;
  marker?: number;
  height?: number;
  track?: string;
}) {
  return (
    <div className="meter" style={{ height, background: track }} role="img" aria-label={`Charge ${percent} percent`}>
      <div className="fill" style={{ width: `${percent}%` }} />
      {marker != null && (
        <div className="marker" style={{ left: `${marker}%`, top: -(height === 14 ? 5 : 4), height: height + (height === 14 ? 10 : 8) }} />
      )}
    </div>
  );
}

export function Bar({
  pct,
  color = "var(--ink)",
  fillBg,
  thick,
  label,
}: {
  pct: number;
  color?: string;
  fillBg?: string;
  thick?: boolean;
  label?: string;
}) {
  return (
    <div className={`bar${thick ? " thick" : ""}`} role={label ? "img" : undefined} aria-label={label}>
      <div style={{ width: `${Math.max(0, Math.min(100, pct))}%`, background: fillBg ?? color }} />
    </div>
  );
}

const STATUS_TEXT: Record<DriveStatus, string> = {
  healthy: "Healthy",
  warning: "Warning",
  failing: "Failing",
  nodata: "No health data",
};

export function DriveStatusMark({ status, text }: { status: DriveStatus; text?: string }) {
  const warn = status === "warning" || status === "failing";
  return (
    <span className={`status${warn ? " warn" : ""}`}>
      {status === "healthy" && <HealthyMark />}
      {warn && <WarningMark />}
      {status === "nodata" && <NoDataMark />}
      {text ?? STATUS_TEXT[status]}
    </span>
  );
}

/** A button that asks once more before doing something that cannot be undone. */
export function ConfirmButton({
  children,
  confirm,
  onConfirm,
  disabled,
  className = "btn xs",
  title,
}: {
  children: ReactNode;
  confirm: string;
  onConfirm: () => void;
  disabled?: boolean;
  className?: string;
  title?: string;
}) {
  const [armed, setArmed] = useState(false);
  return (
    <button
      type="button"
      className={className}
      disabled={disabled}
      title={title}
      onBlur={() => setArmed(false)}
      onClick={() => {
        if (armed) onConfirm();
        setArmed(!armed);
      }}
    >
      {armed ? confirm : children}
    </button>
  );
}

/** Minus and plus around a value. Used instead of a native number input. */
export function Stepper({
  label,
  value,
  onStep,
  canDown,
  canUp,
  less = "Less",
  more = "More",
  className = "",
}: {
  label: string;
  value: ReactNode;
  onStep: (dir: -1 | 1) => void;
  canDown: boolean;
  canUp: boolean;
  less?: string;
  more?: string;
  className?: string;
}) {
  return (
    <div className={`stepper ${className}`} role="group" aria-label={label}>
      <button type="button" aria-label={less} onClick={() => onStep(-1)} disabled={!canDown}>
        -
      </button>
      <span className="m" aria-live="polite">
        {value}
      </span>
      <button type="button" aria-label={more} onClick={() => onStep(1)} disabled={!canUp}>
        +
      </button>
    </div>
  );
}
