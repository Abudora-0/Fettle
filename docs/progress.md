# Progress

## M0 spike (done)

- Tauri 2 skeleton: tray agent with no window at start, main window and flyout created on demand and destroyed on close, exit prevented when the last window closes.
- Single instance, autostart (`--tray`) and notification plugins wired.
- Battery: `GetSystemPowerStatus` plus the battery class IOCTLs, `root\wmi` as fallback. Works without admin.
- Dell charge limit probe: BIOS WMI namespace found, classes need admin, no cctk. Provider trait, Dell value mapping and range checks in place.
- Drives: volumes, volume to disk mapping, `MSFT_PhysicalDisk`. Reliability counters need admin.
- `fettle.exe --spike` dumps everything as JSON. Findings in `docs/dell-spike.md`.

## M1 shell (done)

- Tokens in `src/styles/tokens.css`, bundled variable fonts, folder tab layout with per tab colors, active tab taller, square panel corner on the first and last tab.
- Screens: Overview, Battery, Cleaner, Drives, Space, Settings, tray flyout. Tab labels show live metrics.
- Battery and drive basics are live already; cleaner and space use the design's mock data.
- Settings persist to `%APPDATA%\fettle\config.toml`. Start with Windows drives the autostart plugin.
- Themed checkboxes, switches, stepper and scrollbars. Real buttons, visible focus ring, reduced motion respected.

### Differences from the design reference

Compared side by side in a 1280 wide viewport.

- Battery: the design shows "Lenovo, detected" and "Lenovo conservation"; fettle shows the real vendor ("Dell, detected", "Dell BIOS").
- Battery: on real hardware the capacity chart says "Building history" until M2 records daily samples. Cycle count shows "Cycles not reported" on this Dell.
- Battery: the time to the alert uses the live charge rate; the design's 42 min is a mock value.
- Window buttons are 44 x 36 (design 34 x 30) for the touch target rule.
- Flyout: drive tile number is 30 px instead of 34 px so "1 warning" fits on one line in the 420 px window.
- Settings: "Check for updates" copy says it is off and offline by default, since update checks are off unless enabled.
- Settings: "Old means older than" is a stepper with minus and plus, the design shows a static pill.
- Drives: stat tiles show "n/a, needs the helper" for power-on hours, reallocated and pending sectors on real hardware until M4.
- Space: tiles come from a squarified layout, so their arrangement differs from the hand drawn columns while sizes match.
- Notifications screen: these are Windows toasts (M2). Windows draws them, so colors and the top stripe cannot match.

## M2 battery (done)

- `fettle-helper.exe --serve --client-sid <SID>`: named pipe `\\.\pipe\fettle-helper-v1-<SID>`, DACL for that user only, remote clients rejected, first instance only, JSON lines with a version, 16 KiB line cap, whitelist of commands, exits after 60 s idle. Tested by hand: ping answers, unknown commands and extra fields are rejected, a second server and a malformed SID refuse to start.
- The app starts the helper through UAC only when the user asks to read or apply the charge limit, and checks that the pipe belongs to the `fettle-helper.exe` next to it before sending anything.
- Dell charge limit: reads mode, start and stop with their live bounds; writes in a safe order and reads back. Elevated probe results in `docs/dell-spike.md`.
- Daily capacity history in `%APPDATA%\fettle\history.json`, 24 months, monthly chart, wear per month after 30 days, and a pill when firmware rewrote the design capacity.
- Charge alerts: upper while charging, lower on battery, optional full; one toast per crossing with 2 point hysteresis; Snooze 10 min from the toast; pause for 1 hour from the tray (the menu item turns into "Resume alerts").
- Toasts through WinRT with fettle's own AppUserModelID, replacing tauri-plugin-notification.
- Battery screen: real history chart, draggable alert range (also keyboard), charge limit card with Off and Stop at N%, steppers for stop and start, Apply.

### Checked

- `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace` (43 tests), typecheck, lint, dash check: pass.
- Tray agent in debug: 2.7 MB private, history sample written on start.
- A real toast was shown once through `cargo test -p fettle real_toast -- --ignored`.
- Not done by me: answering the UAC prompt and writing the BIOS. That needs the owner (see below).

### Differences from the design reference

- Charge limit card: the button says "Read from BIOS" instead of "Set up helper", since the helper needs no install step. After reading, start and stop steppers appear under the Off / Stop at toggle; the design shows the toggle only, because Lenovo has a single fixed limit.
- The alert range thumbs can be dragged; the design draws them static.

## M3 cleaner (done)

