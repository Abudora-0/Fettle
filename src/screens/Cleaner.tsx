import { useEffect, useRef, useState } from "react";
import { useData } from "../state";
import { api } from "../lib/api";
import { ago, size, sizeParts } from "../lib/format";
import type { BigProgram, CleanGroup, CleanItem, Config, CustomRuleConfig, RecycleBin, ScanReport, Tool } from "../lib/types";
import { Card, ConfirmButton, Eyebrow, Stepper, Switch } from "../components/ui";
import { Plus, Refresh, Trash } from "../components/icons";

const SHOWN = 4;
const RULE_DAYS = [7, 14, 30, 60, 90, 180, 365];

function defaultSelection(report: ScanReport | null, askPerProject: boolean): Set<string> {
  const ids = new Set<string>();
  for (const g of report?.groups ?? []) {
    if (!g.checked || (askPerProject && g.id === "node_modules")) continue;
    for (const i of g.items) if (!i.kept) ids.add(i.id);
  }
  return ids;
}

function folderName(path: string): string {
  return path.split("\\").filter(Boolean).pop() ?? path;
}

export function Cleaner() {
  const { config, updateConfig, cleaner } = useData();
  const { report, phase, scan, setReport } = cleaner;
  const [sel, setSel] = useState<{ at: number; ids: Set<string> } | null>(null);
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState<"clean" | "undo" | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [message, setMessage] = useState<{ text: string; undo?: boolean; error?: boolean; details?: string[] } | null>(null);
  const lastAuto = useRef(0);

  // Scan on first visit, and again after an undo cleared the old results.
  useEffect(() => {
    if (report || phase || Date.now() - lastAuto.current < 10_000) return;
    lastAuto.current = Date.now();
    void scan();
  }, [report, phase, scan]);

  const ids = report && sel?.at === report.finishedAt ? sel.ids : defaultSelection(report, config.cleaner.ask_per_project);
  const change = (fn: (s: Set<string>) => void) => {
    if (!report) return;
    const next = new Set(ids);
    fn(next);
    setSel({ at: report.finishedAt, ids: next });
    setConfirm(false);
  };

  const all = report?.groups.flatMap((g) => g.items) ?? [];
  const chosen = all.filter((i) => ids.has(i.id) && !i.kept);
  const selected = chosen.reduce((s, i) => s + i.bytes, 0);
  const [big, unit] = sizeParts(selected);
  const recycle = config.cleaner.recycle_bin;
  const safe = report?.groups.filter((g) => g.checked) ?? [];
  const yours = report?.groups.filter((g) => !g.checked) ?? [];
  const drives = perDrive(all.filter((i) => !i.kept));

  const clean = async () => {
    if (!recycle && !confirm) {
      setConfirm(true);
      return;
    }
    setConfirm(false);
    setBusy("clean");
    setMessage(null);
    try {
      const r = await api.cleanerClean(chosen.map((i) => i.id));
      setReport(r.report);
      const where =
        r.removedBytes === 0
          ? "moved to the Recycle Bin"
          : r.removedBytes === r.cleanedBytes
            ? "deleted for good"
            : `${size(r.removedBytes)} of caches deleted and the rest in the Recycle Bin`;
      const busyFiles = r.inUse ? ` ${r.inUse} file${r.inUse === 1 ? " is" : "s are"} open in a program and stayed.` : "";
      const free = r.drive && r.freeBytes != null ? ` ${r.drive} now has ${size(r.freeBytes)} free.` : "";
      setMessage({
        text: (r.cleanedCount > 0 ? `Cleaned ${size(r.cleanedBytes)}, ${where}.${free}` : "Nothing was cleaned.") + busyFiles,
        undo: r.canUndo,
        error: r.failures.length > 0 && r.cleanedCount === 0,
        details: r.failures.slice(0, 3).map((f) => `Skipped ${f.path}: ${f.reason}`),
      });
    } catch (e) {
      setMessage({ text: String(e), error: true });
    } finally {
      setBusy(null);
    }
  };

  const undo = async () => {
    setBusy("undo");
    try {
      const u = await api.cleanerUndo();
      setMessage({ text: `Put back ${u.restored} item${u.restored === 1 ? "" : "s"}${u.missing ? `, ${u.missing} were no longer in the bin` : ""}.` });
      // Restored files are back on disk, so the old results no longer hold.
      setReport(null);
      void scan();
    } catch (e) {
      setMessage({ text: String(e), error: true });
    } finally {
      setBusy(null);
    }
  };

  return (
    <>
      <div className="col" style={{ flex: "1.5 1 560px" }}>
        <Card bg="var(--ground)" padding="28px" label="Scan results">
          <div className="card-head" style={{ gap: 12 }}>
            <div>
              <Eyebrow>Scan results</Eyebrow>
              <div className="note" style={{ marginTop: 6 }} aria-live="polite">
                {phase
                  ? `Scanning ${phase === "starting" ? "" : phase}...`
                  : report
                    ? `last scan ${ago(report.finishedAt)} · ${Math.max(1, Math.round(report.tookMs / 1000))} s${report.cancelled ? " · stopped early" : ""}`
                    : "not scanned yet"}
              </div>
            </div>
            {phase ? (
              <button type="button" className="btn sm" onClick={cleaner.cancel}>
                Stop
              </button>
            ) : (
              <button type="button" className="btn sm" onClick={() => void scan()} disabled={busy != null}>
                <Refresh color="var(--butter)" />
                Rescan
              </button>
            )}
          </div>
          {drives.length > 0 && (
            <div className="pills">
              {drives.map(([drive, bytes]) => (
                <span className="pill on-white" key={drive}>
                  {drive} {size(bytes)} found
                </span>
              ))}
            </div>
          )}
          {!report && !phase && <div style={{ padding: "16px 0", fontSize: 14 }}>No results yet.</div>}
          {[
            { title: "Safe to clean", hint: "Ticked for you. All of it comes back by itself or is plain junk.", groups: safe },
            { title: "Your call", hint: "Not ticked. Open a group and pick what you no longer need.", groups: yours },
          ].map(
            (section) =>
              section.groups.length > 0 && (
                <div key={section.title}>
                  <div className="clean-section">
                    <h2 className="b">{section.title}</h2>
                    <span className="note">{section.hint}</span>
                  </div>
                  {section.groups.map((g, gi) => (
                    <GroupRows
                      key={g.id}
                      group={g}
                      first={gi === 0}
                      ids={ids}
                      expanded={!!expanded[g.id]}
                      onExpand={() => setExpanded((s) => ({ ...s, [g.id]: !s[g.id] }))}
                      change={change}
                    />
                  ))}
                </div>
              ),
          )}
        </Card>
        <Card bg="var(--pink)" padding="22px 26px" gap={8} label="Always kept safe">
          <Eyebrow>Always kept safe</Eyebrow>
          <div style={{ fontSize: 14, lineHeight: 1.6 }}>
            Your documents, photos, sign-ins and bookmarks, the newest save of every game, any project touched in the last{" "}
            {config.cleaner.active_project_days} days, and anything a program has open. fettle never follows links out of a
            folder and never deletes inside Windows or program folders.
          </div>
        </Card>
      </div>

      <div className="col" style={{ flex: "1 1 340px" }}>
        <Card bg="var(--ink)" padding="28px" gap={12} className="on-ink" label="Ready to clean">
          <Eyebrow style={{ color: "var(--lavender)" }}>Ready to clean</Eyebrow>
          <div className="big" style={{ fontSize: 96, lineHeight: 0.9, letterSpacing: "-.03em", color: "var(--butter)" }}>
            {big}
            <span className="unit" style={{ fontSize: 36, marginLeft: 6 }}>{unit}</span>
          </div>
          <div className="m" style={{ fontSize: 12, color: "var(--ground)" }}>
            selected of {size(report?.foundBytes ?? 0)} found
          </div>
          <div style={{ marginTop: 6 }}>
            <button
              type="button"
              className="btn light block"
              style={{ height: 58, fontSize: 18 }}
              disabled={selected === 0 || busy != null || phase != null}
              onClick={() => void clean()}
            >
              <Trash />
              {busy === "clean"
                ? "Cleaning..."
                : recycle
                  ? `Clean ${size(selected)}`
                  : confirm
                    ? "Click again to delete for good"
                    : `Delete ${size(selected)} for good`}
            </button>
          </div>
          {message && (
            <div style={{ fontSize: 13.5, lineHeight: 1.5, color: message.error ? "var(--pink)" : "var(--ground)" }} role="status">
              {message.text}{" "}
              {message.undo && (
                <button type="button" className="link-btn" onClick={() => void undo()} disabled={busy != null}>
                  {busy === "undo" ? "Undoing..." : "Undo"}
                </button>
              )}
              {message.details?.map((d) => (
                <div key={d} className="m" style={{ fontSize: 11, marginTop: 4, overflowWrap: "anywhere" }}>
                  {d}
                </div>
              ))}
            </div>
          )}
          <div className="setting" style={{ color: "var(--ground)", paddingBottom: 0 }}>
            <span style={{ fontSize: 15, fontWeight: 600 }}>Send to Recycle Bin</span>
            <Switch
              label="Send to Recycle Bin"
              checked={recycle}
              onChange={(v) => {
                setConfirm(false);
                updateConfig((c) => ({ ...c, cleaner: { ...c.cleaner, recycle_bin: v } }));
              }}
            />
          </div>
          <div className="m" style={{ fontSize: 11.5, color: "var(--lavender)" }}>
            {recycle
              ? "Files go to the Recycle Bin. Caches, temporary files and crash reports are deleted outright, or no space would come free."
              : "Permanent delete is on. Files will not go to the Recycle Bin. Ren'Py saves still do."}
          </div>
        </Card>

        <BinsCard changed={message?.text} />
        <WindowsCard />
        <ProgramsCard />

        <RulesCard config={config} updateConfig={updateConfig} />
      </div>
    </>
  );
}

