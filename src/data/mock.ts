// Mock data matching the design reference. Used in the browser preview and for
// the parts the browser cannot reach.

import type {
  BackupReport,
  BackupStatus,
  BatteryHistory,
  BatterySnapshot,
  ChargeLimitInfo,
  CleanGroup,
  CleanItem,
  CleanResult,
  Config,
  DiskHealth,
  DrivesReport,
  ReadTestOutcome,
  LargeFile,
  ScanReport,
  SpaceSummary,
  SpaceTop,
  SpaceView,
  SystemInfo,
} from "../lib/types";
import { squarify } from "../lib/treemap";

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

const mockCheckedAt = Math.floor(Date.now() / 1000) - 240;
let mockReadTest: ReadTestOutcome | null = null;
let mockTestCancelled = false;

function health(h: Partial<DiskHealth>): DiskHealth {
  return {
    status: "healthy",
    reason: null,
    short: null,
    tag: null,
    temperatureC: null,
    powerOnHours: null,
    reallocated: null,
    pending: null,
    wearPct: null,
    smart: null,
    smartError: null,
    readTest: null,
    ...h,
  };
}

export function drivesReport(): DrivesReport {
  return {
    volumes: [
      { letter: "C", label: "", fileSystem: "NTFS", totalBytes: 476 * GiB, freeBytes: 64 * GiB, removable: false, diskNumber: 0 },
      { letter: "D", label: "Data", fileSystem: "NTFS", totalBytes: 931 * GiB, freeBytes: 320 * GiB, removable: false, diskNumber: 1 },
      { letter: "E", label: "Backup", fileSystem: "NTFS", totalBytes: 1843 * GiB, freeBytes: 717 * GiB, removable: true, diskNumber: 2 },
    ],
    disks: [
      {
        diskNumber: 0, name: "Samsung 980 NVMe", media: "SSD", bus: "NVMe", osHealth: "Healthy", sizeBytes: 512e9,
        reliability: { temperatureC: 41, temperatureMaxC: 58, wearPct: 4, powerOnHours: 6210, readErrorsUncorrected: 0, writeErrorsUncorrected: 0 },
        health: health({ temperatureC: 41, powerOnHours: 6210, wearPct: 4 }),
      },
      {
        diskNumber: 1, name: "Seagate Barracuda HDD", media: "HDD", bus: "SATA", osHealth: "Healthy", sizeBytes: 1e12,
        reliability: null,
        health: health({
          status: "warning",
          reason: "8 sectors are waiting to be moved to spare space. That often comes before a failure. Copy anything important to another drive this week.",
          short: "8 sectors are waiting to be moved. Copy important files off this drive soon.",
          tag: "has sectors waiting",
          temperatureC: 47,
          powerOnHours: 18420,
          reallocated: 24,
          pending: 8,
          smart: {
            checkedAt: mockCheckedAt,
            rows: [
              { id: "05", name: "Reallocated sectors", value: 96, worst: 96, limit: 36, raw: "24", flagged: true },
              { id: "09", name: "Power-on hours", value: 79, worst: 79, limit: 0, raw: "18,420", flagged: false },
              { id: "0C", name: "Power cycles", value: 98, worst: 98, limit: 20, raw: "2,211", flagged: false },
              { id: "BB", name: "Reported uncorrectable", value: 100, worst: 100, limit: 0, raw: "0", flagged: false },
              { id: "BE", name: "Airflow temperature", value: 53, worst: 48, limit: 45, raw: "47", flagged: false },
              { id: "C5", name: "Current pending sectors", value: 99, worst: 99, limit: 0, raw: "8", flagged: true },
              { id: "C6", name: "Offline uncorrectable", value: 100, worst: 100, limit: 0, raw: "0", flagged: false },
            ],
          },
        }),
      },
      {
        diskNumber: 2, name: "WD Elements USB", media: "HDD", bus: "USB", osHealth: "Unknown", sizeBytes: 2e12, reliability: null,
        health: health({ status: "nodata", smartError: "this drive does not pass SMART data through", readTest: mockReadTest }),
      },
    ],
    disksError: null,
  };
}

