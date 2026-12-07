// Hand drawn SVG line chart of full charge capacity, % of design.

import type { BatteryHistory } from "../lib/types";

const W = 480;
const H = 190;
const X0 = 40;
const X1 = 464;
const TOP = 16;
const BOTTOM = 160;
const MAX = 100;

function monthLabel(ym: string, withYear: boolean): string {
  const [y, m] = ym.split("-").map(Number);
  const d = new Date(y, m - 1, 1);
  return d.toLocaleString("en-US", { month: "short" }) + (withYear ? ` ${String(y).slice(2)}` : "");
}

/** Up to five evenly spaced month labels, first and last with the year. */
function labels(months: string[]): { x: number; text: string }[] {
  const n = months.length;
  const slots = Math.min(5, n);
  return Array.from({ length: slots }, (_, i) => {
    const idx = Math.round((i * (n - 1)) / (slots - 1));
    return { x: X0 + ((X1 - X0) * idx) / (n - 1), text: monthLabel(months[idx], i === 0 || i === slots - 1) };
  });
}

export function CapacityChart({ history }: { history: BatteryHistory | null }) {
  const pct = history?.pct ?? [];
  if (pct.length < 2) {
    const days = history?.daysRecorded ?? 0;
    return (
      <div style={{ height: H, display: "grid", placeItems: "center", textAlign: "center", fontSize: 14, lineHeight: 1.5 }}>
        <div>
          <div style={{ fontWeight: 600 }}>Building history</div>
          <div className="m" style={{ fontSize: 11.5, marginTop: 4 }}>
            fettle saves one sample a day{days > 0 ? `, ${days} so far` : ""}. The curve appears next month.
          </div>
        </div>
      </div>
    );
  }

  // Grid in steps of 5, at least 80 to 100, lower when the battery has worn further.
  const min = Math.min(80, Math.floor((Math.min(...pct) - 2) / 5) * 5);
  const y = (v: number) => BOTTOM - ((Math.max(min, Math.min(MAX, v)) - min) / (MAX - min)) * (BOTTOM - TOP);
  const grid = Array.from({ length: (MAX - min) / 5 + 1 }, (_, i) => min + i * 5);

  const pts = pct.map((v, i) => [X0 + ((X1 - X0) * i) / (pct.length - 1), y(v)] as const);
  const coords = pts.map(([px, py]) => `${px.toFixed(1)},${py.toFixed(1)}`);
  const area = `M${X0},${BOTTOM} L${coords.join(" L")} L${X1},${BOTTOM} Z`;
  const last = pts[pts.length - 1];
  const first = Math.round(pct[0]);
  const end = Math.round(pct[pct.length - 1]);

  return (
    <svg
      viewBox={`0 0 ${W} ${H}`}
      width="100%"
      role="img"
      aria-label={`Full charge capacity went from ${first} percent to ${end} percent over ${pct.length - 1} months`}
      style={{ display: "block", overflow: "visible" }}
    >
      {grid.map((v) => (
        <g key={v}>
          <line x1={X0} x2={X1} y1={y(v)} y2={y(v)} stroke="var(--line)" strokeWidth="1.5" />
          <text x="32" y={y(v) + 3.5} fontFamily="Azeret Mono, monospace" fontSize="10" fill="var(--ink)" textAnchor="end">
            {v}
          </text>
        </g>
      ))}
      {labels(history!.months).map((l) => (
        <text key={l.x} x={l.x} y="182" fontFamily="Azeret Mono, monospace" fontSize="10" fill="var(--ink)" textAnchor="middle">
          {l.text}
        </text>
      ))}
      <path d={area} fill="var(--mint)" opacity=".65" />
      <polyline points={coords.join(" ")} fill="none" stroke="var(--ink)" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
      <circle cx={last[0]} cy={last[1]} r="6.5" fill="var(--butter)" stroke="var(--ink)" strokeWidth="3" />
    </svg>
  );
}