function GroupRows({
  group: g,
  first,
  ids,
  expanded,
  onExpand,
  change,
}: {
  group: CleanGroup;
  first: boolean;
  ids: Set<string>;
  expanded: boolean;
  onExpand: () => void;
  change: (fn: (s: Set<string>) => void) => void;
}) {
  const selectable = g.items.filter((i) => !i.kept);
  const on = selectable.filter((i) => ids.has(i.id)).length;
  const allOn = selectable.length > 0 && on === selectable.length;
  // A safe group stays folded until asked, a group to pick from shows its biggest few.
  const preview = g.checked && g.permanent ? 0 : SHOWN;
  const shown = g.showItems ? (expanded ? g.items : g.items.slice(0, preview)) : [];
  const hidden = g.showItems ? g.items.length - shown.length : 0;

  return (
    <div>
      <label className="clean-group" style={first ? undefined : { borderTop: "1.5px solid var(--line)" }}>
        <input
          type="checkbox"
          className="check"
          checked={allOn}
          disabled={selectable.length === 0}
          ref={(el) => {
            if (el) el.indeterminate = on > 0 && !allOn;
          }}
          onChange={() => change((s) => selectable.forEach((i) => (allOn ? s.delete(i.id) : s.add(i.id))))}
        />
        <div style={{ flex: 1, minWidth: 0 }}>
          <div className="b" style={{ fontSize: 21, fontWeight: 700 }}>{g.title}</div>
          <div className="m" style={{ fontSize: 11.5, marginTop: 3, lineHeight: 1.5 }}>{g.detail}</div>
          {g.errors.map((e) => (
            <div key={e} className="m" style={{ fontSize: 11.5, marginTop: 3, color: "var(--rose)", fontWeight: 600 }}>
              Skipped {e}
            </div>
          ))}
        </div>
        <div className="b" style={{ fontSize: 26, fontWeight: 800, flex: "none" }}>{size(g.bytes)}</div>
      </label>
      {shown.map((it) => (
        <ItemRow key={it.id} item={it} group={g.id} checked={ids.has(it.id)} onToggle={() => change((s) => (s.has(it.id) ? s.delete(it.id) : s.add(it.id)))} />
      ))}
      {hidden > 0 || (expanded && g.items.length > preview) ? (
        <button type="button" className="link-btn m more-btn" onClick={onExpand}>
          {expanded ? "Show fewer" : preview === 0 ? `Show what is in it (${g.items.length})` : `+ ${hidden} more`}
        </button>
      ) : null}
    </div>
  );
}

