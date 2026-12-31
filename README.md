<p align="center">
  <img src="assets/logo.svg" width="128" height="128" alt="Fettle logo: a lavender dot inside a mint ring on a dark rounded square">
</p>

<h1 align="center">Fettle</h1>

<p align="center">
  A small Windows tray app that keeps your laptop in fine fettle.<br>
  <a href="https://fettle-app.vercel.app">Website</a> ·
  <a href="https://fettle-app.vercel.app/download">Download</a> ·
  <a href="https://fettle-app.vercel.app/docs">Docs</a> ·
  <a href="#develop">Build it yourself</a>
</p>

<p align="center">
  <b>English</b> |
  <a href="docs/i18n/README.ur.md">اردو</a> |
  <a href="docs/i18n/README.hi.md">हिन्दी</a> |
  <a href="docs/i18n/README.es.md">Español</a> |
  <a href="docs/i18n/README.zh-CN.md">简体中文</a> |
  <a href="docs/i18n/README.ar.md">العربية</a> |
  <a href="docs/i18n/README.fr.md">Français</a> |
  <a href="docs/i18n/README.pt-BR.md">Português</a>
</p>

## What's inside

Fettle sits in the tray and does six jobs, one tab each.

- Battery: health, wear per month, charge alerts at the levels you pick, and when charging starts and stops on laptops whose firmware can do that. Dell is the one tested so far.
- Cleaner: temporary files, browser and app caches, crash reports, developer leftovers, old installers, old `node_modules`, Ren'Py saves, screenshots and folder rules of your own, per drive. It shows a dry run first and ticks only what is safe. Your own files go to the Recycle Bin by default with an Undo, rebuilt caches are deleted for good.
- Memory: what is using memory and processor, which of it is Windows, a way to end it, warning signs of hidden miners, and the programs that start with Windows.
- Drives: health from Windows and full SMART through the helper (external drives too where the USB case allows), a read test, Windows' repair tools, and a background check every 30 minutes that also warns when a drive is almost full.
- Space: a ranked list and a map of a whole drive you can click into, what the well known Windows folders are for, what grew since the scan before, and the biggest files.
- Backup: installed apps with a winget reinstall file, browser bookmarks and extensions, Wi-Fi names, and one way copies of your folders, weekly if you like. Passwords stay in the browser, so Fettle opens each browser's export page instead of reading them.

The window is created when you open it and destroyed when you close it, so the process that stays resident is tiny (about 2 MB). Nothing leaves the PC: no telemetry and no account. The only network call is the update check, and only if you turn Automatic updates on.

<p align="center">
  <img src="assets/screenshots/overview.png" width="49%" alt="The Overview tab with battery health at 87 percent and cards for the cleaner, drives and space">
  <img src="assets/screenshots/memory.png" width="49%" alt="The Memory tab listing programs by memory use, with one flagged as a fake Windows program">
  <img src="assets/screenshots/cleaner.png" width="49%" alt="The Cleaner tab with safe to clean groups and the space they would free">
  <img src="assets/screenshots/space.png" width="49%" alt="The Space tab with a ranked list of folders on drive C next to a map of the same folders">
</p>
<p align="center"><sub>Screenshots are from the browser preview, which runs on sample data.</sub></p>

<p align="center">
  <a href="https://github.com/Abudora-0/Fettle/actions/workflows/ci.yml"><img src="https://github.com/Abudora-0/Fettle/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="https://github.com/Abudora-0/Fettle/releases/latest"><img src="https://img.shields.io/github/v/release/Abudora-0/Fettle?color=2A2450&labelColor=CFC6F5&label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-PolyForm%20Noncommercial-2A2450?labelColor=BDE8D3" alt="PolyForm Noncommercial license"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-2A2450?labelColor=BFDDF4&logo=windows11&logoColor=2A2450" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/Tauri-2-2A2450?labelColor=F5E39B&logo=tauri&logoColor=2A2450" alt="Tauri 2">
  <img src="https://img.shields.io/badge/Rust-stable-2A2450?labelColor=F6D2B8&logo=rust&logoColor=2A2450" alt="Rust">
  <img src="https://img.shields.io/badge/React-TypeScript-2A2450?labelColor=F2C6D3&logo=react&logoColor=2A2450" alt="React and TypeScript">
  <a href="https://fettle-app.vercel.app"><img src="https://img.shields.io/badge/website-fettle--sable.vercel.app-2A2450?labelColor=CFC6F5" alt="Website"></a>
</p>

## How it works

<p align="center">
  <img src="assets/how-it-works.svg" alt="A small tray process checks battery, drives and space. The window opens and closes, a helper handles admin jobs, and cleaned files go to the Recycle Bin.">
</p>

Fettle is three pieces: a tray process that stays, a window that comes and goes, and a helper for the jobs that need admin rights.

