import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import { listen } from "@tauri-apps/api/event";
import type { LargeFile, SpaceCategory, SpaceProgress, SpaceSummary, SpaceTile, SpaceView, Tab } from "../lib/types";
import { useData } from "../state";
import { api, inTauri } from "../lib/api";
import { size } from "../lib/format";
import { Bar, Card, Eyebrow } from "../components/ui";
import { ArrowUpRight, Refresh, Search } from "../components/icons";

const COLORS: Record<SpaceCategory, string> = {
  games: "var(--mint)",
  appdata: "var(--lavender)",
  apps: "var(--sky)",
  system: "var(--butter)",
  media: "var(--white)",
  downloads: "var(--butter)",
  dev: "var(--pink)",
  user: "var(--lilac)",
  other: "var(--mist)",
  unreadable: "var(--haze)",
};

const GiB = 1024 ** 3;
/** The Easy wins card shows once node_modules folders hold this much. */
const NODE_MODULES_HINT = 0.5 * GiB;

function tileColor(t: SpaceTile): string {
  return t.kind === "more" ? "var(--mist)" : COLORS[t.category];
}

/** Last scan of a drive, kept fresh by the space-changed event. */
function useSummary(letter: string | undefined): SpaceSummary | null {
  const [summary, setSummary] = useState<SpaceSummary | null>(null);
  useEffect(() => {
    if (!letter) return;
    const load = () => api.spaceSummary(letter).then(setSummary).catch(console.warn);
    load();
    if (!inTauri) return;
    const off = listen("space-changed", load);
    return () => void off.then((f) => f());
  }, [letter]);
  return summary;
}

/** Used space split by the biggest folders, for the overview and the flyout. */
export function SpaceStrip({ height = 14 }: { height?: number }) {
  const { report } = useData();
  const vol = report?.volumes.find((v) => v.letter === "C") ?? report?.volumes[0];
  const summary = useSummary(vol?.letter);
  if (!vol) return null;

  const used = vol.totalBytes - vol.freeBytes;
  // Without a scan the strip is just used space.
  const parts = summary ? summary.top.slice(0, 5) : [{ name: "Used", bytes: used, category: "other" as const }];
  const known = parts.reduce((s, n) => s + n.bytes, 0) || 1;
  const label = `${Math.round((used / vol.totalBytes) * 100)} percent used`;
  return (
    <div className="stacked" style={{ height }} role="img" aria-label={label}>
      {parts.map((n, i) => (
        <div
          key={n.name}
          style={{
            width: `${((n.bytes / known) * used * 100) / vol.totalBytes}%`,
            background: summary ? ["var(--ink)", "var(--violet)", "var(--mint)", "var(--butter)", "var(--sky)"][i] : "var(--ink)",
          }}
        />
      ))}
    </div>
  );
}

function compactCount(n: number): string {
  if (n >= 1e6) return `${(n / 1e6).toFixed(1)} M`;
  if (n >= 1e3) return `${Math.round(n / 1e3)} k`;
  return String(n);
}

function ago(unixSecs: number): string {
  const mins = Math.max(0, Math.round((Date.now() / 1000 - unixSecs) / 60));
  if (mins < 1) return "just now";
  if (mins < 60) return `${mins} min ago`;
  const hours = Math.round(mins / 60);
  return hours < 24 ? `${hours} h ago` : `${Math.round(hours / 24)} d ago`;
}

