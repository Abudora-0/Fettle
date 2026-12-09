# Performance

Budget from the brief:

- Idle (tray only, no window): under 15 MB private working set, about 0% CPU.
- Window open: under 120 MB total including WebView2.

Measure with:

```
npx tauri build --no-bundle
powershell -ExecutionPolicy Bypass -File scripts\measure-memory.ps1 -Tab space
```

The script starts `fettle.exe --tray`, waits, reads the private working set of fettle and every child process, launches a second copy (single instance opens the window in the first), measures again, closes the window with `WM_CLOSE` and measures once more.

## Results

| Date | Build | Idle (tray only) | CPU idle | Window open | After closing the window |
| --- | --- | --- | --- | --- | --- |
| 2026-12-07 | M1, release, LTO, opt-level s | **1.8 MB**, 1 process | 0% | **106.7 MB**, 7 processes | 4.0 MB, 1 process |
| 2026-12-07 | M2, debug, battery monitor running | **2.7 MB**, 1 process, 8 threads | 0.09 s CPU in 40 s | not measured | not measured |
| 2026-12-09 | M6, release, LTO, Overview tab | **2 MB**, 1 process | 0% | **109.1 MB**, 7 processes | 4.5 MB, 1 process |
| 2026-12-09 | M6, release, LTO, Space tab, C: tree loaded, every folder kept | 2 MB | 0% | **136.2 MB**, over budget | not measured |
| 2026-12-09 | M6, release, LTO off, Space tab, C: tree loaded, folders under 1 MB folded in | 2 MB | 0% | **104.4 MB**, 7 processes | 4.6 MB, 1 process |

Machine: Dell Latitude 3400, Windows 11 Pro 26300, 8 logical processors.

Notes:

- Closing the window destroys the WebView, and the WebView2 processes exit with it. The tray process keeps running.
- The window number includes the WebView2 browser, GPU, renderer and utility processes.
- Release exe size: 4.2 MB at M1, 4.7 MB at M6. fettle-helper.exe: 0.5 MB. Installer 1.9 MB, portable zip 2.4 MB.
- The Space tab holds the folder tree of the shown drive while the window is open. Keeping every folder of C: cost about 27 MB over the Overview tab and broke the budget. Folders under 1 MB can never get a tile, so they are folded into their parent's totals after a scan and when a cache is read; that brought the Space tab under the Overview number.
- `-Tab` picks the tab the window opens on (`fettle --tab <name>`). The script finds the window by title: `MainWindowHandle` can be the single instance plugin's hidden window, which once made the close step miss.
- Background work since M2: one monitor thread wakes on Windows power events (AC change, percent change) and every 30 s. Each wake is one `GetSystemPowerStatus` call; once a day it also reads the battery IOCTL for the history sample. No WMI in the tray agent.
- The M2 row is a debug build, so it is an upper bound. The next release measurement comes with M3.
- A full LTO release build takes about 30 minutes on this laptop. Use `cargo build` or `npm run tauri dev` for day to day work.

## Cleaner scan

Read-only scan of the real machine with `D:\Code` as the projects folder (51 node_modules folders, 15.5 GB of them stale, plus 259 old screenshots). Measured with the ignored `real_scan` test: `FETTLE_SCAN_ROOT=D:\Code cargo test -p fettle real_scan -- --ignored --nocapture`.

| Date | Build | Time | Found |
| --- | --- | --- | --- |
| 2026-12-07 | debug | 124.8 s | 15.5 GB |
| 2026-12-07 | release, LTO off | **28.8 s** | 15.5 GB |

Notes:

- The scan runs on its own rayon pool with cores minus 1 threads at below normal priority, and can be cancelled from the UI.
- Most of the time goes to sizing node_modules folders, which hold hundreds of thousands of small files. The release run also had a warm file cache from the debug run, so a cold first scan will be slower.
- `cargo test --release` with full LTO crashed rustc while compiling the `windows` crate (STATUS_STACK_BUFFER_OVERRUN). The timing run passed `--config profile.release.lto=false`. LTO changes exe size, not the speed of a file walk.

## Space scan

Full walk of each drive with the ignored test: `cargo test -p fettle real_scan -- --ignored --nocapture` (set `FETTLE_SCAN=D` for D:). Debug build, so the times are an upper bound.

| Date | Drive | Build | Files | Time | Private memory after | Cache file |
| --- | --- | --- | --- | --- | --- | --- |
| 2026-12-09 | C: (SK hynix SATA SSD) | debug | 636,050 | 51.3 s | 52 MB | 12.7 MB |
| 2026-12-09 | D: (Samsung SATA SSD) | debug | 1,326,717 | 29.1 s | 32 MB | 5.3 MB |

Notes:

- Memory is the whole test process after the scan: the folder tree plus whatever the walk left in the allocator. The tree is dropped when the main window closes, so it never counts against the idle budget. With WebView2 on top, C: is the case to check against the 120 MB window budget in M6.
- C: is slower per file than D: because it holds Windows: many small files in deep folders, some of them denied.
- The cache on C: is bigger than on D: despite fewer files because C: has far more folders (Windows, WinSxS) and the cache stores folders, not small files.
