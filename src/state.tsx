import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, inTauri } from "./lib/api";
import { usePoll } from "./lib/usePoll";
import type { Config, DrivesReport, ScanReport, SystemInfo } from "./lib/types";
import { batteryView, driveViews, type BatteryView, type DriveView } from "./data/model";
import * as mock from "./data/mock";

interface Data {
  battery: BatteryView | null;
  drives: DriveView[] | null;
  report: DrivesReport | null;
  system: SystemInfo | null;
  config: Config;
  updateConfig: (fn: (c: Config) => Config) => void;
  cleaner: CleanerState;
}

export interface CleanerState {
  report: ScanReport | null;
  /** What the running scan is looking at, null when idle. */
  phase: string | null;
  scan: () => Promise<void>;
  cancel: () => void;
  setReport: (r: ScanReport | null) => void;
}

/** Bytes the default selection would clean: the checked groups. */
export function readyBytes(report: ScanReport | null): number | null {
  return report ? report.groups.filter((g) => g.checked).reduce((s, g) => s + g.bytes, 0) : null;
}

const Ctx = createContext<Data | null>(null);

const BATTERY_MS = 30_000;
const DRIVES_MS = 30 * 60_000;

export function DataProvider({ children }: { children: ReactNode }) {
  const snapshot = usePoll(api.battery, BATTERY_MS, "battery-changed");
  const history = usePoll(api.history, null, "battery-changed");
  // Rust emits drives-changed after a SMART read, a read test and each background check.
  const report = usePoll(api.drives, DRIVES_MS, "drives-changed");
  const system = usePoll(api.system, null);
  const [config, setConfig] = useState<Config>(mock.config);

  useEffect(() => {
    api.config().then(setConfig).catch(console.warn);
  }, []);

  const [cleanReport, setCleanReport] = useState<ScanReport | null>(null);
  const [phase, setPhase] = useState<string | null>(null);

  useEffect(() => {
    const refresh = () => api.cleanerLast().then(setCleanReport).catch(console.warn);
    refresh();
    if (!inTauri) return;
    const offs = [listen("cleaner-changed", refresh), listen<string>("cleaner-progress", (e) => setPhase(e.payload))];
    return () => offs.forEach((p) => p.then((off) => off()));
  }, []);

  const scan = useCallback(async () => {
    setPhase("starting");
    try {
      setCleanReport(await api.cleanerScan());
    } catch (e) {
      console.warn(e);
    } finally {
      setPhase(null);
    }
  }, []);

  const value = useMemo<Data>(() => {
    const { upper, lower } = config.alerts;
    return {
      battery: snapshot ? batteryView(snapshot, system, history, upper, lower) : null,
      drives: report ? driveViews(report) : null,
      report: report ?? null,
      system: system ?? null,
      config,
      cleaner: { report: cleanReport, phase, scan, cancel: () => void api.cleanerCancel(), setReport: setCleanReport },
      updateConfig: (fn) => {
        setConfig((prev) => {
          const next = fn(prev);
          api.setConfig(next).catch(console.warn);
          return next;
        });
      },
    };
  }, [snapshot, history, report, system, config, cleanReport, phase, scan]);

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useData(): Data {
  const d = useContext(Ctx);
  if (!d) throw new Error("useData outside DataProvider");
  return d;
}
