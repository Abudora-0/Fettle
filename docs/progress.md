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

## Next: M2 battery

- Daily history in `%APPDATA%\fettle\history.json` (24 months), wear per month.
- Power change events plus the 30 s timer, alerts with hysteresis, snooze, pause from the tray.
- Helper pipe server with ACL, `ChargeLimitGet` and `ChargeLimitSet` for Dell, after the elevated probe confirms `PrimaryBattChargeCfg`.