- Scanners: node_modules of inactive projects under the configured project folders, old Ren'Py saves, old screenshots, and custom folder rules. Results come with sizes, ages and the reason anything is kept.
- Clean to the Recycle Bin (or permanently, with a second click), every path checked again right before deletion, junctions and placeholders never followed. Files open in another program are skipped and reported.
- Action log in `%LOCALAPPDATA%\fettle\logs\cleanup-YYYY-MM-DD.log`, one line per recycled, deleted, skipped or restored item.
- Undo of the last cleanup from the screen and from the "Cleaned 3.2 GB" toast, which also has "Open Recycle Bin".
- Scan progress, Stop, low priority scan threads, weekly reminder toast.
- Settings: project folders (native folder picker) and how long a project counts as active. Cleaner: add, edit and remove custom folder rules.
- Overview, flyout and the Cleaner tab show the real "ready to clean" number once a scan exists.

### Checked

- 22 cleaner tests, including: junctions are never crossed by the walk or by delete, a node_modules swapped for a junction after the scan is refused and the junction target survives, wrong shapes and protected folders are refused, drive roots cannot be rules, newest Ren'Py save and `persistent` stay, only selected ids are deleted.
- By hand: a real Recycle Bin round trip (`recycle_and_undo`), and a read only scan of this PC with `D:\Code` as a project folder: 44 stale node_modules (15.5 GB), 7 active kept, 259 old screenshots in OneDrive (41 MB), no Ren'Py games.
- In the preview: selection, group indeterminate state, clean, undo with rescan, permanent delete confirmation.

### Differences from the design reference

- The Rescan button turns into Stop while a scan runs.
- "+ N more folders" expands the list instead of being plain text.
- Active (kept) projects sort last, so they are usually inside "+ N more"; the group line says how many are kept.
- The custom folder rule card can edit the age with a stepper and the file types with a text field, and remove a rule. The design shows a static rule.
- Settings gains "Project folders" and "A project counts as active for" rows in Cleaner defaults.
- With permanent delete on, the big button reads "Delete N for good" and asks for a second click.

## M4 drives (done, live SMART read waits for the owner)

- Helper: `SmartRead` sends ATA SMART READ DATA, READ THRESHOLDS and RETURN STATUS through `IOCTL_ATA_PASS_THROUGH`, or reads the NVMe health log through `IOCTL_STORAGE_QUERY_PROPERTY`. `ReadSample` times one unbuffered read. `fettle-helper --probe-smart` dumps every disk for checking by hand.
- App: ATA attribute table with names, flags and thresholds; NVMe health log as a table; temperature, power on hours, reallocated and pending sectors, SSD wear, all merged with what Windows reports without admin rights.
- Status rules from the brief in Rust, one verdict per disk with a long reason for the screen, a short one for the toast and a few words for the flyout ("D: has sectors waiting").
- Background check 2 minutes after start and every 30 minutes, never prompting for admin. Toast "D: needs a look" with See details and Dismiss when a drive gets worse.
- Drives screen: Recheck reads SMART through the helper, the read test runs with progress and Stop, the attribute table shows real rows and when they were read.

### Checked

- `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace` (83 tests), typecheck, lint, dash check: pass.
- New tests: ATA parsing of the design's example drive (packed raw bytes, thresholds, flags), the threshold fallback when RETURN STATUS is missing, SSD life to wear, NVMe log parsing and warning bits, every status rule just above and at its limit, USB boxes without SMART stay No data, read test spots stay aligned and inside the disk, the helper refuses unaligned or oversized samples, and the pass through struct layouts match the SDK.
- Tray agent (debug build, `--tray`) ran 7 and 35 minutes without exiting, through the checks at 2 and 32 minutes and a full `cargo test` run alongside it. Private working set stayed about 2.8 MB around the first check. Two earlier test runs did end early; one ended when a test session was interrupted, the other is unexplained and did not happen again.
- Unelevated, the helper probe gets "Access is denied" for both SATA SSDs, as expected. The report on this laptop shows both as Healthy from Windows' verdict.
- In the preview: Recheck busy state, read test progress, Stop and result line, NVMe drive with a Wear tile.
- Not done by me: a real SMART read and read test, which need the UAC prompt (see below). This laptop has two SATA SSDs and no NVMe or USB drive, so the NVMe path is tested only with sample data.

### Differences from the design reference

- Recheck reads SMART through the helper, so it asks for admin rights the first time; it says "Checking..." while it runs, and an error shows under the heading.
- Before the first Recheck, stat tiles say "press Recheck" instead of a value.
- NVMe drives show a Wear tile in place of Reallocated and Pending, which NVMe does not have. Their SMART table lists the health log, with only Available spare using the Value and Limit columns.
- The read test tile shows "Reading spot N of 128" with a bar and Stop, then a result line and "Run again".