/** Preview only: pretends to read the drive for a few seconds. */
export async function readTest(diskNumber: number): Promise<ReadTestOutcome> {
  mockTestCancelled = false;
  await new Promise((r) => setTimeout(r, 2500));
  const outcome = { samples: mockTestCancelled ? 40 : 128, unreadable: 0, mbPerSec: 112.4, slowestMs: 61, cancelled: mockTestCancelled, finishedAt: Math.floor(Date.now() / 1000) };
  if (diskNumber === 2) mockReadTest = outcome;
  return outcome;
}

export function cancelReadTest() {
  mockTestCancelled = true;
}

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
  backup: {
    destination: "E:\\",
    folders: ["C:\\Users\\you\\Documents", "D:\\Code\\notes"],
    apps: true,
    browsers: true,
    wifi: true,
    weekly: true,
  },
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

const MB = 1024 ** 2;

function item(id: string, path: string, ageDays: number, bytes: number, kept: string | null = null, count = 1): CleanItem {
  return { id, path, ageDays, bytes, kept, count };
}

const mockGroups: CleanGroup[] = [
  {
    id: "node_modules",
    title: "node_modules",
    detail: "14 folders untouched for 30+ days · 1 active kept",
    bytes: 2.4 * GiB,
    checked: true,
    showItems: true,
    errors: [],
    items: [
      item("node_modules:0", "C:\\dev\\portfolio-site\\node_modules", 94, 612 * MB),
      item("node_modules:1", "C:\\dev\\forum-client\\node_modules", 71, 488 * MB),
      item("node_modules:2", "C:\\dev\\chatbot-ui\\node_modules", 52, 430 * MB),
      ...Array.from({ length: 11 }, (_, i) =>
        item(`node_modules:${i + 3}`, `C:\\dev\\experiment-${i + 1}\\node_modules`, 40 + i * 9, Math.round((2.4 * GiB - 1530 * MB) / 11)),
      ),
      item("node_modules:14", "C:\\dev\\notes-app\\node_modules", 3, 390 * MB, "Active, kept"),
    ],
  },
  {
    id: "renpy",
    title: "Ren'Py saves",
    detail: "%APPDATA%\\RenPy · 38 saves older than 30 days in 9 games · newest save of each game stays",
    bytes: 0.5 * GiB,
    checked: true,
    showItems: true,
    errors: [],
    items: [
      item("renpy:0", "C:\\Users\\you\\AppData\\Roaming\\RenPy\\SummerNights-1650000000", 44, 0.3 * GiB, null, 22),
      item("renpy:1", "C:\\Users\\you\\AppData\\Roaming\\RenPy\\Lighthouse-1690000000", 61, 0.2 * GiB, null, 16),
    ],
  },
  {
    id: "screenshots",
    title: "Old screenshots",
    detail: "Pictures\\Screenshots · 212 files older than 30 days",
    bytes: 0.3 * GiB,
    checked: true,
    showItems: false,
    errors: [],
    items: [item("screenshots:0", "C:\\Users\\you\\Pictures\\Screenshots", 31, 0.3 * GiB, null, 212)],
  },
  {
    id: "custom-0",
    title: "Downloads\\installers",
    detail: "Custom folder · 6 files older than 60 days · .exe .msi",
    bytes: 0.6 * GiB,
    checked: false,
    showItems: false,
    errors: [],
    items: [item("custom-0:0", "C:\\Users\\you\\Downloads\\installers", 63, 0.6 * GiB, null, 6)],
  },
];

let mockState: CleanGroup[] = mockGroups;
let mockScanAt = 0;

function reportOf(groups: CleanGroup[]): ScanReport {
  return {
    groups,
    foundBytes: groups.reduce((s, g) => s + g.bytes, 0),
    tookMs: 18_000,
    finishedAt: mockScanAt,
    cancelled: false,
  };
}

export function scanReport(): ScanReport {
  mockState = mockGroups;
  mockScanAt = Math.floor(Date.now() / 1000) - 7200;
  return reportOf(mockState);
}

/** Preview only: drops the cleaned items from the mock report. */
export function cleanResult(ids: string[]): CleanResult {
  const gone = new Set(ids);
  let cleanedBytes = 0;
  mockState = mockState.map((g) => {
    const items = g.items.filter((i) => {
      if (!gone.has(i.id) || i.kept) return true;
      cleanedBytes += i.bytes;
      return false;
    });
    return { ...g, items, bytes: items.filter((i) => !i.kept).reduce((s, i) => s + i.bytes, 0) };
  });
  return {
    cleanedBytes,
    cleanedCount: ids.length,
    recycled: true,
    failures: [],
    canUndo: true,
    freeBytes: 67 * GiB,
    drive: "C:",
    report: reportOf(mockState),
  };
}

