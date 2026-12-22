// Firmware charge limit: when the laptop starts and stops charging, the same setting the BIOS has.
// Reading and writing go through the elevated helper. Without a prompt the card shows the last
// known values, and Windows asks for permission only when the user presses a button.

import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { ago } from "../lib/format";
import type { ChargeLimit, ChargeLimitInfo, ChargeLimitSupport } from "../lib/types";
import { useData } from "../state";
import { Card, Eyebrow, Pill } from "./ui";
import { RangeSlider } from "./RangeSlider";
import { Shield } from "./icons";

type Custom = Extract<ChargeLimit, { mode: "custom" }>;

const MODE_NAMES: Record<Exclude<ChargeLimit["mode"], "custom">, string> = {
  standard: "Standard",
  adaptive: "Adaptive",
  express: "ExpressCharge",
  primarilyAc: "Primarily AC",
};

const PRESETS: { name: string; limit: ChargeLimit }[] = [
  { name: "Longest life", limit: { mode: "custom", start: 50, stop: 75 } },
  { name: "Every day", limit: { mode: "custom", start: 50, stop: 85 } },
  { name: "Long days", limit: { mode: "custom", start: 50, stop: 90 } },
  { name: "Full charge", limit: { mode: "standard" } },
];

function same(a: ChargeLimit, b: ChargeLimit) {
  if (a.mode === "custom" && b.mode === "custom") return a.start === b.start && a.stop === b.stop;
  return a.mode === b.mode;
}

function describe(l: ChargeLimit) {
  return l.mode === "custom"
    ? `Charging starts below ${l.start}% and stops at ${l.stop}%.`
    : `Charging goes up to 100% (${MODE_NAMES[l.mode]} mode).`;
}

function levels(l: ChargeLimit) {
  return l.mode === "custom" ? `${l.start} to ${l.stop}%` : "to 100%";
}

/** Whether this BIOS would take it. */
function allowed(l: ChargeLimit, info: ChargeLimitInfo) {
  if (!info.modes.includes(l.mode)) return false;
  if (l.mode !== "custom") return true;
  return l.start >= info.startBounds[0] && l.stop <= info.stopBounds[1] && l.stop - l.start >= info.minGap;
}

