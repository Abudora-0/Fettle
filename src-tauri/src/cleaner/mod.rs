//! Cleaner: finds junk (temp files, caches, crash reports, old downloads), stale build folders,
//! old Ren'Py saves, old screenshots and files matched by the user's folder rules. Nothing is
//! deleted during a scan. Cleaning works on item ids from
//! the last scan only, and every path is checked again right before it goes.

pub mod commands;
pub mod bin;
pub mod files;
pub mod junk;
pub mod log;
pub mod node;
pub mod reminder;
pub mod renpy;
pub mod safety;
pub mod walk;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::config;
use safety::{Guard, Shape};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub path: String,
    pub bytes: u64,
    /// Folders or files this item removes.
    pub count: u64,
    pub age_days: Option<u32>,
    /// Why this item stays. Kept items are shown but cannot be cleaned.
    pub kept: Option<String>,
    /// A name to show instead of the path.
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub title: String,
    pub detail: String,
    /// Bytes of the items that can be cleaned.
    pub bytes: u64,
    /// Selected by default.
    pub checked: bool,
    /// Some groups list their items, the others are one row.
    pub show_items: bool,
    /// Removed for good even with the Recycle Bin on. Caches rebuild themselves.
    pub permanent: bool,
    pub items: Vec<Item>,
    pub errors: Vec<String>,
}

impl Group {
    pub fn new(id: &str, title: &str, detail: String, checked: bool, show_items: bool) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail,
            bytes: 0,
            checked,
            show_items,
            permanent: false,
            items: Vec::new(),
            errors: Vec::new(),
        }
    }

    pub fn finish(&mut self) {
        self.bytes = self.items.iter().filter(|i| i.kept.is_none()).map(|i| i.bytes).sum();
    }
}

