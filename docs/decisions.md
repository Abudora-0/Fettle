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
- **Treemap in the browser preview** uses a TypeScript squarify. M5 moved layout to Rust, and 2026-12-22 moved it back to TypeScript.
- **Mock data.** Cleaner and space map show the design's mock data until M3 and M5. Battery and drive basics are live already. In a plain browser (`npm run dev`) everything is mock.
- **typescript 6.0** instead of 7: typescript-eslint supports up to 6.0.
- **Dev port.** Tauri dev uses 1420. The browser preview config uses 1421 because another local process holds 1420 on the dev machine.
- **Notifications screen.** The design's notification cards are Windows toasts. Toasts are drawn by Windows, so only title, body and action buttons can match; colors and the top stripe cannot.

## 2026-12-07, M2

- **Own WinRT toasts instead of tauri-plugin-notification.** The plugin cannot route action button clicks back for a portable exe, and the design needs "Snooze 10 min". fettle registers its AppUserModelID under `HKCU\Software\Classes\AppUserModelId\app.fettle.desktop` (display name and icon) at each start and shows toasts with the `windows` crate. One plugin less in the binary.
- **Alerts read only GetSystemPowerStatus.** The background monitor wakes on Windows power events (AC change, percent change) and every 30 s, and never touches WMI. The daily history sample comes from the battery IOCTL, which is cheap too. This keeps the tray agent's idle memory flat.
- **Upper and full alerts need the charger.** "Battery is at 80%" means "unplug now", so it only fires while plugged in. The low alert only fires on battery.
- **Pause swallows crossings.** A threshold crossed while alerts are paused does not toast later when the pause ends.
- **Charge limit reads on request.** Reading the Dell setting needs admin, so the Battery screen reads it only when the user opens the charge limit card's "Read from BIOS". No UAC prompt at startup.
- **Dell write rules from the live BIOS.** Bounds come from the BIOS itself (50 to 100 on this laptop) plus Dell's documented 5 point gap. Start and stop are written in the order that never breaks the gap, then the mode, then everything is read back.
- **Helper pipe.** One pipe per user (`\.\pipe\fettle-helper-v1-<SID>`), DACL for that SID only, remote clients rejected, first instance only. The app checks that the pipe's server process is the `fettle-helper.exe` next to it before sending anything, and connects with identification-only impersonation.

## 2026-12-07, M3

- **The UI sends item ids, never paths.** A scan keeps a plan per item in Rust (folder it was found in, expected shape, exact targets). Cleaning looks ids up in the last scan, so nothing the webview sends can name a path.
- **Every target is checked twice**, at scan time and right before it goes: plain local drive path, strictly inside the folder it was found in, not inside Windows, Program Files or ProgramData, not containing the user profile, AppData or TEMP, no junction, symlink or placeholder anywhere from that folder down to the target, and the right shape (a `node_modules` folder, a `.save` file, or a plain file). A folder swapped for a junction after the scan is refused; there is a test for exactly that.
- **Cleanup folders.** Project folders and custom rule folders cannot be a whole drive, a system folder, or a folder that contains the user profile. Such a folder shows as "Skipped" with the reason instead of being scanned.
- **node_modules activity** is the newest change to the project's own files, ignoring dependencies, build output and dot folders, looked at up to 5 levels and 20,000 entries deep. Active projects are listed as "Active, kept" and cannot be selected.
- **Ren'Py.** Only `.save` files in `%APPDATA%\RenPy\<game>` that are older than the "old" setting, and never the newest save of a game. `persistent` and everything else stay. Ren'Py saves always go to the Recycle Bin, even with permanent delete on.
- **Screenshots** come from the Screenshots known folder, so a OneDrive redirect is followed. Top level only, image files only. Deleting from a OneDrive folder also deletes in OneDrive (into its own recycle bin), which is what you get from Explorer too.
- **Custom rules delete files only**, never folders, recursively below the rule's folder, filtered by age and optional wildcards (`*.exe, *.msi`). Empty means all files.
- **Placeholders are skipped.** Files with a reparse point (cloud only OneDrive files and similar) are not offered: they take no local space and the delete check would refuse them.
- **Permanent delete asks twice.** With the Recycle Bin off, the button says "Delete N for good" and needs a second click.
- **Undo** restores the last cleanup from the Recycle Bin by original path and deletion time, using the `trash` crate (it shares our `windows` 0.62, so the cost is small). After an undo the screen rescans.
- **Scans run on a pool with one thread less than the CPU count at below normal priority**, built per scan and dropped after, so the tray agent keeps no idle worker threads. The Cleaner tab scans on first visit, not at startup.
- **"Ask before each project"** means node_modules items start unselected.
- **Weekly reminder** fires on Sunday from 9:00 local time, once per Sunday (date kept in `%APPDATA%\fettle\reminder.txt`), and only when more than 1 GB is waiting.
- **Folder picker** is the native Windows dialog (`IFileOpenDialog`) instead of tauri-plugin-dialog, for the same reason as the toasts: one plugin less.

