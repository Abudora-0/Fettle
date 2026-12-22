import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { listen } from "@tauri-apps/api/event";
import type { LargeFile, SpaceCategory, SpaceChange, SpaceEntry, SpaceProgress, SpaceSummary, SpaceView, Tab } from "../lib/types";
import { useData } from "../state";
import { api, inTauri } from "../lib/api";
import { ago, size, thousands } from "../lib/format";
import { fitTiles } from "../lib/treemap";
import { Bar, Card, Eyebrow } from "../components/ui";
import { ArrowUp, ArrowUpRight, FolderOpen, Refresh } from "../components/icons";

const COLORS: Record<SpaceCategory, string> = {
  games: "var(--mint)",
  appdata: "var(--lavender)",
  apps: "var(--sky)",
  system: "var(--butter)",
  media: "var(--rose-tint)",
  downloads: "var(--peach)",
  dev: "var(--pink)",
  user: "var(--lilac)",
  other: "var(--mist)",
  unreadable: "var(--haze)",
};

const MiB = 1024 ** 2;
/** Where the list of big files starts. */
const BIG_FILE = 100 * MiB;
/** The Easy wins card shows once node_modules folders hold this much. */
const NODE_MODULES_HINT = 512 * MiB;
/** Seconds after which opening the tab refreshes the scan by itself. */
const STALE = 7 * 86400;
/** Smallest tile that still has room for a name and a size. */
const TILE = { w: 92, h: 60 };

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

function share(bytes: number, total: number): string {
  const pct = total > 0 ? (bytes / total) * 100 : 0;
  return pct >= 1 ? `${Math.round(pct)}%` : "<1%";
}

function windowsPath(letter: string, path: string[]): string {
  return `${letter}:\\${path.join("\\")}`;
}

