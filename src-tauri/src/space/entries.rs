//! What a folder holds, as the ranked list and the map on the Space screen show it.

use serde::Serialize;

use super::walk::Dir;

/// More rows than anyone scrolls through; the rest is one "smaller items" row.
const MAX_ENTRIES: usize = 200;
/// Largest things named inside a folder's tile.
const INSIDE: usize = 3;
/// Changes smaller than this are noise.
const MIN_DELTA: i64 = 50 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Folder,
    File,
    /// Files below the size kept by name, together.
    Files,
    /// The tail of a very long folder.
    More,
    /// Used space the walk could not see.
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub bytes: u64,
    /// Files inside, for everything but single files.
    pub files: Option<u64>,
    pub kind: Kind,
    /// Colour group: games, apps, system, appdata, user, media, downloads, dev, other.
    pub category: &'static str,
    /// What a well known Windows folder or file is for.
    pub hint: Option<&'static str>,
    /// Growth since the scan before, when it is worth showing.
    pub delta: Option<i64>,
    /// Largest folders and files inside, for the map.
    pub inside: Vec<(String, u64)>,
}

/// Contents of `dir`, largest first. `path` is where it sits below the drive root, `before` is the
/// same folder in the previous scan, and `unreadable` is only given at the root.
pub fn entries(dir: &Dir, path: &[String], before: Option<&Dir>, unreadable: u64) -> Vec<Entry> {
    let entry = |name: &str, bytes: u64, files: Option<u64>, kind: Kind, was: Option<u64>| {
        let mut here = path.to_vec();
        here.push(name.to_string());
        Entry {
            name: name.to_string(),
            bytes,
            files,
            kind,
            category: category(&here, kind),
            hint: if matches!(kind, Kind::Folder | Kind::File) { super::hints::hint(&here) } else { None },
            delta: was.map(|w| bytes as i64 - w as i64).filter(|d| d.abs() >= MIN_DELTA),
            inside: Vec::new(),
        }
    };

    let mut v: Vec<Entry> = Vec::with_capacity(dir.dirs.len() + dir.big.len() + 2);
    for d in &dir.dirs {
        let was = before.map(|b| b.dirs.iter().find(|x| x.name == d.name).map_or(0, |x| x.bytes));
        v.push(Entry { inside: inside(d), ..entry(&d.name, d.bytes, Some(d.files), Kind::Folder, was) });
    }
    for (name, bytes) in &dir.big {
        let was = before.map(|b| b.big.iter().find(|x| x.0 == *name).map_or(0, |x| x.1));
        v.push(entry(name, *bytes, None, Kind::File, was));
    }
    let (bytes, files) = dir.small();
    v.push(entry("Smaller files", bytes, Some(files), Kind::Files, None));
    v.push(entry("Not readable", unreadable, None, Kind::Unreadable, None));
    v.retain(|e| e.bytes > 0);
    v.sort_by_key(|e| std::cmp::Reverse(e.bytes));

    if v.len() > MAX_ENTRIES {
        let rest = v.split_off(MAX_ENTRIES - 1);
        let name = format!("{} smaller items", rest.len());
        let files = rest.iter().map(|e| e.files.unwrap_or(1)).sum();
        v.push(entry(&name, rest.iter().map(|e| e.bytes).sum(), Some(files), Kind::More, None));
    }
    v
}

fn inside(d: &Dir) -> Vec<(String, u64)> {
    let mut v: Vec<(&str, u64)> =
        d.dirs.iter().take(INSIDE).map(|c| (&*c.name, c.bytes)).chain(d.big.iter().take(INSIDE).map(|f| (&*f.0, f.1))).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    v.into_iter().take(INSIDE).map(|(n, b)| (n.to_string(), b)).collect()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// From the drive root.
    pub path: Vec<String>,
    pub delta: i64,
    pub folder: bool,
}

