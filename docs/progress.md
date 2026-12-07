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

## Next: M4 drives

- SMART through the helper (`SmartRead`), temperature, power on hours, reallocated and pending sectors, NVMe wear; status rules from the brief; drive warning toasts.
