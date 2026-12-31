//! node_modules and Cargo target folders of projects nobody touched lately. `npm install` and
//! `cargo build` bring them back.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::SystemTime;

use rayon::prelude::*;

use super::safety::{Guard, Shape};
use super::walk::{self, newer};
use super::{age_days, Disposal, Found, Group, Item, Plan};

/// Folders never searched for projects and ignored when judging activity.
const SKIP: &[&str] = &[
    "node_modules", "dist", "build", "out", "target", "coverage", "vendor", "bower_components", "__pycache__",
];
const MAX_DEPTH: usize = 8;
const ACTIVITY_DEPTH: usize = 5;
const ACTIVITY_BUDGET: i64 = 20_000;

fn name_of(p: &Path) -> String {
    p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_ascii_lowercase()
}

fn skipped(name: &str) -> bool {
    name.starts_with('.') || SKIP.contains(&name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Node,
    Cargo,
}

const LOCKS: &[&str] = &["package-lock.json", "yarn.lock", "pnpm-lock.yaml", "bun.lockb", "bun.lock"];

/// Build folders that sit next to their project file, without entering any of them. With `strict`,
/// node_modules also needs a lock file or a git repository: installed programs ship node_modules
/// too, and those must stay.
pub fn find(dir: &Path, depth: usize, strict: bool, cancel: &AtomicBool) -> Vec<(Kind, PathBuf)> {
    if cancel.load(Ordering::Relaxed) {
        return Vec::new();
    }
    let (files, dirs) = walk::list(dir);
    let has = |name: &str| files.iter().any(|(p, _)| name_of(p) == name);
    let node = has("package.json") && (!strict || LOCKS.iter().any(|l| has(l)) || dirs.iter().any(|d| name_of(d) == ".git"));
    let cargo = has("cargo.toml");
    let mut found = Vec::new();
    let mut rest = Vec::new();
    for d in dirs {
        let n = name_of(&d);
        if n == "node_modules" {
            if node {
                found.push((Kind::Node, d));
            }
        } else if n == "target" && cargo {
            found.push((Kind::Cargo, d));
        } else if !skipped(&n) {
            rest.push(d);
        }
    }
    if depth < MAX_DEPTH {
        let deeper: Vec<_> = rest.par_iter().flat_map_iter(|d| find(d, depth + 1, strict, cancel)).collect();
        found.extend(deeper);
    }
    found
}

/// Where projects may live when the user named no folder: the folders in the profile, and the top
/// folders of every fixed drive that are not Windows' or programs'.
pub fn project_places(guard: &Guard) -> Vec<PathBuf> {
    const NOT_MINE: &[&str] = &["windows", "users", "appdata", "system volume information", "recovery", "perflogs"];
    let mut bases: Vec<PathBuf> = std::env::var_os("USERPROFILE").map(PathBuf::from).into_iter().collect();
    bases.extend(crate::drives::volumes().iter().filter(|v| !v.removable).map(|v| PathBuf::from(format!("{}:\\", v.letter))));
    bases
        .iter()
        .flat_map(|b| walk::list(b).1)
        .filter(|d| {
            let n = name_of(d);
            !n.starts_with(['.', '$']) && !NOT_MINE.contains(&n.as_str()) && guard.check_root(d).is_ok()
        })
        .collect()
}

/// Newest change to the project's own files. Build output and dependencies do not count.
pub fn last_touched(project: &Path, cancel: &AtomicBool) -> Option<SystemTime> {
    let budget = AtomicI64::new(ACTIVITY_BUDGET);
    activity(project, 0, &budget, cancel)
}

fn activity(dir: &Path, depth: usize, budget: &AtomicI64, cancel: &AtomicBool) -> Option<SystemTime> {
    if cancel.load(Ordering::Relaxed) || budget.load(Ordering::Relaxed) <= 0 {
        return None;
    }
    let (files, dirs) = walk::list(dir);
    budget.fetch_sub(files.len() as i64 + 1, Ordering::Relaxed);
    let mut newest = files.iter().filter_map(|(_, m)| m.modified().ok()).max();
    if depth < ACTIVITY_DEPTH {
        let sub = dirs
            .par_iter()
            .filter(|d| !skipped(&name_of(d)))
            .filter_map(|d| activity(d, depth + 1, budget, cancel))
            .max();
        newest = newer(newest, sub);
    }
    newest
}

/// The node_modules group and the Cargo group. `auto` means fettle picked the roots itself, so
/// nothing is selected for the user.
pub fn scan(roots: &[PathBuf], auto: bool, active_days: u32, guard: &Guard, cancel: &AtomicBool, now: SystemTime) -> Vec<Found> {
    let mut errors = Vec::new();
    let mut found: Vec<(Kind, PathBuf, PathBuf)> = Vec::new();
    for root in roots {
        match guard.check_root(root) {
            Ok(()) => found.extend(find(root, 0, auto, cancel).into_iter().map(|(k, dir)| (k, root.clone(), dir))),
            Err(e) => errors.push(format!("{}: {e}", root.display())),
        }
    }

    let mut rows: Vec<(Kind, Item, Option<Plan>)> = found
        .par_iter()
        .map(|(kind, root, dir)| {
            let stats = walk::stats(dir, cancel);
            let touched = dir.parent().and_then(|p| last_touched(p, cancel));
            let age = age_days(touched, now);
            let active = age.is_none_or(|a| a < active_days);
            let item = Item {
                id: String::new(),
                path: dir.display().to_string(),
                bytes: stats.bytes,
                count: 1,
                age_days: age,
                kept: active.then(|| "Active, kept".to_string()),
                label: None,
            };
            let plan = (!active).then(|| Plan {
                root: root.clone(),
                shape: if *kind == Kind::Node { Shape::NodeModules } else { Shape::CargoTarget },
                targets: vec![(dir.clone(), stats.bytes)],
                disposal: Disposal::Setting,
            });
            (*kind, item, plan)
        })
        .collect();
    rows.sort_by(|a, b| a.1.kept.is_some().cmp(&b.1.kept.is_some()).then(b.1.bytes.cmp(&a.1.bytes)));

    let group = |kind: Kind, id: &str, title: &str, checked: bool| {
        let mine: Vec<_> = rows.iter().filter(|r| r.0 == kind).cloned().collect();
        let deletable = mine.iter().filter(|r| r.2.is_some()).count();
        let kept = mine.len() - deletable;
        let mut detail = format!("{deletable} folder{} untouched for {active_days}+ days", if deletable == 1 { "" } else { "s" });
        if kept > 0 {
            detail.push_str(&format!(" · {kept} active kept"));
        }
        let mut group = Group::new(id, title, detail, checked, true);
        let mut plans = Vec::new();
        for (i, (_, mut item, plan)) in mine.into_iter().enumerate() {
            item.id = format!("{id}:{i}");
            if let Some(p) = plan {
                plans.push((item.id.clone(), p));
            }
            group.items.push(item);
        }
        group.finish();
        Found { group, plans }
    };
    let mut out = vec![group(Kind::Node, "node_modules", "node_modules", !auto), group(Kind::Cargo, "cargo", "Rust build folders", false)];
    out[0].group.errors = errors;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("fettle-node-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn age(path: &Path, days: u64) {
        let t = SystemTime::now() - Duration::from_secs(days * 86_400);
        fs::File::options().write(true).open(path).unwrap().set_modified(t).unwrap();
    }

    #[test]
    fn finds_only_project_node_modules_and_judges_activity() {
        let root = tmp();
        // Old project.
        fs::create_dir_all(root.join("old/node_modules/dep/node_modules/inner")).unwrap();
        fs::write(root.join("old/package.json"), "{}").unwrap();
        fs::write(root.join("old/index.js"), "").unwrap();
        fs::write(root.join("old/node_modules/dep/index.js"), [0u8; 100]).unwrap();
        age(&root.join("old/package.json"), 90);
        age(&root.join("old/index.js"), 90);
        // Active project, its node_modules has a fresh file that must not count as activity.
        fs::create_dir_all(root.join("new/node_modules")).unwrap();
        fs::write(root.join("new/package.json"), "{}").unwrap();
        // A node_modules without package.json is not a project.
        fs::create_dir_all(root.join("loose/node_modules")).unwrap();
        // Hidden and build folders are not searched.
        fs::create_dir_all(root.join(".cache/p/node_modules")).unwrap();
        fs::write(root.join(".cache/p/package.json"), "{}").unwrap();

        let cancel = AtomicBool::new(false);
        let mut hits = find(&root, 0, false, &cancel);
        hits.sort();
        assert_eq!(hits, vec![(Kind::Node, root.join("new/node_modules")), (Kind::Node, root.join("old/node_modules"))]);
        // Without a lock file or a repository these could belong to an installed program.
        assert!(find(&root, 0, true, &cancel).is_empty());
        fs::write(root.join("old/package-lock.json"), "{}").unwrap();
        age(&root.join("old/package-lock.json"), 90);
        assert_eq!(find(&root, 0, true, &cancel), vec![(Kind::Node, root.join("old/node_modules"))]);

        let guard = Guard::new(vec![], vec![]);
        let f = scan(std::slice::from_ref(&root), false, 30, &guard, &cancel, SystemTime::now()).remove(0);
        assert_eq!(f.plans.len(), 1);
        assert_eq!(f.plans[0].1.targets[0].0, root.join("old/node_modules"));
        assert_eq!(f.group.bytes, 100);
        assert_eq!(f.group.items.len(), 2);
        assert!(f.group.items[1].kept.is_some());

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn bad_roots_are_reported_not_scanned() {
        let guard = Guard::new(vec![PathBuf::from(r"C:\Windows")], vec![]);
        let f = scan(&[PathBuf::from(r"C:\")], false, 30, &guard, &AtomicBool::new(false), SystemTime::now()).remove(0);
        assert!(f.plans.is_empty());
        assert_eq!(f.group.errors.len(), 1);
    }
}
