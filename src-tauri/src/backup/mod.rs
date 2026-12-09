//! Backup of what is hard to remember after a dead drive: installed apps, browser bookmarks and
//! extensions, Wi-Fi names, and chosen folders.
//!
//! Layout on the destination:
//! `fettle backup\<PC>\snapshots\<date time>\` holds the small lists, one folder per run, the last
//! [`KEEP`] kept. `fettle backup\<PC>\folders\<drive>\<path>` holds the folder copies, updated in place.

pub mod apps;
pub mod browsers;
pub mod copy;
pub mod wifi;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::config;

/// Snapshots kept on the destination.
pub const KEEP: usize = 12;
const WEEK_SECS: u64 = 7 * 24 * 3600;
const REPORT: &str = "report.json";

#[derive(Default)]
pub struct Backup {
    busy: AtomicBool,
    cancel: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Report {
    pub finished_at: u64,
    pub secs: f64,
    /// The snapshot folder of this run.
    pub snapshot: String,
    pub apps: usize,
    pub winget: bool,
    /// "Brave, Default: 312 bookmarks, 9 extensions"
    pub browsers: Vec<String>,
    pub wifi: usize,
    pub files_copied: u64,
    pub bytes_copied: u64,
    pub files_unchanged: u64,
    pub failures: Vec<String>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub last: Option<Report>,
    pub destination: Option<Destination>,
    pub folders: Vec<Folder>,
    pub apps: usize,
    pub winget: bool,
    pub browsers: Vec<browsers::Browser>,
    pub wifi: usize,
    pub busy: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    pub path: String,
    pub ready: bool,
    pub free: Option<u64>,
    /// On the Windows drive, so a dead drive takes the backup with it.
    pub on_system_drive: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub path: String,
    pub exists: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub step: &'static str,
    pub files: u64,
    pub bytes: u64,
}

fn last_file() -> PathBuf {
    config::dir().join("backup.json")
}

/// Kept in the app's folder so the screen and the weekly check know about the last run.
pub fn save_last(r: &Report) {
    let _ = std::fs::create_dir_all(config::dir());
    let _ = std::fs::write(last_file(), serde_json::to_vec_pretty(r).unwrap_or_default());
}

pub fn last() -> Option<Report> {
    serde_json::from_slice(&std::fs::read(last_file()).ok()?).ok()
}

fn free_bytes(path: &Path) -> Option<u64> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut free = 0u64;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(path.as_os_str()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

fn drive_letter(p: &Path) -> Option<char> {
    let s = p.to_string_lossy();
    let mut c = s.chars();
    let l = c.next()?.to_ascii_uppercase();
    (l.is_ascii_alphabetic() && c.next() == Some(':')).then_some(l)
}

fn system_drive() -> Option<char> {
    std::env::var("SystemDrive").ok().and_then(|s| drive_letter(Path::new(&s)))
}

fn pc_name() -> String {
    std::env::var("COMPUTERNAME").map(|n| safe_name(&n)).unwrap_or_else(|_| "This PC".into())
}

/// A file or folder name from text the browser or user chose.
pub fn safe_name(s: &str) -> String {
    let out: String = s.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    let out = out.trim().trim_end_matches('.').to_string();
    if out.is_empty() { "_".into() } else { out }
}

pub fn root(dest: &Path) -> PathBuf {
    dest.join("fettle backup").join(pc_name())
}

pub fn status(cfg: &config::Backup, busy: bool) -> Status {
    let destination = cfg.destination.as_ref().map(|d| Destination {
        path: d.display().to_string(),
        ready: d.is_dir(),
        free: free_bytes(d),
        on_system_drive: drive_letter(d).is_some_and(|l| Some(l) == system_drive()),
    });
    Status {
        last: last(),
        destination,
        folders: cfg.folders.iter().map(|f| Folder { path: f.display().to_string(), exists: f.is_dir() }).collect(),
        apps: apps::installed().len(),
        winget: apps::winget_available(),
        browsers: browsers::find(),
        wifi: wifi::networks().len(),
        busy,
    }
}

/// Checks before a run, in words for the screen.
pub fn check(cfg: &config::Backup) -> Result<PathBuf, String> {
    let dest = cfg.destination.clone().ok_or("Choose where backups go first.")?;
    if !dest.is_dir() {
        return Err(format!("{} is not there. Plug in the drive or choose another place.", dest.display()));
    }
    for f in &cfg.folders {
        if copy::overlaps(f, &dest) {
            return Err(format!("{} and the backup place are inside each other. Pick a backup place outside it.", f.display()));
        }
    }
    Ok(dest)
}

fn stamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

const README: &str = "This folder was made by fettle.\r\n\
\r\n\
apps\\installed-apps.csv   Every program Windows listed as installed. Opens in Excel.\r\n\
apps\\winget.json          Reinstall most of them on a new Windows with: winget import -i winget.json\r\n\
browsers\\<browser>\\...    bookmarks.html imports into any browser (Settings, Import bookmarks).\r\n\
                          Bookmarks.json is the browser's own file. extensions.csv lists extensions with store links.\r\n\
wifi-networks.txt         Names of saved Wi-Fi networks. Passwords are not saved here.\r\n\
\r\n\
Passwords are not in this backup. Export them from the browser itself (fettle can open the page)\r\n\
and keep that file somewhere safe: it is not encrypted.\r\n\
\r\n\
Copied folders are in ..\\..\\folders. Files deleted on the PC stay there.\r\n";

impl Backup {
    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// Runs one backup; the caller saves the report with [`save_last`]. `tick` gets progress about four times a second during the folder copy.
    pub fn run(&self, cfg: &config::Backup, tick: impl Fn(Progress) + Sync) -> Result<Report, String> {
        let dest = check(cfg)?;
        if self.busy.swap(true, Ordering::SeqCst) {
            return Err("A backup is already running.".into());
        }
        self.cancel.store(false, Ordering::SeqCst);
        let result = self.run_inner(cfg, &dest, &tick);
        self.busy.store(false, Ordering::SeqCst);
        result
    }

    fn run_inner(&self, cfg: &config::Backup, dest: &Path, tick: &(impl Fn(Progress) + Sync)) -> Result<Report, String> {
        let start = Instant::now();
        let root = root(dest);
        let snap = root.join("snapshots").join(stamp());
        let io = |e: std::io::Error| format!("Could not write to {}: {e}", dest.display());
        std::fs::create_dir_all(&snap).map_err(io)?;
        std::fs::write(snap.join("README.txt"), README).map_err(io)?;
        let mut r = Report { snapshot: snap.display().to_string(), ..Default::default() };
        let step = |s| tick(Progress { step: s, files: 0, bytes: 0 });

        if cfg.apps {
            step("apps");
            let dir = snap.join("apps");
            std::fs::create_dir_all(&dir).map_err(io)?;
            let list = apps::installed();
            std::fs::write(dir.join("installed-apps.csv"), apps::to_csv(&list)).map_err(io)?;
            r.apps = list.len();
            if apps::winget_available() {
                match apps::winget_export(&dir.join("winget.json")) {
                    Ok(()) => r.winget = true,
                    Err(e) => r.failures.push(e),
                }
            }
        }

        if cfg.browsers && !self.cancel.load(Ordering::SeqCst) {
            step("browsers");
            for b in browsers::find() {
                for p in &b.profiles {
                    let dir = snap.join("browsers").join(b.name).join(safe_name(&p.name));
                    match browsers::backup_profile(&b, p, &dir) {
                        Ok(()) => {
                            let marks = p.bookmarks.map(|n| format!("{n} bookmarks")).unwrap_or_else(|| "bookmarks".into());
                            r.browsers.push(format!("{}, {}: {marks}, {} extensions", b.name, p.name, p.extensions.len()));
                        }
                        Err(e) => r.failures.push(format!("{} {}: {e}", b.name, p.name)),
                    }
                }
            }
        }

        if cfg.wifi && !self.cancel.load(Ordering::SeqCst) {
            step("wifi");
            let names = wifi::networks();
            r.wifi = names.len();
            if !names.is_empty() {
                std::fs::write(snap.join("wifi-networks.txt"), names.join("\r\n") + "\r\n").map_err(io)?;
            }
        }

        if !cfg.folders.is_empty() && !self.cancel.load(Ordering::SeqCst) {
            let progress = copy::Progress::default();
            let done = AtomicBool::new(false);
            let mut totals = copy::Totals::default();
            std::thread::scope(|s| {
                s.spawn(|| {
                    while !done.load(Ordering::Relaxed) {
                        tick(Progress {
                            step: "folders",
                            files: progress.files.load(Ordering::Relaxed),
                            bytes: progress.bytes.load(Ordering::Relaxed),
                        });
                        std::thread::sleep(std::time::Duration::from_millis(250));
                    }
                });
                for f in &cfg.folders {
                    if !f.is_dir() {
                        totals.failures.push(format!("{} is not there any more", f.display()));
                        continue;
                    }
                    copy::mirror(f, &copy::target(&root.join("folders"), f), &self.cancel, &progress, &mut totals);
                }
                done.store(true, Ordering::Relaxed);
            });
            r.files_copied = totals.copied;
            r.bytes_copied = totals.bytes;
            r.files_unchanged = totals.unchanged;
            r.failures.extend(totals.failures);
        }

        r.cancelled = self.cancel.load(Ordering::SeqCst);
        r.finished_at = crate::drives::now_secs();
        r.secs = start.elapsed().as_secs_f64();
        let _ = std::fs::write(snap.join(REPORT), serde_json::to_vec_pretty(&r).unwrap_or_default());
        prune(&root.join("snapshots"), KEEP);
        Ok(r)
    }
}

/// Removes the oldest snapshots past `keep`. Only folders fettle made: named by date and holding
/// a report.
pub fn prune(dir: &Path, keep: usize) {
    let mut snaps: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            is_stamp(&name) && p.join(REPORT).is_file()
        })
        .collect();
    snaps.sort();
    let extra = snaps.len().saturating_sub(keep);
    for old in &snaps[..extra] {
        let _ = std::fs::remove_dir_all(old);
    }
}

