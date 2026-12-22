import { useEffect, useState, type CSSProperties } from "react";
import { api } from "../lib/api";
import { minutes, size } from "../lib/format";
import { readyBytes, useData } from "../state";
import { ChargeMeter, Eyebrow, Switch } from "../components/ui";
import { Gear, Logo } from "../components/icons";
import { SpaceStrip } from "./Space";

export function Flyout() {
  const { battery: b, drives, report, config, cleaner } = useData();
  const [paused, setPaused] = useState(false);
  const upper = config.alerts.upper;
  const alertOn = config.alerts.enabled && config.alerts.notify_upper;

  useEffect(() => {
    api.alertsPaused().then(setPaused).catch(console.warn);
  }, []);

  const togglePause = (v: boolean) => {
    setPaused(v);
    api.setAlertsPaused(v).catch(console.warn);
  };

  const ready = readyBytes(cleaner.report);
  const warned = drives?.filter((d) => d.status === "warning" || d.status === "failing") ?? [];
  const vol = report?.volumes.find((v) => v.letter === "C") ?? report?.volumes[0];

  return (
    <div className="flyout">
      <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
          <Logo size={32} />
          <span className="b" style={{ fontSize: 24, fontWeight: 800, letterSpacing: "-.02em" }}>fettle</span>
        </div>
        <button type="button" className="btn xs" onClick={() => api.openMain()}>
          Open
        </button>
      </div>

      <section className="fly-card" style={{ background: "var(--mint)", borderRadius: 30, padding: 20 }} aria-label="Battery">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-end" }}>
          <div className="big" style={{ fontSize: 92 }}>
            {b?.percent ?? "--"}
            <span className="unit" style={{ fontSize: 34 }}>%</span>
          </div>
          <div style={{ textAlign: "right", fontSize: 13.5, fontWeight: 600, lineHeight: 1.4 }}>
            {b?.charging ? "Charging" : b?.onAc ? "Plugged in" : "On battery"}
            <br />
            {b?.holding && <span className="m" style={{ fontSize: 11, fontWeight: 400 }}>not charging</span>}
            {b?.minutesToAlert != null && (
              <span className="m" style={{ fontSize: 11, fontWeight: 400 }}>
                {minutes(b.minutesToAlert)} to {b.charging ? upper : config.alerts.lower}%
              </span>
            )}
          </div>
        </div>
        <ChargeMeter percent={b?.percent ?? 0} marker={alertOn ? upper : undefined} height={12} />
        <div className="m" style={{ fontSize: 11, display: "flex", justifyContent: "space-between" }}>
          <span>Health {b?.healthPct != null ? `${Math.round(b.healthPct)}%` : "not reported"}</span>
          {alertOn && <span>alert at {upper}</span>}
        </div>
      </section>

      <div style={{ display: "grid", gridTemplateColumns: "repeat(2, minmax(0, 1fr))", gap: 12 }}>
        <div className="fly-tile" style={{ background: "var(--butter)" }}>
          <Eyebrow>Cleaner</Eyebrow>
          <div className="b fly-num">{ready != null ? size(ready) : "--"}</div>
          <div style={{ fontSize: 13 }}>{ready != null ? "ready to clean" : "not scanned yet"}</div>
          <div style={{ marginTop: 6 }}>
            <button type="button" className="btn xs" onClick={() => api.openMain("cleaner")}>
              Clean now
            </button>
          </div>
        </div>
        <div className="fly-tile" style={{ background: "var(--sky)" }}>
          <Eyebrow>Drives</Eyebrow>
          <div className="b fly-num">{warned.length ? `${warned.length} warning${warned.length > 1 ? "s" : ""}` : "All good"}</div>
          <div style={{ fontSize: 13, lineHeight: 1.4 }}>
            {warned.length ? `${warned[0].letter} ${warned[0].tag ?? "needs a look"}` : "No drive needs attention"}
          </div>
          <div style={{ marginTop: 6 }}>
            <button
              type="button"
              className="btn xs"
              style={{ "--btn-fg": "var(--sky)" } as CSSProperties}
              onClick={() => api.openMain("drives")}
            >
              Details
            </button>
          </div>
        </div>
      </div>

      <div className="fly-tile" style={{ background: "var(--pink)", gap: 10 }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "baseline" }}>
          <Eyebrow>Space</Eyebrow>
          {vol && <span className="m" style={{ fontSize: 11.5 }}>of {size(vol.totalBytes)}</span>}
        </div>
        <div className="b fly-num">{vol ? `${size(vol.freeBytes)} free on ${vol.letter}:` : "Reading drives"}</div>
        <SpaceStrip height={12} />
      </div>

      <div className="fly-foot">
        <span style={{ display: "inline-flex", alignItems: "center", gap: 10 }}>
          <Switch checked={paused} onChange={togglePause} label="Pause alerts for 1 hour" />
          Pause alerts for 1 hour
        </span>
        <button type="button" className="win-btn" aria-label="Settings" onClick={() => api.openMain("settings")}>
          <Gear size={22} />
        </button>
      </div>
    </div>
  );
}