export function Space({ go }: { go: (t: Tab) => void }) {
  const { report, config } = useData();
  const hasProjects = config.cleaner.project_roots.length > 0;
  const volumes = report?.volumes ?? [];
  const [letter, setLetter] = useState<string | null>(null);
  const vol = volumes.find((v) => v.letter === letter) ?? volumes.find((v) => v.letter === "C") ?? volumes[0];
  const drive = vol?.letter;

  const [path, setPath] = useState<string[]>([]);
  const [view, setView] = useState<SpaceView | null | undefined>();
  const [progress, setProgress] = useState<SpaceProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [large, setLarge] = useState<LargeFile[] | null>(null);
  const [hover, setHover] = useState<string | null>(null);
  const request = useRef(0);
  const autoScanned = useRef(new Set<string>());
  const scanning = progress != null;

  const load = useCallback(async () => {
    if (!drive) return;
    try {
      const mine = ++request.current;
      const data = await api.spaceView(drive, path);
      // A newer click already asked for another folder.
      if (mine !== request.current) return;
      setView(data);
      setHover(null);
      // A path the tree no longer has comes back as the root.
      if (data && data.path.length !== path.length) setPath(data.path);
    } catch (e) {
      setError(String(e));
    }
  }, [drive, path]);

  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    void load();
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

  // First visit to a drive with no scan, or only an old one: scan it. The old one stays on screen.
  useEffect(() => {
    if (!drive || view === undefined || scanning || autoScanned.current.has(drive)) return;
    if (view && (view.summary.letter !== drive || Date.now() / 1000 - view.summary.scannedAt < STALE)) return;
    const id = window.setTimeout(() => {
      autoScanned.current.add(drive);
      void scan();
    });
    return () => window.clearTimeout(id);
  }, [drive, view, scanning, scan]);

  const up = useCallback(() => setPath((p) => p.slice(0, -1)), []);

  // Backspace and the mouse's back button go up, like in Explorer.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Backspace" && !(e.target instanceof HTMLInputElement)) up();
    };
    const onMouse = (e: MouseEvent) => {
      if (e.button === 3) up();
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("mouseup", onMouse);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mouseup", onMouse);
    };
  }, [up]);

  const pickDrive = (l: string) => {
    if (l === drive) return;
    setLetter(l);
    setPath([]);
    setView(undefined);
    setLarge(null);
    setError(null);
  };

  const showLarge = async () => {
    if (!drive) return;
    try {
      setLarge((await api.spaceLargeFiles(drive, BIG_FILE)) ?? []);
    } catch (e) {
      setError(String(e));
    }
  };

  const openChange = (c: SpaceChange) => {
    setLarge(null);
    setPath(c.folder ? c.path : c.path.slice(0, -1));
  };

  const reveal = (p: string[]) => {
    if (drive) api.spaceReveal(drive, p).catch((e) => setError(String(e)));
  };

  const summary = view?.summary ?? null;
  const used = vol ? vol.totalBytes - vol.freeBytes : 0;

  let note = "";
  if (progress) note = `Reading... ${compactCount(progress.files)} files, ${size(progress.bytes)} so far`;
  else if (summary) note = `${compactCount(summary.files)} files, scanned ${ago(summary.scannedAt)}`;
  else if (view === null) note = "Not scanned yet";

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
          <div className="segmented small" role="group" aria-label="What to show">
            <button type="button" aria-pressed={!large} onClick={() => setLarge(null)}>
              Folders
            </button>
            <button type="button" aria-pressed={large != null} disabled={!summary} onClick={() => void showLarge()}>
              Biggest files
            </button>
          </div>
          {scanning ? (
            <button type="button" className="btn" style={{ height: 42 }} onClick={() => void api.spaceCancel()}>
              Stop
            </button>
          ) : (
            <button type="button" className="btn" style={{ height: 42, "--btn-fg": "var(--pink)" } as CSSProperties} onClick={() => void scan()}>
              <Refresh color="var(--pink)" />
              Rescan
            </button>
          )}
        </div>
      </div>

      <Card bg="var(--ground)" padding="24px 26px" gap={16} label={large ? "Biggest files" : "Folders"}>
        <div className="space-head">
          {large ? (
            <h2 className="b space-title">Biggest files on {drive}:</h2>
          ) : (
            <>
              <button type="button" className="round-btn" aria-label="Up one folder" title="Up one folder (Backspace)" disabled={!path.length} onClick={up}>
                <ArrowUp />
              </button>
              <Crumbs letter={drive ?? "C"} path={path} onPick={setPath} />
              <div className="space-total">
                <span className="b">{size(path.length ? (view?.bytes ?? 0) : used)}</span>
                <span className="m">{path.length ? "in this folder" : `used of ${size(vol?.totalBytes ?? 0)}`}</span>
              </div>
            </>
          )}
        </div>
        {error && (
          <div className="m" role="alert" style={{ fontSize: 12.5, color: "var(--rose)", fontWeight: 600 }}>
            {error}
          </div>
        )}
        {large ? (
          <LargeFiles files={large} letter={drive ?? "C"} onReveal={reveal} />
        ) : view ? (
          <>
            <div className="space-body">
              <EntryList view={view} hover={hover} onHover={setHover} onOpen={(n) => setPath([...view.path, n])} onReveal={(n) => reveal([...view.path, n])} />
              <Map view={view} hover={hover} onHover={setHover} onOpen={(n) => setPath([...view.path, n])} />
            </div>
            {!view.path.length && view.summary.bytes > view.summary.used * 1.02 && (
              <div className="m" style={{ fontSize: 11.5, lineHeight: 1.6 }}>
                The list adds up to {size(view.summary.bytes - view.summary.used)} more than is used. Windows stores many system
                files once and shows them in several folders, so Windows itself is smaller than it looks.
              </div>
            )}
          </>
        ) : (
          <div className="space-empty m">
            {scanning ? "Reading the drive. The list appears when the scan is done, usually within a minute." : view === null ? "No scan of this drive yet." : ""}
          </div>
        )}
      </Card>

      {!large && view && !view.path.length && view.since != null && (
        <Card bg="var(--ground)" padding="22px 26px" gap={12} flex="1.4 1 420px" label="What grew">
          <div className="card-head">
            <Eyebrow>What grew</Eyebrow>
            <span className="m" style={{ fontSize: 11 }}>since the scan {ago(view.since)}</span>
          </div>
          {view.grown.length ? (
            <div>
              {view.grown.map((c) => (
                <button key={c.path.join("\\")} type="button" className="grown-row" onClick={() => openChange(c)}>
                  <span className="b grown">+{size(c.delta)}</span>
                  <span style={{ minWidth: 0 }}>
                    <span className="ellipsis" style={{ display: "block", fontWeight: 600, fontSize: 14.5 }}>{c.path[c.path.length - 1]}</span>
                    <span className="m ellipsis" style={{ display: "block", fontSize: 11 }}>{windowsPath(drive ?? "C", c.path.slice(0, -1))}</span>
                  </span>
                </button>
              ))}
            </div>
          ) : (
            <div style={{ fontSize: 14, lineHeight: 1.5 }}>Nothing grew by more than 200 MB.</div>
          )}
        </Card>
      )}
      {!large && summary && !path.length && summary.nodeModules.bytes >= NODE_MODULES_HINT && (
        <Card bg="var(--butter)" padding="22px 26px" gap={10} flex="1 1 320px" label="Easy wins">
          <Eyebrow>Easy wins</Eyebrow>
          <div style={{ fontSize: 15, lineHeight: 1.5 }}>
            {summary.nodeModules.count} node_modules folders hold {size(summary.nodeModules.bytes)}.{" "}
            {hasProjects
              ? "The cleaner can take the ones in projects you have not touched lately."
              : "Tell fettle where your projects are, and the cleaner can take the ones you have not touched lately."}
          </div>
          <div>
            <button type="button" className="btn sm" onClick={() => go(hasProjects ? "cleaner" : "settings")}>
              <ArrowUpRight color="var(--butter)" />
              {hasProjects ? "Open cleaner" : "Choose project folders"}
            </button>
          </div>
        </Card>
      )}
    </>
  );
}

