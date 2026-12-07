import { useEffect, type CSSProperties } from "react";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { useData } from "../state";
import { api, inTauri } from "../lib/api";
import type { Config } from "../lib/types";
import { Card, Eyebrow, Setting, Stepper, SwitchSetting } from "../components/ui";
import { Logo, NoDataMark, Shield } from "../components/icons";

const AGE_STEPS = [7, 14, 30, 60, 90, 180];

export function Settings() {
  const { config, updateConfig, system } = useData();
  const set = (fn: (c: Config) => Config) => updateConfig(fn);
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
        <SwitchSetting
          title="Check for updates"
          desc="Off. fettle never goes online unless you turn this on."
          checked={config.update_checks}
          onChange={(v) => set((c) => ({ ...c, update_checks: v }))}
        />
      </Card>

      <Card bg="var(--lavender)" padding="26px 28px" flex="1 1 420px" label="Helper">
        <div className="card-head">
          <Eyebrow>Helper</Eyebrow>
          <span className="status">
            <NoDataMark />
            Not installed
          </span>
        </div>
        <div className="b" style={{ fontSize: 26, fontWeight: 700, lineHeight: 1.15 }}>
          A small second program, only for the jobs that need admin rights.
        </div>
        <div style={{ fontSize: 14.5, lineHeight: 1.55 }}>
          Charge limit, drive health on some disks, and the fast space scan. Windows asks once. Everything else works without it.
        </div>
        <div>
          <button type="button" className="btn" style={{ "--btn-fg": "var(--lavender)" } as CSSProperties}>
            <Shield color="var(--lavender)" />
            Install helper
          </button>
        </div>
      </Card>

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
          <span className="m" style={{ fontSize: 11.5 }}>version 0.1.0</span>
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
          Nothing leaves this PC. No account, no telemetry.
        </div>
      </Card>
    </>
  );
}
