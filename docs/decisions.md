# Decisions

Small calls made while building, so they are not asked twice.

## 2026-12-07

- **Battery source.** `IOCTL_BATTERY_*` through the battery class driver is the primary source, `root\wmi` only fills gaps. The IOCTL works without admin; `BatteryStaticData` does not on the owner's laptop.
- **Cycle count 0 means "not reported".** Many firmwares (including the owner's Dell) report 0 when they do not track cycles. A brand new pack showing "not reported" for its first cycle is an acceptable trade.
- **Shared protocol crate.** The helper wire types live in `crates/fettle-proto`, used by both the app and `fettle-helper`, instead of being duplicated in `src-tauri/src/ipc/proto.rs`.
- **Window views by init script.** The main window and the tray flyout load the same `index.html`; Rust injects `window.__FETTLE__ = { view, tab }` with `initialization_script`. One bundle, no router.
- **Flyout close on blur.** The flyout is destroyed when it loses focus. A tray click within 300 ms of that close is ignored so the same click does not reopen it.
- **Started by autostart = tray only.** Autostart passes `--tray`. Launching by hand opens the window.
- **Frameless main window.** The design draws its own minimize, maximize and close. The top bar is the drag region. The buttons are 44 x 36 rather than the design's 34 x 30 to meet the touch target rule.
- **Tray icon.** A white single color glyph (`src-tauri/icons/tray.png`) for the default dark taskbar. A dark variant exists (`tray-light.png`); switching by taskbar theme and the rose attention dot come in M2 with alerts.
- **Fonts.** Latin subsets of the three variable fonts, taken from the design file, bundled as woff2 with their OFL license. English UI only, so latin is enough.
- **Checkboxes and switches are themed**, not browser defaults. The "older than" setting is a stepper (7, 14, 30, 60, 90, 180 days) instead of a native number input.
- **Treemap in the browser preview** uses a TypeScript squarify. M5 moves layout to Rust as the brief asks; the TS version stays for the preview.
- **Mock data.** Cleaner and space map show the design's mock data until M3 and M5. Battery and drive basics are live already. In a plain browser (`npm run dev`) everything is mock.
- **typescript 6.0** instead of 7: typescript-eslint supports up to 6.0.
- **Dev port.** Tauri dev uses 1420. The browser preview config uses 1421 because another local process holds 1420 on the dev machine.
- **Notifications screen.** The design's notification cards are Windows toasts. Toasts are drawn by Windows, so only title, body and action buttons can match; colors and the top stripe cannot.
