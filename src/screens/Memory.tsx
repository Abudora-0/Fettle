import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import { size } from "../lib/format";
import type { MemoryProgram, MemoryReport, SecurityCheck, StartupEntry } from "../lib/types";
import { Card, ConfirmButton, Eyebrow, Switch } from "../components/ui";
import { Refresh, WarningMark } from "../components/icons";

const REFRESH_MS = 3000;
const SHOWN = 12;

type Filter = "all" | "app" | "windows";

const FILTERS: { id: Filter; label: string }[] = [
  { id: "all", label: "Everything" },
  { id: "app", label: "Your programs" },
  { id: "windows", label: "Windows" },
];

const KIND_LABEL: Record<MemoryProgram["kind"], string> = {
  windows: "Part of Windows",
  app: "Other program",
  unknown: "Needs admin to see",
};

const sum = (list: MemoryProgram[]) => list.reduce((s, p) => s + p.memory, 0);
const keyOf = (p: MemoryProgram) => `${p.name}|${p.path ?? ""}`;

/** Reads the process list while the tab is open. */
function useMemory() {
  const [report, setReport] = useState<MemoryReport | null>(null);
  const alive = useRef(true);
  const refresh = useCallback(() => {
    api
      .memory()
      .then((r) => alive.current && setReport(r))
      .catch(console.warn);
  }, []);
  useEffect(() => {
    alive.current = true;
    refresh();
    const id = window.setInterval(refresh, REFRESH_MS);
    return () => {
      alive.current = false;
      window.clearInterval(id);
    };
  }, [refresh]);
  return { report, setReport, refresh };
}

