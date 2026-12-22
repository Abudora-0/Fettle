import { useEffect, useState, type CSSProperties } from "react";
import { listen } from "@tauri-apps/api/event";
import { useData } from "../state";
import { api, inTauri } from "../lib/api";
import { ago, hoursAsAge, size, thousands } from "../lib/format";
import type { DriveView } from "../data/model";
import type { ReadTestOutcome, ReadTestProgress } from "../lib/types";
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
        {noData && <ReadTest d={noData} />}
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
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const recheck = async () => {
    setChecking(true);
    setError(null);
    try {
      await api.drivesReadSmart();
    } catch (e) {
      setError(String(e));
    } finally {
      setChecking(false);
    }
  };

  // Nothing to show before the first read, the text below says how to get it.
  const known = d.smart != null || [temp, d.powerOnHours, d.wearPct, d.reallocated, d.pending].some((v) => v != null);
  const missing = d.smart ? "not reported" : "press Recheck";
  // SSDs often report wear but not every sector counter.
  const wearKnown = d.wearPct != null;
  const showReallocated = d.reallocated != null || !wearKnown;
  const showPending = d.pending != null || !wearKnown;
  return (
    <div className="stack" style={{ flex: "1.5 1 520px", gap: 14 }}>
      <div className="card-head" style={{ gap: 12 }}>
        <h2 className="b" style={{ fontSize: 30, fontWeight: 800, letterSpacing: "-.02em", margin: 0 }}>
          {d.letter} {d.model} <span style={{ fontWeight: 600 }}>{d.sizeLabel}</span>
        </h2>
        <button
          type="button"
          className="btn sm"
          style={{ "--btn-fg": "var(--sky)" } as CSSProperties}
          onClick={recheck}
          disabled={checking}
          title="Reads SMART through the helper. Windows asks first unless the helper is installed in Settings."
        >
          <Refresh color="var(--sky)" />
          {checking ? "Checking..." : "Recheck"}
        </button>
      </div>
      {error && (
        <div className="m" role="status" style={{ fontSize: 12.5, marginTop: -6 }}>
          Could not read SMART: {error}
        </div>
      )}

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

      {d.low && (
        <div className="tile low-space">
          <WarningMark size={18} />
          <span>
            {d.letter} is almost full, {size(d.totalBytes - d.usedBytes)} left. The Space tab shows what fills it.
          </span>
        </div>
      )}

      {known && (
        <div style={{ display: "flex", flexWrap: "wrap", gap: 12 }}>
          <Stat
            label="Temperature"
            value={temp != null ? `${temp}°C` : "n/a"}
            note={temp == null ? missing : temp > 60 ? "Too hot" : temp > 45 ? "Warm, still fine" : "Cool"}
            bad={temp != null && temp > 60}
          />
          <Stat
            label="Hours on"
            value={d.powerOnHours != null ? thousands(d.powerOnHours) : "n/a"}
            note={d.powerOnHours != null ? hoursAsAge(d.powerOnHours) : missing}
          />
          {wearKnown && (
            <Stat label="Wear" value={`${d.wearPct}%`} note={wearNote(d.wearPct ?? 0)} bad={(d.wearPct ?? 0) > 90} />
          )}
          {showReallocated && (
            <Stat
              label="Reallocated"
              value={d.reallocated != null ? String(d.reallocated) : "n/a"}
              note={d.reallocated != null ? "sectors moved" : missing}
              bad={!!d.reallocated}
            />
          )}
          {showPending && (
            <Stat
              label="Pending"
              value={d.pending != null ? String(d.pending) : "n/a"}
              note={d.pending != null ? "sectors waiting" : missing}
              bad={!!d.pending}
            />
          )}
        </div>
      )}

      <div className="smart">
        <div className="card-head" style={{ padding: "0 4px 8px" }}>
          <Eyebrow>SMART attributes</Eyebrow>
          <span className="m" style={{ fontSize: 11 }}>
            {d.smart ? `read through the helper · checked ${ago(d.smart.checkedAt)}` : "read through the helper"}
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
                    <td className="num">{r.value ?? ""}</td>
                    <td className="num">{r.worst ?? ""}</td>
                    <td className="num">{r.limit ?? ""}</td>
                    <td className="num">{r.raw}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <div style={{ fontSize: 14, lineHeight: 1.5, padding: "6px 4px 12px" }}>
            {d.smartError
              ? d.status === "nodata"
                ? "This drive does not pass SMART data through."
                : `The drive did not answer: ${d.smartError}.`
              : "Not checked yet. Press Recheck to read temperature, hours, wear and the full attribute table through the helper. Windows asks first unless the helper is installed in Settings."}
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

function wearNote(pct: number): string {
  if (pct > 90) return "Replace it soon";
  if (pct > 75) return "Worn, keep backups";
  return "of rated life used";
}

function ReadTest({ d }: { d: DriveView }) {
  const [done, setDone] = useState<number | null>(null);
  const [total, setTotal] = useState(128);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<ReadTestOutcome | null>(null);
  const running = done != null;
  const last = result ?? d.readTest;

  useEffect(() => {
    if (!inTauri) return;
    const off = listen<ReadTestProgress>("drives-read-test", (e) => {
      if (e.payload.diskNumber !== d.diskNumber) return;
      setDone(e.payload.done);
      setTotal(e.payload.total);
    });
    return () => void off.then((f) => f());
  }, [d.diskNumber]);

  const start = async () => {
    if (d.diskNumber == null) return;
    setDone(0);
    setError(null);
    try {
      setResult(await api.drivesReadTest(d.diskNumber));
    } catch (e) {
      setError(String(e));
    } finally {
      setDone(null);
    }
  };

  return (
    <div className="tile" style={{ fontSize: 13.5, lineHeight: 1.5 }}>
      {d.letter} {d.removable ? "is a USB drive and its box does not" : "does not"} pass health data through. fettle can still
      run a read test.
      {running ? (
        <div style={{ marginTop: 10 }} role="status">
          <div className="m" style={{ fontSize: 12, marginBottom: 6 }}>
            {inTauri ? `Reading spot ${done} of ${total}` : "Reading the drive..."}
          </div>
          <Bar pct={inTauri ? (done / total) * 100 : 50} fillBg="var(--sky)" label="Read test progress" />
          <div style={{ marginTop: 10 }}>
            <button type="button" className="btn sm" onClick={() => void api.drivesReadTestCancel()}>
              Stop
            </button>
          </div>
        </div>
      ) : (
        <>
          {last && <ReadTestLine t={last} />}
          {error && (
            <div className="m" style={{ fontSize: 12.5, marginTop: 8 }}>
              Could not run the read test: {error}
            </div>
          )}
          <div style={{ marginTop: 10 }}>
            <button
              type="button"
              className="btn"
              style={{ height: 42, "--btn-fg": "var(--sky)" } as CSSProperties}
              onClick={start}
              title="Reads 128 spots across the drive. Nothing is written. Windows asks first unless the helper is installed in Settings."
            >
              {last ? "Run again" : "Run read test"}
            </button>
          </div>
        </>
      )}
    </div>
  );
}

function ReadTestLine({ t }: { t: ReadTestOutcome }) {
  const speed = t.mbPerSec != null ? `, about ${Math.round(t.mbPerSec)} MB/s` : "";
  let text: string;
  if (t.unreadable > 0) text = `Could not read ${t.unreadable} of ${t.samples} spots. Copy anything important off this drive.`;
  else if (t.cancelled) text = `Stopped after ${t.samples} spots, all read fine${speed}.`;
  else text = `All ${t.samples} spots read fine${speed}. Checked ${ago(t.finishedAt)}.`;
  return (
    <div style={{ display: "flex", gap: 8, alignItems: "flex-start", marginTop: 10 }}>
      {t.unreadable > 0 && (
        <span style={{ flex: "none", marginTop: 2 }}>
          <WarningMark size={14} />
        </span>
      )}
      <span style={t.unreadable > 0 ? { color: "var(--rose)", fontWeight: 600 } : undefined}>{text}</span>
    </div>
  );
}