## 2026-12-07, M4

- **The helper returns SMART bytes, fettle parses them.** `SmartRead` answers with the raw ATA READ DATA and READ THRESHOLDS sectors plus RETURN STATUS, or the raw NVMe health log page, hex encoded. All parsing, naming and judging lives in the app (`drives/ata.rs`, `nvme.rs`, `status.rs`), where it is unit tested with sample sectors. The elevated code stays small.
- **SMART needs the helper, so it is read on request.** The Drives screen's Recheck button reads every disk through the helper (one UAC prompt, then the helper stays up for a minute). Results are cached in memory until the app exits. Before Recheck, a drive shows what Windows reports without admin rights.
- **Background checks never prompt.** The tray agent checks drives 2 minutes after start and then every 30 minutes. It uses the helper only when it is already running; otherwise it judges from Windows' own health verdict and any cached SMART. Background SMART without a prompt needs the installed helper planned for M6.
- **Status rules** follow the brief, in this order: SMART overall status failed or Windows says Unhealthy is Failing. Pending sectors, reallocated sectors, an NVMe critical warning bit, wear above 90%, temperature above 60 °C, unreadable read test spots, or a Windows warning are Warning. No SMART, no counters and no trustworthy Windows verdict is No data. A USB box that says "Healthy" without passing SMART through counts as No data, never as Healthy.
- **SATA SSD wear** is 100 minus the normalized value of the life attribute (177 Samsung, 233 Intel, 231 others), so the "above 90%" rule covers SATA SSDs too, not only NVMe percentage used.
- **Without RETURN STATUS** (some bridges drop it) a drive fails when a pre-fail attribute is at or below its threshold, which is the rule the drive itself uses.
- **Raw values** of temperature attributes show the current temperature (lowest raw byte), and counters use the low 4 bytes, since vendors pack minimum, maximum and extra data in the upper bytes.
- **Warning toasts only when a drive gets worse.** The last status of each drive (by model and serial) is kept in `%APPDATA%\fettle\drives.json`. A toast goes out when a drive moves up to Warning or Failing, once; a Recheck from the screen records the new status without a toast. The Drive warnings switch in Settings turns them off.
- **Read test** reads 4 MiB at 128 spots spread evenly over the whole disk with unbuffered reads, through the helper (`ReadSample` returns only timing and an error code, never data). Unreadable spots make the drive Warning. Offered on drives with no health data, as in the design.

## 2026-12-09, M5

