import { useState, type CSSProperties } from "react";
import { useData } from "../state";
import { hoursAsAge, size, thousands } from "../lib/format";
import type { DriveView } from "../data/model";
import { Bar, DriveStatusMark, Eyebrow } from "../components/ui";
import { Disk, Refresh, WarningMark } from "../components/icons";

export function Drives() {
  const { drives } = useData();
  const [picked, setPicked] = useState<string | null>(null);

  if (!drives) return <div className="m" style={{ padding: 8 }}>Reading drives...</div>;

  const firstWarn = drives.find((d) => d.status === "warning" || d.status === "failing");
  const current = drives.find((d) => d.letter === picked) ?? firstWarn ?? drives[0];
  const noData = drives.find((d) => d.status === "nodata");

  return (
    <>
      <div className="stack" style={{ flex: "1 1 360px", gap: 14 }}>
        <Eyebrow>
          {drives.length} drive{drives.length === 1 ? "" : "s"} found
        </Eyebrow>
        {drives.map((d) => (
          <DriveCard key={d.letter} d={d} active={d === current} onPick={() => setPicked(d.letter)} />
        ))}
        {noData && (
          <div className="tile" style={{ fontSize: 13.5, lineHeight: 1.5 }}>
            {noData.letter} {noData.removable ? "is a USB drive and its box" : "does not"} pass health data through. fettle can still
            run a read test.
            <div style={{ marginTop: 10 }}>
              <button type="button" className="btn" style={{ height: 42, "--btn-fg": "var(--sky)" } as CSSProperties}>
                Run read test
              </button>
            </div>
          </div>
        )}
      </div>
      {current && <DriveDetail d={current} />}
    </>
  );
}

function DriveCard({ d, active, onPick }: { d: DriveView; active: boolean; onPick: () => void }) {
  const warn = d.status === "warning" || d.status === "failing";
  const pct = d.totalBytes ? (d.usedBytes / d.totalBytes) * 100 : 0;
  return (
    <button
      type="button"
      className={`drive-card${active ? " active" : ""}${d.status === "nodata" ? " dashed" : ""}`}
      aria-pressed={active}
      onClick={onPick}
    >
      <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
        <span className="drive-icon">
          <Disk />
        </span>
        <div style={{ minWidth: 0, flex: 1 }}>
          <div className="b" style={{ fontSize: 22, fontWeight: 700 }}>{d.letter}</div>
          <div className="m" style={{ fontSize: 11, marginTop: 2 }}>
            {d.model} · {d.sizeLabel}
          </div>
        </div>
      </div>
      <div className="drive-meta">
        <DriveStatusMark status={d.status} />
        <span className="m" style={{ fontSize: 11.5 }}>
          {usedOf(d)}
        </span>
      </div>
      <div style={{ marginTop: 10 }}>
        <Bar pct={pct} fillBg={warn ? "var(--rose)" : "var(--ink)"} label={`${Math.round(pct)} percent used`} />
      </div>
    </button>
  );
}

function usedOf(d: DriveView): string {
  const tb = d.totalBytes >= 1024 ** 4;
  if (tb) return `${(d.usedBytes / 1024 ** 4).toFixed(1)} of ${size(d.totalBytes)} used`;
  return `${Math.round(d.usedBytes / 1024 ** 3)} of ${size(d.totalBytes)} used`;
}

function DriveDetail({ d }: { d: DriveView }) {
  const warn = d.status === "warning" || d.status === "failing";
  const temp = d.temperatureC;
  return (
    <div className="stack" style={{ flex: "1.5 1 520px", gap: 14 }}>
      <div className="card-head" style={{ gap: 12 }}>
        <h2 className="b" style={{ fontSize: 30, fontWeight: 800, letterSpacing: "-.02em", margin: 0 }}>
          {d.letter} {d.model} <span style={{ fontWeight: 600 }}>{d.sizeLabel}</span>
        </h2>
        <button type="button" className="btn sm" style={{ "--btn-fg": "var(--sky)" } as CSSProperties}>
          <Refresh color="var(--sky)" />
          Recheck
        </button>
      </div>

      {warn && d.reason && (
        <div className="alert-box" role="alert">
          <span style={{ flex: "none", marginTop: 2 }}>
            <WarningMark size={24} />
          </span>
          <div>
            <div className="b" style={{ fontSize: 22, fontWeight: 700, color: "var(--rose)" }}>
              {d.status === "failing" ? "This drive is failing" : "Look at this drive soon"}
            </div>
            <div style={{ fontSize: 14.5, lineHeight: 1.5, marginTop: 4 }}>{d.reason}</div>
          </div>
        </div>
      )}

      <div style={{ display: "flex", flexWrap: "wrap", gap: 12 }}>
        <Stat label="Temperature" value={temp != null ? `${temp}°C` : "n/a"} note={temp == null ? "not reported" : temp > 60 ? "Too hot" : temp > 45 ? "Warm, still fine" : "Cool"} bad={temp != null && temp > 60} />
        <Stat
          label="Power-on"
          value={d.powerOnHours != null ? `${thousands(d.powerOnHours)} h` : "n/a"}
          note={d.powerOnHours != null ? hoursAsAge(d.powerOnHours) : "needs the helper"}
        />
        <Stat label="Reallocated" value={d.reallocated != null ? String(d.reallocated) : "n/a"} note={d.reallocated != null ? "sectors moved" : "needs the helper"} bad={!!d.reallocated} />
        <Stat label="Pending" value={d.pending != null ? String(d.pending) : "n/a"} note={d.pending != null ? "sectors waiting" : "needs the helper"} bad={!!d.pending} />
      </div>

      <div className="smart">
        <div className="card-head" style={{ padding: "0 4px 8px" }}>
          <Eyebrow>SMART attributes</Eyebrow>
          <span className="m" style={{ fontSize: 11 }}>
            {d.smart ? `read through the helper · checked ${d.smart.checked}` : "read through the helper"}
          </span>
        </div>
        {d.smart ? (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead>
                <tr>
                  <th>ID</th>
                  <th>Attribute</th>
                  <th className="num">Value</th>
                  <th className="num">Worst</th>
                  <th className="num">Limit</th>
                  <th className="num">Raw</th>
                </tr>
              </thead>
              <tbody>
                {d.smart.rows.map((r) => (
                  <tr key={r.id} className={r.flagged ? "flagged" : undefined}>
                    <td>{r.id}</td>
                    <td>
                      {r.flagged && (
                        <span style={{ marginRight: 6, verticalAlign: -1, display: "inline-block" }}>
                          <WarningMark size={12} />
                        </span>
                      )}
                      {r.name}
                      {r.flagged && <span className="sr-only"> (flagged)</span>}
                    </td>
                    <td className="num">{r.value}</td>
                    <td className="num">{r.worst}</td>
                    <td className="num">{r.limit}</td>
                    <td className="num">{r.raw}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <div style={{ fontSize: 14, lineHeight: 1.5, padding: "6px 4px 12px" }}>
            {d.status === "nodata"
              ? "This drive does not pass SMART data through."
              : "The full attribute table needs the helper, which asks Windows for permission once."}
          </div>
        )}
      </div>
    </div>
  );
}

function Stat({ label, value, note, bad }: { label: string; value: string; note: string; bad?: boolean }) {
  return (
    <div className="stat">
      <div className="m" style={{ fontSize: 10.5, letterSpacing: ".1em", textTransform: "uppercase" }}>{label}</div>
      <div className="b stat-value" style={bad ? { color: "var(--rose)" } : undefined}>{value}</div>
      <div style={{ fontSize: 13, marginTop: 6 }}>{note}</div>
    </div>
  );
}