function Crumbs({ letter, path, onPick }: { letter: string; path: string[]; onPick: (p: string[]) => void }) {
  return (
    <nav className="b crumbs" aria-label="Folder path">
      <button type="button" className="crumb" onClick={() => onPick([])} disabled={!path.length}>
        {letter}:
      </button>
      {path.map((name, i) => (
        <span key={i} className="crumb-part">
          <span aria-hidden="true">/</span>
          <button type="button" className="crumb ellipsis" title={name} onClick={() => onPick(path.slice(0, i + 1))} disabled={i === path.length - 1}>
            {name}
          </button>
        </span>
      ))}
    </nav>
  );
}

/** What the grey line under a name says. */
function subline(e: SpaceEntry): string {
  if (e.hint) return e.hint;
  if (e.kind === "unreadable") return "System areas and other accounts' folders";
  if (e.files != null) return `${thousands(e.files)} file${e.files === 1 ? "" : "s"}`;
  return "File";
}

function EntryList({
  view,
  hover,
  onHover,
  onOpen,
  onReveal,
}: {
  view: SpaceView;
  hover: string | null;
  onHover: (name: string | null) => void;
  onOpen: (name: string) => void;
  onReveal: (name: string) => void;
}) {
  const list = useRef<HTMLUListElement>(null);
  const key = view.path.join("\\");
  useEffect(() => {
    list.current?.scrollTo(0, 0);
  }, [key]);

  if (!view.entries.length) return <div style={{ fontSize: 14.5 }}>This folder is empty.</div>;
  const total = view.entries.reduce((s, e) => s + e.bytes, 0);
  return (
    <ul className="entries" ref={list} onMouseLeave={() => onHover(null)}>
      {view.entries.map((e) => {
        const real = e.kind === "folder" || e.kind === "file";
        const body = (
          <>
            <span className="swatch" style={{ background: COLORS[e.category] }} aria-hidden="true" />
            <span className="entry-name">
              <span className="entry-title">
                <span className="ellipsis">{e.name}</span>
                {e.delta != null && (
                  <span className="m delta" title="Since the scan before">
                    {e.delta > 0 ? "+" : "-"}
                    {size(Math.abs(e.delta))}
                  </span>
                )}
              </span>
              <span className="entry-sub ellipsis" title={subline(e)}>{subline(e)}</span>
            </span>
            <span className="entry-size">
              <span className="b">{size(e.bytes)}</span>
              <span className="entry-share">
                <Bar pct={(e.bytes / total) * 100} />
                <span className="m">{share(e.bytes, total)}</span>
              </span>
            </span>
          </>
        );
        return (
          <li key={`${e.kind} ${e.name}`} className={hover === e.name ? "lit" : undefined} onMouseEnter={() => onHover(e.name)}>
            {e.kind === "folder" ? (
              <button type="button" className="entry" onClick={() => onOpen(e.name)}>
                {body}
              </button>
            ) : (
              <div className="entry">{body}</div>
            )}
            {real ? (
              <button type="button" className="round-btn quiet-btn" aria-label={`Show ${e.name} in Explorer`} title="Show in Explorer" onClick={() => onReveal(e.name)}>
                <FolderOpen size={17} />
              </button>
            ) : (
              <span className="round-gap" />
            )}
          </li>
        );
      })}
    </ul>
  );
}

