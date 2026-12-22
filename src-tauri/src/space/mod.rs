//! Space map: walks a drive, keeps the folder tree, and lists any folder of it on request.
//! The tree stays in memory only while the main window is open; the last scan of each drive is
//! cached on disk.

pub mod cache;
pub mod entries;
pub mod hints;
pub mod walk;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use entries::{Change, Entry, Kind};
use walk::{Dir, Progress};

/// The list of big files stops at this many.
const MAX_LARGE_FILES: usize = 200;
/// Growth worth naming in "What grew", and how many places to name.
const MIN_GROWTH: i64 = 200 << 20;
const MAX_GROWN: usize = 5;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub letter: char,
    /// Unix seconds.
    pub scanned_at: u64,
    pub secs: f64,
    pub files: u64,
    /// What the walk could see.
    pub bytes: u64,
    /// What Windows says is used on the drive.
    pub used: u64,
    pub top: Vec<Top>,
    pub node_modules: Group,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Top {
    pub name: String,
    pub bytes: u64,
    pub category: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub count: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub summary: Summary,
    /// Folder being shown, from the drive root. Empty for the root.
    pub path: Vec<String>,
    pub bytes: u64,
    pub files: u64,
    pub entries: Vec<Entry>,
    /// When the scan that changes are measured against was made, if there is one.
    pub since: Option<u64>,
    /// Where the drive grew since then. Only filled at the root.
    pub grown: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LargeFile {
    /// Folder names from the drive root, then the file name.
    pub path: Vec<String>,
    pub bytes: u64,
    pub category: &'static str,
}

pub struct Scan {
    pub root: Dir,
    pub summary: Summary,
    /// An older scan to compare with, and when it was made.
    pub before: Option<(u64, Dir)>,
}

#[derive(Default)]
pub struct Space {
    scans: Mutex<BTreeMap<char, Arc<Scan>>>,
    cancel: AtomicBool,
    busy: AtomicBool,
}

struct Busy<'a>(&'a AtomicBool);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Only fixed and removable drives fettle lists, as their used space.
fn drive(letter: char) -> Result<(char, u64), String> {
    let letter = letter.to_ascii_uppercase();
    crate::drives::volumes()
        .into_iter()
        .find(|v| v.letter == letter)
        .map(|v| (letter, v.total_bytes - v.free_bytes))
        .ok_or_else(|| format!("{letter}: is not a local drive"))
}

