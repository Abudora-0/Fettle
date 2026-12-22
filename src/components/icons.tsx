// Inline stroke icons: 1.8 stroke, round caps and joins. Never emoji.

type P = { size?: number; color?: string };

const stroke = (color: string) => ({
  fill: "none",
  stroke: color,
  strokeWidth: 1.8,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
});

export function Logo({ size = 38 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 100 100" aria-hidden="true" style={{ flex: "none" }}>
      <rect width="100" height="100" rx="24" fill="var(--ink)" />
      <circle cx="50" cy="52" r="19" fill="var(--lavender)" />
      <path d="M81.95 40.4A34 34 0 1 1 55.9 18.5" fill="none" stroke="var(--mint)" strokeWidth="7" strokeLinecap="round" />
      <circle cx="78" cy="19" r="4" fill="var(--butter)" />
      <circle cx="87" cy="11" r="2.6" fill="var(--butter)" />
    </svg>
  );
}

export function ArrowUpRight({ size = 18, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M5 13L13 5M6 5h7v7" {...stroke(color)} />
    </svg>
  );
}

export function Gear({ size = 18, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path
        d="M9 1.5v2.2M9 14.3v2.2M1.5 9h2.2M14.3 9h2.2M3.7 3.7l1.6 1.6M12.7 12.7l1.6 1.6M3.7 14.3l1.6-1.6M12.7 5.3l1.6-1.6"
        {...stroke(color)}
      />
      <circle cx="9" cy="9" r="2.6" {...stroke(color)} />
    </svg>
  );
}

export function Shield({ size = 18, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M9 2l6 2v5c0 4-3 6.5-6 8-3-1.5-6-4-6-8V4z" {...stroke(color)} />
    </svg>
  );
}

export function Bolt({ size = 16, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M10 2L4 10h5l-1 6 6-8H9z" {...stroke(color)} />
    </svg>
  );
}

export function Plug({ size = 16, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M6 2v4M12 2v4M4 6h10v3a5 5 0 0 1-10 0zM9 14v2.5" {...stroke(color)} />
    </svg>
  );
}

export function Refresh({ size = 18, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M15 9a6 6 0 1 1-2-4.5M15 3v3.5h-3.5" {...stroke(color)} />
    </svg>
  );
}

export function Trash({ size = 18, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M3.5 5h11M7 5V3.5h4V5M5 5l.7 9.5h6.6L13 5" {...stroke(color)} />
    </svg>
  );
}

export function Plus({ size = 18, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M9 3v12M3 9h12" {...stroke(color)} />
    </svg>
  );
}

export function Search({ size = 16, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12zM12.5 12.5L16 16" {...stroke(color)} />
    </svg>
  );
}

export function ArrowUp({ size = 18, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M9 14.5v-11M4.5 8L9 3.5 13.5 8" {...stroke(color)} />
    </svg>
  );
}

export function FolderOpen({ size = 18, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M2.5 13.5v-9h4l1.5 2h6.5V8M2.5 13.5L5 8h11.5L14 13.5z" {...stroke(color)} />
    </svg>
  );
}

export function Disk({ size = 22, color = "var(--ink)" }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M2 6a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2zM2 10h14" {...stroke(color)} />
    </svg>
  );
}

export function Minimize() {
  return (
    <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      <path d="M2 7h10" stroke="var(--ink)" strokeWidth="1.5" strokeLinecap="round" />
    </svg>
  );
}

export function Maximize() {
  return (
    <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      <rect x="2.5" y="2.5" width="9" height="9" rx="2" fill="none" stroke="var(--ink)" strokeWidth="1.5" />
    </svg>
  );
}

export function Close() {
  return (
    <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      <path d="M3 3l8 8M11 3l-8 8" stroke="var(--ink)" strokeWidth="1.5" strokeLinecap="round" />
    </svg>
  );
}

export function HealthyMark({ size = 14 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 14 14" aria-hidden="true" style={{ flex: "none" }}>
      <circle cx="7" cy="7" r="6" fill="var(--green)" />
      <path d="M4 7.2l2 2 4-4.2" fill="none" stroke="var(--ground)" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function WarningMark({ size = 14 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 14 14" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M7 1.2L13 12H1z" fill="var(--rose)" />
      <path d="M7 5.2v3.2M7 10v.1" stroke="var(--ground)" strokeWidth="1.5" strokeLinecap="round" />
    </svg>
  );
}

export function NoDataMark({ size = 14 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 14 14" aria-hidden="true" style={{ flex: "none" }}>
      <circle cx="7" cy="7" r="5.5" fill="none" stroke="var(--ink)" strokeWidth="1.4" strokeDasharray="2.4 2" />
    </svg>
  );
}
