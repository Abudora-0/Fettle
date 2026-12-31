// Mock data matching the design reference. Used in the browser preview and for
// the parts the browser cannot reach.

import type {
  BackupReport,
  BackupStatus,
  BatteryHistory,
  BatterySnapshot,
  BigProgram,
  ChargeLimitInfo,
  CleanGroup,
  CleanItem,
  MemoryProgram,
  MemoryReport,
  RecycleBin,
  SecurityCheck,
  StartupEntry,
  CleanResult,
  Config,
  DiskHealth,
  DrivesReport,
  ReadTestOutcome,
  LargeFile,
  ScanReport,
  SpaceEntry,
  SpaceSummary,
  SpaceTop,
  SpaceView,
  SystemInfo,
} from "../lib/types";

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
      { letter: "C", label: "", fileSystem: "NTFS", totalBytes: 476 * GiB, freeBytes: 64 * GiB, removable: false, diskNumber: 0, low: false },
      { letter: "D", label: "Data", fileSystem: "NTFS", totalBytes: 931 * GiB, freeBytes: 320 * GiB, removable: false, diskNumber: 1, low: false },
      { letter: "E", label: "Backup", fileSystem: "NTFS", totalBytes: 1843 * GiB, freeBytes: 717 * GiB, removable: true, diskNumber: 2, low: false },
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
  low_space_alerts: true,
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
  limit: { mode: "custom", start: 50, stop: 85 },
  modes: ["adaptive", "standard", "express", "primarilyAc", "custom"],
  startBounds: [50, 100],
  stopBounds: [50, 100],
  minGap: 5,
};

const MB = 1024 ** 2;

function item(id: string, path: string, ageDays: number, bytes: number, kept: string | null = null, count = 1): CleanItem {
  return { id, path, ageDays, bytes, kept, count, label: null };
}

function cache(id: string, label: string, path: string, bytes: number, count: number): CleanItem {
  return { id, path, ageDays: null, bytes, kept: null, count, label };
}

function program(
  name: string,
  title: string,
  kind: MemoryProgram["kind"],
  mb: number,
  cpu: number,
  extra: Partial<MemoryProgram> = {},
): MemoryProgram {
  const path = kind === "unknown" ? null : `C:\\Program Files\\${title}\\${name}`;
  return { name, title, kind, memory: mb * MB, cpu, pids: [1000], path, publisher: null, flags: [], canEnd: kind !== "windows", ...extra };
}

export const memoryReport: MemoryReport = {
  total: 8 * GiB,
  available: 1.4 * GiB,
  programs: [
    program("chrome.exe", "Google Chrome", "app", 1810, 6, { publisher: "Google LLC", pids: [1, 2, 3, 4, 5, 6, 7, 8] }),
    program("Code.exe", "Visual Studio Code", "app", 920, 3, { publisher: "Microsoft Corporation", pids: [9, 10, 11] }),
    program("dlIhost.exe", "COM Surrogate", "app", 610, 74, {
      publisher: "Microsoft Corporation",
      path: "C:\\Users\\you\\AppData\\Roaming\\DLL\\dlIhost.exe",
      flags: [
        { level: "danger", text: "Its name is made to look like dllhost.exe, a part of Windows." },
        { level: "danger", text: "It says it is from Microsoft but is not signed." },
      ],
    }),
    program("MsMpEng.exe", "Microsoft Defender antivirus", "windows", 240, 1),
    program("Discord.exe", "Discord", "app", 310, 1, { publisher: "Discord Inc.", pids: [12, 13, 14] }),
    program("dwm.exe", "Desktop window manager", "windows", 130, 2),
    program("svchost.exe", "Windows services", "windows", 420, 1, { pids: Array.from({ length: 60 }, (_, i) => 20 + i), path: null }),
    program("explorer.exe", "File Explorer and taskbar", "windows", 115, 0),
    program("vendorsvc.exe", "vendorsvc", "unknown", 60, 0),
  ],
};

export const securityCheck: SecurityCheck = {
  findings: [
    {
      level: "danger",
      title: "Defender ignores a risky folder",
      detail: "Nothing in C:\\Users\\you\\AppData\\Roaming\\DLL is scanned. Remove it unless you added it.",
    },
  ],
  exclusions: 1,
  tasks: 180,
};

export const startupEntries: StartupEntry[] = [
  { name: "Discord", command: "C:\\Users\\you\\AppData\\Local\\Discord\\Update.exe", source: "userRun", enabled: true, canChange: true },
  { name: "Steam", command: "C:\\Program Files (x86)\\Steam\\steam.exe -silent", source: "userRun", enabled: false, canChange: true },
  { name: "SecurityHealth", command: "%windir%\\system32\\SecurityHealthSystray.exe", source: "machineRun", enabled: true, canChange: false },
];

export const bigPrograms: BigProgram[] = [
  { name: "Visual Studio Build Tools", publisher: "Microsoft Corporation", bytes: 6.2 * GiB },
  { name: "Android Studio", publisher: "Google LLC", bytes: 3.1 * GiB },
  { name: "Microsoft SQL Server", publisher: "Microsoft Corporation", bytes: 2.2 * GiB },
  { name: "Steam", publisher: "Valve", bytes: 0.9 * GiB },
];

export const recycleBins: RecycleBin[] = [
  { letter: "C", bytes: 1.4 * GiB, count: 86 },
  { letter: "D", bytes: 320 * MB, count: 4 },
];

