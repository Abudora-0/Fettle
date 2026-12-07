//! Directory walking for the cleaner. Never enters a reparse point (junction, symlink, mount
//! point, cloud placeholder folder), always checks the cancel flag.

use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use rayon::prelude::*;

use super::safety::is_reparse;

const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Stats {
    pub bytes: u64,
    pub files: u64,
    pub newest: Option<SystemTime>,
}

impl Stats {
    pub fn add(&mut self, bytes: u64, modified: Option<SystemTime>) {
        self.bytes += bytes;
        self.files += 1;
        self.newest = newer(self.newest, modified);
    }

    pub fn merge(mut self, o: Stats) -> Stats {
        self.bytes += o.bytes;
        self.files += o.files;
        self.newest = newer(self.newest, o.newest);
        self
    }
}

pub fn newer(a: Option<SystemTime>, b: Option<SystemTime>) -> Option<SystemTime> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (x, None) => x,
        (None, y) => y,
    }
}

/// One directory listing: files with metadata, and subdirectories that are safe to enter.
/// DirEntry::metadata does not follow links on Windows.
pub fn list(dir: &Path) -> (Vec<(PathBuf, Metadata)>, Vec<PathBuf>) {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (files, dirs);
    };
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        // A junction reports as a symlink, not a directory, so look at the raw attribute.
        if m.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0 {
            if !is_reparse(&m) {
                dirs.push(e.path());
            }
        } else if !m.is_symlink() {
            files.push((e.path(), m));
        }
    }
    (files, dirs)
}

/// Total size, file count and newest change time of everything below `dir`. Runs in parallel
/// on the current rayon pool.
pub fn stats(dir: &Path, cancel: &AtomicBool) -> Stats {
    if cancel.load(Ordering::Relaxed) {
        return Stats::default();
    }
    let (files, dirs) = list(dir);
    let mut s = Stats::default();
    for (_, m) in &files {
        s.add(m.len(), m.modified().ok());
    }
    let sub = dirs.par_iter().map(|d| stats(d, cancel)).reduce(Stats::default, Stats::merge);
    s.merge(sub)
}

/// A pool for one scan: one thread less than the CPU count, below normal priority.
/// Dropped after the scan so the tray agent holds no idle threads.
pub fn pool() -> rayon::ThreadPool {
    let threads = std::thread::available_parallelism().map(|n| n.get().saturating_sub(1).max(1)).unwrap_or(1);
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(|i| format!("fettle-scan-{i}"))
        .start_handler(|_| unsafe {
            use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        })
        .build()
        .expect("scan thread pool")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_files_and_skips_junctions() {
        let root = std::env::temp_dir().join(format!("fettle-walk-{}", std::process::id()));
        let outside = std::env::temp_dir().join(format!("fettle-walk-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
        std::fs::create_dir_all(root.join("a/b")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(root.join("one.txt"), [0u8; 10]).unwrap();
        std::fs::write(root.join("a/b/two.txt"), [0u8; 20]).unwrap();
        std::fs::write(outside.join("big.bin"), [0u8; 1000]).unwrap();
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(root.join("link"))
            .arg(&outside)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok);

        let s = pool().install(|| stats(&root, &AtomicBool::new(false)));
        assert_eq!((s.bytes, s.files), (30, 2));
        assert!(s.newest.is_some());

        let _ = std::fs::remove_dir(root.join("link"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn cancelled_walk_stops() {
        let s = stats(&std::env::temp_dir(), &AtomicBool::new(true));
        assert_eq!(s, Stats::default());
    }
}
