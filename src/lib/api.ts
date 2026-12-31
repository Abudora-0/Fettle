import { invoke } from "@tauri-apps/api/core";
import type {
  UpdateInfo,
  HelperInstall,
  BackupReport,
  BackupStatus,
  BatteryHistory,
  BatterySnapshot,
  BigProgram,
  ChargeLimit,
  ChargeLimitInfo,
  ChargeLimitKnown,
  CleanResult,
  Config,
  DrivesReport,
  ReadTestOutcome,
  LargeFile,
  ScanReport,
  SpaceSummary,
  SpaceView,
  SystemInfo,
  MemoryReport,
  RecycleBin,
  SecurityCheck,
  StartupEntry,
  StartupSource,
  Tab,
  Tool,
  UndoResult,
} from "./types";
import * as mock from "../data/mock";

/** False when the UI runs in a plain browser (vite dev), where mock data stands in. */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function mockDelay<T>(value: T, ms: number): Promise<T> {
  return new Promise((resolve) => setTimeout(() => resolve(value), ms));
}

const mockHelper: { state: HelperInstall } = { state: "notInstalled" };

const mockUpdate = (status: UpdateInfo["status"]): UpdateInfo => ({ current: "0.4.0", portable: false, status });

async function call<T>(cmd: string, fallback: () => T | Promise<T>, args?: Record<string, unknown>): Promise<T> {
  if (!inTauri) return fallback();
  return invoke<T>(cmd, args);
}

export const api = {
  battery: () => call<BatterySnapshot>("battery_snapshot", () => mock.batterySnapshot),
  history: () => call<BatteryHistory>("battery_history", () => mock.batteryHistory),
  chargeLimitGet: () => call<ChargeLimitInfo>("charge_limit_get", () => mock.chargeLimit),
  /** Never asks for permission: a fresh reading when possible, else the last one. */
  chargeLimitKnown: () =>
    call<ChargeLimitKnown | null>("charge_limit_known", () => ({ info: mock.chargeLimit, readAt: Date.now() / 1000 - 7200 })),
  chargeLimitSet: (limit: ChargeLimit) =>
    call<ChargeLimitInfo>("charge_limit_set", () => ({ ...mock.chargeLimit, limit }), { limit }),
  drives: () => call<DrivesReport>("drives_report", () => mock.drivesReport()),
  drivesReadSmart: () => call<DrivesReport>("drives_read_smart", () => mockDelay(mock.drivesReport(), 700)),
  drivesReadTest: (diskNumber: number) =>
    call<ReadTestOutcome>("drives_read_test", () => mock.readTest(diskNumber), { diskNumber }),
  drivesReadTestCancel: () => call<void>("drives_read_test_cancel", () => mock.cancelReadTest()),
  system: () => call<SystemInfo>("system_info", () => mock.systemInfo),
  config: () => call<Config>("get_config", () => mock.config),
  setConfig: (config: Config) => call<void>("set_config", () => undefined, { config }),
  alertsPaused: () => call<boolean>("alerts_paused", () => false),
  setAlertsPaused: (paused: boolean) => call<void>("set_alerts_paused", () => undefined, { paused }),
  cleanerScan: () => call<ScanReport>("cleaner_scan", () => mockDelay(mock.scanReport(), 900)),
  cleanerCancel: () => call<void>("cleaner_cancel", () => undefined),
  cleanerLast: () => call<ScanReport | null>("cleaner_last", () => null),
  cleanerClean: (ids: string[]) => call<CleanResult>("cleaner_clean", () => mock.cleanResult(ids), { ids }),
  cleanerUndo: () => call<UndoResult>("cleaner_undo", () => ({ restored: 1, missing: 0 })),
  recycleBins: () => call<RecycleBin[]>("recycle_bins", () => mock.recycleBins),
  recycleBinEmpty: (letter: string) =>
    call<RecycleBin[]>("recycle_bin_empty", () => mock.recycleBins.filter((b) => b.letter !== letter), { letter }),
  toolRun: (tool: Tool) => call<void>("tool_run", () => undefined, { tool }),
  memory: () => call<MemoryReport>("memory_report", () => mock.memoryReport),
  processEnd: (name: string, pids: number[]) =>
    call<MemoryReport>(
      "process_end",
      () => ({ ...mock.memoryReport, programs: mock.memoryReport.programs.filter((p) => p.name !== name) }),
      { name, pids },
    ),
  memoryTrim: () => call<number>("memory_trim", () => mockDelay(640 * 1024 * 1024, 700)),
  processReveal: (pid: number) => call<void>("process_reveal", () => undefined, { pid }),
  securityCheck: () => call<SecurityCheck>("security_check", () => mockDelay(mock.securityCheck, 900)),
  startupList: () => call<StartupEntry[]>("startup_list", () => mock.startupEntries),
  startupSet: (name: string, source: StartupSource, enabled: boolean) =>
    call<StartupEntry[]>(
      "startup_set",
      () => mock.startupEntries.map((e) => (e.name === name && e.source === source ? { ...e, enabled } : e)),
      { name, source, enabled },
    ),
  startupSettings: () => call<void>("startup_settings", () => undefined),
  bigPrograms: () => call<BigProgram[]>("big_programs", () => mock.bigPrograms),
  openUninstall: () => call<void>("open_uninstall", () => undefined),
  pickFolder: () => call<string | null>("pick_folder", () => "C:\\Users\\you\\Downloads\\old-stuff"),
  spaceScan: (letter: string) => call<SpaceSummary | null>("space_scan", () => mockDelay(mock.spaceSummary, 1500), { letter }),
  spaceCancel: () => call<void>("space_cancel", () => undefined),
  spaceView: (letter: string, path: string[]) => call<SpaceView | null>("space_view", () => mock.spaceView(path), { letter, path }),
  spaceLargeFiles: (letter: string, minBytes: number) =>
    call<LargeFile[] | null>("space_large_files", () => mock.largeFiles, { letter, minBytes }),
  spaceSummary: (letter: string) => call<SpaceSummary | null>("space_summary", () => mock.spaceSummary, { letter }),
  spaceReveal: (letter: string, path: string[]) => call<void>("space_reveal", () => undefined, { letter, path }),
  updateInfo: () => call<UpdateInfo>("update_info", () => mockUpdate({ state: "idle" })),
  updateCheck: () => call<UpdateInfo>("update_check", () => mockDelay(mockUpdate({ state: "ready", version: "0.4.0" }), 900)),
  updateInstall: () => call<void>("update_install", () => undefined),
  helperStatus: () => call<HelperInstall>("helper_status", () => mockHelper.state),
  helperInstall: (install: boolean) =>
    call<HelperInstall>("helper_install", () => mockDelay((mockHelper.state = install ? "installed" : "notInstalled"), 1200), { install }),
  backupStatus: (cfg: Config) => call<BackupStatus>("backup_status", () => mockDelay(mock.backupStatus(cfg), 300)),
  backupRun: () =>
    call<BackupReport>("backup_run", () =>
      mockDelay({ ...mock.backupReport, finishedAt: Math.round(Date.now() / 1000), filesCopied: 3, bytesCopied: 1_200_000 }, 2000),
    ),
  backupCancel: () => call<void>("backup_cancel", () => undefined),
  backupOpenPasswords: (browser: string) => call<void>("backup_open_passwords", () => undefined, { browser }),
  backupReveal: () => call<void>("backup_reveal", () => undefined),
  openMain: (tab?: Tab) => call<void>("open_main", () => undefined, { tab }),
  quit: () => call<void>("quit", () => undefined),
};