function Map({
  view,
  hover,
  onHover,
  onOpen,
}: {
  view: SpaceView;
  hover: string | null;
  onHover: (name: string | null) => void;
  onOpen: (name: string) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [box, setBox] = useState({ w: 0, h: 0 });

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => setBox({ w: el.clientWidth, h: el.clientHeight });
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const { rects, shown } = useMemo(
    () =>
      box.w > 0
        ? fitTiles(view.entries.map((e) => e.bytes), { x: 0, y: 0, w: box.w, h: box.h }, TILE.w, TILE.h)
        : { rects: [], shown: 0 },
    [view, box],
  );
  const rest = view.entries.slice(shown);

  return (
    <div className="treemap" ref={ref} onMouseLeave={() => onHover(null)}>
      {rects.map((r, i) => {
        const pos = { left: r.x, top: r.y, width: r.w, height: r.h };
        if (i >= shown) {
          const bytes = rest.reduce((s, e) => s + e.bytes, 0);
          const name = rest.length === 1 ? rest[0].name : `${rest.length} smaller`;
          return (
            <div key="rest" className="tile-node" style={pos} title={`${name}, ${size(bytes)}`}>
              <span style={{ background: "var(--haze)" }}>
                {r.w >= TILE.w && r.h >= TILE.h && (
                  <>
                    <span className="b name">{name}</span>
                    <span className="m size">{size(bytes)}</span>
                  </>
                )}
              </span>
            </div>
          );
        }
        const e = view.entries[i];
        const lines = Math.max(0, Math.floor((r.h - 84) / 20));
        const body = (
          <span style={{ background: COLORS[e.category] }}>
            <span className="b name">{e.name}</span>
            <span className="m size">{size(e.bytes)}</span>
            {r.w >= 170 && lines > 0 && e.inside.length > 0 && (
              <span className="tile-inside">
                {e.inside.slice(0, lines).map(([name, bytes]) => (
                  <span key={name}>
                    <span className="ellipsis">{name}</span>
                    <span className="m">{size(bytes)}</span>
                  </span>
                ))}
              </span>
            )}
          </span>
        );
        const props = {
          className: `tile-node${hover === e.name ? " lit" : ""}${e.kind === "unreadable" ? " unreadable" : ""}`,
          style: pos,
          title: `${e.name}, ${size(e.bytes)}`,
          onMouseEnter: () => onHover(e.name),
        };
        // The list has the same folders for the keyboard and screen readers.
        return e.kind === "folder" ? (
          <button key={e.name} type="button" tabIndex={-1} aria-hidden="true" onClick={() => onOpen(e.name)} {...props}>
            {body}
          </button>
        ) : (
          <div key={`${e.kind} ${e.name}`} aria-hidden="true" {...props}>
            {body}
          </div>
        );
      })}
    </div>
  );
}

function LargeFiles({ files, letter, onReveal }: { files: LargeFile[]; letter: string; onReveal: (path: string[]) => void }) {
  if (!files.length) return <div style={{ fontSize: 14.5, padding: "8px 0" }}>No file on {letter}: is over 100 MB.</div>;
  return (
    <ul className="entries tall">
      {files.map((f) => {
        const name = f.path[f.path.length - 1];
        const folder = windowsPath(letter, f.path.slice(0, -1));
        return (
          <li key={f.path.join("\\")}>
            <div className="entry">
              <span className="swatch" style={{ background: COLORS[f.category] }} aria-hidden="true" />
              <span className="entry-name">
                <span className="entry-title">
                  <span className="ellipsis" title={name}>{name}</span>
                </span>
                <span className="entry-sub ellipsis" title={folder}>{folder}</span>
              </span>
              <span className="b" style={{ fontSize: 16, fontWeight: 700, flex: "none" }}>{size(f.bytes)}</span>
            </div>
            <button type="button" className="round-btn quiet-btn" aria-label={`Show ${name} in Explorer`} title="Show in Explorer" onClick={() => onReveal(f.path)}>
              <FolderOpen size={17} />
            </button>
          </li>
        );
      })}
    </ul>
  );
}
