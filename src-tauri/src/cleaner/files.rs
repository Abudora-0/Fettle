//! Old files in one folder: the Screenshots folder and the user's custom folder rules.
//! Only files are ever deleted here, never folders.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use rayon::prelude::*;

use super::safety::{is_reparse, Guard, Shape};
use super::walk;
use super::{age_days, Disposal, Found, Group, Item, Plan};
use crate::config::CustomRule;

const IMAGES: &[&str] = &["*.png", "*.jpg", "*.jpeg", "*.gif", "*.bmp", "*.webp", "*.heic"];

/// Case insensitive wildcard match on a file name: `*` is any run, `?` is one character.
pub fn glob(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let (mut pi, mut ni) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ni));
            pi += 1;
        } else if let Some((sp, sn)) = star {
            pi = sp + 1;
            ni = sn + 1;
            star = Some((sp, sn + 1));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

fn matches(globs: &[String], path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    globs.is_empty() || globs.iter().any(|g| glob(g.trim(), name))
}

/// Files below `dir` older than `days` that match one of `globs` (all files when empty).
pub fn old_files(
    dir: &Path,
    days: u32,
    globs: &[String],
    recursive: bool,
    cancel: &AtomicBool,
    now: SystemTime,
) -> Vec<(PathBuf, u64, Option<u32>)> {
    if cancel.load(Ordering::Relaxed) {
        return Vec::new();
    }
    let (files, dirs) = walk::list(dir);
    let mut out: Vec<_> = files
        .into_iter()
        // Cloud placeholders take no local space, and the delete check refuses them anyway.
        .filter(|(p, m)| !is_reparse(m) && matches(globs, p))
        .filter_map(|(p, m)| {
            let age = age_days(m.modified().ok(), now)?;
            (age >= days).then_some((p, m.len(), Some(age)))
        })
        .collect();
    if recursive {
        let sub: Vec<_> = dirs.par_iter().flat_map_iter(|d| old_files(d, days, globs, true, cancel, now)).collect();
        out.extend(sub);
    }
    out
}

fn group_from(
    mut group: Group,
    root: &Path,
    files: Vec<(PathBuf, u64, Option<u32>)>,
) -> Found {
    let mut plans = Vec::new();
    if !files.is_empty() {
        let id = format!("{}:0", group.id);
        group.items.push(Item {
            id: id.clone(),
            path: root.display().to_string(),
            bytes: files.iter().map(|f| f.1).sum(),
            count: files.len() as u64,
            age_days: files.iter().filter_map(|f| f.2).min(),
            kept: None,
            label: None,
        });
        plans.push((
            id,
            Plan {
                root: root.to_path_buf(),
                shape: Shape::File,
                targets: files.into_iter().map(|(p, b, _)| (p, b)).collect(),
                disposal: Disposal::Setting,
            },
        ));
    }
    group.finish();
    Found { group, plans }
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// Shows paths under the user profile the way people know them: Pictures\Screenshots.
fn short(p: &Path) -> String {
    std::env::var_os("USERPROFILE")
        .and_then(|home| p.strip_prefix(home).ok().map(|r| r.display().to_string()))
        .unwrap_or_else(|| p.display().to_string())
}

pub fn screenshots_dir() -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Screenshots, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0 as _));
        path
    }
}

pub fn screenshots(dir: Option<&Path>, days: u32, guard: &Guard, cancel: &AtomicBool, now: SystemTime) -> Found {
    let mut group = Group::new("screenshots", "Old screenshots", String::new(), true, false);
    let Some(dir) = dir.filter(|d| d.is_dir()) else {
        group.detail = "No Screenshots folder on this PC".into();
        group.finish();
        return Found { group, plans: Vec::new() };
    };
    if let Err(e) = guard.check_root(dir) {
        group.errors.push(format!("{}: {e}", dir.display()));
        group.finish();
        return Found { group, plans: Vec::new() };
    }
    let globs: Vec<String> = IMAGES.iter().map(|s| s.to_string()).collect();
    let files = old_files(dir, days, &globs, false, cancel, now);
    group.detail = format!("{} · {} older than {days} days", short(dir), plural(files.len(), "file"));
    group_from(group, dir, files)
}

pub fn custom(index: usize, rule: &CustomRule, guard: &Guard, cancel: &AtomicBool, now: SystemTime) -> Found {
    let dir = &rule.path;
    let tail: Vec<_> = dir.components().rev().take(2).collect();
    let title = tail.into_iter().rev().collect::<PathBuf>().display().to_string();
    let mut group = Group::new(&format!("custom-{index}"), &title, String::new(), false, false);
    if let Err(e) = guard.check_root(dir) {
        group.detail = "Custom folder · not scanned".into();
        group.errors.push(format!("{}: {e}", dir.display()));
        group.finish();
        return Found { group, plans: Vec::new() };
    }
    if !dir.is_dir() {
        group.detail = "Custom folder · folder not found".into();
        group.finish();
        return Found { group, plans: Vec::new() };
    }
    let files = old_files(dir, rule.older_than_days, &rule.globs, true, cancel, now);
    let mut detail = format!("Custom folder · {} older than {} days", plural(files.len(), "file"), rule.older_than_days);
    if !rule.globs.is_empty() {
        detail.push_str(" · ");
        detail.push_str(&rule.globs.iter().map(|g| g.trim_start_matches('*')).collect::<Vec<_>>().join(" "));
    }
    group.detail = detail;
    group_from(group, dir, files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    #[test]
    fn glob_matching() {
        assert!(glob("*.exe", "Setup.EXE"));
        assert!(glob("*", "anything"));
        assert!(glob("node-v?.msi", "node-v8.msi"));
        assert!(glob("*setup*.exe", "my-setup-1.2.exe"));
        assert!(!glob("*.exe", "setup.exe.txt"));
        assert!(!glob("a?c", "ac"));
        assert!(glob("*.tar.gz", "x.tar.gz"));
    }

    #[test]
    fn custom_rule_takes_old_matching_files_only() {
        let dir = std::env::temp_dir().join(format!("fettle-files-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        let now = SystemTime::now();
        let make = |name: &str, days: u64| {
            let p = dir.join(name);
            fs::write(&p, [0u8; 5]).unwrap();
            fs::File::options().write(true).open(&p).unwrap().set_modified(now - Duration::from_secs(days * 86_400)).unwrap();
        };
        make("old.exe", 90);
        make("new.exe", 5);
        make("old.txt", 90);
        make("sub/old.msi", 70);

        let rule = CustomRule { path: dir.clone(), older_than_days: 60, globs: vec!["*.exe".into(), "*.msi".into()] };
        let f = custom(0, &rule, &Guard::new(vec![], vec![]), &AtomicBool::new(false), now);
        let mut names: Vec<_> = f.plans[0].1.targets.iter().map(|t| t.0.file_name().unwrap().to_owned()).collect();
        names.sort();
        assert_eq!(names, ["old.exe", "old.msi"]);
        assert_eq!(f.plans[0].1.shape, Shape::File);
        assert!(!f.group.checked);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn custom_rule_on_a_drive_root_is_refused() {
        let rule = CustomRule { path: PathBuf::from(r"C:\"), older_than_days: 1, globs: vec![] };
        let f = custom(0, &rule, &Guard::new(vec![], vec![]), &AtomicBool::new(false), SystemTime::now());
        assert!(f.plans.is_empty());
        assert_eq!(f.group.errors.len(), 1);
    }
}