## M5 space map (done, MFT scan left for later)

- Parallel walk of a whole drive on the scan pool, below normal priority, with Stop. Never enters junctions, symlinks or mount points; online only cloud files count as 0.
- Squarified treemap laid out in Rust, two levels at a time, drill down by clicking, breadcrumb back. Colours by category. Small items merged into "N more", unseen used space as a dashed "Not readable" tile.
- "Find files over 1 GB" with Show in Explorer, Biggest folders (clickable), Easy wins card linking to the Cleaner when node_modules hold over 0.5 GB.
- Last scan per drive cached on disk; the overview and tray strip show the real top folders of C:.

### Checked

- Clippy, tests, typecheck, lint, dash check: pass. New tests: the walk builds a sorted tree and skips a junction, squarify fills the box with no overlap and no slivers, the two level layout and tail merge, categories, the cache round trip and a damaged cache, node_modules counting, the root only "Not readable" tile, large file filtering, and that Show in Explorer refuses paths the scan did not see.
- Real scans of both drives (see `docs/perf.md`): C: 636k files in 51 s, D: 1.33M files in 29 s, debug build. D: found 72 node_modules folders holding 17.6 GB.
- In the preview: the map, the large files list and back, Biggest folders, Easy wins.

### Differences from the design reference

- The Rescan button turns into Stop while a scan runs, and the scan line shows files and size counted so far.
- Crumbs are links back up the path.
- The Easy wins card counts all node_modules folders on the drive and says the Cleaner takes the ones in projects not touched lately; the design says "14 old node_modules folders".
- A dashed "Not readable" tile and, on C:, one line explaining why folders add up to more than the used space.

## M7 backup (done)

- New Backup tab: installed apps (CSV plus a winget reinstall file), bookmarks and extensions of Brave, Chrome, Edge, Vivaldi, Opera and Firefox, Wi-Fi names, and one way copies of chosen folders.
- Passwords: buttons that open each browser's own password page for its export, with a warning that the export is plain text. fettle never reads them.
- Backup place with free space, a warning when it is on the Windows drive, Back up now with Stop and progress, last backup summary, Open the backup folder, weekly backup from the tray (opt in) with a toast.

### Checked

- Clippy, tests, typecheck, lint, dash check: pass. New tests: CSV quoting, installed apps read from this PC, bookmark count and HTML export (nesting, escaping, empty roots left out), extension names from the default locale, folder target paths, overlap check, copy of new and changed files that never deletes and leaves no part files, stop before copying, snapshot names and pruning that leaves other folders alone, refusals before a run, and a full run into a temp folder.
- Real backup of this PC into a scratch folder (ignored test `real_backup`): 93 apps, winget file with 63 packages, Brave (173 bookmarks, 9 extensions), Edge (1 bookmark, 7 extensions), Firefox (bookmark backup, 5 extensions), 20 Wi-Fi names, in 125 s, almost all of it winget. The HTML files have the right structure. The scratch copy was deleted afterwards.
- In the preview: the screen, Back up now and its result, and all seven tabs on one row at the 980 px minimum width.

## M6 polish and ship (done)

- Helper install from Settings: one UAC prompt copies the helper to Program Files and adds a start task for this account; afterwards fettle starts it without a prompt and background drive checks read full SMART. Remove helper undoes both, an older copy shows "Needs an update". Drives screen copy says when Windows asks.
- Notifications: the four toasts of the design were built in M2 to M4 and match its text and buttons; checked again, nothing changed.
- Memory against the budget with the release build: idle 2 MB, window 104 to 109 MB depending on the tab, 4.5 MB after closing. The Space tab with C: loaded was 136 MB until folders under 1 MB were folded into their parents.
- `npm run release` builds the NSIS installer (per user, helper inside next to fettle.exe) and a portable zip (fettle.exe and fettle-helper.exe).
- README: what fettle does, install, the helper, release, memory script.

### Checked

- Clippy, tests, typecheck, lint, dash check. New tests: task XML (one user, highest rights, the installed path, no triggers, escaping), task name and install path, tree pruning keeps sizes, cache reads drop small folders.
- An ignored test creates the same task without elevation under a throwaway name, runs it, sees the helper pipe come up, and deletes it.
- The installer script lists fettle-helper.exe next to fettle.exe; the zip holds both exes.
- Settings helper card in the preview: Install, Installed, Remove.

### Not checked here

- Install helper on this PC needs the owner's click on the UAC prompt, then a Recheck on the Drives tab without a prompt.
- Running the installer itself.

## Next

- Space map phase 2: MFT read through the helper for near instant scans and exact sizes on C:.
