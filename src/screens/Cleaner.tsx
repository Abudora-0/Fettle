import { useState } from "react";
import { useData } from "../state";
import { size } from "../lib/format";
import { cleaner, type CleanGroup } from "../data/mock";
import { Card, Eyebrow, Switch } from "../components/ui";
import { Plus, Refresh, Trash } from "../components/icons";

export function Cleaner() {
  const { config, updateConfig } = useData();
  const [groups, setGroups] = useState<CleanGroup[]>(cleaner.groups);
  const [items, setItems] = useState<Record<string, boolean>>(() =>
    Object.fromEntries(cleaner.groups.flatMap((g) => g.items.map((i) => [i.path, g.checked && !i.active]))),
  );

  const selected = groups.filter((g) => g.checked).reduce((s, g) => s + g.bytes, 0);
  const toggleGroup = (id: string) => setGroups((gs) => gs.map((g) => (g.id === id ? { ...g, checked: !g.checked } : g)));
  const rule = config.cleaner.custom_rules[0];

  return (
    <>
      <div className="col" style={{ flex: "1.5 1 560px" }}>
        <Card bg="var(--ground)" padding="28px" label="Scan results">
          <div className="card-head" style={{ gap: 12 }}>
            <div>
              <Eyebrow>Scan results</Eyebrow>
              <div className="note" style={{ marginTop: 6 }}>{cleaner.lastScan}</div>
            </div>
            <button type="button" className="btn sm">
              <Refresh color="var(--butter)" />
              Rescan
            </button>
          </div>
          <div>
            {groups.map((g, gi) => (
              <div key={g.id}>
                <label className="clean-group" style={gi > 0 ? { borderTop: "1.5px solid var(--line)" } : undefined}>
                  <input type="checkbox" className="check" checked={g.checked} onChange={() => toggleGroup(g.id)} />
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div className="b" style={{ fontSize: 21, fontWeight: 700 }}>{g.title}</div>
                    <div className="m" style={{ fontSize: 11.5, marginTop: 3, lineHeight: 1.5 }}>{g.detail}</div>
                  </div>
                  <div className="b" style={{ fontSize: 26, fontWeight: 800, flex: "none" }}>{(g.bytes / 1024 ** 3).toFixed(1)} GB</div>
                </label>
                {g.items.map((it) => (
                  <label key={it.path} className="clean-item">
                    <input
                      type="checkbox"
                      className="check sm"
                      checked={items[it.path] ?? false}
                      onChange={() => setItems((s) => ({ ...s, [it.path]: !s[it.path] }))}
                    />
                    <span className="m path">{it.path}</span>
                    {it.active && <span className="tag">Active, kept</span>}
                    <span className="m" style={{ fontSize: 11.5, flex: "none" }}>{it.ageDays} days</span>
                    <span className="m size">{size(it.bytes)}</span>
                  </label>
                ))}
                {g.more ? <div className="m" style={{ fontSize: 11.5, padding: "6px 0 6px 36px" }}>+ {g.more} more folders</div> : null}
              </div>
            ))}
          </div>
        </Card>
        <Card bg="var(--pink)" padding="22px 26px" gap={8} label="Always kept safe">
          <Eyebrow>Always kept safe</Eyebrow>
          <div style={{ fontSize: 14, lineHeight: 1.6 }}>
            The newest save of every game, Ren'Py persistent data, any project touched in the last{" "}
            {config.cleaner.active_project_days} days, and anything open in another program.
          </div>
        </Card>
      </div>

      <div className="col" style={{ flex: "1 1 340px" }}>
        <Card bg="var(--ink)" padding="28px" gap={12} className="on-ink" label="Ready to clean">
          <Eyebrow style={{ color: "var(--lavender)" }}>Ready to clean</Eyebrow>
          <div className="big" style={{ fontSize: 96, lineHeight: 0.9, letterSpacing: "-.03em", color: "var(--butter)" }}>
            {(selected / 1024 ** 3).toFixed(1)}
            <span className="unit" style={{ fontSize: 36, marginLeft: 6 }}>GB</span>
          </div>
          <div className="m" style={{ fontSize: 12, color: "var(--ground)" }}>selected of {size(cleaner.foundBytes)} found</div>
          <div style={{ marginTop: 6 }}>
            <button type="button" className="btn light block" style={{ height: 58, fontSize: 18 }} disabled={selected === 0}>
              <Trash />
              Clean {size(selected)}
            </button>
          </div>
          <div className="setting" style={{ color: "var(--ground)", paddingBottom: 0 }}>
            <span style={{ fontSize: 15, fontWeight: 600 }}>Send to Recycle Bin</span>
            <Switch
              label="Send to Recycle Bin"
              checked={config.cleaner.recycle_bin}
              onChange={(v) => updateConfig((c) => ({ ...c, cleaner: { ...c.cleaner, recycle_bin: v } }))}
            />
          </div>
          <div className="m" style={{ fontSize: 11.5, color: "var(--lavender)" }}>
            {config.cleaner.recycle_bin
              ? "Nothing is deleted for good until you empty the bin."
              : "Permanent delete is on. Files will not go to the Recycle Bin."}
          </div>
        </Card>

        <Card bg="var(--lavender)" padding="26px" gap={12} label="Custom folder rule">
          <div className="card-head">
            <Eyebrow>Custom folder rule</Eyebrow>
            <span className="m" style={{ fontSize: 11 }}>
              {config.cleaner.custom_rules.length} rule{config.cleaner.custom_rules.length === 1 ? "" : "s"}
            </span>
          </div>
          {rule && (
            <div className="rule-box">
              <div className="m" style={{ fontSize: 12, overflowWrap: "anywhere" }}>{rule.path}</div>
              <div style={{ fontSize: 14, lineHeight: 1.4 }}>
                Older than {rule.older_than_days} days
                {rule.globs.length > 0 && `, only ${rule.globs.map((g) => g.replace("*", "")).join(" and ")}`}
              </div>
            </div>
          )}
          <div>
            <button type="button" className="btn outline" style={{ height: 46 }}>
              <Plus />
              Add a folder
            </button>
          </div>
        </Card>
      </div>
    </>
  );
}