export function Space({ go }: { go: (t: Tab) => void }) {
  const { report } = useData();
  const volumes = report?.volumes ?? [];
  const [letter, setLetter] = useState<string | null>(null);
  const vol = volumes.find((v) => v.letter === letter) ?? volumes.find((v) => v.letter === "C") ?? volumes[0];
  const drive = vol?.letter;

  const [path, setPath] = useState<string[]>([]);
  const [view, setView] = useState<{ data: SpaceView | null; w: number; h: number } | undefined>();
  const [progress, setProgress] = useState<SpaceProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [large, setLarge] = useState<LargeFile[] | null>(null);
  const [box, setBox] = useState({ w: 0, h: 0 });
  const mapRef = useRef<HTMLDivElement>(null);
  const autoScanned = useRef(new Set<string>());
  const scanning = progress != null;

  useEffect(() => {
    const el = mapRef.current;
    if (!el) return;
    // Measure now too: ResizeObserver only reports once the page paints.
    const r = el.getBoundingClientRect();
    setBox({ w: Math.round(r.width), h: Math.round(r.height) });
    const ro = new ResizeObserver(([e]) => setBox({ w: Math.round(e.contentRect.width), h: Math.round(e.contentRect.height) }));
    ro.observe(el);
    return () => ro.disconnect();
  }, [large]);

  const load = useCallback(async () => {
    if (!drive || box.w < 10 || box.h < 10) return;
    try {
      const data = await api.spaceView(drive, path, box.w, box.h);
      setView({ data, w: box.w, h: box.h });
      // A path the tree no longer has comes back as the root.
      if (data && data.path.length !== path.length) setPath(data.path);
    } catch (e) {
      setError(String(e));
    }
  }, [drive, path, box.w, box.h]);

  useEffect(() => {
    const id = window.setTimeout(load, 120);
    return () => window.clearTimeout(id);
  }, [load]);

  const scan = useCallback(async () => {
    if (!drive) return;
    setError(null);
    setProgress({ letter: drive, files: 0, bytes: 0 });
    try {
      await api.spaceScan(drive);
    } catch (e) {
      setError(String(e));
    } finally {
      setProgress(null);
      setLarge(null);
      void load();
    }
  }, [drive, load]);

  useEffect(() => {
    if (!inTauri) return;
    const off = listen<SpaceProgress>("space-progress", (e) => setProgress((p) => (p ? e.payload : p)));
    return () => void off.then((f) => f());
  }, []);

  // First visit to a drive with no scan yet: scan it, like the Cleaner does.
  useEffect(() => {
    if (!drive || view?.data !== null || scanning || autoScanned.current.has(drive)) return;
    autoScanned.current.add(drive);
    void scan();
  }, [drive, view, scanning, scan]);

  const pickDrive = (l: string) => {
    setLetter(l);
    setPath([]);
    setView(undefined);
    setLarge(null);
  };

  const toggleLarge = async () => {
    if (large || !drive) {
      setLarge(null);
      return;
    }
    try {
      setLarge((await api.spaceLargeFiles(drive, GiB)) ?? []);
    } catch (e) {
      setError(String(e));
    }
  };

  const data = view?.data ?? null;
  const summary = data?.summary ?? null;
  const used = vol ? vol.totalBytes - vol.freeBytes : 0;

  let note = "";
  if (progress) note = `Reading... ${compactCount(progress.files)} files, ${size(progress.bytes)} so far`;
  else if (summary) note = `${compactCount(summary.files)} files read in ${summary.secs.toFixed(1)} s · ${ago(summary.scannedAt)}`;
  else if (view?.data === null) note = "Not scanned yet";

  return (
    <>
      <div className="space-bar">
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }} role="group" aria-label="Drive">
          {volumes.map((v) => (
            <button
              key={v.letter}
              type="button"
              className="chip"
              aria-pressed={v.letter === drive}
              disabled={scanning && v.letter !== drive}
              onClick={() => pickDrive(v.letter)}
            >
              {v.letter}:
            </button>
          ))}
          <span className="m" style={{ fontSize: 12, marginLeft: 8 }} role="status">
            {note}
          </span>
        </div>
        <div style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "center" }}>
          <button type="button" className="chip search" aria-pressed={large != null} disabled={!summary} onClick={toggleLarge}>
            <Search />
            Find files over 1 GB
          </button>
          {scanning ? (
            <button type="button" className="btn" style={{ height: 42 }} onClick={() => void api.spaceCancel()}>
              Stop
            </button>
          ) : (
            <button type="button" className="btn" style={{ height: 42, "--btn-fg": "var(--pink)" } as CSSProperties} onClick={scan}>
              <Refresh color="var(--pink)" />
              Rescan
            </button>
          )}
        </div>
      </div>

      <Card bg="var(--ground)" padding="24px 26px" flex="2 1 640px" label={large ? "Files over 1 GB" : "Space map"}>
        <div className="card-head">
          <Eyebrow>{large ? "Files over 1 GB" : "Space map"}</Eyebrow>
          {!large && (
            <nav className="m crumbs" aria-label="Folder path">
              <button type="button" className="crumb" onClick={() => setPath([])} disabled={!path.length}>
                {drive ?? "C"}:
              </button>
              {path.length === 0 && (
                <>
                  <span>/</span>
                  <span>all folders</span>
                </>
              )}
              {path.map((name, i) => (
                <span key={i} style={{ display: "contents" }}>
                  <span>/</span>
                  <button
                    type="button"
                    className="crumb"
                    onClick={() => setPath(path.slice(0, i + 1))}
                    disabled={i === path.length - 1}
                  >
                    {name}
                  </button>
                </span>
              ))}
              <span>·</span>
              <span>{path.length ? size(data?.bytes ?? 0) : `${size(used)} used`}</span>
            </nav>
          )}
        </div>
        {!large && path.length === 0 && summary && summary.bytes > summary.used * 1.02 && (
          <div className="m" style={{ fontSize: 12, lineHeight: 1.5 }}>
            Folders add up to {size(summary.bytes - summary.used)} more than is used. Windows keeps many system files once
            and links them into several folders, and each link counts here, mostly inside Windows.
          </div>
        )}
        {error && (
          <div className="m" role="alert" style={{ fontSize: 12.5 }}>
            {error}
          </div>
        )}
        {large ? (
          <LargeFiles files={large} letter={drive ?? "C"} />
        ) : (
          <div className="treemap" ref={mapRef}>
            {view && data && <Tiles view={data} w={view.w} h={view.h} onOpen={setPath} />}
            {!data && (
              <div className="treemap-empty m">
                {scanning ? "Reading the drive. The map appears when the scan is done." : view ? "No scan of this drive yet." : ""}
              </div>
            )}
          </div>
        )}
      </Card>

      <div className="col" style={{ flex: "1 1 300px" }}>
        <Card bg="var(--ground)" padding="24px 26px" label="Biggest folders">
          <Eyebrow>Biggest folders</Eyebrow>
          {data?.biggest.length ? (
            data.biggest.map((n) => (
              <button key={n.name} type="button" className="big-row" onClick={() => inTauri && setPath([...data.path, n.name])}>
                <div style={{ display: "flex", justifyContent: "space-between", fontSize: 14.5, fontWeight: 600, gap: 8 }}>
                  <span className="ellipsis">{n.name}</span>
                  <span className="m" style={{ fontSize: 12, fontWeight: 500, flex: "none" }}>{size(n.bytes)}</span>
                </div>
                <div style={{ marginTop: 6 }}>
                  <Bar pct={(n.bytes / data.biggest[0].bytes) * 100} />
                </div>
              </button>
            ))
          ) : (
            <div style={{ fontSize: 14 }}>{data ? "No folders here." : "Shows up after a scan."}</div>
          )}
        </Card>
        {summary && summary.nodeModules.bytes >= NODE_MODULES_HINT && (
          <Card bg="var(--butter)" padding="22px 26px" gap={10} label="Easy wins">
            <Eyebrow>Easy wins</Eyebrow>
            <div style={{ fontSize: 15, lineHeight: 1.5 }}>
              {summary.nodeModules.count} node_modules folders hold {size(summary.nodeModules.bytes)}. The cleaner can take the ones in
              projects you have not touched lately.
            </div>
            <div>
              <button type="button" className="btn sm" onClick={() => go("cleaner")}>
                <ArrowUpRight color="var(--butter)" />
                Open cleaner
              </button>
            </div>
          </Card>
        )}
      </div>
    </>
  );
}