/// Where the drive grew by at least `min` since the previous scan. Names the deepest folder that
/// explains the growth, so "Users" does not hide the one download that did it.
pub fn grown(now: &Dir, before: &Dir, min: i64, max: usize) -> Vec<Change> {
    let mut out = Vec::new();
    grown_in(now, before, min, &mut Vec::new(), &mut out);
    out.sort_by_key(|c| std::cmp::Reverse(c.delta));
    out.truncate(max);
    out
}

fn grown_in(now: &Dir, before: &Dir, min: i64, path: &mut Vec<String>, out: &mut Vec<Change>) {
    let delta = now.bytes as i64 - before.bytes as i64;
    let dirs: Vec<(&Dir, Option<&Dir>, i64)> = now
        .dirs
        .iter()
        .map(|d| {
            let was = before.dirs.iter().find(|x| x.name == d.name);
            (d, was, d.bytes as i64 - was.map_or(0, |w| w.bytes as i64))
        })
        .filter(|x| x.2 >= min)
        .collect();
    let files: Vec<(&str, i64)> = now
        .big
        .iter()
        .map(|(n, b)| (&**n, *b as i64 - before.big.iter().find(|x| x.0 == *n).map_or(0, |x| x.1 as i64)))
        .filter(|x| x.1 >= min)
        .collect();

    let explained: i64 = dirs.iter().map(|x| x.2).sum::<i64>() + files.iter().map(|x| x.1).sum::<i64>();
    if !path.is_empty() && explained * 10 < delta * 6 {
        out.push(Change { path: path.clone(), delta, folder: true });
        return;
    }
    for (d, was, delta) in dirs {
        path.push(d.name.to_string());
        match was {
            Some(was) => grown_in(d, was, min, path, out),
            // New since then: the folder itself is the answer.
            None => out.push(Change { path: path.clone(), delta, folder: true }),
        }
        path.pop();
    }
    for (name, delta) in files {
        path.push(name.to_string());
        out.push(Change { path: path.clone(), delta, folder: false });
        path.pop();
    }
}

pub fn category(path: &[String], kind: Kind) -> &'static str {
    if kind == Kind::Unreadable {
        return "unreadable";
    }
    let lower: Vec<String> = path.iter().map(|p| p.to_lowercase()).collect();
    let has = |names: &[&str]| lower.iter().any(|p| names.contains(&p.as_str()));
    let first = lower.first().map(String::as_str).unwrap_or("");
    let last = lower.last().map(String::as_str).unwrap_or("");

    if has(&["steamapps", "steam", "steamlibrary", "games", "epic games", "riot games", "xboxgames", "gog games"]) {
        "games"
    } else if has(&["node_modules", ".git", ".cargo", ".rustup", ".npm", "target", "code", "devtools", "msys64", "repos"]) {
        "dev"
    } else if first == "windows" || (lower.len() == 1 && ["pagefile.sys", "hiberfil.sys", "swapfile.sys"].contains(&last)) {
        "system"
    } else if has(&["program files", "program files (x86)", "programdata"]) {
        "apps"
    } else if has(&["appdata"]) {
        "appdata"
    } else if has(&["downloads"]) {
        "downloads"
    } else if has(&["videos", "pictures", "music"]) || is_media(last) {
        "media"
    } else if first == "users" {
        "user"
    } else {
        "other"
    }
}

