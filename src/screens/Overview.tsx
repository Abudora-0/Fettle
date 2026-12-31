import { useEffect, useState } from "react";
import type { HelperInstall, MemoryReport, Tab } from "../lib/types";
import { api } from "../lib/api";
import { ago, size } from "../lib/format";
import { readyBytes, useData } from "../state";
import { Card, ChargeMeter, DriveStatusMark, Eyebrow, GoLink, Pill } from "../components/ui";
import { Shield, WarningMark } from "../components/icons";
import { SpaceStrip } from "./Space";

export function Overview({ go }: { go: (t: Tab) => void }) {
  const { battery, drives, report, system, config, cleaner } = useData();
  const alertAt = config.alerts.enabled && config.alerts.notify_upper ? config.alerts.upper : null;
  const ready = readyBytes(cleaner.report);
  const byGroup = cleaner.report?.groups.filter((g) => g.checked && g.bytes > 0) ?? [];
  const warnings = drives?.filter((d) => d.status === "warning" || d.status === "failing").length ?? 0;
  const sys = report?.volumes.find((v) => v.letter === "C") ?? report?.volumes[0];
  const [memory, setMemory] = useState<MemoryReport | null>(null);
  useEffect(() => {
    api.memory().then(setMemory).catch(console.warn);
  }, []);
  const inUse = memory?.total ? Math.round((1 - memory.available / memory.total) * 100) : null;
  const flagged = memory?.programs.filter((p) => p.flags.some((f) => f.level === "danger")).length ?? 0;
  const topProgram = memory?.programs.find((p) => p.kind === "app");
  const [helper, setHelper] = useState<HelperInstall | null>(null);
  useEffect(() => {
    api.helperStatus().then(setHelper).catch(console.warn);
  }, []);
  const mb = system ? Math.max(1, Math.round(system.memoryBytes / 1024 ** 2)) : null;

  return (
    <>
      <Card bg="var(--mint)" padding="30px" gap={18} flex="1.2 1 420px" label="Battery health">
        <div className="card-head">
          <Eyebrow>Battery health</Eyebrow>
          <GoLink label="Open battery" color="var(--mint)" onClick={() => go("battery")} />
        </div>
        {battery?.present === false ? (
          <div className="big" style={{ fontSize: 64 }}>No battery</div>
        ) : (
          <div className="big" style={{ fontSize: 210 }}>
            {battery?.healthPct != null ? Math.round(battery.healthPct) : "--"}
            <span className="unit" style={{ fontSize: 76 }}>%</span>
          </div>
        )}
        {battery?.fullWh != null && battery.designedWh != null && (
          <div style={{ fontSize: 16, lineHeight: 1.45 }}>
            Holds {battery.fullWh.toFixed(1)} of the {battery.designedWh.toFixed(1)} Wh it was designed for.
          </div>
        )}
        <div className="pills">
          {alertAt != null && <Pill>Alert at {alertAt}%</Pill>}
          <Pill>{battery?.cycles != null ? `${battery.cycles} cycles` : "Cycles not reported"}</Pill>
        </div>
        {battery?.percent != null && (
          <div style={{ marginTop: "auto" }}>
            <div className="charge-now">
              <span className="b">{battery.percent}%</span>
              <span>{battery.charging ? "charging" : battery.holding ? "plugged in, not charging" : battery.onAc ? "plugged in" : "on battery"}</span>
            </div>
            <ChargeMeter percent={battery.percent} marker={alertAt ?? undefined} />
            <div className="meter-labels">
              <span style={{ left: 0 }}>0</span>
              {alertAt != null && alertAt < 95 && <span style={{ left: `${alertAt}%`, transform: "translateX(-50%)" }}>alert {alertAt}</span>}
              <span style={{ right: 0 }}>100</span>
            </div>
          </div>
        )}
      </Card>

      <div className="stack" style={{ flex: "1 1 380px" }}>
        <Card bg="var(--butter)" padding="24px 26px" gap={10} flex="1" label="Cleaner">
          <div className="card-head">
            <Eyebrow>Cleaner</Eyebrow>
            <GoLink small label="Open cleaner" color="var(--butter)" onClick={() => go("cleaner")} />
          </div>
          <div className="big mid">
            {ready != null ? size(ready) : "--"}
            <span className="tail">{ready != null ? "ready to clean" : "not scanned yet"}</span>
          </div>
          <div className="m" style={{ fontSize: 11.5, lineHeight: 1.8 }}>
            {byGroup.length > 0
              ? byGroup.map((g) => `${g.title} ${size(g.bytes)}`).join(" / ")
              : ready != null
                ? "Nothing waiting. Nice."
                : "Open the cleaner to look around. Nothing is deleted without you."}
          </div>
        </Card>

        <Card bg="var(--lime)" padding="24px 26px" gap={10} flex="1" label="Memory">
          <div className="card-head">
            <Eyebrow>Memory</Eyebrow>
            <GoLink small label="Open memory" color="var(--lime)" onClick={() => go("memory")} />
          </div>
          <div className="big mid">
            {inUse != null ? `${inUse}%` : "--"}
            <span className="tail">{memory ? `of ${size(memory.total)} in use` : "reading"}</span>
          </div>
          {flagged > 0 ? (
            <span className="status warn">
              <WarningMark />
              {flagged} program{flagged === 1 ? "" : "s"} to check
            </span>
          ) : (
            topProgram && (
              <div className="m" style={{ fontSize: 11.5 }}>
                {topProgram.title} uses the most, {size(topProgram.memory)}
              </div>
            )
          )}
        </Card>

        <Card bg="var(--sky)" padding="24px 26px" gap={10} flex="1" label="Drives">
          <div className="card-head">
            <Eyebrow>Drives</Eyebrow>
            <GoLink small label="Open drives" color="var(--sky)" onClick={() => go("drives")} />
          </div>
          <div className="big mid">{warnings ? `${warnings} warning${warnings > 1 ? "s" : ""}` : "All healthy"}</div>
          <div style={{ display: "flex", gap: 16, flexWrap: "wrap", fontSize: 14 }}>
            {drives?.map((d) => (
              <DriveStatusMark
                key={d.letter}
                status={d.status}
                text={`${d.letter} ${
                  d.status === "healthy" ? "healthy" : d.status === "nodata" ? "no data" : d.status === "failing" ? "failing" : "look at it"
                }`}
              />
            ))}
          </div>
        </Card>

        <Card bg="var(--pink)" padding="24px 26px" gap={10} flex="1" label="Space">
          <div className="card-head">
            <Eyebrow>Space on {sys ? `${sys.letter}:` : "C:"}</Eyebrow>
            <GoLink small label="Open space map" color="var(--pink)" onClick={() => go("space")} />
          </div>
          {sys && (
            <div className="big mid">
              {size(sys.freeBytes)}
              <span className="tail">free of {size(sys.totalBytes)}</span>
            </div>
          )}
          {sys?.low && (
            <div style={{ fontSize: 14 }}>
              <span className="status warn">
                <WarningMark />
                Almost full
              </span>
            </div>
          )}
          <SpaceStrip />
        </Card>
      </div>

      <div className="footer-strip">
        <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
          <span className="dot" />
          fettle is resting in the tray
        </span>
        {mb != null && <span className="m quiet">{mb} MB in use</span>}
        {cleaner.report && <span className="m quiet">cleaner scan {ago(cleaner.report.finishedAt)}</span>}
        {helper && (
          <span style={{ marginLeft: "auto", display: "inline-flex", alignItems: "center", gap: 8 }}>
            <Shield size={16} />
            {helper === "installed" ? "Helper installed" : helper === "outdated" ? "Helper needs an update" : "Helper off, asks only when needed"}
          </span>
        )}
      </div>
    </>
  );
}
