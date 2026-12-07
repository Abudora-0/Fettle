import { useEffect, useState } from "react";

/** Runs fn now and then every `ms` while mounted. Pass null to fetch once. */
export function usePoll<T>(fn: () => Promise<T>, ms: number | null): T | undefined {
  const [value, setValue] = useState<T>();

  useEffect(() => {
    let alive = true;
    const run = () =>
      fn()
        .then((v) => alive && setValue(v))
        .catch((e) => console.warn(e));
    run();
    const id = ms ? window.setInterval(run, ms) : undefined;
    return () => {
      alive = false;
      if (id) window.clearInterval(id);
    };
    // fn is a stable module function in every caller.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ms]);

  return value;
}
