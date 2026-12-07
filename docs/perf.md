# Performance

Budget from the brief:

- Idle (tray only, no window): under 15 MB private working set, about 0% CPU.
- Window open: under 120 MB total including WebView2.

Measure with:

```
npx tauri build --no-bundle
powershell -ExecutionPolicy Bypass -File scripts\measure-memory.ps1
```

The script starts `fettle.exe --tray`, waits, reads the private working set of fettle and every child process, launches a second copy (single instance opens the window in the first), measures again, closes the window with `WM_CLOSE` and measures once more.

## Results

| Date | Build | Idle (tray only) | CPU idle | Window open | After closing the window |
| --- | --- | --- | --- | --- | --- |
| 2026-12-07 | M1, release, LTO, opt-level s | **1.8 MB**, 1 process | 0% | **106.7 MB**, 7 processes | 4.0 MB, 1 process |
| 2026-12-07 | M2, debug, battery monitor running | **2.7 MB**, 1 process, 8 threads | 0.09 s CPU in 40 s | not measured | not measured |

Machine: Dell Latitude 3400, Windows 11 Pro 26300, 8 logical processors.

Notes:

- Closing the window destroys the WebView, and the WebView2 processes exit with it. The tray process keeps running.
- The window number includes the WebView2 browser, GPU, renderer and utility processes.
- Release exe size: 4.2 MB.
- Background work since M2: one monitor thread wakes on Windows power events (AC change, percent change) and every 30 s. Each wake is one `GetSystemPowerStatus` call; once a day it also reads the battery IOCTL for the history sample. No WMI in the tray agent.
- The M2 row is a debug build, so it is an upper bound. The next release measurement comes with M3.
- A full LTO release build takes about 30 minutes on this laptop. Use `cargo build` or `npm run tauri dev` for day to day work.
