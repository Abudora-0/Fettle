import { useData } from "../state";
import { minutes } from "../lib/format";
import { Bar, Card, ChargeMeter, Eyebrow, Pill, SwitchSetting } from "../components/ui";
import { Bolt, Plug } from "../components/icons";
import { RangeSlider } from "../components/RangeSlider";
import { CapacityChart } from "../components/CapacityChart";
import { ChargeLimitCard } from "../components/ChargeLimitCard";

export function Battery() {
  const { battery: b, system, config, updateConfig } = useData();
  const { upper, lower } = config.alerts;
  const support = system?.chargeLimit;
  const vendor = b?.vendor || "This laptop";

  const setAlert = (key: "notify_upper" | "notify_lower" | "notify_full", v: boolean) =>
    updateConfig((c) => ({ ...c, alerts: { ...c.alerts, [key]: v } }));
  const setRange = (lo: number, hi: number) => updateConfig((c) => ({ ...c, alerts: { ...c.alerts, lower: lo, upper: hi } }));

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
  // Some firmware moves the design value along with the full charge.
  const sameReading = b?.designedWh != null && b.designedWh === b.fullWh;
  const wear = b?.history?.wearPerMonth ?? null;
  const change = b?.history?.designChange ?? null;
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
            <div style={{ fontSize: 15, lineHeight: 1.45, maxWidth: 220, paddingBottom: 6 }}>
              {health == null
                ? "Capacity is not reported by this battery."
                : sameReading
                  ? "The battery reports the same number for designed and full, so its real wear may not show."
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
            <Pill white>{wear != null ? `${wear}% per month` : "Trend after 30 days"}</Pill>
            {change && (
              <span title={`Design capacity was ${(change.fromMwh / 1000).toFixed(1)} Wh when fettle first saw this battery.`}>
                <Pill white>Design value changed by firmware</Pill>
              </span>
            )}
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
            {b?.holding && <Pill>Not charging</Pill>}
          </div>
        </Card>

        <ChargeLimitCard support={support} vendor={vendor} />

        <Card bg="var(--ground)" padding="26px" gap={6} label="Charge alerts">
          <div className="card-head">
            <Eyebrow>Charge alerts</Eyebrow>
            <span className="m" style={{ fontSize: 11 }}>works on every laptop</span>
          </div>
          <RangeSlider
            lower={lower}
            upper={upper}
            low={[5, 50]}
            high={[50, 100]}
            gap={10}
            labels={["Low battery alert", "Charge alert"]}
            onChange={setRange}
          />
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