fn is_stamp(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 15
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b' ',
            _ => c.is_ascii_digit(),
        })
}

/// Weekly backup, from the monitor thread. Runs when a week has passed and the destination is
/// there, so a USB drive plugged in later still gets its backup.
pub fn tick(app: &tauri::AppHandle) {
    use tauri::Manager;
    let cfg = app.state::<crate::AppState>().config.lock().unwrap().backup.clone();
    if !cfg.weekly || cfg.destination.as_ref().is_none_or(|d| !d.is_dir()) {
        return;
    }
    if last().is_some_and(|r| crate::drives::now_secs().saturating_sub(r.finished_at) < WEEK_SECS) {
        return;
    }
    if app.state::<Backup>().busy() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<Backup>();
        let result = state.run(&cfg, |_| {});
        if let Ok(r) = &result {
            save_last(r);
        }
        let (title, body) = match &result {
            Ok(r) if r.failures.is_empty() => ("Weekly backup done".to_string(), summary(r)),
            Ok(r) => ("Weekly backup done, with problems".to_string(), format!("{} item(s) could not be copied. Open fettle to see them.", r.failures.len())),
            Err(e) => ("Weekly backup did not run".to_string(), e.clone()),
        };
        let toast = crate::notify::Toast { tag: "backup", title: &title, body: &body, launch: "open:backup", actions: &[] };
        let handle = app.clone();
        let _ = crate::notify::show(&toast, move |arg| crate::cleaner::commands::on_toast(&handle, &arg));
    });
}