const spaceTop: SpaceTop[] = [
  { name: "Games", bytes: 142 * GiB, category: "games" },
  { name: "AppData", bytes: 63 * GiB, category: "appdata" },
  { name: "Program Files", bytes: 52 * GiB, category: "apps" },
  { name: "Windows", bytes: 41 * GiB, category: "system" },
  { name: "Videos", bytes: 38 * GiB, category: "media" },
  { name: "Downloads", bytes: 22 * GiB, category: "downloads" },
  { name: "ProgramData", bytes: 18 * GiB, category: "apps" },
  { name: "Other", bytes: 12 * GiB, category: "other" },
];

export const spaceSummary: SpaceSummary = {
  letter: "C",
  scannedAt: Math.floor(Date.now() / 1000) - 600,
  secs: 8.4,
  files: 1_200_000,
  bytes: 388 * GiB,
  used: 412 * GiB,
  top: spaceTop,
  nodeModules: { count: 14, bytes: 2.4 * GiB },
};

const spaceNotes: Record<string, string> = { Games: "31 titles", AppData: "Chrome, Discord, Ren'Py" };

/** Preview only: one level of the design's map, laid out with the browser squarify. */
export function spaceView(width: number, height: number): SpaceView {
  const items = [
    ...spaceTop.map((t) => ({ ...t, kind: "folder" as const })),
    { name: "Hibernation, pagefile", bytes: 24 * GiB, category: "system" as const, kind: "files" as const },
  ].sort((a, b) => b.bytes - a.bytes);
  const rects = squarify(items.map((i) => i.bytes), { x: 0, y: 0, w: width, h: height });
  return {
    summary: spaceSummary,
    path: [],
    bytes: spaceSummary.bytes,
    files: spaceSummary.files,
    biggest: spaceTop.slice(0, 5),
    tiles: items.map((it, i) => ({
      name: it.name,
      bytes: it.bytes,
      kind: it.kind,
      category: it.category,
      depth: 1,
      rect: rects[i],
      open: null,
      note: spaceNotes[it.name] ?? null,
    })),
  };
}

export const largeFiles: LargeFile[] = [
  { path: ["Games", "Witcher 3", "content", "content0.bundle"], bytes: 6.2 * GiB, category: "games" },
  { path: ["hiberfil.sys"], bytes: 6.1 * GiB, category: "system" },
  { path: ["Users", "you", "Videos", "trip-2025.mp4"], bytes: 3.4 * GiB, category: "media" },
  { path: ["Users", "you", "Downloads", "ubuntu-24.04.iso"], bytes: 2.6 * GiB, category: "downloads" },
];

const ext = (name: string, id: string) => ({ name, id, version: "1.0" });

export const backupReport: BackupReport = {
  finishedAt: Math.round(Date.now() / 1000) - 6 * 86400,
  secs: 41,
  snapshot: "E:\\fettle backup\\LAPTOP\\snapshots\\2026-12-03 2100",
  apps: 142,
  winget: true,
  browsers: ["Brave, Default: 312 bookmarks, 9 extensions", "Edge, Default: 14 bookmarks, 1 extensions"],
  wifi: 20,
  filesCopied: 37,
  bytesCopied: 214_000_000,
  filesUnchanged: 4120,
  failures: [],
  cancelled: false,
};

export function backupStatus(cfg: Config): BackupStatus {
  return {
    last: backupReport,
    destination: cfg.backup.destination
      ? { path: cfg.backup.destination, ready: true, free: 412e9, onSystemDrive: cfg.backup.destination.startsWith("C") }
      : null,
    folders: cfg.backup.folders.map((path) => ({ path, exists: true })),
    apps: 142,
    winget: true,
    browsers: [
      {
        id: "brave",
        name: "Brave",
        canOpen: true,
        profiles: [
          {
            dir: "Default",
            name: "Person 1",
            bookmarks: 312,
            extensions: [ext("uBlock Origin", "a"), ext("Bitwarden", "b"), ext("Dark Reader", "c")],
          },
        ],
      },
      { id: "edge", name: "Edge", canOpen: true, profiles: [{ dir: "Default", name: "Profile 1", bookmarks: 14, extensions: [] }] },
    ],
    wifi: 20,
    busy: false,
  };
}