export function Memory() {
  const { report, setReport, refresh } = useMemory();
  const [filter, setFilter] = useState<Filter>("all");
  const [all, setAll] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  if (!report) return <div className="m" style={{ padding: 8 }}>Reading what is running...</div>;

  const used = report.total - report.available;
  const pct = report.total ? Math.round((used / report.total) * 100) : 0;
  const windows = sum(report.programs.filter((p) => p.kind !== "app"));
  const apps = sum(report.programs.filter((p) => p.kind === "app"));
  const listed = report.programs.filter((p) => filter === "all" || (filter === "app") === (p.kind === "app"));
  const shown = all ? listed : listed.slice(0, SHOWN);
  const top = report.programs.find((p) => p.kind === "app" && p.canEnd);

  const trim = async () => {
    setBusy(true);
    setMessage(null);
    try {
      const freed = await api.memoryTrim();
      setMessage(
        freed > 50 * 1024 * 1024
          ? `${size(freed)} came free. Programs take memory back as they need it, closing one helps for longer.`
          : "Nothing much was idle. Closing a program is what frees memory now.",
      );
      refresh();
    } catch (e) {
      setMessage(String(e));
    } finally {
      setBusy(false);
    }
  };

  const end = async (p: MemoryProgram) => {
    setMessage(null);
    try {
      setReport(await api.processEnd(p.name, p.pids));
      setMessage(`Closed ${p.title}.`);
    } catch (e) {
      setMessage(String(e));
    }
  };

  return (
    <>
      <div className="col" style={{ flex: "1.6 1 560px" }}>
        <Card bg="var(--ink)" padding="26px 28px" gap={12} className="on-ink" label="Memory in use">
          <div className="card-head">
            <Eyebrow style={{ color: "var(--lime)" }}>Memory in use</Eyebrow>
            <button type="button" className="btn light xs" disabled={busy} onClick={() => void trim()}>
              <Refresh />
              {busy ? "Freeing..." : "Free up memory"}
            </button>
          </div>
          <div style={{ display: "flex", alignItems: "baseline", gap: 14, flexWrap: "wrap" }}>
            <div className="big" style={{ fontSize: 76, lineHeight: 0.95, color: "var(--lime)" }}>
              {pct}
              <span className="unit" style={{ fontSize: 30 }}>%</span>
            </div>
            <div className="m" style={{ fontSize: 12.5, color: "var(--ground)" }}>
              {size(used)} of {size(report.total)}, {size(report.available)} free
            </div>
          </div>
          <div className="mem-bar" role="img" aria-label={`${pct} percent of memory in use`}>
            <span style={{ width: `${(apps / report.total) * 100}%`, background: "var(--lime)" }} />
            <span style={{ width: `${(windows / report.total) * 100}%`, background: "var(--sky)" }} />
            <span style={{ width: `${(Math.max(0, used - apps - windows) / report.total) * 100}%`, background: "var(--lavender)" }} />
          </div>
          <div className="mem-legend m">
            <span><i style={{ background: "var(--lime)" }} />Your programs {size(apps)}</span>
            <span><i style={{ background: "var(--sky)" }} />Windows {size(windows)}</span>
            <span><i style={{ background: "var(--lavender)" }} />Shared and cache {size(Math.max(0, used - apps - windows))}</span>
          </div>
          {pct >= 80 && top && (
            <div style={{ fontSize: 14, lineHeight: 1.5, color: "var(--ground)" }}>
              Memory is running short. {top.title} uses the most of your programs, {size(top.memory)}.
            </div>
          )}
          {message && (
            <div style={{ fontSize: 13.5, lineHeight: 1.5, color: "var(--ground)" }} role="status">
              {message}
            </div>
          )}
        </Card>

        <Card bg="var(--ground)" padding="24px 26px" gap={6} label="Running programs">
          <div className="card-head" style={{ paddingBottom: 8 }}>
            <Eyebrow>Who uses it</Eyebrow>
            <div className="seg" role="group" aria-label="Show">
              {FILTERS.map((f) => (
                <button key={f.id} type="button" aria-pressed={filter === f.id} onClick={() => setFilter(f.id)}>
                  {f.label}
                </button>
              ))}
            </div>
          </div>
          {shown.map((p) => (
            <ProgramRow key={keyOf(p)} p={p} total={report.total} onEnd={() => void end(p)} />
          ))}
          {listed.length > SHOWN && (
            <button type="button" className="link-btn m more-btn" onClick={() => setAll((v) => !v)}>
              {all ? "Show fewer" : `+ ${listed.length - SHOWN} smaller`}
            </button>
          )}
        </Card>
      </div>

      <div className="col" style={{ flex: "1 1 340px" }}>
        <SafetyCard programs={report.programs} onChecked={refresh} />
        <StartupCard />
      </div>
    </>
  );
}

function ProgramRow({ p, total, onEnd }: { p: MemoryProgram; total: number; onEnd: () => void }) {
  const danger = p.flags.some((f) => f.level === "danger");
  return (
    <div className={`proc${danger ? " danger" : ""}`}>
      <div className="proc-main">
        <div className="proc-name">
          {p.flags.length > 0 && <WarningMark size={14} />}
          <b title={p.path ?? p.name}>{p.title}</b>
          {p.pids.length > 1 && <span className="m">×{p.pids.length}</span>}
        </div>
        <div className="proc-sub m">
          <span className={`kind ${p.kind}`}>{KIND_LABEL[p.kind]}</span>
          <span>{p.name}</span>
          {p.publisher && <span>{p.publisher}</span>}
        </div>
        {p.flags.map((f) => (
          <div key={f.text} className="proc-flag">{f.text}</div>
        ))}
      </div>
      <div className="proc-num">
        <b>{size(p.memory)}</b>
        <span className="m">{p.cpu != null ? `${p.cpu < 1 ? "<1" : Math.round(p.cpu)}% CPU` : ""}</span>
        <div className="proc-meter">
          <div style={{ width: `${Math.min(100, (p.memory / total) * 100 * 3)}%` }} />
        </div>
      </div>
      <div className="proc-actions">
        {p.canEnd && (
          <ConfirmButton className="btn outline xs" confirm="Sure?" title="Closes it at once, unsaved work is lost" onConfirm={onEnd}>
            End
          </ConfirmButton>
        )}
        {p.path && (
          <button type="button" className="link-btn m" onClick={() => void api.processReveal(p.pids[0]).catch(console.warn)}>
            Show file
          </button>
        )}
      </div>
    </div>
  );
}

