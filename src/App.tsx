import { useEffect, useState, type CSSProperties } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import { inTauri } from "./lib/api";
import type { Tab } from "./lib/types";
import { size } from "./lib/format";
import { readyBytes, useData } from "./state";
import { Close, Gear, Logo, Maximize, Minimize } from "./components/icons";
import { Overview } from "./screens/Overview";
import { Battery } from "./screens/Battery";
import { Cleaner } from "./screens/Cleaner";
import { Memory } from "./screens/Memory";
import { Drives } from "./screens/Drives";
import { Space } from "./screens/Space";
import { Backup } from "./screens/Backup";
import { Settings } from "./screens/Settings";

const TABS: { id: Tab; label: string; color: string }[] = [
  { id: "overview", label: "Overview", color: "var(--lavender)" },
  { id: "battery", label: "Battery", color: "var(--mint)" },
  { id: "cleaner", label: "Cleaner", color: "var(--butter)" },
  { id: "memory", label: "Memory", color: "var(--lime)" },
  { id: "drives", label: "Drives", color: "var(--sky)" },
  { id: "space", label: "Space", color: "var(--pink)" },
  { id: "backup", label: "Backup", color: "var(--peach)" },
  { id: "settings", label: "Settings", color: "var(--white)" },
];

function initialTab(): Tab {
  const t = window.__FETTLE__?.tab;
  return TABS.some((x) => x.id === t) ? (t as Tab) : "overview";
}

export function App() {
  const [tab, setTab] = useState<Tab>(initialTab);

  useEffect(() => {
    if (!inTauri) return;
    const off = listen<Tab>("navigate", (e) => setTab(e.payload));
    return () => {
      off.then((fn) => fn());
    };
  }, []);

  // Ctrl+1 to Ctrl+8 switch tabs.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.altKey || e.shiftKey) return;
      const t = TABS[Number(e.key) - 1];
      if (!t) return;
      e.preventDefault();
      setTab(t.id);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // A new tab starts at its top.
  useEffect(() => {
    window.scrollTo(0, 0);
  }, [tab]);

  const metrics = useTabMetrics();
  const active = TABS.find((t) => t.id === tab)!;
  const index = TABS.indexOf(active);

  return (
    <div className="shell">
      <TopBar />
      <nav className="tabs" aria-label="Sections">
        {TABS.map((t, i) => (
          <button
            key={t.id}
            type="button"
            className={`tab${t.id === "settings" ? " settings" : ""}`}
            aria-current={t.id === tab ? "page" : undefined}
            aria-label={t.id === "settings" ? t.label : undefined}
            title={`${t.label} (Ctrl+${i + 1})`}
            style={{ "--tab": t.color, zIndex: TABS.length - 1 - i } as CSSProperties}
            onClick={() => setTab(t.id)}
          >
            {t.id === "settings" && <Gear />}
            <span className="tab-label">{t.label}</span>
            {t.id !== tab && metrics[t.id] && <span className="metric">{metrics[t.id]}</span>}
          </button>
        ))}
      </nav>
      <main
        className={`panel${index === 0 ? " first" : ""}${index === TABS.length - 1 ? " last" : ""}`}
        style={{ "--panel": active.color } as CSSProperties}
      >
        {tab === "overview" && <Overview go={setTab} />}
        {tab === "battery" && <Battery />}
        {tab === "cleaner" && <Cleaner />}
        {tab === "memory" && <Memory />}
        {tab === "drives" && <Drives />}
        {tab === "backup" && <Backup />}
        {tab === "space" && <Space go={setTab} />}
        {tab === "settings" && <Settings />}
      </main>
    </div>
  );
}

function useTabMetrics(): Partial<Record<Tab, string>> {
  const { battery, drives, report, cleaner } = useData();
  const ready = readyBytes(cleaner.report);
  const warnings = drives?.filter((d) => d.status === "warning" || d.status === "failing").length ?? 0;
  const system = report?.volumes.find((v) => v.letter === "C") ?? report?.volumes[0];
  return {
    battery: battery?.healthPct != null ? `${Math.round(battery.healthPct)}%` : undefined,
    cleaner: cleaner.phase ? "scanning" : ready != null ? size(ready) : undefined,
    drives: drives ? (warnings ? `${warnings} warning${warnings > 1 ? "s" : ""}` : "all healthy") : undefined,
    space: system ? `${size(system.freeBytes)} free` : undefined,
  };
}

function TopBar() {
  const win = inTauri ? getCurrentWindow() : null;
  return (
    <header className="topbar" data-tauri-drag-region>
      <div className="brand">
        <Logo />
        <span className="wordmark">fettle</span>
      </div>
      <div className="win-controls">
        <button type="button" className="win-btn" aria-label="Minimize" onClick={() => win?.minimize()}>
          <Minimize />
        </button>
        <button type="button" className="win-btn" aria-label="Maximize" onClick={() => win?.toggleMaximize()}>
          <Maximize />
        </button>
        <button type="button" className="win-btn" aria-label="Close to tray" onClick={() => win?.close()}>
          <Close />
        </button>
      </div>
    </header>
  );
}
