import { useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import type { Tab } from "../lib/types";
import { useData } from "../state";
import { size } from "../lib/format";
import { squarify } from "../lib/treemap";
import { space } from "../data/mock";
import { Bar, Card, Eyebrow } from "../components/ui";
import { ArrowUpRight, Refresh, Search } from "../components/icons";

const STRIP_COLORS = ["var(--ink)", "var(--violet)", "var(--mint)", "var(--butter)", "var(--sky)"];

/** Used space split by the biggest folders, for the overview and the flyout. */
export function SpaceStrip({ height = 14 }: { height?: number }) {
  const { report } = useData();
  const vol = report?.volumes.find((v) => v.letter === "C") ?? report?.volumes[0];
  const nodes = space.nodes.slice(0, 5);
  const total = vol?.totalBytes ?? space.nodes.reduce((s, n) => s + n.bytes, 0);
  const used = vol ? vol.totalBytes - vol.freeBytes : total;
  const known = nodes.reduce((s, n) => s + n.bytes, 0);
  return (
    <div className="stacked" style={{ height }} role="img" aria-label={`${Math.round((used / total) * 100)} percent used`}>
      {nodes.map((n, i) => (
        <div key={n.name} style={{ width: `${((n.bytes / known) * used * 100) / total}%`, background: STRIP_COLORS[i] }} />
      ))}
    </div>
  );
}

export function Space({ go }: { go: (t: Tab) => void }) {
  const { report } = useData();
  const volumes = report?.volumes ?? [];
  const [letter, setLetter] = useState(volumes[0]?.letter ?? "C");
  const vol = volumes.find((v) => v.letter === letter) ?? volumes[0];
  const used = vol ? vol.totalBytes - vol.freeBytes : 0;

  const nodes = space.nodes;
  const [box, setBox] = useState({ w: 2, h: 1 });
  const mapRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = mapRef.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => setBox({ w: e.contentRect.width || 2, h: e.contentRect.height || 1 }));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  // Lay out in real pixels so tiles come out square, then convert to percentages.
  const rects = useMemo(
    () =>
      squarify(nodes.map((n) => n.bytes), { x: 0, y: 0, w: box.w, h: box.h }).map((r) => ({
        x: (r.x / box.w) * 100,
        y: (r.y / box.h) * 100,
        w: (r.w / box.w) * 100,
        h: (r.h / box.h) * 100,
      })),
    [nodes, box],
  );
  const biggest = nodes.slice(0, 5);

  return (
    <>
      <div className="space-bar">
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }} role="group" aria-label="Drive">
          {volumes.map((v) => (
            <button
              key={v.letter}
              type="button"
              className="chip"
              aria-pressed={v.letter === vol?.letter}
              onClick={() => setLetter(v.letter)}
            >
              {v.letter}:
            </button>
          ))}
          <span className="m" style={{ fontSize: 12, marginLeft: 8 }}>{space.scanNote}</span>
        </div>
        <div style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "center" }}>
          <button type="button" className="chip search">
            <Search />
            Find files over 1 GB
          </button>
          <button type="button" className="btn" style={{ height: 42, "--btn-fg": "var(--pink)" } as CSSProperties}>
            <Refresh color="var(--pink)" />
            Rescan
          </button>
        </div>
      </div>

      <Card bg="var(--ground)" padding="24px 26px" flex="2 1 640px" label="Space map">
        <div className="card-head">
          <Eyebrow>Space map</Eyebrow>
          <div className="m crumbs">
            <span>{vol ? `${vol.letter}:` : "C:"}</span>
            <span>/</span>
            <span>all folders</span>
            <span>·</span>
            <span>{size(used)} used</span>
          </div>
        </div>
        <div className="treemap" ref={mapRef}>
          {nodes.map((n, i) => {
            const r = rects[i];
            return (
              <button
                key={n.name}
                type="button"
                className="tile-node"
                style={{ left: `${r.x}%`, top: `${r.y}%`, width: `${r.w}%`, height: `${r.h}%` }}
                aria-label={`${n.name}, ${size(n.bytes)}`}
              >
                <span style={{ background: n.color }}>
                  <span className="b name">{n.name}</span>
                  <span className="m" style={{ fontSize: 12, marginTop: 3 }}>{size(n.bytes)}</span>
                  {n.note && <span className="m" style={{ fontSize: 11.5, marginTop: 3 }}>{n.note}</span>}
                </span>
              </button>
            );
          })}
        </div>
      </Card>

      <div className="col" style={{ flex: "1 1 300px" }}>
        <Card bg="var(--ground)" padding="24px 26px" label="Biggest folders">
          <Eyebrow>Biggest folders</Eyebrow>
          {biggest.map((n) => (
            <div key={n.name}>
              <div style={{ display: "flex", justifyContent: "space-between", fontSize: 14.5, fontWeight: 600, gap: 8 }}>
                <span>{n.name}</span>
                <span className="m" style={{ fontSize: 12, fontWeight: 500 }}>{size(n.bytes)}</span>
              </div>
              <div style={{ marginTop: 6 }}>
                <Bar pct={(n.bytes / biggest[0].bytes) * 100} />
              </div>
            </div>
          ))}
        </Card>
        <Card bg="var(--butter)" padding="22px 26px" gap={10} label="Easy wins">
          <Eyebrow>Easy wins</Eyebrow>
          <div style={{ fontSize: 15, lineHeight: 1.5 }}>
            {space.nodeModulesCount} old node_modules folders hold {size(space.nodeModulesBytes)}. The cleaner can take them in one go.
          </div>
          <div>
            <button type="button" className="btn sm" onClick={() => go("cleaner")}>
              <ArrowUpRight color="var(--butter)" />
              Open cleaner
            </button>
          </div>
        </Card>
      </div>
    </>
  );
}
