// Two thumb slider for a pair of charge levels. Drag, click the track, or use the keyboard.

import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

type Which = "lower" | "upper";

export function RangeSlider({
  lower,
  upper,
  low,
  high,
  gap,
  labels,
  disabled = false,
  onChange,
}: {
  lower: number;
  upper: number;
  /** Lowest and highest value of each thumb. */
  low: [number, number];
  high: [number, number];
  /** Least distance between the two. */
  gap: number;
  /** Accessible names of the lower and upper thumb. */
  labels: [string, string];
  disabled?: boolean;
  onChange: (lower: number, upper: number) => void;
}) {
  const [draft, setDraftState] = useState<[number, number] | null>(null);
  const [lo, hi] = draft ?? [lower, upper];
  const track = useRef<HTMLDivElement>(null);
  const dragging = useRef<Which | null>(null);
  // Pointer up can arrive before React re-renders, so the latest drag value lives in a ref too.
  const latest = useRef<[number, number] | null>(null);
  const setDraft = (d: [number, number] | null) => {
    latest.current = d;
    setDraftState(d);
  };

  const clamp = (which: Which, v: number, other: number) =>
    which === "lower"
      ? Math.max(low[0], Math.min(v, low[1], other - gap))
      : Math.min(high[1], Math.max(v, high[0], other + gap));

  const move = (which: Which, v: number): [number, number] =>
    which === "lower" ? [clamp("lower", v, hi), hi] : [lo, clamp("upper", v, lo)];

  const valueAt = (clientX: number) => {
    const r = track.current!.getBoundingClientRect();
    return Math.round(((clientX - r.left) / r.width) * 100);
  };

  const onDown = (e: PointerEvent) => {
    if (disabled) return;
    const v = valueAt(e.clientX);
    const which: Which = Math.abs(v - lo) <= Math.abs(v - hi) ? "lower" : "upper";
    dragging.current = which;
    track.current!.setPointerCapture(e.pointerId);
    setDraft(move(which, v));
  };

  const onMove = (e: PointerEvent) => {
    if (dragging.current) setDraft(move(dragging.current, valueAt(e.clientX)));
  };

  const onUp = () => {
    if (!dragging.current) return;
    dragging.current = null;
    if (latest.current) onChange(latest.current[0], latest.current[1]);
    setDraft(null);
  };

  const onKey = (which: Which) => (e: KeyboardEvent) => {
    if (disabled) return;
    const cur = which === "lower" ? lo : hi;
    const step: Record<string, number> = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageDown: -5, PageUp: 5 };
    let v: number | null = null;
    if (e.key in step) v = cur + step[e.key];
    else if (e.key === "Home") v = 0;
    else if (e.key === "End") v = 100;
    if (v == null) return;
    e.preventDefault();
    const [nlo, nhi] = move(which, v);
    if (nlo !== lower || nhi !== upper) onChange(nlo, nhi);
  };

  const thumb = (which: Which, v: number, label: string, [min, max]: [number, number]) => (
    <div
      className="thumb"
      role="slider"
      tabIndex={disabled ? -1 : 0}
      aria-disabled={disabled || undefined}
      aria-label={label}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={v}
      aria-valuetext={`${v}%`}
      style={{ left: `${v}%` }}
      onKeyDown={onKey(which)}
    />
  );

  return (
    <>
      <div className={`range${disabled ? " off" : ""}`} ref={track} onPointerDown={onDown} onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={onUp}>
        <div className="band" style={{ left: `${lo}%`, width: `${hi - lo}%` }} />
        {thumb("lower", lo, labels[0], low)}
        {thumb("upper", hi, labels[1], high)}
      </div>
      <div className="meter-labels" style={{ margin: "0 8px 6px" }} aria-hidden="true">
        <span style={{ left: `${lo}%`, transform: "translateX(-50%)" }}>{lo}</span>
        <span style={{ left: `${hi}%`, transform: "translateX(-50%)" }}>{hi}</span>
      </div>
    </>
  );
}