pub fn summary(r: &Report) -> String {
    let mut parts = Vec::new();
    if r.apps > 0 {
        parts.push(format!("{} apps", r.apps));
    }
    if !r.browsers.is_empty() {
        parts.push(format!("{} browser profile(s)", r.browsers.len()));
    }
    if r.files_copied > 0 {
        parts.push(format!("{} new or changed files", r.files_copied));
    }
    if parts.is_empty() { "Nothing new to copy.".into() } else { parts.join(", ") + "." }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_for_folders() {
        assert_eq!(safe_name("Work: Main?"), "Work_ Main_");
        assert_eq!(safe_name(" .. "), "_");
        assert_eq!(safe_name("Person 1."), "Person 1");
    }

    #[test]
    fn stamps_are_recognised() {
        assert!(is_stamp(&stamp()));
        assert!(is_stamp("2026-12-09 1430"));
        assert!(!is_stamp("2026-12-09 14:30"));
        assert!(!is_stamp("my stuff"));
    }

    #[test]
    fn prune_keeps_the_newest_and_leaves_other_folders() {
        let dir = std::env::temp_dir().join(format!("fettle-prune-{}", std::process::id()));
        for name in ["2026-01-01 1000", "2026-02-01 1000", "2026-03-01 1000"] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            std::fs::write(dir.join(name).join(REPORT), "{}").unwrap();
        }
        std::fs::create_dir_all(dir.join("2025-01-01 1000")).unwrap(); // no report: not ours
        std::fs::create_dir_all(dir.join("photos")).unwrap();
        prune(&dir, 2);
        let mut left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(left, ["2025-01-01 1000", "2026-02-01 1000", "2026-03-01 1000", "photos"]);
    }

    #[test]
    fn check_refuses_missing_and_nested_places() {
        let mut cfg = config::Backup::default();
        assert!(check(&cfg).is_err());
        let tmp = std::env::temp_dir();
        cfg.destination = Some(tmp.join("fettle-no-such-place"));
        assert!(check(&cfg).unwrap_err().contains("not there"));
        cfg.destination = Some(tmp.clone());
        cfg.folders = vec![tmp.parent().unwrap().to_path_buf()];
        assert!(check(&cfg).unwrap_err().contains("inside each other"));
        cfg.folders.clear();
        assert_eq!(check(&cfg).unwrap(), tmp);
    }

    /// FETTLE_BACKUP_DEST=<folder> cargo test real_backup -- --ignored --nocapture
    #[test]
    #[ignore = "runs winget and reads the real browsers"]
    fn real_backup() {
        let dest = PathBuf::from(std::env::var("FETTLE_BACKUP_DEST").expect("set FETTLE_BACKUP_DEST"));
        std::fs::create_dir_all(&dest).unwrap();
        let cfg = config::Backup { destination: Some(dest.clone()), weekly: false, ..Default::default() };
        let r = Backup::default().run(&cfg, |_| {}).unwrap();
        println!("{r:#?}");
        let mut stack = vec![PathBuf::from(&r.snapshot)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let m = e.metadata().unwrap();
                if m.is_dir() {
                    stack.push(e.path());
                } else {
                    println!("{:>10}  {}", m.len(), e.path().strip_prefix(&r.snapshot).unwrap().display());
                }
            }
        }
    }

    #[test]
    fn full_run_into_a_temp_folder() {
        let base = std::env::temp_dir().join(format!("fettle-backup-{}", std::process::id()));
        let (dest, src) = (base.join("dest"), base.join("notes"));
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("todo.txt"), "milk").unwrap();
        // winget is slow and online, so leave it to the real backup.
        let cfg = config::Backup { destination: Some(dest.clone()), folders: vec![src.clone()], apps: false, browsers: true, wifi: true, weekly: false };
        let r = Backup::default().run(&cfg, |_| {}).unwrap();
        let root = root(&dest);
        let ok = Path::new(&r.snapshot).join("README.txt").is_file()
            && Path::new(&r.snapshot).join(REPORT).is_file()
            && copy::target(&root.join("folders"), &src).join("todo.txt").is_file();
        let _ = std::fs::remove_dir_all(&base);
        assert!(ok, "{r:?}");
        assert_eq!(r.files_copied, 1);
        assert!(!r.cancelled);
    }
}
