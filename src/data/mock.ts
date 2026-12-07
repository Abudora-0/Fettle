// Mock data matching the design reference. Used in the browser preview and for
// modules whose backend is not built yet (cleaner, space map, SMART table).

import type { BatteryHistory, BatterySnapshot, ChargeLimitInfo, Config, DrivesReport, SystemInfo } from "../lib/types";

const GiB = 1024 ** 3;

export const batterySnapshot: BatterySnapshot = {
  present: true,
  percent: 64,
  onAc: true,
  charging: true,
  designedMwh: 56000,
  fullChargeMwh: 48720,
  remainingMwh: 31180,
  healthPct: 87,
  wearPct: 13,
  cycleCount: 412,
  rateMw: 38000,
  voltageMv: 12300,
  manufacturer: "Dell",
  deviceName: "Primary",
};

export const drivesReport: DrivesReport = {
  volumes: [
    { letter: "C", label: "", fileSystem: "NTFS", totalBytes: 476 * GiB, freeBytes: 64 * GiB, removable: false, diskNumber: 0 },
    { letter: "D", label: "Data", fileSystem: "NTFS", totalBytes: 931 * GiB, freeBytes: 320 * GiB, removable: false, diskNumber: 1 },
    { letter: "E", label: "Backup", fileSystem: "NTFS", totalBytes: 1843 * GiB, freeBytes: 717 * GiB, removable: true, diskNumber: 2 },
  ],
  disks: [
    {
      diskNumber: 0, name: "Samsung 980 NVMe", media: "SSD", bus: "NVMe", osHealth: "Healthy", sizeBytes: 512e9,
      reliability: { temperatureC: 41, temperatureMaxC: 58, wearPct: 4, powerOnHours: 6210, readErrorsUncorrected: 0, writeErrorsUncorrected: 0 },
    },
    {
      diskNumber: 1, name: "Seagate Barracuda HDD", media: "HDD", bus: "SATA", osHealth: "Healthy", sizeBytes: 1e12,
      reliability: { temperatureC: 47, temperatureMaxC: 53, wearPct: null, powerOnHours: 18420, readErrorsUncorrected: 0, writeErrorsUncorrected: 0 },
    },
    { diskNumber: 2, name: "WD Elements USB", media: "HDD", bus: "USB", osHealth: "Unknown", sizeBytes: 2e12, reliability: null },
  ],
  disksError: null,
};

export const systemInfo: SystemInfo = {
  machine: { manufacturer: "Dell Inc.", model: "Latitude 3500" },
  chargeLimit: { kind: "needsHelper", vendor: "Dell", method: "BIOS WMI" },
  memoryBytes: 11 * 1024 ** 2,
};

export const config: Config = {
  start_with_windows: true,
  keep_in_tray: true,
  update_checks: false,
  alerts: { enabled: true, upper: 80, lower: 20, notify_upper: true, notify_lower: true, notify_full: false },
  cleaner: {
    recycle_bin: true,
    old_after_days: 30,
    active_project_days: 30,
    ask_per_project: false,
    project_roots: ["C:\\dev"],
    custom_rules: [{ path: "C:\\Users\\deus\\Downloads\\installers", older_than_days: 60, globs: ["*.exe", "*.msi"] }],
  },
  drive_warnings: true,
  weekly_cleanup_reminder: false,
};

/** Monthly full charge capacity in % of design, oldest first. */
const capacityHistory = [94, 93.4, 92.7, 92.1, 91.2, 90.6, 90, 89.4, 88.9, 88.3, 87.8, 87.4, 87];

function lastMonths(count: number): string[] {
  const now = new Date();
  return Array.from({ length: count }, (_, i) => {
    const d = new Date(now.getFullYear(), now.getMonth() - (count - 1 - i), 1);
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
  });
}

export const batteryHistory: BatteryHistory = {
  months: lastMonths(capacityHistory.length),
  pct: capacityHistory,
  wearPerMonth: 0.6,
  designChange: null,
  daysRecorded: 365,
};

export const chargeLimit: ChargeLimitInfo = {
  limit: { mode: "custom", start: 50, stop: 80 },
  modes: ["adaptive", "standard", "express", "primarilyAc", "custom"],
  startBounds: [50, 100],
  stopBounds: [50, 100],
  minGap: 5,
};

