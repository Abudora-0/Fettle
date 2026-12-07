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

## Next: M3 cleaner

- Scanners for node_modules (inactive projects), Ren'Py saves, old screenshots, custom folders; dry run, Recycle Bin, safety blocklist, reparse points never followed, action log and undo.
