import { useEffect, useState, type CSSProperties } from "react";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { useData } from "../state";
import { api, inTauri } from "../lib/api";
import { listen } from "@tauri-apps/api/event";
import type { Config, HelperInstall, UpdateInfo, UpdateStatus } from "../lib/types";
import { Card, Eyebrow, Setting, Stepper, SwitchSetting } from "../components/ui";
import { HealthyMark, Logo, NoDataMark, Shield, WarningMark } from "../components/icons";

const AGE_STEPS = [7, 14, 30, 60, 90, 180];

export function Settings() {
  const { config, updateConfig, system } = useData();
  const set = (fn: (c: Config) => Config) => updateConfig(fn);
  const [version, setVersion] = useState("");
  useEffect(() => {
    api.updateInfo().then((i) => setVersion(i.current)).catch(console.warn);
  }, []);
  const mb = system ? Math.max(1, Math.round(system.memoryBytes / 1024 ** 2)) : 11;

  // The registry entry is the source of truth for autostart; mirror it into config.
  useEffect(() => {
    if (!inTauri) return;
    isEnabled()
      .then((on) => {
        if (on !== config.start_with_windows) updateConfig((c) => ({ ...c, start_with_windows: on }));
      })
      .catch(console.warn);
    // Only on mount.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const setAutostart = (on: boolean) => {
    set((c) => ({ ...c, start_with_windows: on }));
    if (inTauri) (on ? enable() : disable()).catch(console.warn);
  };

  const age = config.cleaner.old_after_days;
  const stepAge = (dir: 1 | -1) => {
    const i = AGE_STEPS.findIndex((d) => d >= age);
    const next = AGE_STEPS[Math.max(0, Math.min(AGE_STEPS.length - 1, (i < 0 ? AGE_STEPS.length - 1 : i) + dir))];
    set((c) => ({ ...c, cleaner: { ...c.cleaner, old_after_days: next } }));
  };

  const active = config.cleaner.active_project_days;
  const stepActive = (dir: 1 | -1) => {
    const i = AGE_STEPS.findIndex((d) => d >= active);
    const next = AGE_STEPS[Math.max(0, Math.min(AGE_STEPS.length - 1, (i < 0 ? AGE_STEPS.length - 1 : i) + dir))];
    set((c) => ({ ...c, cleaner: { ...c.cleaner, active_project_days: next } }));
  };

  const roots = config.cleaner.project_roots;
  const setRoots = (fn: (r: string[]) => string[]) =>
    set((c) => ({ ...c, cleaner: { ...c.cleaner, project_roots: fn(c.cleaner.project_roots) } }));
  const addRoot = async () => {
    const path = await api.pickFolder().catch(() => null);
    if (path && !roots.some((r) => r.toLowerCase() === path.toLowerCase())) setRoots((r) => [...r, path]);
  };

  return (
    <>
      <Card bg="var(--ground)" padding="26px 28px" gap={4} flex="1 1 420px" label="General">
        <Eyebrow>General</Eyebrow>
        <SwitchSetting
          title="Start with Windows"
          desc={`Runs quietly in the tray, about ${mb} MB.`}
          checked={config.start_with_windows}
          onChange={setAutostart}
        />
        <SwitchSetting
          title="Keep running in the tray when closed"
          desc="The window opens fresh each time to save memory."
          checked={config.keep_in_tray}
          onChange={(v) => set((c) => ({ ...c, keep_in_tray: v }))}
        />
        <UpdateSetting on={config.update_checks} onChange={(v) => set((c) => ({ ...c, update_checks: v }))} />
      </Card>

      <HelperCard />

      <Card bg="var(--ground)" padding="26px 28px" gap={4} flex="1 1 420px" label="Notifications">
        <Eyebrow>Notifications</Eyebrow>
        <SwitchSetting
          title="Charge alerts"
          desc={`At ${config.alerts.upper}% and below ${config.alerts.lower}%.`}
          checked={config.alerts.enabled}
          onChange={(v) => set((c) => ({ ...c, alerts: { ...c.alerts, enabled: v } }))}
        />
        <SwitchSetting
          title="Drive warnings"
          desc="When a health check changes."
          checked={config.drive_warnings}
          onChange={(v) => set((c) => ({ ...c, drive_warnings: v }))}
        />
        <SwitchSetting
          title="Low disk space"
          desc="Once, when a drive is almost full."
          checked={config.low_space_alerts}
          onChange={(v) => set((c) => ({ ...c, low_space_alerts: v }))}
        />
        <SwitchSetting
          title="Weekly cleanup reminder"
          desc="Sundays at 9:00 if more than 1 GB is waiting."
          checked={config.weekly_cleanup_reminder}
          onChange={(v) => set((c) => ({ ...c, weekly_cleanup_reminder: v }))}
        />
      </Card>

      <Card bg="var(--butter)" padding="26px 28px" gap={4} flex="1 1 420px" label="Cleaner defaults">
        <Eyebrow>Cleaner defaults</Eyebrow>
        <SwitchSetting
          title="Send to Recycle Bin"
          desc="Turn off only if you like living dangerously."
          checked={config.cleaner.recycle_bin}
          onChange={(v) => set((c) => ({ ...c, cleaner: { ...c.cleaner, recycle_bin: v } }))}
        />
        <Setting title="Old means older than" desc="For screenshots and custom folders.">
          <Stepper
            label="Old means older than"
            value={`${age} days`}
            onStep={stepAge}
            canDown={age > AGE_STEPS[0]}
            canUp={age < AGE_STEPS[AGE_STEPS.length - 1]}
            less="Fewer days"
            more="More days"
          />
        </Setting>
        <Setting title="Project folders" desc="Where fettle looks for node_modules.">
          <button type="button" className="btn outline xs" onClick={() => void addRoot()}>
            Add
          </button>
        </Setting>
        {roots.length > 0 && (
          <ul className="folder-list">
            {roots.map((r) => (
              <li key={r}>
                <span className="m">{r}</span>
                <button type="button" className="link-btn" aria-label={`Remove ${r}`} onClick={() => setRoots((x) => x.filter((y) => y !== r))}>
                  Remove
                </button>
              </li>
            ))}
          </ul>
        )}
        <Setting title="A project counts as active for" desc="Its node_modules stay while you work on it.">
          <Stepper
            label="A project counts as active for"
            value={`${active} days`}
            onStep={stepActive}
            canDown={active > AGE_STEPS[0]}
            canUp={active < AGE_STEPS[AGE_STEPS.length - 1]}
            less="Fewer days"
            more="More days"
          />
        </Setting>
        <SwitchSetting
          title="Ask before each project"
          desc="For node_modules, one by one."
          checked={config.cleaner.ask_per_project}
          onChange={(v) => set((c) => ({ ...c, cleaner: { ...c.cleaner, ask_per_project: v } }))}
        />
      </Card>

      <Card bg="var(--ground)" padding="26px 28px" flex="1 1 420px" label="About">
        <div className="card-head">
          <Eyebrow>About</Eyebrow>
          <span className="m" style={{ fontSize: 11.5 }}>{version && `version ${version}`}</span>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 14 }}>
          <Logo size={56} />
          <div>
            <div className="b" style={{ fontSize: 28, fontWeight: 800, letterSpacing: "-.02em" }}>fettle</div>
            <div style={{ fontSize: 14, lineHeight: 1.5 }}>Keep your machine in fine fettle.</div>
          </div>
        </div>
        <div className="m" style={{ fontSize: 11.5, lineHeight: 1.7 }}>
          Settings live in %APPDATA%\fettle\config.toml
          <br />
          No account, no telemetry. Only the update check goes online.
        </div>
      </Card>
    </>
  );
}

