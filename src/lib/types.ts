// Shapes returned by the Rust commands. Keep in sync with src-tauri.

export interface BatterySnapshot {
  present: boolean;
  percent: number | null;
  onAc: boolean | null;
  charging: boolean | null;
  designedMwh: number | null;
  fullChargeMwh: number | null;
  remainingMwh: number | null;
  healthPct: number | null;
  wearPct: number | null;
  cycleCount: number | null;
  rateMw: number | null;
  voltageMv: number | null;
  manufacturer: string | null;
  deviceName: string | null;
}

export interface Reliability {
  temperatureC: number | null;
  temperatureMaxC: number | null;
  wearPct: number | null;
  powerOnHours: number | null;
  readErrorsUncorrected: number | null;
  writeErrorsUncorrected: number | null;
}

export interface PhysicalDisk {
  diskNumber: number;
  name: string;
  media: string;
  bus: string;
  osHealth: "Healthy" | "Warning" | "Unhealthy" | "Unknown";
  sizeBytes: number | null;
  reliability: Reliability | null;
  health: DiskHealth;
}

/** Verdict and numbers worked out in Rust from Windows, SMART and the read test. */
export interface DiskHealth {
  status: DriveStatus;
  /** One or two sentences for the drive screen. */
  reason: string | null;
  /** One sentence, as in the toast. */
  short: string | null;
  /** A few words after the drive letter, for the flyout. */
  tag: string | null;
  temperatureC: number | null;
  powerOnHours: number | null;
  reallocated: number | null;
  pending: number | null;
  wearPct: number | null;
  smart: { rows: SmartRow[]; checkedAt: number } | null;
  smartError: string | null;
  readTest: ReadTestOutcome | null;
}

export interface SmartRow {
  /** Two hex digits, "05". */
  id: string;
  name: string;
  value: number | null;
  worst: number | null;
  limit: number | null;
  raw: string;
  flagged: boolean;
}

export interface ReadTestOutcome {
  samples: number;
  unreadable: number;
  mbPerSec: number | null;
  slowestMs: number;
  cancelled: boolean;
  finishedAt: number;
}

export interface ReadTestProgress {
  diskNumber: number;
  done: number;
  total: number;
}

export interface Volume {
  letter: string;
  label: string;
  fileSystem: string;
  totalBytes: number;
  freeBytes: number;
  removable: boolean;
  diskNumber: number | null;
  /** Almost full. */
  low: boolean;
}

export interface DrivesReport {
  volumes: Volume[];
  disks: PhysicalDisk[];
  disksError: string | null;
}

export type ChargeLimitSupport =
  | { kind: "needsHelper"; vendor: string; method: string }
  | { kind: "notSupported"; reason: string };

export interface BatteryHistory {
  /** "YYYY-MM", oldest first, no gaps. */
  months: string[];
  /** Full charge capacity per month, % of the first design capacity seen. */
  pct: number[];
  wearPerMonth: number | null;
  designChange: { fromMwh: number; toMwh: number } | null;
  daysRecorded: number;
}

export type ChargeLimit =
  | { mode: "standard" | "express" | "primarilyAc" | "adaptive" }
  | { mode: "custom"; start: number; stop: number };

export interface ChargeLimitInfo {
  limit: ChargeLimit;
  modes: string[];
  startBounds: [number, number];
  stopBounds: [number, number];
  minGap: number;
}

/** The limit as fettle last saw it. */
export interface ChargeLimitKnown {
  info: ChargeLimitInfo;
  /** Unix seconds. */
  readAt: number;
}

export interface CleanItem {
  id: string;
  path: string;
  bytes: number;
  count: number;
  ageDays: number | null;
  /** Why the item stays. Kept items cannot be selected. */
  kept: string | null;
  /** A name to show instead of the path. */
  label: string | null;
}

export interface CleanGroup {
  id: string;
  title: string;
  detail: string;
  bytes: number;
  checked: boolean;
  showItems: boolean;
  /** Removed for good even with the Recycle Bin on. */
  permanent: boolean;
  items: CleanItem[];
  errors: string[];
}

export interface ScanReport {
  groups: CleanGroup[];
  foundBytes: number;
  tookMs: number;
  /** Unix seconds. */
  finishedAt: number;
  cancelled: boolean;
}

export interface CleanResult {
  cleanedBytes: number;
  cleanedCount: number;
  /** The part of cleanedBytes that is gone for good. */
  removedBytes: number;
  /** Cache files left because a program had them open. */
  inUse: number;
  failures: { path: string; reason: string }[];
  canUndo: boolean;
  freeBytes: number | null;
  drive: string | null;
  report: ScanReport;
}

export interface RecycleBin {
  letter: string;
  bytes: number;
  count: number;
}

export type Tool =
  | { name: "diskCleanup" | "shrinkWindows" | "hibernateOff" | "hibernateOn" | "systemFiles" | "repairImage" }
  | { name: "checkDrive" | "fixDrive" | "surfaceScan"; letter: string };

export interface Flag {
  level: "watch" | "danger";
  text: string;
}

