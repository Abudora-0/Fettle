//! One way folder copy: new and changed files go to the backup, nothing there is ever deleted.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use crate::cleaner::safety::is_reparse;

const MAX_FAILURES: usize = 50;
/// FAT32 and exFAT keep modified times to 2 seconds.
const TIME_SLACK: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Totals {
    pub copied: u64,
    pub bytes: u64,
    pub unchanged: u64,
    pub failures: Vec<String>,
}

impl Totals {
    fn fail(&mut self, path: &Path, e: impl std::fmt::Display) {
        if self.failures.len() < MAX_FAILURES {
            self.failures.push(format!("{}: {e}", path.display()));
        }
    }
}

/// Where a source folder lands inside the backup: "D:\Code\notes" becomes "<into>\D\Code\notes",
/// so two folders with the same name never meet.
pub fn target(into: &Path, src: &Path) -> PathBuf {
    let mut out = into.to_path_buf();
    for c in src.components() {
        match c {
            std::path::Component::Prefix(p) => {
                let s = p.as_os_str().to_string_lossy();
                out.push(s.trim_end_matches(':').trim_start_matches(r"\\?\").replace(['\\', ':'], "_"));
            }
            std::path::Component::Normal(n) => out.push(n),
            _ => {}
        }
    }
    out
}

fn same(src: &std::fs::Metadata, dst: &Path) -> bool {
    let Ok(d) = std::fs::metadata(dst) else { return false };
    if d.len() != src.len() {
        return false;
    }
    match (src.modified(), d.modified()) {
        (Ok(s), Ok(d)) => d + TIME_SLACK >= s,
        _ => false,
    }
}

/// Copies `src` into `dst`. Junctions and links are not followed. Stops between files when
/// `cancel` is set.
pub fn mirror(src: &Path, dst: &Path, cancel: &AtomicBool, progress: &Progress, totals: &mut Totals) {
    let mut stack = vec![(src.to_path_buf(), dst.to_path_buf())];
    while let Some((from, to)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        if let Err(e) = std::fs::create_dir_all(&to) {
            totals.fail(&to, e);
            continue;
        }
        let entries = match std::fs::read_dir(&from) {
            Ok(r) => r,
            Err(e) => {
                totals.fail(&from, e);
                continue;
            }
        };
        for entry in entries.flatten() {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            if is_reparse(&meta) {
                continue;
            }
            let out = to.join(entry.file_name());
            if meta.is_dir() {
                stack.push((path, out));
                continue;
            }
            progress.files.fetch_add(1, Ordering::Relaxed);
            if same(&meta, &out) {
                totals.unchanged += 1;
                continue;
            }
            // Copy beside the target first so a cancelled or failed copy never leaves half a file.
            let part = to.join(format!("{}.fettle-part", entry.file_name().to_string_lossy()));
            match std::fs::copy(&path, &part).and_then(|n| std::fs::rename(&part, &out).map(|_| n)) {
                Ok(n) => {
                    totals.copied += 1;
                    totals.bytes += n;
                    progress.bytes.fetch_add(n, Ordering::Relaxed);
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&part);
                    totals.fail(&path, e);
                }
            }
        }
    }
}

/// Refuses a folder that holds the backup or sits inside it, which would copy forever.
pub fn overlaps(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().to_lowercase().trim_end_matches('\\').to_string() + "\\";
    let (a, b) = (norm(a), norm(b));
    a.starts_with(&b) || b.starts_with(&a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_keeps_the_drive_and_path() {
        assert_eq!(target(Path::new(r"E:\fettle backup"), Path::new(r"D:\Code\notes")), Path::new(r"E:\fettle backup\D\Code\notes"));
    }

    #[test]
    fn overlap_checks_whole_folder_names() {
        assert!(overlaps(Path::new(r"D:\Code"), Path::new(r"d:\code\backup")));
        assert!(overlaps(Path::new(r"D:\Code\backup\"), Path::new(r"D:\Code")));
        assert!(!overlaps(Path::new(r"D:\Code"), Path::new(r"D:\Codes")));
    }

    #[test]
    fn copies_new_and_changed_files_and_never_deletes() {
        let base = std::env::temp_dir().join(format!("fettle-copy-{}", std::process::id()));
        let (src, dst) = (base.join("src"), base.join("dst"));
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::write(src.join("a.txt"), "one").unwrap();
        std::fs::write(src.join("sub").join("b.txt"), "two").unwrap();

        let run = || {
            let mut t = Totals::default();
            mirror(&src, &dst, &AtomicBool::new(false), &Progress::default(), &mut t);
            t
        };
        let first = run();
        assert_eq!((first.copied, first.unchanged), (2, 0));
        assert_eq!(std::fs::read_to_string(dst.join("sub").join("b.txt")).unwrap(), "two");

        std::fs::write(src.join("a.txt"), "changed").unwrap();
        std::fs::remove_file(src.join("sub").join("b.txt")).unwrap();
        let second = run();
        assert_eq!((second.copied, second.unchanged), (1, 0));
        assert_eq!(std::fs::read_to_string(dst.join("a.txt")).unwrap(), "changed");
        assert!(dst.join("sub").join("b.txt").is_file(), "files removed from the source stay in the backup");
        assert!(std::fs::read_dir(&dst).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with(".fettle-part")));

        let third = run();
        assert_eq!((third.copied, third.unchanged), (0, 1));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cancel_stops_before_copying() {
        let base = std::env::temp_dir().join(format!("fettle-cancel-{}", std::process::id()));
        std::fs::create_dir_all(base.join("src")).unwrap();
        std::fs::write(base.join("src").join("a.txt"), "x").unwrap();
        let mut t = Totals::default();
        mirror(&base.join("src"), &base.join("dst"), &AtomicBool::new(true), &Progress::default(), &mut t);
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(t, Totals::default());
    }
}
