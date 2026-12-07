// Hand drawn SVG line chart of full charge capacity, % of design.

const W = 480;
const H = 190;
const X0 = 40;
const X1 = 464;
const TOP = 16;
const BOTTOM = 160;
const MIN = 80;
const MAX = 100;

const y = (v: number) => BOTTOM - ((Math.max(MIN, Math.min(MAX, v)) - MIN) / (MAX - MIN)) * (BOTTOM - TOP);

function monthLabels(count: number): { x: number; text: string }[] {
  const now = new Date();
  const fmt = (d: Date, withYear: boolean) =>
    d.toLocaleString("en-US", { month: "short" }) + (withYear ? ` ${String(d.getFullYear()).slice(2)}` : "");
  const step = (count - 1) / 4;
  return [0, 1, 2, 3, 4].map((i) => {
    const back = Math.round((count - 1) - i * step);
    const d = new Date(now.getFullYear(), now.getMonth() - back, 1);
    return { x: X0 + ((X1 - X0) * i) / 4, text: fmt(d, i === 0 || i === 4) };
  });
}

export function CapacityChart({ history }: { history: number[] | null }) {
  if (!history || history.length < 2) {
    return (
      <div style={{ height: H, display: "grid", placeItems: "center", textAlign: "center", fontSize: 14, lineHeight: 1.5 }}>
        <div>
          <div style={{ fontWeight: 600 }}>Building history</div>
          <div className="m" style={{ fontSize: 11.5, marginTop: 4 }}>fettle saves one sample a day. The curve appears after a few days.</div>
        </div>
      </div>
    );
  }

  const pts = history.map((v, i) => [X0 + ((X1 - X0) * i) / (history.length - 1), y(v)] as const);
  const line = pts.map(([px, py]) => `${px.toFixed(1)},${py.toFixed(1)}`).join(" ");
  const area = `M${X0},${BOTTOM} L${pts.map(([px, py]) => `${px.toFixed(1)},${py.toFixed(1)}`).join(" L")} L${X1},${BOTTOM} Z`;
  const last = pts[pts.length - 1];
  const first = Math.round(history[0]);
  const end = Math.round(history[history.length - 1]);

  return (
    <svg
      viewBox={`0 0 ${W} ${H}`}
      width="100%"
      role="img"
      aria-label={`Full charge capacity went from ${first} percent to ${end} percent over ${history.length - 1} months`}
      style={{ display: "block", overflow: "visible" }}
    >
      {[80, 85, 90, 95, 100].map((v) => (
        <g key={v}>
          <line x1={X0} x2={X1} y1={y(v)} y2={y(v)} stroke="var(--line)" strokeWidth="1.5" />
          <text x="32" y={y(v) + 3.5} fontFamily="Azeret Mono, monospace" fontSize="10" fill="var(--ink)" textAnchor="end">
            {v}
          </text>
        </g>
      ))}
      {monthLabels(history.length).map((l) => (
        <text key={l.x} x={l.x} y="182" fontFamily="Azeret Mono, monospace" fontSize="10" fill="var(--ink)" textAnchor="middle">
          {l.text}
        </text>
      ))}
      <path d={area} fill="var(--mint)" opacity=".65" />
      <polyline points={line} fill="none" stroke="var(--ink)" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
      <circle cx={last[0]} cy={last[1]} r="6.5" fill="var(--butter)" stroke="var(--ink)" strokeWidth="3" />
    </svg>
  );
}
