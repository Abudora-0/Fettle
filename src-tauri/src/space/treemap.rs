//! Squarified treemap (Bruls, Huizing, van Wijk) and the two level layout the Space map draws.
//! Works in pixels of the map box so tiles come out close to square.

use serde::Serialize;

use super::walk::Dir;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

fn worst(row: &[f64], side: f64) -> f64 {
    let sum: f64 = row.iter().sum();
    let max = row.iter().cloned().fold(f64::MIN, f64::max);
    let min = row.iter().cloned().fold(f64::MAX, f64::min);
    let (s2, sum2) = (side * side, sum * sum);
    f64::max(s2 * max / sum2, sum2 / (s2 * min))
}

/// Lays out `values`, sorted large to small, inside `area`. Returns one rect per value, in order.
pub fn squarify(values: &[f64], area: Rect) -> Vec<Rect> {
    let total: f64 = values.iter().sum();
    if total <= 0.0 || area.w <= 0.0 || area.h <= 0.0 {
        return values.iter().map(|_| Rect { w: 0.0, h: 0.0, ..area }).collect();
    }
    let scale = area.w * area.h / total;
    let mut out = Vec::with_capacity(values.len());
    let mut free = area;
    let mut row: Vec<f64> = Vec::new();

    let mut place = |row: &mut Vec<f64>, free: &mut Rect| {
        let sum: f64 = row.iter().sum();
        if free.w >= free.h {
            // A column on the left of the free space.
            let w = sum / free.h;
            let mut y = free.y;
            for a in row.drain(..) {
                let h = a / w;
                out.push(Rect { x: free.x, y, w, h });
                y += h;
            }
            *free = Rect { x: free.x + w, w: free.w - w, ..*free };
        } else {
            let h = sum / free.w;
            let mut x = free.x;
            for a in row.drain(..) {
                let w = a / h;
                out.push(Rect { x, y: free.y, w, h });
                x += w;
            }
            *free = Rect { y: free.y + h, h: free.h - h, ..*free };
        }
    };

    let mut i = 0;
    while i < values.len() {
        let next = values[i] * scale;
        let side = free.w.min(free.h);
        let mut longer = row.clone();
        longer.push(next);
        if row.is_empty() || worst(&longer, side) <= worst(&row, side) {
            row = longer;
            i += 1;
        } else {
            place(&mut row, &mut free);
        }
    }
    if !row.is_empty() {
        place(&mut row, &mut free);
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Folder,
    File,
    /// Files below the size kept by name, together.
    Files,
    /// Many small tiles merged into one.
    More,
    /// Used space the walk could not see.
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tile {
    pub name: String,
    pub bytes: u64,
    pub kind: Kind,
    /// Colour group: games, apps, system, appdata, user, media, downloads, dev, other.
    pub category: &'static str,
    /// 1 for the folder being looked at, 2 inside a folder tile.
    pub depth: u8,
    pub rect: Rect,
    /// Folder to open when the tile is clicked, from the drive root.
    pub open: Option<Vec<String>>,
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
struct Item {
    name: String,
    bytes: u64,
    kind: Kind,
    note: Option<String>,
}

/// Header strip of a folder tile, where its name and size sit above the inner tiles.
const HEADER: f64 = 52.0;
const INSET: f64 = 7.0;
const GAP: f64 = 3.0;

fn items(dir: &Dir, unreadable: u64) -> Vec<Item> {
    let mut v: Vec<Item> = dir
        .dirs
        .iter()
        .map(|d| Item { name: d.name.to_string(), bytes: d.bytes, kind: Kind::Folder, note: None })
        .chain(dir.big.iter().map(|(n, b)| Item { name: n.to_string(), bytes: *b, kind: Kind::File, note: None }))
        .collect();
    let (bytes, files) = dir.small();
    if bytes > 0 {
        let note = Some(format!("{files} file{}", if files == 1 { "" } else { "s" }));
        v.push(Item { name: "Files".into(), bytes, kind: Kind::Files, note });
    }
    if unreadable > 0 {
        let note = Some("system and other users' folders".into());
        v.push(Item { name: "Not readable".into(), bytes: unreadable, kind: Kind::Unreadable, note });
    }
    v.retain(|i| i.bytes > 0);
    v.sort_by_key(|i| std::cmp::Reverse(i.bytes));
    v
}

/// Keeps items while they get a usable tile, merges the rest into one "more" tile.
fn trim(mut v: Vec<Item>, area: f64, min_area: f64, max: usize) -> Vec<Item> {
    let total: u64 = v.iter().map(|i| i.bytes).sum();
    if total == 0 {
        return Vec::new();
    }
    let keep = v
        .iter()
        .take(max)
        .take_while(|i| i.bytes as f64 / total as f64 * area >= min_area)
        .count()
        .max(1);
    if keep + 1 >= v.len() {
        return v;
    }
    let rest: Vec<Item> = v.split_off(keep);
    let n = rest.len();
    v.push(Item {
        name: format!("{n} more"),
        bytes: rest.iter().map(|i| i.bytes).sum(),
        kind: Kind::More,
        note: Some("too small to show".into()),
    });
    v
}

fn inset(r: Rect, pad: f64) -> Rect {
    Rect { x: r.x + pad, y: r.y + pad, w: (r.w - 2.0 * pad).max(0.0), h: (r.h - 2.0 * pad).max(0.0) }
}

/// Tiles for one folder: its contents, and one level deeper inside folder tiles that have room.
/// `path` is where `dir` sits below the drive root; `unreadable` is only given at the root.
pub fn layout(dir: &Dir, path: &[String], unreadable: u64, w: f64, h: f64) -> Vec<Tile> {
    let area = Rect { x: 0.0, y: 0.0, w, h };
    let top = trim(items(dir, unreadable), w * h, 2500.0, 40);
    let rects = squarify(&top.iter().map(|i| i.bytes as f64).collect::<Vec<_>>(), area);

    let mut tiles = Vec::new();
    for (item, rect) in top.into_iter().zip(rects) {
        let mut here = path.to_vec();
        here.push(item.name.clone());
        let category = category(&here, item.kind);
        let folder = item.kind == Kind::Folder;

        // Inner tiles go below the header, inside the tile's padding.
        let inner = Rect { y: rect.y + HEADER, h: rect.h - HEADER - INSET, ..inset(rect, INSET + GAP) };
        let child = folder.then(|| dir.dirs.iter().find(|d| *d.name == item.name)).flatten();
        let mut inner_tiles = Vec::new();
        if let Some(child) = child.filter(|_| inner.w >= 90.0 && inner.h >= 50.0) {
            let sub = trim(items(child, 0), inner.w * inner.h, 900.0, 24);
            // One inner tile would only repeat the folder tile.
            let sub = if sub.len() > 1 { sub } else { Vec::new() };
            let sub_rects = squarify(&sub.iter().map(|i| i.bytes as f64).collect::<Vec<_>>(), inner);
            for (s, r) in sub.into_iter().zip(sub_rects) {
                let mut deeper = here.clone();
                deeper.push(s.name.clone());
                inner_tiles.push(Tile {
                    category: category_or(&deeper, s.kind, category),
                    open: Some(if s.kind == Kind::Folder { deeper } else { here.clone() }),
                    name: s.name,
                    bytes: s.bytes,
                    kind: s.kind,
                    depth: 2,
                    rect: inset(r, GAP / 2.0),
                    note: s.note,
                });
            }
        }

        tiles.push(Tile {
            name: item.name,
            bytes: item.bytes,
            kind: item.kind,
            category,
            depth: 1,
            rect,
            open: folder.then_some(here),
            note: item.note,
        });
        tiles.extend(inner_tiles);
    }
    tiles
}

/// A child keeps its parent's colour unless it clearly belongs elsewhere (node_modules in a project).
fn category_or(path: &[String], kind: Kind, parent: &'static str) -> &'static str {
    match category(path, kind) {
        "other" => parent,
        c => c,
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

    fn dir(name: &str, bytes: u64, dirs: Vec<Dir>) -> Dir {
        let files = dirs.iter().map(|d| d.files).sum::<u64>() + 1;
        Dir { name: name.into(), bytes, files, dirs, ..Default::default() }
    }

    #[test]
    fn squarify_fills_the_box_without_overlap() {
        let values = [500.0, 300.0, 120.0, 50.0, 20.0, 10.0];
        let area = Rect { x: 0.0, y: 0.0, w: 800.0, h: 480.0 };
        let rects = squarify(&values, area);
        let covered: f64 = rects.iter().map(|r| r.w * r.h).sum();
        assert!((covered - 800.0 * 480.0).abs() < 1e-6);
        for (r, v) in rects.iter().zip(values) {
            assert!((r.w * r.h / covered - v / 1000.0).abs() < 1e-9, "area matches its share");
            assert!(r.x >= -1e-9 && r.y >= -1e-9 && r.x + r.w <= 800.0 + 1e-6 && r.y + r.h <= 480.0 + 1e-6);
        }
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                let overlap_w = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                let overlap_h = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                assert!(overlap_w <= 1e-6 || overlap_h <= 1e-6);
            }
        }
        // The point of squarifying: no sliver tiles for this kind of input.
        assert!(rects.iter().take(4).all(|r| r.w.max(r.h) / r.w.min(r.h) < 3.0));
    }

    #[test]
    fn zero_total_gives_empty_rects() {
        let r = squarify(&[0.0, 0.0], Rect { x: 0.0, y: 0.0, w: 10.0, h: 10.0 });
        assert!(r.iter().all(|r| r.w == 0.0 && r.h == 0.0));
    }

    #[test]
    fn layout_has_two_levels_and_merges_the_tail() {
        let mut games = dir("Games", 600, vec![dir("Witcher", 400, vec![]), dir("Celeste", 200, vec![])]);
        games.files = 2;
        let mut tiny: Vec<Dir> = (0..30).map(|i| dir(&format!("t{i}"), 1, vec![])).collect();
        let mut root_dirs = vec![games, dir("Windows", 300, vec![])];
        root_dirs.append(&mut tiny);
        let root = Dir { name: "C:".into(), bytes: 930, files: 33, dirs: root_dirs, ..Default::default() };

        let tiles = layout(&root, &[], 70, 1000.0, 600.0);
        let top: Vec<_> = tiles.iter().filter(|t| t.depth == 1).collect();
        let names: Vec<_> = top.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Games", "Windows", "Not readable", "30 more"]);
        assert_eq!(top[0].category, "games");
        assert_eq!(top[1].category, "system");
        assert_eq!(top[2].kind, Kind::Unreadable);
        assert_eq!(top[3].bytes, 30);
        assert_eq!(top[0].open.as_deref(), Some(&["Games".to_string()][..]));

        let inner: Vec<_> = tiles.iter().filter(|t| t.depth == 2).collect();
        let inner_names: Vec<_> = inner.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(inner_names, ["Witcher", "Celeste"]);
        assert_eq!(inner[0].open.as_deref(), Some(&["Games".to_string(), "Witcher".to_string()][..]));
        assert_eq!(inner[0].category, "games");
        let g = top[0].rect;
        assert!(inner.iter().all(|t| t.rect.y >= g.y + HEADER && t.rect.x >= g.x && t.rect.x + t.rect.w <= g.x + g.w));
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
