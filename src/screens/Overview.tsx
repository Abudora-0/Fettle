import type { Tab } from "../lib/types";
import { size } from "../lib/format";
import { readyBytes, useData } from "../state";
import { Card, ChargeMeter, DriveStatusMark, Eyebrow, GoLink, Pill } from "../components/ui";
import { Shield } from "../components/icons";
import { SpaceStrip } from "./Space";

export function Overview({ go }: { go: (t: Tab) => void }) {
  const { battery, drives, report, system, config, cleaner } = useData();
  const upper = config.alerts.upper;
  const ready = readyBytes(cleaner.report);
  const byGroup = cleaner.report?.groups.filter((g) => g.checked && g.bytes > 0) ?? [];
  const warnings = drives?.filter((d) => d.status === "warning" || d.status === "failing").length ?? 0;
  const sys = report?.volumes.find((v) => v.letter === "C") ?? report?.volumes[0];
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
        <div className="pills">
          {battery?.percent != null && (
            <Pill>
              {battery.charging ? "Charging" : battery.onAc ? "Plugged in" : "On battery"}, {battery.percent}%
            </Pill>
          )}
          <Pill>Alert at {upper}%</Pill>
          <Pill>{battery?.cycles != null ? `${battery.cycles} cycles` : "Cycles not reported"}</Pill>
        </div>
        {battery?.percent != null && (
          <div style={{ marginTop: "auto" }}>
            <ChargeMeter percent={battery.percent} marker={upper} />
            <div className="meter-labels">
              <span style={{ left: 0 }}>0</span>
              <span style={{ left: `${upper}%`, transform: "translateX(-50%)" }}>alert {upper}</span>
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
              ? byGroup.map((g) => `${g.title} ${(g.bytes / 1024 ** 3).toFixed(1)}`).join(" / ")
              : ready != null
                ? "Nothing waiting. Nice."
                : "Open the cleaner to look around. Nothing is deleted without you."}
          </div>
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
              <span className="tail">free of {Math.round(sys.totalBytes / 1024 ** 3)}</span>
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
        <span className="m quiet">last scan 2 hours ago</span>
        <span style={{ marginLeft: "auto", display: "inline-flex", alignItems: "center", gap: 8 }}>
          <Shield size={16} />
          Helper off, asks only when needed
        </span>
      </div>
    </>
  );
}
