import { invoke } from "@tauri-apps/api/core";
import type { BatteryHistory, BatterySnapshot, ChargeLimit, ChargeLimitInfo, Config, DrivesReport, SystemInfo, Tab } from "./types";
import * as mock from "../data/mock";

/** False when the UI runs in a plain browser (vite dev), where mock data stands in. */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, fallback: () => T, args?: Record<string, unknown>): Promise<T> {
  if (!inTauri) return fallback();
  return invoke<T>(cmd, args);
}

export const api = {
  battery: () => call<BatterySnapshot>("battery_snapshot", () => mock.batterySnapshot),
  history: () => call<BatteryHistory>("battery_history", () => mock.batteryHistory),
  chargeLimitGet: () => call<ChargeLimitInfo>("charge_limit_get", () => mock.chargeLimit),
  chargeLimitSet: (limit: ChargeLimit) =>
    call<ChargeLimitInfo>("charge_limit_set", () => ({ ...mock.chargeLimit, limit }), { limit }),
  drives: () => call<DrivesReport>("drives_report", () => mock.drivesReport),
  system: () => call<SystemInfo>("system_info", () => mock.systemInfo),
  config: () => call<Config>("get_config", () => mock.config),
  setConfig: (config: Config) => call<void>("set_config", () => undefined, { config }),
  alertsPaused: () => call<boolean>("alerts_paused", () => false),
  setAlertsPaused: (paused: boolean) => call<void>("set_alerts_paused", () => undefined, { paused }),
  openMain: (tab?: Tab) => call<void>("open_main", () => undefined, { tab }),
  quit: () => call<void>("quit", () => undefined),
};