const mockGroups: CleanGroup[] = [
  {
    id: "temp",
    title: "Temporary files",
    detail: "Scratch files programs left behind, a day old or more",
    bytes: 1.1 * GiB,
    checked: true,
    showItems: true,
    permanent: true,
    errors: [],
    items: [cache("temp:0", "Your temporary folder", "C:\\Users\\you\\AppData\\Local\\Temp", 1.1 * GiB, 4210)],
  },
  {
    id: "browsers",
    title: "Browser caches",
    detail: "Saved copies of web pages. Sign-ins, history and bookmarks stay",
    bytes: 1.7 * GiB,
    checked: true,
    showItems: true,
    permanent: true,
    errors: [],
    items: [
      cache("browsers:0", "Chrome cache", "C:\\Users\\you\\AppData\\Local\\Google\\Chrome", 1.2 * GiB, 9100),
      cache("browsers:1", "Edge cache", "C:\\Users\\you\\AppData\\Local\\Microsoft\\Edge", 0.5 * GiB, 3020),
    ],
  },
  {
    id: "dev",
    title: "Developer download caches",
    detail: "Packages your tools will download again when a project needs them",
    bytes: 2.2 * GiB,
    checked: false,
    showItems: true,
    permanent: true,
    errors: [],
    items: [
      cache("dev:0", "Cargo downloads", "C:\\Users\\you\\.cargo\\registry", 1.5 * GiB, 18000),
      cache("dev:1", "npm cache", "C:\\Users\\you\\AppData\\Local\\npm-cache", 0.7 * GiB, 5200),
    ],
  },
  {
    id: "node_modules",
    title: "node_modules",
    detail: "14 folders untouched for 30+ days · 1 active kept",
    bytes: 2.4 * GiB,
    checked: true,
    showItems: true,
    permanent: false,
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
    permanent: false,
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
    permanent: false,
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
    permanent: false,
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
    removedBytes: 0,
    inUse: 0,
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

type Node = [name: string, gib: number, category: SpaceTop["category"], hint?: string, children?: Node[], delta?: number];

const spaceTree: Node[] = [
  ["Users", 160, "user", "Every account's files and app data", [
    ["you", 159.6, "user", undefined, [
      ["AppData", 63, "appdata", "Settings, caches and data of your apps", [
        ["Local", 48, "appdata", "App data that stays on this PC, mostly caches"],
        ["Roaming", 15, "appdata", "App settings and data"],
      ], 6.2],
      ["Videos", 38, "media"],
      ["code", 24, "dev"],
      ["Downloads", 22, "downloads", "Everything you downloaded", undefined, 9.4],
      ["Documents", 12, "user"],
    ]],
    ["Public", 0.05, "user", "Files shared between accounts"],
  ], 15.6],
  ["Games", 142, "games", undefined, [["Witcher 3", 51, "games"], ["Baldur's Gate 3", 62, "games"], ["Celeste", 1.2, "games"]]],
  ["Program Files", 32, "apps", "Installed programs"],
  ["Windows", 41, "system", "Windows itself", [
    ["WinSxS", 18, "system", "Windows parts and update leftovers. Looks bigger than it is, never delete by hand"],
    ["System32", 7.5, "system", "The core of Windows"],
    ["SoftwareDistribution", 2.6, "system", "Downloaded Windows updates"],
  ]],
  ["Program Files (x86)", 7.7, "apps", "Installed programs, 32 bit"],
  ["pagefile.sys", 8.5, "system", "Extra memory for Windows. It manages the size itself"],
  ["ProgramData", 3.8, "apps", "Data that programs share between accounts"],
  ["hiberfil.sys", 3.2, "system", "Memory saved for hibernate and fast startup"],
  ["SQL2025", 2.2, "other"],
  ["$WinREAgent", 2, "other", "Left over from a Windows recovery update"],
  ["msys64", 1.4, "dev"],
  ["Recovery", 0.6, "other", "Windows recovery tools"],
  ["Drivers", 0.3, "other"],
];

/** Preview only: a small folder tree that can be opened like the real one. */
export function spaceView(path: string[]): SpaceView {
  let nodes = spaceTree;
  const at: string[] = [];
  for (const name of path) {
    const next = nodes.find((n) => n[0] === name);
    if (!next) break;
    at.push(name);
    nodes = next[4] ?? [["Smaller files", next[1], next[2]]];
  }
  const entries: SpaceEntry[] = nodes
    .map(([name, gib, category, hint, children, delta]) => ({
      name,
      bytes: gib * GiB,
      files: name.endsWith(".sys") ? null : Math.round(gib * 900),
      kind: name.endsWith(".sys") ? ("file" as const) : name === "Smaller files" ? ("files" as const) : ("folder" as const),
      category,
      hint: hint ?? null,
      delta: delta ? delta * GiB : null,
      inside: (children ?? []).slice(0, 3).map((c): [string, number] => [c[0], c[1] * GiB]),
    }))
    .sort((a, b) => b.bytes - a.bytes);
  return {
    summary: spaceSummary,
    path: at,
    bytes: entries.reduce((s, e) => s + e.bytes, 0),
    files: entries.reduce((s, e) => s + (e.files ?? 1), 0),
    entries,
    since: spaceSummary.scannedAt - 11 * 86400,
    grown: at.length
      ? []
      : [
          { path: ["Users", "you", "Downloads"], delta: 9.4 * GiB, folder: true },
          { path: ["Users", "you", "AppData", "Local", "Docker", "docker_data.vhdx"], delta: 6.2 * GiB, folder: false },
        ],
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