impl Space {
    /// Walks the whole drive. `tick` is called a few times a second with what was counted so far.
    /// A stopped scan returns None and keeps the previous result.
    pub fn scan(&self, letter: char, tick: impl Fn(u64, u64) + Sync) -> Result<Option<Summary>, String> {
        let (letter, used) = drive(letter)?;
        if self.busy.swap(true, Ordering::SeqCst) {
            return Err("A scan is already running.".into());
        }
        let _busy = Busy(&self.busy);
        self.cancel.store(false, Ordering::SeqCst);

        let start = Instant::now();
        let progress = Progress::default();
        let done = AtomicBool::new(false);
        let root = std::thread::scope(|s| {
            s.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    tick(progress.files.load(Ordering::Relaxed), progress.bytes.load(Ordering::Relaxed));
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            });
            let path = PathBuf::from(format!("{letter}:\\"));
            let root = crate::cleaner::walk::pool()
                .install(|| walk::walk(&path, format!("{letter}:").into(), &self.cancel, &progress));
            done.store(true, Ordering::Relaxed);
            root
        });
        if self.cancel.load(Ordering::SeqCst) {
            return Ok(None);
        }

        let mut root = root;
        let summary = summarize(letter, used, &root, start.elapsed().as_secs_f64());
        root.prune(walk::KEEP_MIN);
        let _ = cache::save(&cache::dir(), &summary, &root);
        self.scans.lock().unwrap().insert(letter, Arc::new(Scan { root, summary: summary.clone(), before: cache::before(&cache::dir(), letter) }));
        Ok(Some(summary))
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// The last scan of a drive, from memory or from the disk cache.
    fn get(&self, letter: char) -> Option<Arc<Scan>> {
        let letter = letter.to_ascii_uppercase();
        if let Some(s) = self.scans.lock().unwrap().get(&letter) {
            return Some(s.clone());
        }
        let base = cache::dir();
        let summary = cache::summary(&base, letter)?;
        let root = cache::tree(&base, letter).ok()?;
        let scan = Arc::new(Scan { root, summary, before: cache::before(&base, letter) });
        self.scans.lock().unwrap().insert(letter, scan.clone());
        Some(scan)
    }

    /// Frees the trees. The tray agent should not hold them once the window is gone.
    pub fn forget(&self) {
        self.scans.lock().unwrap().clear();
    }

    pub fn view(&self, letter: char, path: &[String]) -> Option<View> {
        let scan = self.get(letter)?;
        // A folder that is gone from the tree (after a rescan) falls back to the root.
        let (dir, path) = match scan.root.find(path) {
            Some(d) => (d, path.to_vec()),
            None => (&scan.root, Vec::new()),
        };
        let at_root = path.is_empty();
        let unreadable = if at_root { scan.summary.used.saturating_sub(scan.root.bytes) } else { 0 };
        let before = scan.before.as_ref();
        Some(View {
            summary: scan.summary.clone(),
            bytes: dir.bytes,
            files: dir.files,
            entries: entries::entries(dir, &path, before.and_then(|b| b.1.find(&path)), unreadable),
            since: before.map(|b| b.0),
            grown: before.filter(|_| at_root).map_or_else(Vec::new, |b| entries::grown(dir, &b.1, MIN_GROWTH, MAX_GROWN)),
            path,
        })
    }

    pub fn large_files(&self, letter: char, min_bytes: u64) -> Option<Vec<LargeFile>> {
        let scan = self.get(letter)?;
        let mut out = Vec::new();
        scan.root.visit(&mut Vec::new(), &mut |path, d| {
            if d.bytes < min_bytes {
                return false;
            }
            for (name, bytes) in d.big.iter().filter(|f| f.1 >= min_bytes) {
                let full: Vec<String> = path.iter().map(|s| s.to_string()).chain([name.to_string()]).collect();
                out.push(LargeFile { category: entries::category(&full, Kind::File), path: full, bytes: *bytes });
            }
            true
        });
        out.sort_by_key(|f| std::cmp::Reverse(f.bytes));
        out.truncate(MAX_LARGE_FILES);
        Some(out)
    }

    /// Full path of a folder or file that the last scan saw. Anything else is refused, so the
    /// webview cannot name an arbitrary path.
    pub fn resolve(&self, letter: char, path: &[String]) -> Option<PathBuf> {
        let scan = self.get(letter)?;
        let (last, parents) = path.split_last()?;
        let parent = scan.root.find(parents)?;
        let known = parent.dirs.iter().any(|d| *d.name == **last) || parent.big.iter().any(|f| *f.0 == **last);
        known.then(|| path.iter().fold(PathBuf::from(format!("{}:\\", scan.summary.letter)), |p, n| p.join(n)))
    }
}

pub fn summary(letter: char) -> Option<Summary> {
    cache::summary(&cache::dir(), letter.to_ascii_uppercase())
}

fn top(dir: &Dir, path: &[String], n: usize) -> Vec<Top> {
    dir.dirs
        .iter()
        .take(n)
        .map(|d| {
            let mut here = path.to_vec();
            here.push(d.name.to_string());
            Top { name: d.name.to_string(), bytes: d.bytes, category: entries::category(&here, Kind::Folder).into() }
        })
        .collect()
}