1. The tray process is written in Rust and does the background checks: battery level, drive health and free space.
2. Opening Fettle creates the window, and closing it destroys the window again. That is why the part that stays is so small.
3. Raw SMART reads and the charge limit need admin rights. Those requests go to `fettle-helper.exe` over a pipe that only your account can open.
4. The cleaner lists what it found and how much space it would free. Files move to the Recycle Bin after you confirm, and Undo brings them back.
5. A space scan is saved, so the next one can show what grew since then.

## Install

Download the [installer](https://fettle-app.vercel.app/download) or the [portable zip](https://fettle-app.vercel.app/download/portable). Fettle runs on Windows 10 and 11, x64.

- `fettle_<version>_x64-setup.exe` installs for the current user and needs no admin. It adds a Start menu entry and an uninstaller.
- `fettle_<version>_portable.zip` runs from any folder. Keep `fettle-helper.exe` next to `fettle.exe`.

The builds are not code signed yet, so SmartScreen may ask you to confirm on the first run.

Settings live in `%APPDATA%\fettle`. Caches such as space scans and cleanup logs live in `%LOCALAPPDATA%\fettle`.

### The helper

A few jobs need admin rights: the charge limit, raw SMART reads and the malware signs check. `fettle-helper.exe` does only those, over a pipe that only your account can open, and it quits after a minute. If you never install it, Windows asks each time it starts.

Settings, Install helper asks once more, then copies the helper to `Program Files\fettle` and adds a start task for your account, so drives are also checked in the background. Remove helper undoes both. Remove it before uninstalling Fettle, because the uninstaller runs without admin rights and cannot.

## Stack

- Tauri 2 with a Rust core and a WebView2 UI.
- React, Vite and TypeScript with plain CSS and design tokens. No UI framework and no chart library.
- `crates/fettle-helper` is the elevated helper for the charge limit, raw SMART reads, the read test and the malware signs check.
- `crates/fettle-proto` is the JSON lines protocol between the two.
- `site/` is the landing page, plain HTML, CSS and a little JavaScript, deployed on Vercel.

## Develop

You need Node 24, Rust stable (MSVC) and WebView2, which Windows 11 already has.

```
npm install
npm run tauri dev
```

`npm run dev` alone serves the UI in a browser with sample data. Add `?view=flyout` to see the tray flyout.

A report of what your machine exposes:

```
cargo build -p fettle
target\debug\fettle.exe --spike
```

Ctrl+1 to Ctrl+7 switch tabs. In the Space tab, Backspace or the mouse's back button goes up a folder.

Command line: `fettle --tray` starts in the tray only (autostart uses it), and `fettle --tab space` opens a tab.

## Release

```
npm run release
```

This builds `fettle-helper` and Fettle with full LTO, which is slow on a laptop, then the signed NSIS installer with the helper inside, `latest.json` and the portable zip. All land in `release/`. See `scripts/release.mjs`.

### Shipping an update

1. Raise the version in `src-tauri/tauri.conf.json`, `Cargo.toml` and `package.json`.
2. `npm run release`. It signs the installer with `~/.tauri/fettle.key`. Back that file up and never commit it: installed copies refuse updates signed with any other key.
3. `gh release create v<version> release/*`, so `latest.json` is part of the latest release.

Installed copies with **Settings, Automatic updates** on then download it within a day and ask before installing. The portable build only says a new version is out.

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

1. No em dashes or en dashes anywhere: code, comments, docs, UI text, commit messages. `scripts/check-no-emdash.mjs` enforces it in the pre-commit hook and in CI.
2. Only the owner appears as an author. No co-author lines, no "generated with" lines, no tool credits in commits, PRs or files. `.githooks/commit-msg` rejects them. Run `git config core.hooksPath .githooks` after cloning.
3. Small commits, one concern each, imperative subject under 60 characters.
4. Decisions go in `docs/decisions.md`, progress per milestone in `docs/progress.md`.

## Docs

- `docs/dell-spike.md`: what the first spike found on the owner's laptop.
- `docs/perf.md`: memory and CPU against the budget.
- `docs/progress.md`: milestones and differences from the design.
- `docs/decisions.md`: calls made along the way.

## Contributing

Bug reports, ideas and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to send one, and the [code of conduct](CODE_OF_CONDUCT.md) applies to everyone taking part. Please report security problems the way [SECURITY.md](SECURITY.md) describes.

## License and fonts

Fettle is released under the [PolyForm Noncommercial License 1.0.0](LICENSE). You can use, change and share it for free for noncommercial purposes. Selling it or using it commercially is not allowed. The type is Bricolage Grotesque, Instrument Sans and Azeret Mono, bundled under the SIL Open Font License. See `src/assets/fonts/OFL.txt`.
