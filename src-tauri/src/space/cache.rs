//! Last scan per drive in %LOCALAPPDATA%\fettle\space: the folder tree as a compact binary file
//! (`C.bin`) and a small JSON summary (`C.json`) that the overview and flyout read without
//! loading the tree.

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use super::walk::{Dir, KEEP_MIN};
use super::Summary;

/// A rescan replaces the scan to compare with only when it is at least this much newer, so
/// scanning twice in a row does not wipe out "what grew".
const COMPARE_AFTER: u64 = 20 * 3600;

const MAGIC: &[u8; 5] = b"FTSP1";
/// Far above any real folder, low enough that a damaged file cannot make us allocate gigabytes.
const MAX_COUNT: u32 = 5_000_000;

pub fn dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("fettle").join("space")
}

fn paths(base: &Path, letter: char) -> (PathBuf, PathBuf) {
    (base.join(format!("{letter}.bin")), base.join(format!("{letter}.json")))
}

fn before_paths(base: &Path, letter: char) -> (PathBuf, PathBuf) {
    (base.join(format!("{letter}.before.bin")), base.join(format!("{letter}.before.json")))
}

pub fn save(base: &Path, summary: &Summary, root: &Dir) -> io::Result<()> {
    std::fs::create_dir_all(base)?;
    let (bin, json) = paths(base, summary.letter);
    if self::summary(base, summary.letter).is_some_and(|s| summary.scanned_at >= s.scanned_at + COMPARE_AFTER) {
        let (old_bin, old_json) = before_paths(base, summary.letter);
        std::fs::rename(&bin, old_bin)?;
        std::fs::rename(&json, old_json)?;
    }
    let tmp = bin.with_extension("bin.tmp");
    {
        let mut w = BufWriter::new(File::create(&tmp)?);
        w.write_all(MAGIC)?;
        put_dir(&mut w, root)?;
        w.flush()?;
    }
    std::fs::rename(&tmp, &bin)?;
    // The summary goes last: a summary on disk always has its tree next to it.
    std::fs::write(json, serde_json::to_vec(summary).map_err(io::Error::other)?)
}

pub fn summary(base: &Path, letter: char) -> Option<Summary> {
    let (bin, json) = paths(base, letter);
    if !bin.is_file() {
        return None;
    }
    serde_json::from_slice(&std::fs::read(json).ok()?).ok()
}

/// The older scan kept for comparison, with its time.
pub fn before(base: &Path, letter: char) -> Option<(u64, Dir)> {
    let (bin, json) = before_paths(base, letter);
    let summary: Summary = serde_json::from_slice(&std::fs::read(json).ok()?).ok()?;
    Some((summary.scanned_at, read_tree(&bin).ok()?))
}

pub fn tree(base: &Path, letter: char) -> io::Result<Dir> {
    read_tree(&paths(base, letter).0)
}

fn read_tree(path: &Path) -> io::Result<Dir> {
    let mut r = BufReader::new(File::open(path)?);
    let mut magic = [0u8; 5];
    r.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not a fettle space cache"));
    }
    get_dir(&mut r)
}

fn put_str(w: &mut impl Write, s: &str) -> io::Result<()> {
    let len = u16::try_from(s.len()).map_err(io::Error::other)?;
    w.write_all(&len.to_le_bytes())?;
    w.write_all(s.as_bytes())
}

fn put_dir(w: &mut impl Write, d: &Dir) -> io::Result<()> {
    put_str(w, &d.name)?;
    w.write_all(&d.bytes.to_le_bytes())?;
    w.write_all(&d.files.to_le_bytes())?;
    w.write_all(&[d.denied as u8])?;
    w.write_all(&(d.big.len() as u32).to_le_bytes())?;
    w.write_all(&(d.dirs.len() as u32).to_le_bytes())?;
    for (name, bytes) in &d.big {
        put_str(w, name)?;
        w.write_all(&bytes.to_le_bytes())?;
    }
    d.dirs.iter().try_for_each(|c| put_dir(w, c))
}