fn summarize(letter: char, used: u64, root: &Dir, secs: f64) -> Summary {
    let mut node_modules = Group::default();
    root.visit(&mut Vec::new(), &mut |_, d| {
        if d.name.eq_ignore_ascii_case("node_modules") {
            node_modules.count += 1;
            node_modules.bytes += d.bytes;
            return false;
        }
        true
    });
    Summary {
        letter,
        scanned_at: crate::drives::now_secs(),
        secs,
        files: root.files,
        bytes: root.bytes,
        used,
        top: top(root, &[], 8),
        node_modules,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Dir {
        let leaf = |name: &str, bytes| Dir { name: name.into(), bytes, files: 1, ..Default::default() };
        let site = Dir { name: "site".into(), bytes: 300, files: 2, dirs: vec![leaf("node_modules", 250)], ..Default::default() };
        let code = Dir { name: "code".into(), bytes: 300, files: 2, dirs: vec![site], ..Default::default() };
        let users = Dir {
            name: "Users".into(),
            bytes: 2_500,
            files: 4,
            dirs: vec![code],
            big: vec![("movie.mkv".into(), 2_000), ("small.iso".into(), 200)],
            ..Default::default()
        };
        Dir { name: "C:".into(), bytes: 2_600, files: 5, dirs: vec![users, leaf("node_modules", 100)], ..Default::default() }
    }

    fn space_with(root: Dir) -> Space {
        let s = Space::default();
        let summary = summarize('C', 3_000, &root, 1.0);
        s.scans.lock().unwrap().insert('C', Arc::new(Scan { root, summary, before: None }));
        s
    }

    #[test]
    fn summary_counts_outer_node_modules_only() {
        let s = summarize('C', 3_000, &tree(), 2.5);
        assert_eq!(s.node_modules, Group { count: 2, bytes: 350 });
        assert_eq!(s.top[0].name, "Users");
        assert_eq!((s.files, s.bytes, s.used), (5, 2_600, 3_000));
    }

    #[test]
    fn view_shows_unreadable_only_at_the_root() {
        let s = space_with(tree());
        let root = s.view('c', &[]).unwrap();
        assert!(root.entries.iter().any(|t| t.kind == Kind::Unreadable && t.bytes == 400));
        let users = s.view('C', &["Users".into()]).unwrap();
        assert_eq!(users.path, ["Users"]);
        assert!(users.entries.iter().all(|t| t.kind != Kind::Unreadable));
        // A stale path falls back to the root.
        assert!(s.view('C', &["Gone".into()]).unwrap().path.is_empty());
    }

    #[test]
    fn large_files_are_sorted_and_filtered() {
        let s = space_with(tree());
        let files = s.large_files('C', 150).unwrap();
        let names: Vec<_> = files.iter().map(|f| f.path.join("\\")).collect();
        assert_eq!(names, ["Users\\movie.mkv", "Users\\small.iso"]);
        assert_eq!(files[0].category, "media");
        assert!(s.large_files('C', 5_000).unwrap().is_empty());
    }

    /// cargo test real_scan -- --ignored --nocapture
    #[test]
    #[ignore = "walks a whole drive"]
    fn real_scan() {
        let letter = std::env::var("FETTLE_SCAN").ok().and_then(|v| v.chars().next()).unwrap_or('C');
        let before = crate::memory::app_private_bytes();
        let s = Space::default();
        let sum = s.scan(letter, |_, _| {}).unwrap().unwrap();
        let after = crate::memory::app_private_bytes();
        let gb = |b: u64| b as f64 / 1e9;
        println!(
            "{letter}: {} files, {:.1} GB seen of {:.1} GB used, {:.1} s, private memory {:.0} -> {:.0} MB",
            sum.files,
            gb(sum.bytes),
            gb(sum.used),
            sum.secs,
            before as f64 / 1e6,
            after as f64 / 1e6
        );
        println!("node_modules: {} folders, {:.1} GB", sum.node_modules.count, gb(sum.node_modules.bytes));
        let v = s.view(letter, &[]).unwrap();
        for t in &v.entries {
            println!("  {:<40} {:>8.1} GB  {:?} {}", t.name, gb(t.bytes), t.kind, t.category);
        }
        let big = s.large_files(letter, 1 << 30).unwrap();
        println!("files over 1 GB: {}", big.len());
        let cache = std::fs::metadata(cache::dir().join(format!("{letter}.bin"))).map(|m| m.len()).unwrap_or(0);
        println!("cache file {:.1} MB", cache as f64 / 1e6);
    }

    #[test]
    fn resolve_only_knows_scanned_paths() {
        let s = space_with(tree());
        assert_eq!(s.resolve('C', &["Users".into(), "movie.mkv".into()]), Some(PathBuf::from(r"C:\Users\movie.mkv")));
        assert_eq!(s.resolve('C', &["Users".into(), "code".into()]), Some(PathBuf::from(r"C:\Users\code")));
        assert_eq!(s.resolve('C', &["Windows".into(), "System32".into()]), None);
        assert_eq!(s.resolve('C', &["..".into()]), None);
        assert_eq!(s.resolve('C', &[]), None);
    }
}
