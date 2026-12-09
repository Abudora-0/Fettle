import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useData } from "../state";
import { api, inTauri } from "../lib/api";
import { size, thousands } from "../lib/format";
import type { BackupProgress, BackupReport, BackupStatus, Config } from "../lib/types";
import { Card, Eyebrow, Setting, Switch } from "../components/ui";
import { Plus, Shield } from "../components/icons";

type Backup = Config["backup"];

function since(unixSecs: number): { big: string; unit: string } {
  const h = (Date.now() / 1000 - unixSecs) / 3600;
  if (h < 1) return { big: "Just", unit: "now" };
  if (h < 48) return { big: String(Math.round(h)), unit: Math.round(h) === 1 ? "hour ago" : "hours ago" };
  const d = Math.round(h / 24);
  return { big: String(d), unit: "days ago" };
}

const STEPS: Record<BackupProgress["step"], string> = {
  apps: "Listing apps and asking winget for a reinstall file...",
  browsers: "Copying bookmarks...",
  wifi: "Saving Wi-Fi names...",
  folders: "Copying folders",
};

export function Backup() {
  const { config, updateConfig } = useData();
  const b = config.backup;
  const [status, setStatus] = useState<BackupStatus | null>(null);
  const [progress, setProgress] = useState<BackupProgress | null>(null);
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<{ report?: BackupReport; error?: string } | null>(null);

  const set = useCallback((fn: (b: Backup) => Backup) => updateConfig((c) => ({ ...c, backup: fn(c.backup) })), [updateConfig]);

  // Folder and destination checks depend on the settings, so reload when they change.
  const key = JSON.stringify([b.destination, b.folders]);
  useEffect(() => {
    let live = true;
    api
      .backupStatus(config)
      .then((s) => live && setStatus(s))
      .catch(console.warn);
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  useEffect(() => {
    if (!inTauri) return;
    const off = listen<BackupProgress>("backup-progress", (e) => setProgress(e.payload));
    return () => void off.then((f) => f());
  }, []);

  const run = async () => {
    setRunning(true);
    setResult(null);
    setProgress({ step: "apps", files: 0, bytes: 0 });
    try {
      const report = await api.backupRun();
      setResult({ report });
      setStatus((s) => (s ? { ...s, last: report } : s));
    } catch (e) {
      setResult({ error: String(e) });
    } finally {
      setRunning(false);
      setProgress(null);
    }
  };

  const choose = async (apply: (path: string) => void) => {
    const path = await api.pickFolder();
    if (path) apply(path);
  };

  const dest = status?.destination;
  const last = status?.last;
  const ago = last ? since(last.finishedAt) : null;
  const nothing = !b.apps && !b.browsers && !b.wifi && b.folders.length === 0;

  return (
    <>
      <div className="col" style={{ flex: "1.5 1 560px" }}>
        <Card bg="var(--ground)" padding="28px" gap={4} label="What gets saved">
          <Eyebrow>What gets saved</Eyebrow>
          <div className="b" style={{ fontSize: 24, fontWeight: 700, lineHeight: 1.2, margin: "8px 0 6px" }}>
            The things you only miss after a drive dies.
          </div>
          <Setting
            title="Installed apps"
            desc={
              status
                ? `${thousands(status.apps)} programs as a spreadsheet${status.winget ? ", plus a winget file that reinstalls most of them in one go." : ". winget is not on this PC, so there is no reinstall file."}`
                : "Reading the list..."
            }
          >
            <Switch label="Installed apps" checked={b.apps} onChange={(v) => set((x) => ({ ...x, apps: v }))} />
          </Setting>
          <Setting title="Browser bookmarks and extensions" desc={browserLine(status)}>
            <Switch label="Browser bookmarks and extensions" checked={b.browsers} onChange={(v) => set((x) => ({ ...x, browsers: v }))} />
          </Setting>
          <Setting
            title="Wi-Fi network names"
            desc={status ? `${status.wifi} saved networks. Names only, no passwords.` : "Reading the list..."}
          >
            <Switch label="Wi-Fi network names" checked={b.wifi} onChange={(v) => set((x) => ({ ...x, wifi: v }))} />
          </Setting>

          <div className="setting-title" style={{ marginTop: 18 }}>
            Folders to copy
          </div>
          <div className="setting-desc" style={{ marginBottom: 8 }}>
            New and changed files are copied each time. Files you delete here stay in the backup.
          </div>
          {b.folders.map((f) => {
            const missing = status?.folders.find((x) => x.path === f)?.exists === false;
            return (
              <div className="backup-folder" key={f}>
                <span className="m ellipsis" title={f}>
                  {f}
                </span>
                {missing && <span className="tag">not found</span>}
                <button type="button" className="link-btn" onClick={() => set((x) => ({ ...x, folders: x.folders.filter((p) => p !== f) }))}>
                  Remove
                </button>
              </div>
            );
          })}
          <div style={{ marginTop: 10 }}>
            <button
              type="button"
              className="btn outline"
              style={{ height: 46 }}
              onClick={() => void choose((p) => set((x) => (x.folders.includes(p) ? x : { ...x, folders: [...x.folders, p] })))}
            >
              <Plus />
              Add a folder
            </button>
          </div>
        </Card>

        <PasswordsCard status={status} />
      </div>

      <div className="col" style={{ flex: "1 1 340px" }}>
        <Card bg="var(--ink)" padding="28px" gap={12} className="on-ink" label="Last backup">
          <Eyebrow style={{ color: "var(--peach)" }}>Last backup</Eyebrow>
          <div className="big" style={{ fontSize: 88, lineHeight: 0.9, letterSpacing: "-.03em", color: "var(--peach)" }}>
            {ago ? ago.big : "Never"}
            {ago && (
              <span className="unit" style={{ fontSize: 30, marginLeft: 8 }}>
                {ago.unit}
              </span>
            )}
          </div>
          {last && (
            <div className="m" style={{ fontSize: 12, color: "var(--ground)", lineHeight: 1.6 }}>
              {reportLine(last)}
            </div>
          )}

          <div className="dest-box">
            <div className="m" style={{ fontSize: 11, color: "var(--lavender)" }}>
              BACKUP GOES TO
            </div>
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <div className="b ellipsis" style={{ fontSize: 18, fontWeight: 700, flex: 1 }} title={b.destination ?? undefined}>
                {b.destination ?? "Not chosen yet"}
              </div>
              <button type="button" className="link-btn" onClick={() => void choose((p) => set((x) => ({ ...x, destination: p })))}>
                {b.destination ? "Change" : "Choose"}
              </button>
            </div>
            {dest && (
              <div className="m" style={{ fontSize: 11.5, lineHeight: 1.5, color: dest.ready && !dest.onSystemDrive ? "var(--ground)" : "var(--pink)" }}>
                {!dest.ready
                  ? "Not there right now. Plug in the drive, or the weekly backup waits until it is back."
                  : dest.onSystemDrive
                    ? "This is on the Windows drive. If that drive dies, the backup goes with it. A USB stick or another drive is safer."
                    : dest.free != null
                      ? `${size(dest.free)} free`
                      : ""}
              </div>
            )}
          </div>

          <button
            type="button"
            className="btn light block"
            style={{ height: 58, fontSize: 18 }}
            disabled={!running && (!dest?.ready || nothing)}
            onClick={() => (running ? void api.backupCancel() : void run())}
          >
            <Shield />
            {running ? "Stop" : "Back up now"}
          </button>

          <div aria-live="polite" role="status" style={{ fontSize: 13.5, lineHeight: 1.5, color: result?.error ? "var(--pink)" : "var(--ground)" }}>
            {running && progress && (
              <span>
                {STEPS[progress.step]}
                {progress.step === "folders" && `: ${thousands(progress.files)} files checked, ${size(progress.bytes)} copied`}
              </span>
            )}
            {result?.error}
            {result?.report && (
              <>
                {result.report.cancelled ? "Stopped. What was copied so far is kept." : "Backup done."}{" "}
                <button type="button" className="link-btn" onClick={() => void api.backupReveal()}>
                  Open the backup folder
                </button>
                {result.report.failures.slice(0, 3).map((f) => (
                  <div key={f} className="m" style={{ fontSize: 11, marginTop: 4, overflowWrap: "anywhere" }}>
                    {f}
                  </div>
                ))}
                {result.report.failures.length > 3 && (
                  <div className="m" style={{ fontSize: 11, marginTop: 4 }}>
                    and {result.report.failures.length - 3} more
                  </div>
                )}
              </>
            )}
          </div>

          <div className="setting" style={{ color: "var(--ground)", paddingBottom: 0 }}>
            <span style={{ fontSize: 15, fontWeight: 600 }}>Every week</span>
            <Switch label="Back up every week" checked={b.weekly} onChange={(v) => set((x) => ({ ...x, weekly: v }))} />
          </div>
          <div className="m" style={{ fontSize: 11.5, color: "var(--lavender)", lineHeight: 1.5 }}>
            {b.weekly
              ? "Runs quietly once a week while fettle is in the tray. A USB drive gets its backup when you plug it in."
              : "Off. Back up by hand when you like."}
          </div>
        </Card>
      </div>
    </>
  );
}

function browserLine(status: BackupStatus | null): string {
  if (!status) return "Looking for browsers...";
  if (status.browsers.length === 0) return "No Chrome, Edge, Brave, Vivaldi, Opera or Firefox profiles found.";
  const parts = status.browsers.map((br) => {
    const marks = br.profiles.reduce((n, p) => n + (p.bookmarks ?? 0), 0);
    const exts = br.profiles.reduce((n, p) => n + p.extensions.length, 0);
    const profiles = br.profiles.length > 1 ? `${br.profiles.length} profiles, ` : "";
    return br.id === "firefox" ? `${br.name} (${profiles}bookmark backup)` : `${br.name} (${profiles}${marks} bookmarks, ${exts} extensions)`;
  });
  return `${parts.join(", ")}. Saved as a file any browser can import.`;
}

function reportLine(r: BackupReport): string {
  const parts: string[] = [];
  if (r.apps) parts.push(`${r.apps} apps${r.winget ? " + winget file" : ""}`);
  if (r.browsers.length) parts.push(`${r.browsers.length} browser profile${r.browsers.length > 1 ? "s" : ""}`);
  if (r.wifi) parts.push(`${r.wifi} Wi-Fi names`);
  if (r.filesCopied || r.filesUnchanged) parts.push(`${thousands(r.filesCopied)} files copied (${size(r.bytesCopied)}), ${thousands(r.filesUnchanged)} unchanged`);
  if (r.failures.length) parts.push(`${r.failures.length} problems`);
  if (r.cancelled) parts.push("stopped early");
  return parts.join(" · ");
}

function PasswordsCard({ status }: { status: BackupStatus | null }) {
  const [error, setError] = useState<string | null>(null);
  const browsers = status?.browsers.filter((b) => b.canOpen) ?? [];
  return (
    <Card bg="var(--pink)" padding="26px 28px" gap={10} label="Passwords">
      <Eyebrow>Passwords</Eyebrow>
      <div style={{ fontSize: 14.5, lineHeight: 1.55 }}>
        fettle never reads your saved passwords. Your browser can export them itself: open its password page, choose{" "}
        <b>Export passwords</b>, and save the file on the backup drive.
      </div>
      <div className="m" style={{ fontSize: 11.5, lineHeight: 1.5, color: "var(--rose)", fontWeight: 600 }}>
        That file is plain text. Anyone who opens it can read every password, so keep it only on a drive you trust and delete old copies.
        If your browser syncs to an account, that sync is already a backup.
      </div>
      {browsers.length > 0 && (
        <div style={{ display: "flex", flexWrap: "wrap", gap: 10, marginTop: 4 }}>
          {browsers.map((b) => (
            <button
              key={b.id}
              type="button"
              className="btn outline"
              style={{ height: 42 }}
              onClick={() => api.backupOpenPasswords(b.id).catch((e) => setError(String(e)))}
            >
              Open {b.name} passwords
            </button>
          ))}
        </div>
      )}
      {error && (
        <div className="m" role="status" style={{ fontSize: 11.5, color: "var(--rose)" }}>
          {error}
        </div>
      )}
    </Card>
  );
}
