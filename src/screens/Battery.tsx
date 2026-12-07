import { useData } from "../state";
import { minutes } from "../lib/format";
import { Bar, Card, ChargeMeter, Eyebrow, Pill, SwitchSetting } from "../components/ui";
import { Bolt, Plug, Shield } from "../components/icons";
import { CapacityChart } from "../components/CapacityChart";

export function Battery() {
  const { battery: b, system, config, updateConfig } = useData();
  const { upper, lower } = config.alerts;
  const support = system?.chargeLimit;
  const vendor = b?.vendor || "This laptop";

  const setAlert = (key: "notify_upper" | "notify_lower" | "notify_full", v: boolean) =>
    updateConfig((c) => ({ ...c, alerts: { ...c.alerts, [key]: v } }));

  if (b && !b.present) {
    return (
      <Card bg="var(--ground)" padding="28px" label="Battery">
        <Eyebrow>Battery</Eyebrow>
        <div className="big" style={{ fontSize: 64 }}>No battery found</div>
        <div style={{ fontSize: 15 }}>This PC runs on mains power only, so battery alerts stay off.</div>
      </Card>
    );
  }

  const health = b?.healthPct != null ? Math.round(b.healthPct) : null;
  const state = b?.charging ? "Charging" : b?.onAc ? "Plugged in" : "On battery";

  return (
    <>
      <div className="col" style={{ flex: "1.1 1 440px" }}>
        <Card bg="var(--ground)" padding="28px" gap={18} label="Battery health">
          <div className="card-head">
            <Eyebrow>Battery health</Eyebrow>
            <Pill white>{vendor}, detected</Pill>
          </div>
          <div style={{ display: "flex", alignItems: "flex-end", gap: 18, flexWrap: "wrap" }}>
            <div className="big" style={{ fontSize: 170, lineHeight: 0.8 }}>
              {health ?? "--"}
              <span className="unit" style={{ fontSize: 60 }}>%</span>
            </div>
            <div style={{ fontSize: 15, lineHeight: 1.45, maxWidth: 200, paddingBottom: 6 }}>
              {health == null
                ? "Capacity is not reported by this battery."
                : `of its original capacity is left. ${health >= 80 ? "Wear is slow and steady." : "Plan for a new battery."}`}
            </div>
          </div>
          <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            <CapacityRow label="Designed" wh={b?.designedWh} pct={100} fill="var(--lavender)" />
            <CapacityRow label="Full charge today" wh={b?.fullWh} pct={health ?? 0} fill="var(--ink)" />
          </div>
          <div className="pills">
            <Pill white>{b?.cycles != null ? `${b.cycles} cycles` : "Cycles not reported"}</Pill>
            {b?.wearPct != null && <Pill white>{Math.round(b.wearPct)}% worn</Pill>}
            <Pill white>{b?.wearPerMonth != null ? `${b.wearPerMonth}% per month` : "Trend after 30 days"}</Pill>
          </div>
        </Card>

        <Card bg="var(--white)" padding="24px 26px 18px" label="Full charge capacity history">
          <div className="card-head">
            <Eyebrow>Full charge capacity, 12 months</Eyebrow>
            <span className="eyebrow" style={{ textTransform: "none", letterSpacing: 0 }}>% of design</span>
          </div>
          <CapacityChart history={b?.history ?? null} />
        </Card>
      </div>

      <div className="col" style={{ flex: "1 1 380px" }}>
        <Card bg="var(--lavender)" padding="26px" label="Right now">
          <div className="card-head">
            <Eyebrow>Right now</Eyebrow>
            <Pill>
              {b?.charging ? <Bolt /> : <Plug />}
              {state}
            </Pill>
          </div>
          <div className="big" style={{ fontSize: 76, lineHeight: 0.9, letterSpacing: "-.03em" }}>
            {b?.percent ?? "--"}
            <span className="unit" style={{ fontSize: 30 }}>%</span>
          </div>
          <ChargeMeter percent={b?.percent ?? 0} marker={b?.charging ? upper : undefined} />
          <div className="pills">
            {b?.watts != null && <Pill>{Math.round(b.watts)} W {b.charging ? "in" : "out"}</Pill>}
            {b?.minutesToAlert != null && (
              <Pill>
                {minutes(b.minutesToAlert)} to {b.charging ? upper : lower}%
              </Pill>
            )}
            <Pill>{b?.onAc ? "Plugged in" : "Unplugged"}</Pill>
          </div>
        </Card>

        <Card bg="var(--ground)" padding="26px" gap={6} label="Charge alerts">
          <div className="card-head">
            <Eyebrow>Charge alerts</Eyebrow>
            <span className="m" style={{ fontSize: 11 }}>works on every laptop</span>
          </div>
          <RangeView lower={lower} upper={upper} />
          <SwitchSetting
            title={`Tell me at ${upper}% while charging`}
            desc="Unplug now, your battery will last longer."
            checked={config.alerts.notify_upper}
            onChange={(v) => setAlert("notify_upper", v)}
          />
          <SwitchSetting
            title={`Tell me below ${lower}%`}
            desc="Before Windows gets loud about it."
            checked={config.alerts.notify_lower}
            onChange={(v) => setAlert("notify_lower", v)}
          />
          <SwitchSetting
            title="Tell me when fully charged"
            desc="Off by default, 100% is the hardest on cells."
            checked={config.alerts.notify_full}
            onChange={(v) => setAlert("notify_full", v)}
          />
        </Card>

        <Card bg="var(--butter)" padding="26px" label="Charge limit">
          <div className="card-head">
            <Eyebrow>Charge limit</Eyebrow>
            <Pill>{support?.kind === "needsHelper" ? `${support.vendor} BIOS` : "Alerts only"}</Pill>
          </div>
          {support?.kind === "needsHelper" ? (
            <>
              <div className="segmented" role="group" aria-label="Charge limit mode">
                <button type="button" aria-pressed="false">Off</button>
                <button type="button" aria-pressed="true">Stop at {upper}%</button>
              </div>
              <div style={{ fontSize: 14, lineHeight: 1.5 }}>
                Your {vendor} keeps a firmware charge limit. Reading and setting it needs the helper, so Windows asks for
                permission once. If a BIOS password is set, fettle will say so here.
              </div>
              <div>
                <button type="button" className="btn">
                  <Shield color="var(--butter)" />
                  Set up helper
                </button>
              </div>
            </>
          ) : (
            <>
              <div className="big" style={{ fontSize: 34, letterSpacing: "-.02em", lineHeight: 1 }}>
                Not supported here, alerts only
              </div>
              <div style={{ fontSize: 14, lineHeight: 1.5 }}>
                {support?.reason ?? "Checking this laptop."} Charge alerts above still protect the battery.
              </div>
            </>
          )}
        </Card>
      </div>
    </>
  );
}

function CapacityRow({ label, wh, pct, fill }: { label: string; wh: number | null | undefined; pct: number; fill: string }) {
  return (
    <div>
      <div className="m" style={{ display: "flex", justifyContent: "space-between", fontSize: 11.5, marginBottom: 6 }}>
        <span>{label}</span>
        <span>{wh != null ? `${wh.toFixed(1)} Wh` : "not reported"}</span>
      </div>
      <Bar pct={wh != null ? pct : 0} fillBg={fill} thick />
    </div>
  );
}

function RangeView({ lower, upper }: { lower: number; upper: number }) {
  return (
    <>
      <div className="range" role="img" aria-label={`Alerts below ${lower} and above ${upper} percent`}>
        <div className="band" style={{ left: `${lower}%`, width: `${upper - lower}%` }} />
        <div className="thumb" style={{ left: `${lower}%` }} />
        <div className="thumb" style={{ left: `${upper}%` }} />
      </div>
      <div className="meter-labels" style={{ margin: "0 8px 6px" }}>
        <span style={{ left: `${lower}%`, transform: "translateX(-50%)" }}>{lower}</span>
        <span style={{ left: `${upper}%`, transform: "translateX(-50%)" }}>{upper}</span>
      </div>
    </>
  );
}
