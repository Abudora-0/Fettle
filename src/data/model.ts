// Turns raw command results into what the screens draw.

import type { BatterySnapshot, DriveStatus, DrivesReport, PhysicalDisk, SystemInfo, Volume } from "../lib/types";
import { diskSize } from "../lib/format";
import { capacityHistory, smartByDisk, wearPerMonth, type SmartRow } from "./mock";
import { inTauri } from "../lib/api";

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
  /** Minutes until the upper alert while charging, or the lower alert while discharging. */
  minutesToAlert: number | null;
  vendor: string;
  history: number[] | null;
  wearPerMonth: number | null;
}

export function batteryView(b: BatterySnapshot, sys: SystemInfo | undefined, upper: number, lower: number): BatteryView {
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
    minutesToAlert,
    vendor: maker,
    // Daily history starts in M2. Until then only the preview shows a curve.
    history: inTauri ? null : capacityHistory,
    wearPerMonth: inTauri ? null : wearPerMonth,
  };
}

export interface DriveView {
  letter: string;
  model: string;
  sizeLabel: string;
  usedBytes: number;
  totalBytes: number;
  removable: boolean;
  status: DriveStatus;
  /** One sentence explaining a warning, in plain words. */
  reason: string | null;
  temperatureC: number | null;
  powerOnHours: number | null;
  reallocated: number | null;
  pending: number | null;
  smart: { rows: SmartRow[]; checked: string } | null;
}

export interface HealthInput {
  osHealth: PhysicalDisk["osHealth"] | null;
  bus: string | null;
  temperatureC: number | null;
  wearPct: number | null;
  reallocated: number | null;
  pending: number | null;
  hasReliability: boolean;
}

/** Status rules from the brief. Never guesses: no data in, "nodata" out. */
export function driveStatus(h: HealthInput): { status: DriveStatus; reason: string | null } {
  if (h.osHealth === "Unhealthy") {
    return { status: "failing", reason: "Windows reports this drive as failing. Copy your files off it now." };
  }
  if (h.pending != null && h.pending > 0) {
    return {
      status: "warning",
      reason: `${h.pending} sector${h.pending === 1 ? " is" : "s are"} waiting to be moved to spare space. That often comes before a failure. Copy anything important to another drive this week.`,
    };
  }
  if (h.reallocated != null && h.reallocated > 0) {
    return { status: "warning", reason: `${h.reallocated} sectors were already moved to spare space. Keep a backup of this drive.` };
  }
  if (h.wearPct != null && h.wearPct > 90) {
    return { status: "warning", reason: `This SSD has used ${h.wearPct}% of its rated writes.` };
  }
  if (h.temperatureC != null && h.temperatureC > 60) {
    return { status: "warning", reason: `It is running hot at ${h.temperatureC} C. Check airflow around it.` };
  }
  if (h.osHealth === "Warning") {
    return { status: "warning", reason: "Windows flags this drive with a warning." };
  }
  const known = h.hasReliability || h.osHealth === "Healthy";
  if (!known || h.bus === "USB") {
    return { status: "nodata", reason: null };
  }
  return { status: "healthy", reason: null };
}

export function driveViews(report: DrivesReport): DriveView[] {
  return report.volumes.map((v: Volume) => {
    const disk = report.disks.find((d) => d.diskNumber === v.diskNumber) ?? null;
    const rel = disk?.reliability ?? null;
    const smart = !inTauri && disk ? smartByDisk[disk.diskNumber] ?? null : null;
    const { status, reason } = driveStatus({
      osHealth: disk?.osHealth ?? null,
      bus: disk?.bus ?? null,
      temperatureC: rel?.temperatureC ?? null,
      wearPct: rel?.wearPct ?? null,
      reallocated: smart?.reallocated ?? null,
      pending: smart?.pending ?? null,
      hasReliability: rel != null,
    });
    const kind = disk ? (disk.bus === "USB" ? "USB" : disk.bus === "NVMe" ? "" : disk.media) : "";
    const name = disk?.name || v.label || "Drive";
    return {
      letter: `${v.letter}:`,
      model: kind && !name.includes(kind) ? `${name} ${kind}` : name,
      sizeLabel: disk?.sizeBytes ? diskSize(disk.sizeBytes) : diskSize(v.totalBytes),
      usedBytes: v.totalBytes - v.freeBytes,
      totalBytes: v.totalBytes,
      removable: v.removable,
      status,
      reason,
      temperatureC: rel?.temperatureC ?? null,
      powerOnHours: rel?.powerOnHours ?? null,
      reallocated: smart?.reallocated ?? null,
      pending: smart?.pending ?? null,
      smart: smart ? { rows: smart.rows, checked: smart.checked } : null,
    };
  });
}
