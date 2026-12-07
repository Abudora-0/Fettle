import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { api } from "./lib/api";
import { usePoll } from "./lib/usePoll";
import type { Config, DrivesReport, SystemInfo } from "./lib/types";
import { batteryView, driveViews, type BatteryView, type DriveView } from "./data/model";
import * as mock from "./data/mock";

interface Data {
  battery: BatteryView | null;
  drives: DriveView[] | null;
  report: DrivesReport | null;
  system: SystemInfo | null;
  config: Config;
  updateConfig: (fn: (c: Config) => Config) => void;
}

const Ctx = createContext<Data | null>(null);

const BATTERY_MS = 30_000;
const DRIVES_MS = 30 * 60_000;

export function DataProvider({ children }: { children: ReactNode }) {
  const snapshot = usePoll(api.battery, BATTERY_MS, "battery-changed");
  const history = usePoll(api.history, null, "battery-changed");
  const report = usePoll(api.drives, DRIVES_MS);
  const system = usePoll(api.system, null);
  const [config, setConfig] = useState<Config>(mock.config);

  useEffect(() => {
    api.config().then(setConfig).catch(console.warn);
  }, []);

  const value = useMemo<Data>(() => {
    const { upper, lower } = config.alerts;
    return {
      battery: snapshot ? batteryView(snapshot, system, history, upper, lower) : null,
      drives: report ? driveViews(report) : null,
      report: report ?? null,
      system: system ?? null,
      config,
      updateConfig: (fn) => {
        setConfig((prev) => {
          const next = fn(prev);
          api.setConfig(next).catch(console.warn);
          return next;
        });
      },
    };
  }, [snapshot, history, report, system, config]);

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useData(): Data {
  const d = useContext(Ctx);
  if (!d) throw new Error("useData outside DataProvider");
  return d;
}
