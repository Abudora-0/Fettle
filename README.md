# fettle

A small Windows utility that keeps a laptop in fine fettle:

- **Battery:** health, wear per month, charge alerts at your thresholds, and the firmware charge limit where the laptop has one.
- **Cleaner:** old node_modules, Ren'Py saves, old screenshots and your own folder rules. Dry run first, Recycle Bin by default, Undo.
- **Drives:** health from Windows and full SMART through the helper, a read test, background checks every 30 minutes.
- **Space:** a treemap of a whole drive, drill down, files over 1 GB.
- **Backup:** installed apps with a winget reinstall file, browser bookmarks and extensions, Wi-Fi names, and one way copies of your folders, weekly if you like. Passwords stay in the browser: fettle opens its export page instead.

fettle lives in the tray. The window is created when you open it and destroyed when you close it, so the resident process stays tiny (about 2 MB). Nothing leaves the PC: no network calls, no telemetry, no account.

Windows 10 and 11, x64.

## Install

Two builds come out of `npm run release`, both in `release/`:

- `fettle_<version>_x64-setup.exe`: installer for the current user, no admin needed. Adds a Start menu entry and an uninstaller.
- `fettle_<version>_portable.zip`: unzip anywhere and run `fettle.exe`. Keep `fettle-helper.exe` next to it.

Settings live in `%APPDATA%\fettle`, caches (space scans, cleanup logs) in `%LOCALAPPDATA%\fettle`.

### The helper

A few jobs need admin rights: the charge limit and raw SMART reads. `fettle-helper.exe` does only those, over a pipe only your account can open, and quits after a minute. Without installing it, Windows asks each time it starts.

**Settings, Install helper** asks once more, then copies the helper to `Program Files\fettle` and adds a start task for your account, so drives are also checked in the background. **Remove helper** undoes both. Remove it before uninstalling fettle, since the uninstaller runs without admin rights and cannot.

## Stack

- Tauri 2 (Rust core, WebView2 UI)
- React, Vite, TypeScript, plain CSS with tokens. No UI framework, no chart library.
- `crates/fettle-helper`: the elevated helper for the charge limit, raw SMART reads and the read test.
- `crates/fettle-proto`: the JSON lines protocol between the two.

## Develop

Needs Node 24, Rust stable (MSVC) and WebView2 (built into Windows 11).

```
npm install
npm run tauri dev
```

`npm run dev` alone serves the UI in a browser with mock data. Add `?view=flyout` to see the tray flyout.

Spike report of what this machine exposes:

```
cargo build -p fettle
target\debug\fettle.exe --spike
```

Command line: `fettle --tray` starts in the tray only (used by autostart), `fettle --tab space` opens a tab.

## Release

```
npm run release
```

Builds `fettle-helper` and fettle with full LTO (slow on a laptop), the NSIS installer with the helper inside, and the portable zip. See `scripts/release.mjs`.

Memory against the budget:

```
powershell -File scripts/measure-memory.ps1 -Tab space
```

## Checks

```
npm run check
cargo clippy --workspace --all-targets
cargo test --workspace
```

## Rules for this repo

1. **No em dashes or en dashes** anywhere: code, comments, docs, UI text, commit messages. `scripts/check-no-emdash.mjs` enforces it in the pre-commit hook and in CI.
2. **Only the owner appears as an author.** No co-author lines, no "generated with" lines, no tool credits in commits, PRs or files. `.githooks/commit-msg` rejects them. Run `git config core.hooksPath .githooks` after cloning.
3. Small commits, one concern each, imperative subject under 60 characters.
4. Decisions go in `docs/decisions.md`, progress per milestone in `docs/progress.md`.

## Docs

- `docs/dell-spike.md`: what the M0 spike found on the owner's laptop
- `docs/perf.md`: memory and CPU against the budget
- `docs/progress.md`: milestones and differences from the design
- `docs/decisions.md`: calls made along the way

## Fonts

Bricolage Grotesque, Instrument Sans and Azeret Mono, bundled under the SIL Open Font License. See `src/assets/fonts/OFL.txt`.