export function ChargeLimitCard({ support, vendor }: { support: ChargeLimitSupport | undefined; vendor: string }) {
  const { config, updateConfig } = useData();
  const [info, setInfo] = useState<ChargeLimitInfo | null>(null);
  const [readAt, setReadAt] = useState<number | null>(null);
  const [draft, setDraft] = useState<ChargeLimit | null>(null);
  const [busy, setBusy] = useState<"read" | "apply" | null>(null);
  const [note, setNote] = useState<{ text: string; error: boolean } | null>(null);
  const supported = support?.kind === "needsHelper";

  useEffect(() => {
    if (!supported) return;
    let gone = false;
    api
      .chargeLimitKnown()
      .then((k) => {
        if (gone || !k) return;
        // A button press may have answered first, and that reading is newer.
        setInfo((i) => i ?? k.info);
        setReadAt((t) => t ?? k.readAt);
      })
      .catch(console.warn);
    return () => {
      gone = true;
    };
  }, [supported]);

  const run = async (what: "read" | "apply", call: () => Promise<ChargeLimitInfo>) => {
    setBusy(what);
    setNote(null);
    try {
      const next = await call();
      setInfo(next);
      setReadAt(Date.now() / 1000);
      setDraft(null);
      if (what === "apply") setNote({ text: `Saved in the BIOS. ${describe(next.limit)}`, error: false });
    } catch (e) {
      setNote({ text: String(e), error: true });
    } finally {
      setBusy(null);
    }
  };

  if (!supported) {
    return (
      <Card bg="var(--butter)" padding="26px" label="Charge limit">
        <div className="card-head">
          <Eyebrow>Charge limit</Eyebrow>
          <Pill>Alerts only</Pill>
        </div>
        <div className="big" style={{ fontSize: 30, letterSpacing: "-.02em", lineHeight: 1.05 }}>
          {support ? "Not available on this laptop" : "Checking this laptop"}
        </div>
        {support && (
          <div style={{ fontSize: 14, lineHeight: 1.5 }}>
            {support.reason}. The charge alerts still protect the battery.
          </div>
        )}
      </Card>
    );
  }

  if (!info) {
    return (
      <Card bg="var(--butter)" padding="26px" label="Charge limit">
        <div className="card-head">
          <Eyebrow>Charge limit</Eyebrow>
          <Pill>{support.vendor} BIOS</Pill>
        </div>
        <div className="b" style={{ fontSize: 24, fontWeight: 700, lineHeight: 1.15 }}>
          Choose when charging starts and stops, without opening the BIOS.
        </div>
        <div style={{ fontSize: 14, lineHeight: 1.5 }}>
          Your {vendor} keeps this setting itself, so it works even when fettle is closed. Windows asks for permission first.
        </div>
        {note && <Note {...note} />}
        <div>
          <button type="button" className="btn" disabled={busy != null} onClick={() => void run("read", api.chargeLimitGet)}>
            <Shield color="var(--butter)" />
            {busy === "read" ? "Waiting for permission..." : "Set it up"}
          </button>
        </div>
      </Card>
    );
  }

  const limit = draft ?? info.limit;
  const changed = !same(limit, info.limit);
  const customOffered = info.modes.includes("custom");
  // Outside custom mode the thumbs rest where a first drag would start from.
  const shown: Custom = limit.mode === "custom" ? limit : { mode: "custom", start: Math.max(50, info.startBounds[0]), stop: info.stopBounds[1] };
  const pick = (l: ChargeLimit) => {
    setNote(null);
    setDraft(l);
  };
  // The alert would ask to unplug before the BIOS gets to stop on its own.
  const alertFirst = info.limit.mode === "custom" && config.alerts.notify_upper && config.alerts.upper <= info.limit.stop && !changed;

  return (
    <Card bg="var(--butter)" padding="26px" label="Charge limit">
      <div className="card-head">
        <Eyebrow>Charge limit</Eyebrow>
        <Pill>{support.vendor} BIOS</Pill>
      </div>

      <div className="limit-pair">
        <div>
          <span className="m">Start below</span>
          <span className="b">{limit.mode === "custom" ? `${limit.start}%` : "any"}</span>
        </div>
        <div>
          <span className="m">Stop at</span>
          <span className="b">{limit.mode === "custom" ? `${limit.stop}%` : "100%"}</span>
        </div>
      </div>

      {customOffered && (
        <div className="on-butter">
          <RangeSlider
            lower={shown.start}
            upper={shown.stop}
            low={info.startBounds}
            high={info.stopBounds}
            gap={info.minGap}
            labels={["Start charging below", "Stop charging at"]}
            disabled={busy != null}
            onChange={(start, stop) => pick({ mode: "custom", start, stop })}
          />
        </div>
      )}

      <div className="presets" role="group" aria-label="Presets">
        {PRESETS.filter((p) => allowed(p.limit, info)).map((p) => (
          <button key={p.name} type="button" aria-pressed={same(p.limit, limit)} disabled={busy != null} onClick={() => pick(p.limit)}>
            <span>{p.name}</span>
            <span className="m">{levels(p.limit)}</span>
          </button>
        ))}
      </div>

      {note ? (
        <Note {...note} />
      ) : (
        <div style={{ fontSize: 14, lineHeight: 1.5 }} aria-live="polite">
          {changed ? `${describe(limit)} Not saved yet.` : describe(info.limit)}
        </div>
      )}
      {alertFirst && (
        <div style={{ fontSize: 13.5, lineHeight: 1.5 }}>
          The {config.alerts.upper}% alert comes before that.{" "}
          <button
            type="button"
            className="link-btn"
            onClick={() => updateConfig((c) => ({ ...c, alerts: { ...c.alerts, notify_upper: false } }))}
          >
            Turn that alert off
          </button>
        </div>
      )}

      <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: "10px 16px" }}>
        <button type="button" className="btn" disabled={!changed || busy != null} onClick={() => void run("apply", () => api.chargeLimitSet(limit))}>
          <Shield color="var(--butter)" />
          {busy === "apply" ? "Saving..." : "Save to BIOS"}
        </button>
        {changed ? (
          <button type="button" className="link-btn" disabled={busy != null} onClick={() => setDraft(null)}>
            Cancel
          </button>
        ) : (
          <button type="button" className="link-btn" disabled={busy != null} onClick={() => void run("read", api.chargeLimitGet)}>
            {busy === "read" ? "Reading..." : "Read again"}
          </button>
        )}
      </div>
      <div className="m" style={{ fontSize: 11, lineHeight: 1.6 }}>
        {customOffered && `This BIOS takes ${info.startBounds[0]}% or more for both. `}
        {readAt != null && `Last read ${ago(readAt)}.`}
      </div>
    </Card>
  );
}

function Note({ text, error }: { text: string; error: boolean }) {
  return (
    <div
      role={error ? "alert" : "status"}
      style={{ fontSize: 14, lineHeight: 1.5, color: error ? "var(--rose)" : undefined, fontWeight: error ? 600 : undefined }}
    >
      {text}
    </div>
  );
}
