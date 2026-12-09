//! Parallel walk of a whole volume into a tree of folders. Reparse point folders (junctions,
//! symlinks, mount points, cloud folders) are never entered, so nothing is counted twice and
//! the walk never leaves the volume.

use std::cmp::Reverse;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use rayon::prelude::*;

use crate::cleaner::safety::is_reparse;

/// Files at least this big are kept by name, so the map can show them as tiles.
pub const LEAF_MIN: u64 = 32 * 1024 * 1024;
const LEAF_MAX: usize = 64;

const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_OFFLINE: u32 = 0x1000;
const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x40000;
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x400000;
/// Online only cloud files report their full size but take no space on the disk.
const NOT_LOCAL: u32 = FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Dir {
    pub name: Box<str>,
    /// Everything below this folder.
    pub bytes: u64,
    pub files: u64,
    /// Largest first.
    pub dirs: Vec<Dir>,
    /// Files of at least LEAF_MIN directly in this folder, largest first.
    pub big: Vec<(Box<str>, u64)>,
    /// The folder could not be listed, usually access denied.
    pub denied: bool,
}

/// Folders smaller than this never get a tile of their own, so they are not kept: their size and
/// file count stay in the parent's totals and show in its "Files" tile. Cuts C: to a fraction.
pub const KEEP_MIN: u64 = 1 << 20;

impl Dir {
    /// Drops subfolders under `min` bytes, all the way down.
    pub fn prune(&mut self, min: u64) {
        self.dirs.retain(|d| d.bytes >= min);
        self.dirs.shrink_to_fit();
        for d in &mut self.dirs {
            d.prune(min);
        }
    }

    /// Files directly in this folder that are not in `big`.
    pub fn small(&self) -> (u64, u64) {
        let bytes = self.bytes - self.dirs.iter().map(|d| d.bytes).sum::<u64>() - self.big.iter().map(|f| f.1).sum::<u64>();
        let files = self.files - self.dirs.iter().map(|d| d.files).sum::<u64>() - self.big.len() as u64;
        (bytes, files)
    }

    pub fn find(&self, path: &[String]) -> Option<&Dir> {
        path.iter().try_fold(self, |d, name| d.dirs.iter().find(|c| *c.name == **name))
    }

    /// Calls `f` with the path of every folder, parents first. `f` returns false to skip the subtree.
    pub fn visit<'a>(&'a self, path: &mut Vec<&'a str>, f: &mut impl FnMut(&[&'a str], &'a Dir) -> bool) {
        if !f(path, self) {
            return;
        }
        for d in &self.dirs {
            path.push(&d.name);
            d.visit(path, f);
            path.pop();
        }
    }
}

#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
}

/// Walks `path` on the current rayon pool. A cancelled walk returns a partial tree.
pub fn walk(path: &Path, name: Box<str>, cancel: &AtomicBool, progress: &Progress) -> Dir {
    let mut dir = Dir { name, ..Default::default() };
    if cancel.load(Ordering::Relaxed) {
        return dir;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        dir.denied = true;
        return dir;
    };

    let mut subdirs = Vec::new();
    let (mut bytes, mut files) = (0u64, 0u64);
    for e in entries.flatten() {
        // DirEntry::metadata comes from the directory listing: no file is opened, nothing is followed.
        let Ok(m) = e.metadata() else { continue };
        let attrs = m.file_attributes();
        if attrs & FILE_ATTRIBUTE_DIRECTORY != 0 {
            if !is_reparse(&m) {
                subdirs.push(e.file_name());
            }
        } else if !m.is_symlink() && attrs & NOT_LOCAL == 0 {
            let len = m.len();
            bytes += len;
            files += 1;
            if len >= LEAF_MIN {
                dir.big.push((e.file_name().to_string_lossy().into(), len));
            }
        }
    }
    progress.files.fetch_add(files, Ordering::Relaxed);
    progress.bytes.fetch_add(bytes, Ordering::Relaxed);

    dir.dirs = subdirs
        .into_par_iter()
        .map(|n| walk(&path.join(&n), n.to_string_lossy().into(), cancel, progress))
        .collect();
    dir.dirs.sort_unstable_by_key(|d| Reverse(d.bytes));
    dir.big.sort_unstable_by_key(|f| Reverse(f.1));
    dir.big.truncate(LEAF_MAX);
    dir.bytes = bytes + dir.dirs.iter().map(|d| d.bytes).sum::<u64>();
    dir.files = files + dir.dirs.iter().map(|d| d.files).sum::<u64>();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaner::walk::pool;

    #[test]
    fn prune_drops_small_folders_but_keeps_their_size() {
        let leaf = |name: &str, bytes| Dir { name: name.into(), bytes, files: 1, ..Default::default() };
        let mut root = Dir {
            name: "C:".into(),
            bytes: 3 << 20,
            files: 3,
            dirs: vec![Dir { dirs: vec![leaf("small", 10)], ..leaf("big", 2 << 20) }, leaf("tiny", 10)],
            ..Default::default()
        };
        root.prune(KEEP_MIN);
        assert_eq!(root.dirs.len(), 1);
        assert!(root.dirs[0].dirs.is_empty());
        assert_eq!(root.small(), ((3 << 20) - (2 << 20), 2), "the tiny folder counts as loose files");
    }

    #[test]
    fn builds_a_sorted_tree_and_skips_junctions() {
        let root = std::env::temp_dir().join(format!("fettle-space-{}", std::process::id()));
        let outside = std::env::temp_dir().join(format!("fettle-space-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
        std::fs::create_dir_all(root.join("small")).unwrap();
        std::fs::create_dir_all(root.join("large/deep")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(root.join("top.txt"), [0u8; 5]).unwrap();
        std::fs::write(root.join("small/a.txt"), [0u8; 10]).unwrap();
        std::fs::write(root.join("large/deep/b.bin"), [0u8; 300]).unwrap();
        std::fs::write(outside.join("huge.bin"), [0u8; 5000]).unwrap();
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(root.join("link"))
            .arg(&outside)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok);

        let progress = Progress::default();
        let tree = pool().install(|| walk(&root, "root".into(), &AtomicBool::new(false), &progress));

        let _ = std::fs::remove_dir(root.join("link"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);

        assert_eq!((tree.bytes, tree.files), (315, 3));
        let names: Vec<_> = tree.dirs.iter().map(|d| &*d.name).collect();
        assert_eq!(names, ["large", "small"], "sorted by size, junction skipped");
        assert_eq!(tree.small(), (5, 1));
        assert_eq!(tree.find(&["large".into(), "deep".into()]).unwrap().bytes, 300);
        assert!(tree.find(&["link".into()]).is_none());
        assert_eq!(progress.files.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn missing_folder_is_marked_denied() {
        let d = walk(Path::new(r"C:\no\such\folder\fettle"), "x".into(), &AtomicBool::new(false), &Progress::default());
        assert!(d.denied);
        assert_eq!(d.bytes, 0);
    }
}
