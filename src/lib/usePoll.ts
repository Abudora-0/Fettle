import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { inTauri } from "./api";

/** Runs fn now, then every `ms` and on each `event` from Rust while mounted. Pass null to skip the timer. */
export function usePoll<T>(fn: () => Promise<T>, ms: number | null, event?: string): T | undefined {
  const [value, setValue] = useState<T>();

  useEffect(() => {
    let alive = true;
    const run = () =>
      fn()
        .then((v) => alive && setValue(v))
        .catch((e) => console.warn(e));
    run();
    const id = ms ? window.setInterval(run, ms) : undefined;
    const unlisten = event && inTauri ? listen(event, run) : undefined;
    return () => {
      alive = false;
      if (id) window.clearInterval(id);
      unlisten?.then((off) => off());
    };
    // fn is a stable module function in every caller.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ms, event]);

  return value;
}