fn get<const N: usize>(r: &mut impl Read) -> io::Result<[u8; N]> {
    let mut b = [0u8; N];
    r.read_exact(&mut b)?;
    Ok(b)
}

fn get_count(r: &mut impl Read) -> io::Result<usize> {
    let n = u32::from_le_bytes(get(r)?);
    if n > MAX_COUNT {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "count out of range"));
    }
    Ok(n as usize)
}

fn get_str(r: &mut impl Read) -> io::Result<Box<str>> {
    let mut buf = vec![0u8; u16::from_le_bytes(get(r)?) as usize];
    r.read_exact(&mut buf)?;
    String::from_utf8(buf).map(String::into_boxed_str).map_err(io::Error::other)
}

fn get_dir(r: &mut impl Read) -> io::Result<Dir> {
    let name = get_str(r)?;
    let bytes = u64::from_le_bytes(get(r)?);
    let files = u64::from_le_bytes(get(r)?);
    let denied = get::<1>(r)?[0] != 0;
    let nbig = get_count(r)?;
    let ndirs = get_count(r)?;
    let mut big = Vec::with_capacity(nbig.min(1024));
    for _ in 0..nbig {
        big.push((get_str(r)?, u64::from_le_bytes(get(r)?)));
    }
    let mut dirs = Vec::new();
    for _ in 0..ndirs {
        // Older caches kept every folder.
        let d = get_dir(r)?;
        if d.bytes >= KEEP_MIN {
            dirs.push(d);
        }
    }
    dirs.shrink_to_fit();
    Ok(Dir { name, bytes, files, dirs, big, denied })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_and_summary_round_trip() {
        let base = std::env::temp_dir().join(format!("fettle-space-cache-{}", std::process::id()));
        const MB: u64 = 1 << 20;
        let mut root = Dir {
            name: "C:".into(),
            bytes: 900 * MB,
            files: 4,
            big: vec![("pagefile.sys".into(), 500 * MB)],
            dirs: vec![
                Dir { name: "Users".into(), bytes: 400 * MB, files: 2, denied: true, ..Default::default() },
                Dir { name: "tiny".into(), bytes: 1000, files: 1, ..Default::default() },
            ],
            denied: false,
        };
        let summary = Summary { letter: 'C', files: 4, bytes: 900 * MB, ..Default::default() };
        save(&base, &summary, &root).unwrap();

        // Folders under 1 MB are left out when the tree is read back.
        root.dirs.pop();
        assert_eq!(tree(&base, 'C').unwrap(), root);
        assert_eq!(super::summary(&base, 'C').unwrap().bytes, 900 * MB);
        assert!(super::summary(&base, 'D').is_none());

        std::fs::write(base.join("C.bin"), b"FTSP1\x02\x00").unwrap();
        assert!(tree(&base, 'C').is_err(), "a cut off file is an error, not a panic");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn an_older_scan_is_kept_to_compare_with() {
        let base = std::env::temp_dir().join(format!("fettle-space-before-{}", std::process::id()));
        let scan = |at: u64, mb: u64| {
            let root = Dir { name: "C:".into(), bytes: mb << 20, files: 1, ..Default::default() };
            save(&base, &Summary { letter: 'C', scanned_at: at, ..Default::default() }, &root).unwrap();
        };
        let kept = || before(&base, 'C').map(|(at, d)| (at, d.bytes >> 20));
        scan(1_000, 10);
        assert_eq!(kept(), None);
        scan(1_000 + COMPARE_AFTER, 20);
        assert_eq!(kept(), Some((1_000, 10)));
        scan(1_060 + COMPARE_AFTER, 30);
        assert_eq!(kept(), Some((1_000, 10)), "a quick second scan keeps the comparison");
        assert_eq!(tree(&base, 'C').unwrap().bytes >> 20, 30);
        let _ = std::fs::remove_dir_all(&base);
    }
}