export interface SmartRow {
  id: string;
  name: string;
  value: number;
  worst: number;
  limit: number;
  raw: string;
  flagged: boolean;
}

/** SMART table for the HDD in the design. Real values arrive through the helper in M4. */
export const smartByDisk: Record<number, { rows: SmartRow[]; reallocated: number; pending: number; checked: string }> = {
  1: {
    reallocated: 24,
    pending: 8,
    checked: "4 min ago",
    rows: [
      { id: "05", name: "Reallocated sectors", value: 96, worst: 96, limit: 36, raw: "24", flagged: true },
      { id: "09", name: "Power-on hours", value: 79, worst: 79, limit: 0, raw: "18420", flagged: false },
      { id: "0C", name: "Power cycles", value: 98, worst: 98, limit: 20, raw: "2,211", flagged: false },
      { id: "BB", name: "Reported uncorrectable", value: 100, worst: 100, limit: 0, raw: "0", flagged: false },
      { id: "BE", name: "Airflow temperature", value: 53, worst: 48, limit: 45, raw: "47", flagged: false },
      { id: "C5", name: "Current pending sectors", value: 99, worst: 99, limit: 0, raw: "8", flagged: true },
      { id: "C6", name: "Offline uncorrectable", value: 100, worst: 100, limit: 0, raw: "0", flagged: false },
    ],
  },
};

export interface CleanItem {
  path: string;
  ageDays: number;
  bytes: number;
  active?: boolean;
}

export interface CleanGroup {
  id: string;
  title: string;
  detail: string;
  bytes: number;
  checked: boolean;
  items: CleanItem[];
  more?: number;
}

export const cleaner = {
  lastScan: "last scan 2 hours ago · 18 s",
  foundBytes: 3.8 * GiB,
  groups: [
    {
      id: "node_modules",
      title: "node_modules",
      detail: "14 folders in 6 projects · untouched for 30+ days",
      bytes: 2.4 * GiB,
      checked: true,
      more: 10,
      items: [
        { path: "C:\\dev\\portfolio-site\\node_modules", ageDays: 94, bytes: 612 * 1024 ** 2 },
        { path: "C:\\dev\\forum-client\\node_modules", ageDays: 71, bytes: 488 * 1024 ** 2 },
        { path: "C:\\dev\\chatbot-ui\\node_modules", ageDays: 52, bytes: 430 * 1024 ** 2 },
        { path: "C:\\dev\\notes-app\\node_modules", ageDays: 3, bytes: 390 * 1024 ** 2, active: true },
      ],
    },
    {
      id: "renpy",
      title: "Ren'Py saves",
      detail: "%APPDATA%\\RenPy · 38 saves in 9 games · newest save of each game stays",
      bytes: 0.5 * GiB,
      checked: true,
      items: [],
    },
    {
      id: "screenshots",
      title: "Old screenshots",
      detail: "Pictures\\Screenshots · 212 files older than 30 days",
      bytes: 0.3 * GiB,
      checked: true,
      items: [],
    },
    {
      id: "custom-0",
      title: "Downloads\\installers",
      detail: "Custom folder · 6 files older than 60 days · .exe .msi",
      bytes: 0.6 * GiB,
      checked: false,
      items: [],
    },
  ] as CleanGroup[],
};

export interface SpaceNode {
  name: string;
  bytes: number;
  note?: string;
  color: string;
}

export const space = {
  scanNote: "1.2 M files read in 8.4 s",
  nodes: [
    { name: "Games", bytes: 142 * GiB, note: "31 titles", color: "var(--mint)" },
    { name: "AppData", bytes: 63 * GiB, note: "Chrome, Discord, Ren'Py", color: "var(--lavender)" },
    { name: "Program Files", bytes: 52 * GiB, color: "var(--sky)" },
    { name: "Windows", bytes: 41 * GiB, color: "var(--butter)" },
    { name: "Videos", bytes: 38 * GiB, color: "var(--white)" },
    { name: "Hibernation, pagefile", bytes: 24 * GiB, color: "var(--haze)" },
    { name: "Downloads", bytes: 22 * GiB, color: "var(--butter)" },
    { name: "ProgramData", bytes: 18 * GiB, color: "var(--lilac)" },
    { name: "Other", bytes: 12 * GiB, color: "var(--mist)" },
  ] as SpaceNode[],
  nodeModulesBytes: 2.4 * GiB,
  nodeModulesCount: 14,
};