export interface MemoryProgram {
  name: string;
  title: string;
  publisher: string | null;
  path: string | null;
  kind: "windows" | "app" | "unknown";
  memory: number;
  /** Percent of the whole CPU, null on the first reading. */
  cpu: number | null;
  pids: number[];
  flags: Flag[];
  canEnd: boolean;
}

export interface MemoryReport {
  total: number;
  available: number;
  /** Biggest first. */
  programs: MemoryProgram[];
}

export interface SecurityCheck {
  findings: { level: "watch" | "danger"; title: string; detail: string }[];
  exclusions: number;
  tasks: number;
}

export type StartupSource = "userRun" | "machineRun" | "machineRun32" | "userFolder" | "commonFolder";

export interface StartupEntry {
  name: string;
  command: string;
  source: StartupSource;
  enabled: boolean;
  canChange: boolean;
}

export interface BigProgram {
  name: string;
  publisher: string;
  bytes: number | null;
}

export interface UndoResult {
  restored: number;
  missing: number;
}

export interface SystemInfo {
  machine: { manufacturer: string; model: string };
  chargeLimit: ChargeLimitSupport;
  memoryBytes: number;
}

export interface CustomRuleConfig {
  path: string;
  older_than_days: number;
  globs: string[];
}

export interface Config {
  start_with_windows: boolean;
  keep_in_tray: boolean;
  update_checks: boolean;
  alerts: {
    enabled: boolean;
    upper: number;
    lower: number;
    notify_upper: boolean;
    notify_lower: boolean;
    notify_full: boolean;
  };
  cleaner: {
    recycle_bin: boolean;
    old_after_days: number;
    active_project_days: number;
    ask_per_project: boolean;
    project_roots: string[];
    custom_rules: CustomRuleConfig[];
  };
  drive_warnings: boolean;
  low_space_alerts: boolean;
  weekly_cleanup_reminder: boolean;
  backup: {
    destination: string | null;
    folders: string[];
    apps: boolean;
    browsers: boolean;
    wifi: boolean;
    weekly: boolean;
  };
}

export type Tab = "overview" | "battery" | "cleaner" | "memory" | "drives" | "space" | "backup" | "settings";

export type UpdateStatus =
  | { state: "idle" | "checking" | "upToDate" }
  | { state: "downloading" | "ready" | "available"; version: string }
  | { state: "failed"; message: string };

export interface UpdateInfo {
  current: string;
  portable: boolean;
  status: UpdateStatus;
}

export type HelperInstall = "notInstalled" | "installed" | "outdated";

export interface BackupReport {
  finishedAt: number;
  secs: number;
  snapshot: string;
  apps: number;
  winget: boolean;
  browsers: string[];
  wifi: number;
  filesCopied: number;
  bytesCopied: number;
  filesUnchanged: number;
  failures: string[];
  cancelled: boolean;
}

export interface BrowserProfile {
  dir: string;
  name: string;
  /** null for Firefox, whose bookmark backups are compressed. */
  bookmarks: number | null;
  extensions: { name: string; id: string; version: string }[];
}

export interface BrowserInfo {
  id: string;
  name: string;
  profiles: BrowserProfile[];
  canOpen: boolean;
}

export interface BackupStatus {
  last: BackupReport | null;
  destination: { path: string; ready: boolean; free: number | null; onSystemDrive: boolean } | null;
  folders: { path: string; exists: boolean }[];
  apps: number;
  winget: boolean;
  browsers: BrowserInfo[];
  wifi: number;
  busy: boolean;
}

export interface BackupProgress {
  step: "apps" | "browsers" | "wifi" | "folders";
  files: number;
  bytes: number;
}

export type DriveStatus = "healthy" | "warning" | "failing" | "nodata";

export type SpaceCategory =
  | "games"
  | "apps"
  | "system"
  | "appdata"
  | "user"
  | "media"
  | "downloads"
  | "dev"
  | "other"
  | "unreadable";

export interface SpaceTop {
  name: string;
  bytes: number;
  category: SpaceCategory;
}

export interface SpaceSummary {
  letter: string;
  /** Unix seconds. */
  scannedAt: number;
  secs: number;
  files: number;
  /** What the walk could see. */
  bytes: number;
  /** What Windows says is used. */
  used: number;
  top: SpaceTop[];
  nodeModules: { count: number; bytes: number };
}

export interface SpaceEntry {
  name: string;
  bytes: number;
  /** Files inside, null for a single file. */
  files: number | null;
  kind: "folder" | "file" | "files" | "more" | "unreadable";
  category: SpaceCategory;
  /** What a well known Windows folder or file is for. */
  hint: string | null;
  /** Growth since the scan before, null when there is none worth showing. */
  delta: number | null;
  /** Largest things inside, [name, bytes]. */
  inside: [string, number][];
}

export interface SpaceChange {
  path: string[];
  delta: number;
  folder: boolean;
}

export interface SpaceView {
  summary: SpaceSummary;
  path: string[];
  bytes: number;
  files: number;
  /** Largest first. */
  entries: SpaceEntry[];
  /** When the scan that changes are measured against was made. */
  since: number | null;
  grown: SpaceChange[];
}

export interface LargeFile {
  path: string[];
  bytes: number;
  category: SpaceCategory;
}

export interface SpaceProgress {
  letter: string;
  files: number;
  bytes: number;
}
