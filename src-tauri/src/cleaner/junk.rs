//! Junk fettle knows about without being told: temporary files, caches, crash reports and old
//! downloads. Only files are removed, never folders.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

use super::files::{glob, old_files};
use super::safety::{Guard, Shape};
use super::{walk, Disposal, Found, Group, Item, Plan};

/// The folders junk hides in. Separate from the environment so tests can point it elsewhere.
#[derive(Debug, Default, Clone)]
pub struct Places {
    pub temp: Option<PathBuf>,
    pub local: Option<PathBuf>,
    pub roaming: Option<PathBuf>,
    pub home: Option<PathBuf>,
    pub downloads: Option<PathBuf>,
}

impl Places {
    pub fn from_env() -> Self {
        let var = |n: &str| std::env::var_os(n).map(PathBuf::from);
        let home = var("USERPROFILE");
        Self {
            temp: var("TEMP"),
            local: var("LOCALAPPDATA"),
            roaming: var("APPDATA"),
            downloads: downloads_dir().or_else(|| home.as_ref().map(|h| h.join("Downloads"))),
            home,
        }
    }
}

fn downloads_dir() -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0 as _));
        path
    }
}

/// One row: the files of some folders that all sit under `root`.
struct Source {
    label: String,
    root: PathBuf,
    dirs: Vec<PathBuf>,
}

fn source(label: &str, root: &Option<PathBuf>, dirs: &[&str]) -> Option<Source> {
    let root = root.as_ref()?;
    let dirs: Vec<PathBuf> = dirs.iter().map(|d| root.join(d)).filter(|d| d.is_dir()).collect();
    (!dirs.is_empty()).then(|| Source { label: label.into(), root: root.clone(), dirs })
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    walk::list(dir).1
}

fn name_of(p: &Path) -> &str {
    p.file_name().and_then(|n| n.to_str()).unwrap_or_default()
}

fn browsers(places: &Places) -> Vec<Source> {
    let Some(local) = &places.local else { return Vec::new() };
    let mut out = Vec::new();
    let chromium = [
        ("Chrome", r"Google\Chrome\User Data"),
        ("Edge", r"Microsoft\Edge\User Data"),
        ("Brave", r"BraveSoftware\Brave-Browser\User Data"),
        ("Vivaldi", r"Vivaldi\User Data"),
    ];
    for (name, dir) in chromium {
        let root = local.join(dir);
        let dirs: Vec<PathBuf> = subdirs(&root)
            .into_iter()
            .filter(|p| name_of(p) == "Default" || name_of(p).starts_with("Profile "))
            .flat_map(|p| [p.join("Cache"), p.join("Code Cache"), p.join("GPUCache")])
            .filter(|d| d.is_dir())
            .collect();
        if !dirs.is_empty() {
            out.push(Source { label: format!("{name} cache"), root, dirs });
        }
    }
    let firefox = local.join(r"Mozilla\Firefox\Profiles");
    let dirs: Vec<PathBuf> = subdirs(&firefox).into_iter().map(|p| p.join("cache2")).filter(|d| d.is_dir()).collect();
    if !dirs.is_empty() {
        out.push(Source { label: "Firefox cache".into(), root: firefox, dirs });
    }
    out
}

fn apps(places: &Places) -> Vec<Source> {
    let mut out = Vec::new();
    // Electron apps (VS Code, Discord, Slack and many more) all keep these three.
    if let Some(roaming) = &places.roaming {
        for app in subdirs(roaming) {
            let mut dirs: Vec<PathBuf> = ["Code Cache", "GPUCache", "CachedData"].iter().map(|d| app.join(d)).collect();
            // A plain "Cache" folder could be anything, so only the browser engine's kind.
            if app.join(r"Cache\Cache_Data").is_dir() {
                dirs.push(app.join(r"Cache\Cache_Data"));
            }
            dirs.retain(|d| d.is_dir());
            if !dirs.is_empty() {
                out.push(Source { label: format!("{} cache", name_of(&app)), root: app, dirs });
            }
        }
    }
    out.extend(source("Graphics shader cache", &places.local, &["D3DSCache", r"NVIDIA\DXCache", r"NVIDIA\GLCache", r"AMD\DxCache"]));
    out.extend(source("Spotify cache", &places.local, &[r"Spotify\Data"]));
    out
}