- **Own parallel walk instead of jwalk.** The cleaner already had a rayon walk that never enters reparse points and has a junction test. The space walk reuses that pool and the same reparse check, so no new dependency.
- **Folders, not files, are kept.** The tree stores every folder with its total size and file count, plus files of 32 MB or more by name (up to 64 per folder), so big files can be tiles and "Find files over 1 GB" works. Smaller files are one "Files" tile per folder. This keeps C: (636k files) to a few tens of MB.
- **Sizes are file lengths.** Online only cloud files (OneDrive placeholders) count as 0, since they take no space. Hard links count once per link and compressed files at their full length, so on C: the folders add up to more than the used space (129 GB seen, 115 GB used, mostly WinSxS). The map says so in one line instead of hiding it. Reading the MFT through the helper (phase 2) would fix both and is left for later.
- **"Not readable" tile.** When the walk sees less than Windows reports as used, the difference is a dashed tile at the drive root (system folders and other users' folders that need admin).
- **Tree only while the window is open.** The tree is dropped when the main window closes. The last scan of each drive is cached in `%LOCALAPPDATA%\fettle\space` as a small binary tree file plus a JSON summary; the overview and tray strip read only the summary.
- **Layout in Rust, two levels.** The screen asks for a folder and its pixel size; Rust returns tiles for that folder and, inside folder tiles with room, their contents. Tiles too small to read are merged into "N more". A folder whose only content is its loose files gets no inner tiles.
- **Categories by path,** for colours: games, dev (node_modules, .git, Code, DevTools and similar), Windows and its system files, apps (Program Files, ProgramData), AppData, downloads, media (media folders and file types), user, other.
- **Paths from the UI are names from the tree.** "Show in Explorer" takes folder names from the drive root and is refused unless the last scan saw that exact item.
- **First visit scans.** Opening the Space tab on a drive without a cached scan starts one, like the Cleaner tab.

## 2026-12-09, M7 backup

- **Not in the design reference.** The owner asked for it after M4: a dead drive should not mean forgetting which apps, bookmarks and folders there were. It is its own tab between Space and Settings, in a new peach colour. On narrow windows the Settings tab shows only the gear so seven tabs fit on one row.
- **Passwords are never read.** Chromium browsers encrypt saved passwords with DPAPI and an app bound key; decrypting them would make fettle a password stealer in all but name. The Backup screen opens the browser's own password page instead, where the owner exports them, and says plainly that the export is plain text.
- **Wi-Fi: names only.** Keys are only shown in plain text to admins, and a backup drive is the wrong place for them.
- **Apps from the uninstall keys,** both registry views plus this user, without system components and updates, as a CSV. Plus `winget export` when winget is there, which `winget import` reinstalls from. winget runs hidden with a 3 minute limit; it exits with an error when some apps have no package, so the file counts, not the exit code.
- **Bookmarks:** the browser's own `Bookmarks` file plus a Netscape `bookmarks.html` any browser imports. Firefox keeps dated compressed bookmark backups, so the newest one is copied as is. Extensions as a CSV with store links.
- **Folders are copied one way.** New and changed files (size and time, 2 s slack for FAT32 and exFAT) are copied through a `.fettle-part` file and renamed, so a stop never leaves half a file. Nothing in the backup is deleted, so a file deleted or broken on the PC is still there. Junctions are not followed. A folder and the backup place may not be inside each other.
- **Layout:** `fettle backup\<PC>\snapshots\<date time>` per run for the small lists (the last 12 kept, only folders fettle made are pruned), and `fettle backup\<PC>\folders\<drive>\<path>` for the copies, so two folders with the same name never meet. A README in each snapshot says how to restore.
- **Weekly is opt in** and runs from the tray's monitor thread once a week has passed and the backup place is there, so a USB drive gets its backup when it is plugged in. A toast says how it went.
- **Warns when the backup place is on the Windows drive,** since the drive that dies takes the backup with it.

## 2026-12-09, M6

- **Installed helper = Program Files copy plus a scheduled task.** "Install helper" runs `fettle-helper --install` with one UAC prompt. It copies itself to `Program Files\fettle` (only admins can change files there, so nobody can swap the exe the task starts) and registers `\fettle\helper-<SID>`: no triggers, started on demand, the user's own SID, highest privileges, one instance. fettle then starts the helper with `schtasks /Run`, which needs no prompt, so background drive checks read full SMART. Without it, everything works as before with a prompt per start.
- **What the installed helper allows.** Any program running as this user could start the task, exactly as it could talk to a running helper before. It still answers only the fixed command list (charge limit, SMART read, timing only read test), over a pipe only this user can open, and quits after a minute. The Settings copy says what it does and that Remove undoes both parts.
- **The pipe check accepts both copies.** fettle talks only to `fettle-helper.exe` next to itself or the one in `Program Files\fettle`.
- **Outdated copy.** If the installed exe differs from the bundled one, Settings shows "Needs an update" and an Update button. It is still started quietly, since an old helper answers SMART the same way; a protocol change would make requests fail, not misbehave.
- **Standard accounts.** The task runs with the highest rights the account has. On a standard account that is not admin, so the helper cannot read SMART; fettle notices the pipe never appears within 15 s and falls back to the UAC prompt on a user request.
- **Uninstalling fettle leaves the helper.** The NSIS installer is per user and runs without admin rights, so it cannot delete the task or the Program Files copy. The README says to remove the helper in Settings first.
- **Release config apart from dev.** Tauri checks bundled files at compile time, so bundling `target/release/fettle-helper.exe` in `tauri.conf.json` would break `tauri dev`. `src-tauri/tauri.release.json` adds it, and `npm run release` builds the helper first, then the installer and a portable zip.
- **Notifications screen** is the four Windows toasts of the design (80%, 20%, drive warning, cleaned). They were built in M2 to M4 and match the design text and buttons word for word; nothing new was needed.
- **`--tab <name>`** opens the window on a tab, so the memory script can measure the Space tab with a drive tree loaded.

## 2026-12-10, updates, installer art, scrolling

- **Automatic updates use Tauri's updater** with `latest.json` on the latest GitHub release. Off by default, so fettle stays offline until the owner turns it on; this reuses the unused `update_checks` setting. When on, it checks 2 minutes after start and then daily, downloads in the background, shows a toast and a button, and installs only when asked (installing closes the app). Check now works either way.
- **Signed releases.** The updater installs only files signed with fettle's key (`~/.tauri/fettle.key`, no password, never committed). The public key is in `tauri.conf.json`. Losing the private key means installed copies can no longer update and need a manual install.
- **Portable copies only announce** a new version and link to the releases page: running the installer would add a second, installed copy. The installed copy is recognised by the `uninstall.exe` next to it.
- **0.1.0 cannot update itself,** it has no updater. 0.2.0 has to be installed by hand once.
- **Installer art** is HTML in `assets/installer` rendered to BMP by `scripts/installer-art.ps1`: an ink side panel with the mark, the name and the folder tabs, and a small header with the mark.
- **No rubber band scrolling.** WebView2's ElasticOverscroll stretched the page at its ends. It is switched off through the browser arguments (the same string on every window, since they share one WebView2 environment) and `overscroll-behavior: none`.

## 2026-12-22, space rework, charge limit, polish

- **The Space tab is a ranked list first, a map second.** The two level treemap drew thin inner tiles over their neighbours and left most tiles without a label. The list names everything with size and share; the map beside it shows one level, and a tile that would be too small for its name goes into one "smaller" tile.
- **Map layout moved to TypeScript** (`src/lib/treemap.ts`), so it follows the real size of the card. Rust sends plain rows. This replaces the M5 decision to lay out in Rust. `npm test` checks that tiles never overlap.
- **Hints** for well known folders and files (`space/hints.rs`) are fixed sentences, no lookups.
- **What grew** compares with an older scan kept as `<drive>.before.*`. A rescan replaces it only when the last scan is at least 20 hours old, so scanning twice in a row keeps the comparison. A folder is named only if its own contents do not explain most of the growth.
- **Scans older than a week refresh on their own** when the tab opens. The old one stays on screen meanwhile.
- **Charge limit without a prompt.** The card shows the last known values (`charge-limit.json`) or a fresh reading when the installed helper can give one. Windows asks only on a button press. This replaces "reads on request".
- **The BIOS sets the range.** Dell accepts 50% or more for both levels with at least 5% between them, so starting at 45% is not possible. The slider stops at what the firmware reports and the card says so.
- **Almost full** means less than a tenth of the drive or 10 GB, whichever is smaller. One notification until the drive has clearly more room again. Removable drives do not count.
- **Settings load before anything is drawn.** The first frame used to hold sample defaults, and a very early change could have saved them over the real settings.

## 2026-12-31, memory tab, smarter cleaner, repair tools

- **Caches are deleted for good, your files go to the Recycle Bin.** A cache in the bin frees no space and rebuilds anyway. Only things that are safe to lose are ticked.
- **Downloads and developer caches are never ticked.** Fettle cannot know whether an old installer is still wanted.
- **Warning signs, not an antivirus.** Flags come from the name, the signature and where the file sits. Fettle shows the file and removes nothing. Store apps are signed as a package, so files under `WindowsApps` are not judged.
- **The admin check only reads.** Defender exclusions, scheduled tasks and process files go through the helper.
- **Free up memory is described honestly.** Windows pages the memory back in as programs need it.
- **Repairs are Windows' own tools** (`chkdsk`, `sfc`, `DISM`) in a visible window, so the result is theirs and can be read.
- **Startup entries for all users are read only.** Changing them needs admin, Windows Settings already does it.
