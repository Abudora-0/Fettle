# fettle

A small Windows utility that keeps a laptop in fine fettle: battery health with charge alerts and limits, a cleaner for node_modules, Ren'Py saves, old screenshots and custom folders, drive health, and a space map.

fettle lives in the tray. The window is created when you open it and destroyed when you close it, so the resident process stays tiny. Nothing leaves the PC: no network calls, no telemetry, no account.

## Stack

- Tauri 2 (Rust core, WebView2 UI)
- React, Vite, TypeScript, plain CSS with tokens. No UI framework, no chart library.
- `crates/fettle-helper`: an elevated helper started with a UAC prompt only for charge limit, raw SMART reads and the MFT scan.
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