const HELPER_STATUS: Record<HelperInstall, string> = {
  notInstalled: "Not installed",
  installed: "Installed",
  outdated: "Needs an update",
};

function HelperCard() {
  const [state, setState] = useState<HelperInstall | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.helperStatus().then(setState).catch((e) => setError(String(e)));
  }, []);

  const change = async (install: boolean) => {
    setBusy(true);
    setError(null);
    try {
      setState(await api.helperInstall(install));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const installed = state === "installed" || state === "outdated";
  return (
    <Card bg="var(--lavender)" padding="26px 28px" flex="1 1 420px" label="Helper">
      <div className="card-head">
        <Eyebrow>Helper</Eyebrow>
        {state && (
          <span className="status">
            {state === "installed" ? <HealthyMark /> : state === "outdated" ? <WarningMark /> : <NoDataMark />}
            {HELPER_STATUS[state]}
          </span>
        )}
      </div>
      <div className="b" style={{ fontSize: 26, fontWeight: 700, lineHeight: 1.15 }}>
        A small second program, only for the jobs that need admin rights.
      </div>
      <div style={{ fontSize: 14.5, lineHeight: 1.55 }}>
        {installed
          ? "Drive health and the charge limit work without asking, and drives are checked in the background. It only does those jobs and closes after a minute."
          : "Drive health and the charge limit need it. Without installing, Windows asks each time. Install once and Windows asks one last time, then drives are also checked in the background."}
      </div>
      {state === "outdated" && (
        <div className="m" style={{ fontSize: 11.5, lineHeight: 1.5 }}>
          This copy came with an older fettle. Update it so both speak the same language.
        </div>
      )}
      <div style={{ display: "flex", flexWrap: "wrap", gap: 12, alignItems: "center" }}>
        {state !== "installed" && (
          <button
            type="button"
            className="btn"
            style={{ "--btn-fg": "var(--lavender)" } as CSSProperties}
            disabled={busy || state === null}
            onClick={() => void change(true)}
          >
            <Shield color="var(--lavender)" />
            {busy ? "Waiting for Windows..." : state === "outdated" ? "Update helper" : "Install helper"}
          </button>
        )}
        {installed && (
          <button type="button" className="link-btn" disabled={busy} onClick={() => void change(false)}>
            {busy && state === "installed" ? "Removing..." : "Remove helper"}
          </button>
        )}
      </div>
      <div className="m" style={{ fontSize: 11, lineHeight: 1.5 }}>
        {installed
          ? "Lives in Program Files with a start task for your account only. Remove it here at any time."
          : "Windows shows a prompt from fettle-helper. It copies itself to Program Files and adds a start task for your account only."}
      </div>
      {error && (
        <div className="m" role="status" style={{ fontSize: 11.5, color: "var(--rose)", fontWeight: 600 }}>
          {error}
        </div>
      )}
    </Card>
  );
}

function updateLine(status: UpdateStatus, on: boolean): string {
  switch (status.state) {
    case "checking":
      return "Looking for a new version...";
    case "upToDate":
      return "You have the newest version.";
    case "downloading":
      return `Downloading ${status.version}...`;
    case "ready":
      return `${status.version} is downloaded and ready to install.`;
    case "available":
      return `${status.version} is out.`;
    case "failed":
      return status.message;
    case "idle":
      return on ? "Checks once a day." : "Off. fettle never goes online unless you turn this on.";
  }
}

function UpdateSetting({ on, onChange }: { on: boolean; onChange: (v: boolean) => void }) {
  const [info, setInfo] = useState<UpdateInfo | null>(null);

  useEffect(() => {
    const load = () => api.updateInfo().then(setInfo).catch(console.warn);
    void load();
    if (!inTauri) return;
    const off = listen("update-changed", load);
    return () => void off.then((f) => f());
  }, []);

  const check = () => {
    setInfo((i) => (i ? { ...i, status: { state: "checking" } } : i));
    api.updateCheck().then(setInfo).catch(console.warn);
  };

  const status = info?.status ?? { state: "idle" as const };
  const busy = status.state === "checking" || status.state === "downloading";
  return (
    <>
      <SwitchSetting
        title="Automatic updates"
        desc="Downloads new versions from GitHub on its own. You choose when to install."
        checked={on}
        onChange={(v) => {
          onChange(v);
          if (v) check();
        }}
      />
      <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 12, paddingTop: 8 }}>
        <div className="m" role="status" style={{ fontSize: 11.5, lineHeight: 1.5, flex: "1 1 180px" }}>
          {info && `Version ${info.current}. `}
          {updateLine(status, on)}
        </div>
        {status.state === "ready" || status.state === "available" ? (
          <button type="button" className="btn sm" onClick={() => api.updateInstall().catch(console.warn)}>
            {status.state === "ready" ? "Install and restart" : "Get it"}
          </button>
        ) : (
          <button type="button" className="link-btn" disabled={busy} onClick={check}>
            Check now
          </button>
        )}
      </div>
    </>
  );
}