fn crashes(places: &Places) -> Vec<Source> {
    [
        source("App crash dumps", &places.local, &["CrashDumps"]),
        source("Windows error reports", &places.local, &[r"Microsoft\Windows\WER\ReportArchive", r"Microsoft\Windows\WER\ReportQueue"]),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn dev(places: &Places) -> Vec<Source> {
    [
        source("npm cache", &places.local, &[r"npm-cache\_cacache"]),
        source("Yarn cache", &places.local, &[r"Yarn\Cache"]),
        source("pip cache", &places.local, &[r"pip\cache"]),
        source("NuGet downloads", &places.local, &[r"NuGet\v3-cache"]),
        source("NuGet packages", &places.home, &[r".nuget\packages"]),
        source("Cargo downloads", &places.home, &[r".cargo\registry\cache", r".cargo\registry\src"]),
        source("Gradle cache", &places.home, &[r".gradle\caches"]),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A group with one row per source, biggest first.
fn cache_group(
    mut group: Group,
    sources: Vec<Source>,
    min_age_days: u32,
    guard: &Guard,
    cancel: &AtomicBool,
    now: SystemTime,
) -> Found {
    group.permanent = true;
    let mut rows = Vec::new();
    for s in sources {
        if guard.check_cache_root(&s.root).is_err() {
            continue;
        }
        let files: Vec<(PathBuf, u64)> = s
            .dirs
            .iter()
            .flat_map(|d| old_files(d, min_age_days, &[], true, cancel, now))
            .map(|(p, bytes, _)| (p, bytes))
            .collect();
        let bytes: u64 = files.iter().map(|f| f.1).sum();
        if bytes > 0 {
            rows.push((bytes, s, files));
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.0));

    let mut plans = Vec::new();
    for (i, (bytes, s, targets)) in rows.into_iter().enumerate() {
        let id = format!("{}:{i}", group.id);
        group.items.push(Item {
            id: id.clone(),
            path: s.dirs.first().unwrap_or(&s.root).display().to_string(),
            bytes,
            count: targets.len() as u64,
            age_days: None,
            kept: None,
            label: Some(s.label),
        });
        plans.push((id, Plan { root: s.root, shape: Shape::Cache, targets, disposal: Disposal::Delete }));
    }
    group.finish();
    Found { group, plans }
}

/// Installers that were run long ago and downloads that never finished.
fn downloads(places: &Places, old_after_days: u32, guard: &Guard, cancel: &AtomicBool, now: SystemTime) -> Found {
    const UNFINISHED: &[&str] = &["*.crdownload", "*.part", "*.partial"];
    let mut group = Group::new(
        "downloads",
        "Old installers and broken downloads",
        format!("Installers older than {old_after_days} days, and downloads that stopped half way"),
        false,
        true,
    );
    let mut rows: Vec<(PathBuf, PathBuf, u64, Option<u32>)> = Vec::new();
    if let Some(dir) = places.downloads.as_ref().filter(|d| guard.check_cache_root(d).is_ok()) {
        let installers: Vec<String> = ["*.exe", "*.msi", "*.msix"].map(String::from).into();
        let unfinished: Vec<String> = UNFINISHED.iter().map(|s| s.to_string()).collect();
        let found = old_files(dir, old_after_days, &installers, false, cancel, now)
            .into_iter()
            .chain(old_files(dir, 2, &unfinished, false, cancel, now));
        rows.extend(found.map(|(p, b, age)| (dir.clone(), p, b, age)));
    }
    // Ollama leaves a half fetched model behind when a pull is stopped.
    if let Some(blobs) = places.home.as_ref().map(|h| h.join(r".ollama\models\blobs")).filter(|d| d.is_dir()) {
        let partial = old_files(&blobs, 2, &[], false, cancel, now)
            .into_iter()
            .filter(|(p, _, _)| glob("*-partial*", name_of(p)));
        rows.extend(partial.map(|(p, b, age)| (blobs.clone(), p, b, age)));
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.2));

    let mut plans = Vec::new();
    for (i, (root, path, bytes, age_days)) in rows.into_iter().enumerate() {
        let id = format!("downloads:{i}");
        group.items.push(Item {
            id: id.clone(),
            path: path.display().to_string(),
            bytes,
            count: 1,
            age_days,
            kept: None,
            label: Some(name_of(&path).to_string()),
        });
        plans.push((id, Plan { root, shape: Shape::Cache, targets: vec![(path, bytes)], disposal: Disposal::Setting }));
    }
    group.finish();
    Found { group, plans }
}

pub fn scan(places: &Places, old_after_days: u32, guard: &Guard, cancel: &AtomicBool, now: SystemTime) -> Vec<Found> {
    let temp = places.temp.clone().map(|t| Source { label: "Your temporary folder".into(), dirs: vec![t.clone()], root: t });
    let group = |id, title, detail: &str, checked| Group::new(id, title, detail.into(), checked, true);
    vec![
        // Installers still running keep fresh files there, hence the day.
        cache_group(
            group("temp", "Temporary files", "Scratch files programs left behind, a day old or more", true),
            temp.into_iter().collect(),
            1,
            guard,
            cancel,
            now,
        ),
        cache_group(
            group("browsers", "Browser caches", "Saved copies of web pages. Sign-ins, history and bookmarks stay", true),
            browsers(places),
            0,
            guard,
            cancel,
            now,
        ),
        cache_group(
            group("apps", "App caches", "Caches of VS Code, Discord and other apps. They rebuild on next start", true),
            apps(places),
            0,
            guard,
            cancel,
            now,
        ),
        cache_group(group("crashes", "Crash reports", "Dumps and reports of programs that crashed", true), crashes(places), 0, guard, cancel, now),
        cache_group(
            group("dev", "Developer download caches", "Packages your tools will download again when a project needs them", false),
            dev(places),
            0,
            guard,
            cancel,
            now,
        ),
        downloads(places, old_after_days, guard, cancel, now),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    fn put(path: &Path, days: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, [0u8; 10]).unwrap();
        let t = SystemTime::now() - Duration::from_secs(days * 86_400 + 60);
        fs::File::options().write(true).open(path).unwrap().set_modified(t).unwrap();
    }

    #[test]
    fn finds_caches_and_old_downloads_and_leaves_the_rest() {
        let root = std::env::temp_dir().join(format!("fettle-junk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let places = Places {
            temp: Some(root.join("temp")),
            local: Some(root.join("local")),
            roaming: Some(root.join("roaming")),
            home: Some(root.join("home")),
            downloads: Some(root.join("home/Downloads")),
        };
        put(&root.join("temp/old.tmp"), 3);
        put(&root.join("temp/new.tmp"), 0);
        put(&root.join(r"local/Google/Chrome/User Data/Default/Cache/data_1"), 0);
        put(&root.join(r"local/Google/Chrome/User Data/Default/Cookies"), 9);
        put(&root.join("roaming/Editor/Code Cache/js"), 0);
        put(&root.join("roaming/Game/Cache/save.dat"), 90);
        put(&root.join("home/Downloads/setup.exe"), 90);
        put(&root.join("home/Downloads/fresh.exe"), 1);
        put(&root.join("home/Downloads/photo.jpg"), 90);
        put(&root.join("home/Downloads/film.crdownload"), 5);
        put(&root.join("home/.ollama/models/blobs/sha256-ab-partial"), 5);
        put(&root.join("home/.ollama/models/blobs/sha256-cd"), 5);

        let guard = Guard::new(vec![], vec![]);
        let found = scan(&places, 30, &guard, &AtomicBool::new(false), SystemTime::now());
        let mut targets: Vec<String> = found
            .iter()
            .flat_map(|f| &f.plans)
            .flat_map(|(_, p)| &p.targets)
            .map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        targets.sort();
        assert_eq!(targets, ["data_1", "film.crdownload", "js", "old.tmp", "setup.exe", "sha256-ab-partial"]);

        // Every target passes the delete check.
        for (_, plan) in found.iter().flat_map(|f| &f.plans) {
            for (path, _) in &plan.targets {
                guard.check(path, &plan.root, plan.shape).unwrap();
            }
        }
        let _ = fs::remove_dir_all(root);
    }
}
