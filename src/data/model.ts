// Turns raw command results into what the screens draw.

import type { BatteryHistory, BatterySnapshot, DiskHealth, DriveStatus, DrivesReport, ReadTestOutcome, SystemInfo, Volume } from "../lib/types";
import { diskSize } from "../lib/format";

export interface BatteryView {
  present: boolean;
  percent: number | null;
  charging: boolean;
  onAc: boolean;
  healthPct: number | null;
  wearPct: number | null;
  designedWh: number | null;
  fullWh: number | null;
  cycles: number | null;
  watts: number | null;
  /** Plugged in but resting, usually because the charge limit was reached. */
  holding: boolean;
  /** Minutes until the upper alert while charging, or the lower alert while discharging. */
  minutesToAlert: number | null;
  vendor: string;
  history: BatteryHistory | null;
}

export function batteryView(
  b: BatterySnapshot,
  sys: SystemInfo | undefined,
  history: BatteryHistory | undefined,
  upper: number,
  lower: number,
): BatteryView {
  const charging = b.charging === true;
  const watts = b.rateMw != null && b.rateMw !== 0 ? Math.abs(b.rateMw) / 1000 : null;

  let minutesToAlert: number | null = null;
  if (b.remainingMwh != null && b.fullChargeMwh != null && b.rateMw) {
    const target = (charging ? upper : lower) / 100 * b.fullChargeMwh;
    const delta = charging ? target - b.remainingMwh : b.remainingMwh - target;
    if (delta > 0) minutesToAlert = (delta / Math.abs(b.rateMw)) * 60;
  }

  const maker = sys?.machine.manufacturer.replace(/\s*(Inc\.?|Corporation|Ltd\.?)$/i, "") ?? "";
  return {
    present: b.present,
    percent: b.percent,
    charging,
    onAc: b.onAc === true,
    healthPct: b.healthPct,
    wearPct: b.wearPct,
    designedWh: b.designedMwh != null ? b.designedMwh / 1000 : null,
    fullWh: b.fullChargeMwh != null ? b.fullChargeMwh / 1000 : null,
    cycles: b.cycleCount,
    watts,
    holding: b.onAc === true && !charging && b.percent != null && b.percent < 100,
    minutesToAlert,
    vendor: maker,
    history: history ?? null,
  };
}

export interface DriveView {
  letter: string;
  diskNumber: number | null;
  model: string;
  sizeLabel: string;
  usedBytes: number;
  totalBytes: number;
  removable: boolean;
  /** "NTFS", "exFAT". */
  fileSystem: string;
  /** Almost full. */
  low: boolean;
  status: DriveStatus;
  /** One or two sentences explaining a warning, in plain words. */
  reason: string | null;
  /** A few words after the letter, "has sectors waiting". */
  tag: string | null;
  temperatureC: number | null;
  powerOnHours: number | null;
  reallocated: number | null;
  pending: number | null;
  wearPct: number | null;
  smart: DiskHealth["smart"];
  smartError: string | null;
  readTest: ReadTestOutcome | null;
}

export function driveViews(report: DrivesReport): DriveView[] {
  return report.volumes.map((v: Volume) => {
    const disk = report.disks.find((d) => d.diskNumber === v.diskNumber) ?? null;
    const h = disk?.health ?? null;
    const kind = disk ? (disk.bus === "USB" ? "USB" : disk.bus === "NVMe" ? "" : disk.media) : "";
    const name = disk?.name || v.label || "Drive";
    return {
      letter: `${v.letter}:`,
      diskNumber: disk?.diskNumber ?? null,
      model: kind && !name.includes(kind) ? `${name} ${kind}` : name,
      sizeLabel: disk?.sizeBytes ? diskSize(disk.sizeBytes) : diskSize(v.totalBytes),
      usedBytes: v.totalBytes - v.freeBytes,
      totalBytes: v.totalBytes,
      removable: v.removable,
      fileSystem: v.fileSystem,
      low: v.low,
      status: h?.status ?? "nodata",
      reason: h?.reason ?? null,
      tag: h?.tag ?? null,
      temperatureC: h?.temperatureC ?? null,
      powerOnHours: h?.powerOnHours ?? null,
      reallocated: h?.reallocated ?? null,
      pending: h?.pending ?? null,
      wearPct: h?.wearPct ?? null,
      smart: h?.smart ?? null,
      smartError: h?.smartError ?? null,
      readTest: h?.readTest ?? null,
    };
  });
}