/// What one item id deletes. Stays in Rust; the UI only ever sends ids back.
#[derive(Debug, Clone)]
pub struct Plan {
    pub root: PathBuf,
    pub shape: Shape,
    pub targets: Vec<(PathBuf, u64)>,
    pub disposal: Disposal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disposal {
    /// Recycle Bin or not, as the user set it.
    Setting,
    /// Ren'Py saves never skip the Recycle Bin.
    Recycle,
    /// Caches go for good, or cleaning them would free nothing.
    Delete,
}

pub struct Found {
    pub group: Group,
    pub plans: Vec<(String, Plan)>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub groups: Vec<Group>,
    pub found_bytes: u64,
    pub took_ms: u64,
    /// Unix seconds.
    pub finished_at: u64,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanResult {
    pub cleaned_bytes: u64,
    pub cleaned_count: u64,
    /// The part of `cleaned_bytes` that is gone for good.
    pub removed_bytes: u64,
    /// Cache files left because a program had them open.
    pub in_use: u64,
    pub failures: Vec<Failure>,
    pub can_undo: bool,
    /// Free space on the drive of the first cleaned path, after cleaning.
    pub free_bytes: Option<u64>,
    pub drive: Option<String>,
    pub report: ScanReport,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoResult {
    pub restored: usize,
    pub missing: usize,
}

struct Last {
    report: ScanReport,
    plans: HashMap<String, Plan>,
}

struct UndoBatch {
    paths: Vec<PathBuf>,
    started: i64,
}

#[derive(Default)]
pub struct Cleaner {
    last: Mutex<Option<Last>>,
    undo: Mutex<Option<UndoBatch>>,
    cancel: AtomicBool,
    busy: AtomicBool,
}

/// Clears the busy flag even when a scan panics.
struct Busy<'a>(&'a AtomicBool);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub fn age_days(t: Option<SystemTime>, now: SystemTime) -> Option<u32> {
    let d = now.duration_since(t?).unwrap_or_default();
    Some((d.as_secs() / 86_400) as u32)
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Cleaner {
    fn enter(&self) -> Result<Busy<'_>, String> {
        if self.busy.swap(true, Ordering::SeqCst) {
            return Err("A scan or cleanup is already running".into());
        }
        Ok(Busy(&self.busy))
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn last_report(&self) -> Option<ScanReport> {
        self.last.lock().unwrap().as_ref().map(|l| l.report.clone())
    }

    pub fn scan(&self, cfg: &config::Cleaner, progress: impl Fn(&str) + Sync) -> Result<ScanReport, String> {
        let _busy = self.enter()?;
        self.cancel.store(false, Ordering::SeqCst);
        let cancel = &self.cancel;
        let guard = Guard::from_env();
        let now = SystemTime::now();
        let start = Instant::now();

        let pool = walk::pool();
        let found: Vec<Found> = pool.install(|| {
            let mut out = Vec::new();
            progress("temporary files and caches");
            out.extend(junk::scan(&junk::Places::from_env(), cfg.old_after_days, &guard, cancel, now));
            progress("build folders");
            // Without folders of the user's own, look everywhere but Windows and programs.
            let auto = cfg.project_roots.is_empty();
            let roots = if auto { node::project_places(&guard) } else { cfg.project_roots.clone() };
            out.extend(node::scan(&roots, auto, cfg.active_project_days, &guard, cancel, now));
            progress("Ren'Py saves");
            out.push(renpy::scan(renpy::default_dir().as_deref(), cfg.old_after_days, &guard, cancel, now));
            progress("screenshots");
            out.push(files::screenshots(files::screenshots_dir().as_deref(), cfg.old_after_days, &guard, cancel, now));
            for (i, rule) in cfg.custom_rules.iter().enumerate() {
                progress("custom folders");
                out.push(files::custom(i, rule, &guard, cancel, now));
            }
            out
        });
        drop(pool);

        let mut plans = HashMap::new();
        let mut groups = Vec::new();
        for f in found {
            // Empty groups would only be noise, unless they have something to say.
            if f.group.items.is_empty() && f.group.errors.is_empty() && !f.group.id.starts_with("custom-") {
                continue;
            }
            plans.extend(f.plans);
            groups.push(f.group);
        }
        let report = ScanReport {
            found_bytes: groups.iter().map(|g| g.bytes).sum(),
            groups,
            took_ms: start.elapsed().as_millis() as u64,
            finished_at: unix_now(),
            cancelled: cancel.load(Ordering::SeqCst),
        };
        *self.last.lock().unwrap() = Some(Last { report: report.clone(), plans });
        Ok(report)
    }

    pub fn clean(&self, ids: &[String], recycle_bin: bool) -> Result<CleanResult, String> {
        let _busy = self.enter()?;
        let mut last_guard = self.last.lock().unwrap();
        let last = last_guard.as_mut().ok_or("Scan first")?;
        let guard = Guard::from_env();
        let mut log = log::Log::open();
        let started = unix_now() as i64;

        let mut result = CleanResult {
            cleaned_bytes: 0,
            cleaned_count: 0,
            removed_bytes: 0,
            in_use: 0,
            failures: Vec::new(),
            can_undo: false,
            free_bytes: None,
            drive: None,
            report: last.report.clone(),
        };
        let mut recycled_paths = Vec::new();
        let mut first_done: Option<PathBuf> = None;

        let wanted: HashSet<&String> = ids.iter().collect();
        for (id, plan) in last.plans.iter_mut().filter(|(id, _)| wanted.contains(id)) {
            let recycle = match plan.disposal {
                Disposal::Setting => recycle_bin,
                Disposal::Recycle => true,
                Disposal::Delete => false,
            };
            // A cache is thousands of files: one log line for the lot, and no list of busy ones.
            let cache = plan.disposal == Disposal::Delete;
            let mut cache_bytes = 0;
            let mut remaining = Vec::new();
            for (path, bytes) in plan.targets.drain(..) {
                let outcome = guard.check(&path, &plan.root, plan.shape).and_then(|_| remove(&path, plan.shape, recycle));
                match outcome {
                    Ok(()) => {
                        if cache {
                            cache_bytes += bytes;
                        } else {
                            log.line(if recycle { "recycled" } else { "deleted" }, bytes, &path, Some(id));
                        }
                        result.cleaned_bytes += bytes;
                        result.cleaned_count += 1;
                        first_done.get_or_insert_with(|| path.clone());
                        if recycle {
                            recycled_paths.push(path);
                        } else {
                            result.removed_bytes += bytes;
                        }
                    }
                    Err(reason) if cache && reason == IN_USE => {
                        result.in_use += 1;
                        remaining.push((path, bytes));
                    }
                    Err(reason) => {
                        log.line("skipped", bytes, &path, Some(&reason));
                        result.failures.push(Failure { path: path.display().to_string(), reason });
                        remaining.push((path, bytes));
                    }
                }
            }
            if cache_bytes > 0 {
                log.line("deleted", cache_bytes, &plan.root, Some(id));
            }
            plan.targets = remaining;
        }

        // Items that are fully cleaned disappear from the report; partly cleaned ones shrink.
        last.plans.retain(|_, p| !p.targets.is_empty());
        for g in &mut last.report.groups {
            g.items.retain_mut(|item| match last.plans.get(&item.id) {
                Some(p) => {
                    item.bytes = p.targets.iter().map(|t| t.1).sum();
                    item.count = p.targets.len() as u64;
                    // What a program held open is not waiting to be cleaned any more.
                    if wanted.contains(&item.id) && p.disposal == Disposal::Delete {
                        item.kept = Some("In use".into());
                    }
                    true
                }
                None => item.kept.is_some() || !wanted.contains(&item.id),
            });
            g.finish();
        }
        for item in last.report.groups.iter().flat_map(|g| &g.items).filter(|i| i.kept.is_some()) {
            last.plans.remove(&item.id);
        }
        last.report.found_bytes = last.report.groups.iter().map(|g| g.bytes).sum();
        result.report = last.report.clone();

        if !recycled_paths.is_empty() {
            *self.undo.lock().unwrap() = Some(UndoBatch { paths: recycled_paths, started });
            result.can_undo = true;
        }
        if let Some(p) = first_done {
            result.drive = drive_of(&p);
            result.free_bytes = result.drive.as_deref().and_then(free_space);
        }
        Ok(result)
    }

    /// Puts the last cleanup back from the Recycle Bin.
    pub fn undo(&self) -> Result<UndoResult, String> {
        let _busy = self.enter()?;
        let batch = self.undo.lock().unwrap().take().ok_or("Nothing to undo")?;
        let wanted: HashSet<String> = batch.paths.iter().map(|p| p.to_string_lossy().to_lowercase()).collect();

        let mut newest: HashMap<String, trash::TrashItem> = HashMap::new();
        for item in trash::os_limited::list().map_err(|e| e.to_string())? {
            let key = item.original_path().to_string_lossy().to_lowercase();
            // A minute of slack for clock rounding.
            if item.time_deleted + 60 < batch.started || !wanted.contains(&key) {
                continue;
            }
            if newest.get(&key).is_none_or(|old| old.time_deleted < item.time_deleted) {
                newest.insert(key, item);
            }
        }

        let found = newest.len();
        let mut log = log::Log::open();
        let items: Vec<trash::TrashItem> = newest.into_values().collect();
        for i in &items {
            log.line("restored", 0, &i.original_path(), None);
        }
        trash::os_limited::restore_all(items).map_err(|e| match e {
            trash::Error::RestoreCollision { path, .. } => format!("{} exists again, so it was not restored", path.display()),
            e => e.to_string(),
        })?;
        // The report no longer matches the disk.
        *self.last.lock().unwrap() = None;
        Ok(UndoResult { restored: found, missing: batch.paths.len() - found })
    }
}

fn remove(path: &Path, shape: Shape, recycle: bool) -> Result<(), String> {
    let r = if recycle {
        trash::delete(path).map_err(|e| e.to_string())
    } else if matches!(shape, Shape::NodeModules | Shape::CargoTarget) {
        // remove_dir_all does not follow junctions inside the tree.
        std::fs::remove_dir_all(path).map_err(|e| e.to_string())
    } else {
        std::fs::remove_file(path).map_err(|e| e.to_string())
    };
    r.map_err(|e| {
        // Windows says "access denied" rather than "in use" for a running program's file.
        if e.contains("used by another") || e.contains("os error 32") || e.contains("os error 5") {
            IN_USE.into()
        } else {
            e
        }
    })
}

const IN_USE: &str = "open in another program";

fn drive_of(p: &Path) -> Option<String> {
    match p.components().next()? {
        std::path::Component::Prefix(pre) => Some(pre.as_os_str().to_string_lossy().to_uppercase()),
        _ => None,
    }
}

fn free_space(drive: &str) -> Option<u64> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let root = HSTRING::from(format!("{drive}\\"));
    let mut free = 0u64;
    unsafe { GetDiskFreeSpaceExW(&root, Some(&mut free), None, None) }.ok()?;
    Some(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_is_whole_days() {
        let now = SystemTime::now();
        assert_eq!(age_days(Some(now - std::time::Duration::from_secs(86_400 * 3 + 5)), now), Some(3));
        assert_eq!(age_days(Some(now + std::time::Duration::from_secs(50)), now), Some(0));
        assert_eq!(age_days(None, now), None);
    }

    fn project(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("fettle-clean-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("app/node_modules/dep")).unwrap();
        std::fs::write(root.join("app/package.json"), "{}").unwrap();
        std::fs::write(root.join("app/node_modules/dep/index.js"), [0u8; 64]).unwrap();
        root
    }

    /// Scans with "untouched for 0 days" so the fresh test project counts as stale.
    fn scanned(root: &Path) -> (Cleaner, String) {
        let guard = Guard::from_env();
        let f = node::scan(&[root.to_path_buf()], false, 0, &guard, &AtomicBool::new(false), SystemTime::now()).remove(0);
        let id = f.plans[0].0.clone();
        let report = ScanReport { found_bytes: f.group.bytes, groups: vec![f.group], took_ms: 0, finished_at: 0, cancelled: false };
        let c = Cleaner::default();
        *c.last.lock().unwrap() = Some(Last { report, plans: f.plans.into_iter().collect() });
        (c, id)
    }

    #[test]
    fn clean_deletes_only_the_selected_ids() {
        let root = project("ok");
        let (c, id) = scanned(&root);
        let unknown = c.clean(&["node_modules:99".into()], false).unwrap();
        assert_eq!(unknown.cleaned_count, 0);
        assert!(root.join("app/node_modules").exists());

        let r = c.clean(&[id], false).unwrap();
        assert_eq!((r.cleaned_count, r.cleaned_bytes), (1, 64));
        assert!(r.failures.is_empty());
        assert!(!root.join("app/node_modules").exists());
        assert!(root.join("app/package.json").exists());
        assert_eq!(r.report.found_bytes, 0);
        assert!(!r.can_undo, "permanent delete has no undo");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_folder_swapped_for_a_junction_after_the_scan_is_refused() {
        let root = project("swap");
        let outside = std::env::temp_dir().join(format!("fettle-clean-outside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&outside);
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("precious.txt"), "keep me").unwrap();

        let (c, id) = scanned(&root);
        std::fs::remove_dir_all(root.join("app/node_modules")).unwrap();
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(root.join("app").join("node_modules"))
            .arg(&outside)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok);

        let r = c.clean(&[id], false).unwrap();
        assert_eq!(r.cleaned_count, 0);
        assert_eq!(r.failures.len(), 1);
        assert!(outside.join("precious.txt").exists());

        let _ = std::fs::remove_dir(root.join("app").join("node_modules"));
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(outside);
    }

    #[test]
    fn only_one_job_at_a_time() {
        let c = Cleaner::default();
        let _held = c.enter().unwrap();
        assert!(c.clean(&[], false).is_err());
    }

    /// Uses the real Recycle Bin. Run by hand: cargo test -p fettle recycle_and_undo -- --ignored
    #[test]
    #[ignore]
    fn recycle_and_undo() {
        let root = project("undo");
        let (c, id) = scanned(&root);
        let r = c.clean(&[id], true).unwrap();
        assert!(r.can_undo && r.removed_bytes == 0);
        assert!(!root.join("app/node_modules").exists());
        let u = c.undo().unwrap();
        assert_eq!((u.restored, u.missing), (1, 0));
        assert!(root.join("app/node_modules/dep/index.js").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    /// Read only scan of this machine with the saved config, plus D:\Code as a project root.
    /// Run by hand: cargo test -p fettle real_scan -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_scan() {
        let mut cfg = config::load().cleaner;
        if let Some(extra) = std::env::var_os("FETTLE_SCAN_ROOT") {
            cfg.project_roots.push(PathBuf::from(extra));
        }
        let r = Cleaner::default().scan(&cfg, |_| {}).unwrap();
        println!("took {} ms, found {} bytes", r.took_ms, r.found_bytes);
        for g in &r.groups {
            println!("{}: {} bytes, {} items, {} | {:?}", g.title, g.bytes, g.items.len(), g.detail, g.errors);
        }
    }

    #[test]
    fn drive_letter() {
        assert_eq!(drive_of(Path::new(r"c:\dev\x")).as_deref(), Some("C:"));
    }
}