function SafetyCard({ programs, onChecked }: { programs: MemoryProgram[]; onChecked: () => void }) {
  const [check, setCheck] = useState<SecurityCheck | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const flagged = programs.filter((p) => p.flags.length > 0);
  const danger = flagged.some((p) => p.flags.some((f) => f.level === "danger")) || !!check?.findings.some((f) => f.level === "danger");

  const run = async () => {
    setBusy(true);
    setError(null);
    try {
      setCheck(await api.securityCheck());
      onChecked();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card bg={danger ? "var(--rose-tint)" : "var(--mint)"} padding="24px 26px" gap={10} label="Warning signs">
      <Eyebrow>Hidden miners and fakes</Eyebrow>
      <div className="b" style={{ fontSize: 22, fontWeight: 700, lineHeight: 1.2 }}>
        {flagged.length === 0
          ? "Nothing running looks like it is hiding."
          : `${flagged.length} program${flagged.length === 1 ? " is" : "s are"} worth a look, marked in the list.`}
      </div>
      <div style={{ fontSize: 13.5, lineHeight: 1.55 }}>
        fettle looks for names made to look like Windows, false Microsoft labels and unsigned files in app data. The admin
        check adds what hides from here: Defender exclusions and tasks that start with Windows' own rights.
      </div>
      {check && (
        <div role="status">
          {check.findings.length === 0 && (
            <div className="finding">No exclusions or system tasks stand out. {check.tasks} tasks read.</div>
          )}
          {check.findings.map((f) => (
            <div className="finding" key={f.title + f.detail}>
              <b style={f.level === "danger" ? { color: "var(--rose)" } : undefined}>{f.title}</b>
              <div>{f.detail}</div>
            </div>
          ))}
        </div>
      )}
      {error && <div className="note" role="status">{error}</div>}
      <div>
        <button type="button" className="btn" style={{ height: 42 }} disabled={busy} onClick={() => void run()}>
          {busy ? "Checking..." : check ? "Check again" : "Run admin check"}
        </button>
      </div>
      <div className="note">
        These are signs, not proof, and no replacement for antivirus. If something is flagged, show its file and scan it with
        Windows Security.
      </div>
    </Card>
  );
}

function StartupCard() {
  const [entries, setEntries] = useState<StartupEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.startupList().then(setEntries).catch(console.warn);
  }, []);

  if (!entries) return null;
  const set = (e: StartupEntry, enabled: boolean) => {
    setError(null);
    api
      .startupSet(e.name, e.source, enabled)
      .then(setEntries)
      .catch((err) => setError(String(err)));
  };
  const on = entries.filter((e) => e.enabled).length;

  return (
    <Card bg="var(--lavender)" padding="24px 26px" gap={8} label="Starts with Windows">
      <div className="card-head">
        <Eyebrow>Starts with Windows</Eyebrow>
        <span className="m" style={{ fontSize: 11 }}>{on} on</span>
      </div>
      <div style={{ fontSize: 13.5, lineHeight: 1.5 }}>Turning off what you do not need gives memory back at every sign-in.</div>
      {entries.map((e) => (
        <div className="tool-row" key={`${e.source}|${e.name}`}>
          <div style={{ minWidth: 0 }}>
            <div className="tool-title">{e.name}</div>
            <div className="m startup-path" title={e.command}>{e.command}</div>
          </div>
          {e.canChange ? (
            <Switch label={`Start ${e.name} with Windows`} checked={e.enabled} onChange={(v) => set(e, v)} />
          ) : (
            <span className="tag">{e.enabled ? "All users" : "Off"}</span>
          )}
        </div>
      ))}
      {error && <div className="note" role="status">{error}</div>}
      <div>
        <button type="button" className="link-btn" onClick={() => void api.startupSettings().catch(console.warn)}>
          Manage all users entries in Windows Settings
        </button>
      </div>
    </Card>
  );
}
