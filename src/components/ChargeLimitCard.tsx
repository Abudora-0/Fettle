// Firmware charge limit. Reading and writing go through the elevated helper, so nothing
// happens until the user asks, and Windows shows its permission prompt then.

import { useState } from "react";
import { api } from "../lib/api";
import type { ChargeLimit, ChargeLimitInfo, ChargeLimitSupport } from "../lib/types";
import { Card, Eyebrow, Pill, Stepper } from "./ui";
import { Shield } from "./icons";

const MODE_NAMES: Record<string, string> = {
  standard: "Standard",
  adaptive: "Adaptive",
  express: "ExpressCharge",
  primarilyAc: "Primarily AC",
  custom: "Custom",
};

const STEP = 5;

function same(a: ChargeLimit, b: ChargeLimit) {
  if (a.mode !== b.mode) return false;
  return a.mode !== "custom" || (b.mode === "custom" && a.start === b.start && a.stop === b.stop);
}

function describe(l: ChargeLimit) {
  return l.mode === "custom"
    ? `The BIOS stops charging at ${l.stop}% and starts again below ${l.start}%.`
    : `The BIOS charges to 100% (${MODE_NAMES[l.mode]} mode).`;
}

export function ChargeLimitCard({ support, vendor }: { support: ChargeLimitSupport | undefined; vendor: string }) {
  const [info, setInfo] = useState<ChargeLimitInfo | null>(null);
  const [draft, setDraft] = useState<ChargeLimit | null>(null);
  const [busy, setBusy] = useState<"read" | "apply" | null>(null);
  const [note, setNote] = useState<{ text: string; error: boolean } | null>(null);

  const run = async (what: "read" | "apply", call: () => Promise<ChargeLimitInfo>) => {
    setBusy(what);
    setNote(null);
    try {
      const next = await call();
      setInfo(next);
      setDraft(next.limit);
      if (what === "apply") setNote({ text: `Applied. ${describe(next.limit)}`, error: false });
    } catch (e) {
      setNote({ text: String(e), error: true });
    } finally {
      setBusy(null);
    }
  };

  if (support?.kind !== "needsHelper") {
    return (
      <Card bg="var(--butter)" padding="26px" label="Charge limit">
        <div className="card-head">
          <Eyebrow>Charge limit</Eyebrow>
          <Pill>Alerts only</Pill>
        </div>
        <div className="big" style={{ fontSize: 34, letterSpacing: "-.02em", lineHeight: 1 }}>
          Not supported here, alerts only
        </div>
        <div style={{ fontSize: 14, lineHeight: 1.5 }}>
          {support?.reason ?? "Checking this laptop."} Charge alerts above still protect the battery.
        </div>
      </Card>
    );
  }

  const limit = draft ?? info?.limit;
  const custom = info && limit?.mode === "custom" ? limit : null;
  const lastCustom: ChargeLimit =
    info?.limit.mode === "custom" ? info.limit : { mode: "custom", start: 50, stop: Math.min(80, info?.stopBounds[1] ?? 80) };
  const offered = (m: string) => info?.modes.includes(m) ?? false;
  const changed = info && limit ? !same(limit, info.limit) : false;

  const stepStop = (dir: -1 | 1) =>
    custom && info && setDraft({ ...custom, stop: Math.min(info.stopBounds[1], Math.max(custom.start + info.minGap, custom.stop + dir * STEP)) });
  const stepStart = (dir: -1 | 1) =>
    custom && info && setDraft({ ...custom, start: Math.max(info.startBounds[0], Math.min(custom.stop - info.minGap, custom.start + dir * STEP)) });

  return (
    <Card bg="var(--butter)" padding="26px" label="Charge limit">
      <div className="card-head">
        <Eyebrow>Charge limit</Eyebrow>
        <Pill>{support.vendor} BIOS</Pill>
      </div>

      {info && limit ? (
        <>
          <div className="segmented" role="group" aria-label="Charge limit mode">
            <button
              type="button"
              aria-pressed={limit.mode === "standard"}
              disabled={!offered("standard") || busy != null}
              onClick={() => setDraft({ mode: "standard" })}
            >
              Off
            </button>
            <button
              type="button"
              aria-pressed={limit.mode === "custom"}
              disabled={!offered("custom") || busy != null}
              onClick={() => setDraft(lastCustom)}
            >
              Stop at {custom ? custom.stop : lastCustom.mode === "custom" ? lastCustom.stop : 80}%
            </button>
          </div>

          {custom && (
            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              <div className="limit-row">
                <span>Stop charging at</span>
                <Stepper
                  className="on-butter"
                  label="Stop charging at"
                  value={`${custom.stop}%`}
                  onStep={stepStop}
                  canDown={custom.stop > custom.start + info.minGap}
                  canUp={custom.stop < info.stopBounds[1]}
                  less="Lower stop"
                  more="Higher stop"
                />
              </div>
              <div className="limit-row">
                <span>Start again below</span>
                <Stepper
                  className="on-butter"
                  label="Start charging again below"
                  value={`${custom.start}%`}
                  onStep={stepStart}
                  canDown={custom.start > info.startBounds[0]}
                  canUp={custom.start < custom.stop - info.minGap}
                  less="Lower start"
                  more="Higher start"
                />
              </div>
            </div>
          )}

          <div style={{ fontSize: 14, lineHeight: 1.5 }} aria-live="polite">
            {note ? (
              <span style={{ color: note.error ? "var(--rose)" : undefined, fontWeight: note.error ? 600 : undefined }}>{note.text}</span>
            ) : changed ? (
              "Not applied yet. Windows asks for permission again if the helper has closed."
            ) : (
              describe(info.limit)
            )}
          </div>

          <div>
            <button type="button" className="btn" disabled={!changed || busy != null} onClick={() => run("apply", () => api.chargeLimitSet(limit))}>
              <Shield color="var(--butter)" />
              {busy === "apply" ? "Applying..." : "Apply"}
            </button>
          </div>
        </>
      ) : (
        <>
          <div style={{ fontSize: 14, lineHeight: 1.5 }}>
            Your {vendor} keeps a firmware charge limit. Reading and setting it needs the helper, so Windows asks for permission. If a
            BIOS password is set, fettle will say so here.
          </div>
          {note && (
            <div style={{ fontSize: 14, lineHeight: 1.5, color: "var(--rose)", fontWeight: 600 }} role="alert">
              {note.text}
            </div>
          )}
          <div>
            <button type="button" className="btn" disabled={busy != null} onClick={() => run("read", api.chargeLimitGet)}>
              <Shield color="var(--butter)" />
              {busy === "read" ? "Waiting for permission..." : "Read from BIOS"}
            </button>
          </div>
        </>
      )}
    </Card>
  );
}