fn is_media(name: &str) -> bool {
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    ["mp4", "mkv", "avi", "mov", "wmv", "webm", "jpg", "jpeg", "png", "heic", "raw", "mp3", "flac", "wav", "m4a"]
        .contains(&ext)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1 << 20;

    fn dir(name: &str, bytes: u64, dirs: Vec<Dir>) -> Dir {
        let files = dirs.iter().map(|d| d.files).sum::<u64>() + 1;
        Dir { name: name.into(), bytes: bytes * MB, files, dirs, ..Default::default() }
    }

    fn names(v: &[Entry]) -> Vec<&str> {
        v.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn everything_in_the_folder_is_listed_and_adds_up() {
        let mut root = dir("C:", 1000, vec![dir("Users", 600, vec![dir("me", 590, vec![])]), dir("Windows", 200, vec![])]);
        root.big = vec![("pagefile.sys".into(), 150 * MB)];
        root.files += 1;
        let v = entries(&root, &[], None, 70 * MB);
        assert_eq!(names(&v), ["Users", "Windows", "pagefile.sys", "Not readable", "Smaller files"]);
        assert_eq!(v.iter().map(|e| e.bytes).sum::<u64>(), 1070 * MB);
        assert_eq!(v[0].inside, [("me".to_string(), 590 * MB)]);
        assert!(v[2].hint.is_some());
        assert!(v.iter().all(|e| e.delta.is_none()), "no previous scan, no change");
    }

    #[test]
    fn a_very_long_folder_ends_in_one_row() {
        let root = dir("C:", 300, (0..300).map(|i| dir(&format!("d{i}"), 1, vec![])).collect());
        let v = entries(&root, &[], None, 0);
        assert_eq!(v.len(), MAX_ENTRIES);
        assert_eq!(v.last().unwrap().name, "101 smaller items");
        assert_eq!(v.iter().map(|e| e.bytes).sum::<u64>(), 300 * MB);
    }

    #[test]
    fn deltas_need_a_real_change() {
        let before = dir("C:", 500, vec![dir("a", 100, vec![]), dir("b", 100, vec![])]);
        let now = dir("C:", 900, vec![dir("new", 300, vec![]), dir("a", 200, vec![]), dir("b", 110, vec![])]);
        let v = entries(&now, &[], Some(&before), 0);
        let delta = |n: &str| v.iter().find(|e| e.name == n).unwrap().delta;
        assert_eq!(delta("a"), Some(100 * MB as i64));
        assert_eq!(delta("b"), None);
        assert_eq!(delta("new"), Some(300 * MB as i64));
    }

    #[test]
    fn growth_is_pinned_to_the_folder_that_caused_it() {
        let before = dir("C:", 1000, vec![dir("Users", 600, vec![dir("Downloads", 100, vec![]), dir("Docs", 500, vec![])])]);
        let mut downloads = dir("Downloads", 900, vec![]);
        downloads.big = vec![("game.iso".into(), 800 * MB)];
        downloads.files = 2;
        let now = dir("C:", 2300, vec![dir("Users", 1400, vec![downloads, dir("Docs", 500, vec![])]), dir("Games", 500, vec![dir("x", 500, vec![])])]);
        let g = grown(&now, &before, 200 * MB as i64, 5);
        let paths: Vec<_> = g.iter().map(|c| c.path.join("/")).collect();
        assert_eq!(paths, ["Users/Downloads/game.iso", "Games"]);
        assert!(!g[0].folder && g[1].folder);
        assert!(grown(&before, &now, 200 * MB as i64, 5).is_empty(), "shrinking is not growth");
    }

    #[test]
    fn categories() {
        let c = |p: &[&str]| category(&p.iter().map(|s| s.to_string()).collect::<Vec<_>>(), Kind::Folder);
        assert_eq!(c(&["Program Files (x86)", "Steam", "steamapps"]), "games");
        assert_eq!(c(&["Program Files", "Adobe"]), "apps");
        assert_eq!(c(&["Users", "me", "AppData", "Local"]), "appdata");
        assert_eq!(c(&["Users", "me", "code", "site", "node_modules"]), "dev");
        assert_eq!(c(&["Users", "me", "Downloads"]), "downloads");
        assert_eq!(c(&["Users", "me", "Videos"]), "media");
        assert_eq!(c(&["Users", "me", "Documents"]), "user");
        assert_eq!(c(&["Windows", "WinSxS"]), "system");
        assert_eq!(c(&["hiberfil.sys"]), "system");
        assert_eq!(c(&["Code", "fettle"]), "dev");
        assert_eq!(c(&["Data"]), "other");
    }
}