function ItemRow({ item, group, checked, onToggle }: { item: CleanItem; group: string; checked: boolean; onToggle: () => void }) {
  const label =
    group === "renpy"
      ? `${folderName(item.path)} · ${item.count} save${item.count === 1 ? "" : "s"}`
      : (item.label ?? item.path);
  return (
    <label className="clean-item">
      <input type="checkbox" className="check sm" checked={checked && !item.kept} disabled={!!item.kept} onChange={onToggle} />
      <span className="m path" title={item.path}>{label}</span>
      {item.kept && <span className="tag">{item.kept}</span>}
      {item.ageDays != null && <span className="m" style={{ fontSize: 11.5, flex: "none" }}>{item.ageDays} days</span>}
      <span className="m size">{size(item.bytes)}</span>
    </label>
  );
}

/** Bytes found per drive, biggest first. */
function perDrive(items: CleanItem[]): [string, number][] {
  const out = new Map<string, number>();
  for (const i of items) {
    const drive = i.path.slice(0, 2).toUpperCase();
    out.set(drive, (out.get(drive) ?? 0) + i.bytes);
  }
  return [...out].filter(([, bytes]) => bytes > 0).sort((a, b) => b[1] - a[1]);
}

function BinsCard({ changed }: { changed?: string }) {
  const [bins, setBins] = useState<RecycleBin[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Cleaning moves things into the bin, so ask again after each message.
  useEffect(() => {
    api.recycleBins().then(setBins).catch(console.warn);
  }, [changed]);

  if (!bins?.length) return null;
  return (
    <Card bg="var(--mint)" padding="24px 26px" gap={10} label="Recycle Bin">
      <Eyebrow>Recycle Bin</Eyebrow>
      {bins.map((b) => (
        <div className="tool-row" key={b.letter}>
          <span>
            <b>{b.letter}:</b> {size(b.bytes)} in {b.count} item{b.count === 1 ? "" : "s"}
          </span>
          <ConfirmButton
            confirm="Delete for good?"
            onConfirm={() => void api.recycleBinEmpty(b.letter).then(setBins).catch((e) => setError(String(e)))}
          >
            Empty
          </ConfirmButton>
        </div>
      ))}
      {error && <div className="note" role="status">{error}</div>}
    </Card>
  );
}

const WINDOWS_TOOLS: { tool: Tool; title: string; about: string; button: string }[] = [
  {
    tool: { name: "diskCleanup" },
    title: "Old updates and Windows copies",
    about: "Opens Disk Cleanup. Choose Clean up system files, then tick what to remove.",
    button: "Open",
  },
  {
    tool: { name: "shrinkWindows" },
    title: "Replaced system files",
    about: "Shrinks the WinSxS folder. Takes a few minutes and is safe.",
    button: "Run",
  },
  {
    tool: { name: "hibernateOff" },
    title: "Hibernation file",
    about: "Frees hiberfil.sys, several GB. Hibernate and fast startup go away until turned on again.",
    button: "Turn off",
  },
];

function WindowsCard() {
  const [note, setNote] = useState<string | null>(null);
  const run = (tool: Tool) => {
    setNote(null);
    api
      .toolRun(tool)
      .then(() => setNote("Started. It runs in its own window."))
      .catch((e) => setNote(String(e)));
  };
  return (
    <Card bg="var(--sky)" padding="24px 26px" gap={14} label="Windows files">
      <Eyebrow>Windows' own files</Eyebrow>
      {WINDOWS_TOOLS.map((t) => (
        <div className="tool-row" key={t.title}>
          <div>
            <div className="tool-title">{t.title}</div>
            <div className="tool-about">{t.about}</div>
          </div>
          <button type="button" className="btn xs" onClick={() => run(t.tool)}>
            {t.button}
          </button>
        </div>
      ))}
      <div className="note" role="status">
        {note ?? "These use Windows' tools and ask for permission first."}{" "}
        <button type="button" className="link-btn" onClick={() => run({ name: "hibernateOn" })}>
          Turn hibernation back on
        </button>
      </div>
    </Card>
  );
}

function ProgramsCard() {
  const [programs, setPrograms] = useState<BigProgram[]>([]);
  useEffect(() => {
    api.bigPrograms().then(setPrograms).catch(console.warn);
  }, []);

  if (!programs.length) return null;
  return (
    <Card bg="var(--peach)" padding="24px 26px" gap={8} label="Biggest programs">
      <Eyebrow>Biggest programs</Eyebrow>
      {programs.map((p) => (
        <div className="tool-row" key={p.name}>
          <span style={{ minWidth: 0, fontSize: 14 }}>{p.name}</span>
          <b style={{ flex: "none" }}>{p.bytes != null ? size(p.bytes) : ""}</b>
        </div>
      ))}
      <div className="note">Sizes are what each installer reported.</div>
      <div>
        <button type="button" className="btn xs" onClick={() => void api.openUninstall().catch(console.warn)}>
          Uninstall in Windows
        </button>
      </div>
    </Card>
  );
}

function RulesCard({ config, updateConfig }: { config: Config; updateConfig: (fn: (c: Config) => Config) => void }) {
  const rules = config.cleaner.custom_rules;
  const setRules = (fn: (r: CustomRuleConfig[]) => CustomRuleConfig[]) =>
    updateConfig((c) => ({ ...c, cleaner: { ...c.cleaner, custom_rules: fn(c.cleaner.custom_rules) } }));
  const edit = (i: number, patch: Partial<CustomRuleConfig>) => setRules((r) => r.map((x, j) => (j === i ? { ...x, ...patch } : x)));

  const add = async () => {
    const path = await api.pickFolder().catch(() => null);
    if (path && !rules.some((r) => r.path.toLowerCase() === path.toLowerCase())) {
      setRules((r) => [...r, { path, older_than_days: 60, globs: [] }]);
    }
  };

  return (
    <Card bg="var(--lavender)" padding="26px" gap={12} label="Custom folder rules">
      <div className="card-head">
        <Eyebrow>Custom folder rule</Eyebrow>
        <span className="m" style={{ fontSize: 11 }}>
          {rules.length} rule{rules.length === 1 ? "" : "s"}
        </span>
      </div>
      {rules.map((rule, i) => (
        <div className="rule-box" key={rule.path}>
          <div className="m" style={{ fontSize: 12, overflowWrap: "anywhere" }}>{rule.path}</div>
          <div className="limit-row">
            <span>Older than</span>
            <Stepper
              className="raised"
              label="Older than"
              value={`${rule.older_than_days} days`}
              onStep={(dir) => {
                const at = RULE_DAYS.findIndex((d) => d >= rule.older_than_days);
                const idx = Math.max(0, Math.min(RULE_DAYS.length - 1, (at < 0 ? RULE_DAYS.length - 1 : at) + dir));
                edit(i, { older_than_days: RULE_DAYS[idx] });
              }}
              canDown={rule.older_than_days > RULE_DAYS[0]}
              canUp={rule.older_than_days < RULE_DAYS[RULE_DAYS.length - 1]}
              less="Fewer days"
              more="More days"
            />
          </div>
          <GlobInput value={rule.globs} onCommit={(globs) => edit(i, { globs })} />
          <div>
            <button type="button" className="link-btn" onClick={() => setRules((r) => r.filter((_, j) => j !== i))}>
              Remove rule
            </button>
          </div>
        </div>
      ))}
      {rules.length > 0 && (
        <div className="m" style={{ fontSize: 11 }}>
          Only files are removed, never folders. Rescan to see what a rule finds.
        </div>
      )}
      <div>
        <button type="button" className="btn outline" style={{ height: 46 }} onClick={() => void add()}>
          <Plus />
          Add a folder
        </button>
      </div>
    </Card>
  );
}

/** Text field for "*.exe, *.msi". Saves on blur or Enter, not on every key. */
function GlobInput({ value, onCommit }: { value: string[]; onCommit: (globs: string[]) => void }) {
  const [text, setText] = useState(value.join(", "));
  const commit = () => {
    const globs = text
      .split(/[,\s]+/)
      .map((g) => g.trim())
      .filter(Boolean)
      .map((g) => (g.startsWith(".") ? `*${g}` : g));
    if (globs.join() !== value.join()) onCommit(globs);
    setText(globs.join(", "));
  };
  return (
    <label className="field-row">
      <span>Only</span>
      <input
        type="text"
        className="field"
        value={text}
        placeholder="all files, or *.exe, *.zip"
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => e.key === "Enter" && commit()}
        spellCheck={false}
      />
    </label>
  );
}