function Tiles({ view, w, h, onOpen }: { view: SpaceView; w: number; h: number; onOpen: (p: string[]) => void }) {
  const pos = (t: SpaceTile): CSSProperties => ({
    left: `${(t.rect.x / w) * 100}%`,
    top: `${(t.rect.y / h) * 100}%`,
    width: `${(t.rect.w / w) * 100}%`,
    height: `${(t.rect.h / h) * 100}%`,
  });
  return (
    <>
      {view.tiles.map((t, i) => {
        const roomy = t.depth === 1 ? t.rect.w >= 64 && t.rect.h >= 40 : t.rect.w >= 54 && t.rect.h >= 32;
        const label = `${t.name}, ${size(t.bytes)}${t.note ? `, ${t.note}` : ""}`;
        const body = (
          <span style={t.depth === 1 ? { background: tileColor(t) } : undefined}>
            {roomy && (
              <>
                <span className="b name">{t.name}</span>
                <span className="m size">{size(t.bytes)}</span>
                {t.depth === 1 && t.note && t.rect.h >= 90 && <span className="m size">{t.note}</span>}
              </>
            )}
          </span>
        );
        const cls = `tile-node${t.depth === 2 ? " inner" : ""}${t.kind === "unreadable" ? " unreadable" : ""}`;
        return t.open ? (
          <button key={i} type="button" className={cls} style={pos(t)} aria-label={label} title={label} onClick={() => onOpen(t.open!)}>
            {body}
          </button>
        ) : (
          <div key={i} className={`${cls} static`} style={pos(t)} role="img" aria-label={label} title={label}>
            {body}
          </div>
        );
      })}
    </>
  );
}

function LargeFiles({ files, letter }: { files: LargeFile[]; letter: string }) {
  if (!files.length) return <div style={{ fontSize: 14.5, padding: "8px 0" }}>No file on {letter}: is over 1 GB.</div>;
  return (
    <ul className="large-files">
      {files.map((f) => {
        const name = f.path[f.path.length - 1];
        const folder = `${letter}:\\${f.path.slice(0, -1).join("\\")}`;
        return (
          <li key={f.path.join("\\")}>
            <span className="swatch" style={{ background: COLORS[f.category] }} aria-hidden />
            <div style={{ minWidth: 0, flex: 1 }}>
              <div className="ellipsis" style={{ fontWeight: 600, fontSize: 14.5 }}>{name}</div>
              <div className="m ellipsis" style={{ fontSize: 11.5, marginTop: 2 }}>{folder}</div>
            </div>
            <span className="m" style={{ fontSize: 12.5, flex: "none" }}>{size(f.bytes)}</span>
            <button type="button" className="btn xs" onClick={() => void api.spaceReveal(letter, f.path)} aria-label={`Show ${name} in Explorer`}>
              Show
            </button>
          </li>
        );
      })}
    </ul>
  );
}
