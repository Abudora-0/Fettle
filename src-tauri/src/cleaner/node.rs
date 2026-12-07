//! node_modules of projects nobody touched lately. `npm install` brings them back.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::SystemTime;

use rayon::prelude::*;

use super::safety::{Guard, Shape};
use super::walk::{self, newer};
use super::{age_days, Found, Group, Item, Plan};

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

/// node_modules folders that sit next to a package.json, without entering any node_modules.
pub fn find(dir: &Path, depth: usize, cancel: &AtomicBool) -> Vec<PathBuf> {
    if cancel.load(Ordering::Relaxed) {
        return Vec::new();
    }
    let (files, dirs) = walk::list(dir);
    let is_project = files.iter().any(|(p, _)| name_of(p) == "package.json");
    let mut found = Vec::new();
    let mut rest = Vec::new();
    for d in dirs {
        let n = name_of(&d);
        if n == "node_modules" {
            if is_project {
                found.push(d);
            }
        } else if !skipped(&n) {
            rest.push(d);
        }
    }
    if depth < MAX_DEPTH {
        let deeper: Vec<PathBuf> = rest.par_iter().flat_map_iter(|d| find(d, depth + 1, cancel)).collect();
        found.extend(deeper);
    }
    found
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

pub fn scan(roots: &[PathBuf], active_days: u32, guard: &Guard, cancel: &AtomicBool, now: SystemTime) -> Found {
    let mut errors = Vec::new();
    let mut found: Vec<(PathBuf, PathBuf)> = Vec::new();
    for root in roots {
        match guard.check_root(root) {
            Ok(()) => found.extend(find(root, 0, cancel).into_iter().map(|nm| (root.clone(), nm))),
            Err(e) => errors.push(format!("{}: {e}", root.display())),
        }
    }

    let mut rows: Vec<(Item, Option<Plan>)> = found
        .par_iter()
        .map(|(root, nm)| {
            let stats = walk::stats(nm, cancel);
            let touched = nm.parent().and_then(|p| last_touched(p, cancel));
            let age = age_days(touched, now);
            let active = age.is_none_or(|a| a < active_days);
            let item = Item {
                id: String::new(),
                path: nm.display().to_string(),
                bytes: stats.bytes,
                count: 1,
                age_days: age,
                kept: active.then(|| "Active, kept".to_string()),
            };
            let plan = (!active).then(|| Plan {
                root: root.clone(),
                shape: Shape::NodeModules,
                targets: vec![(nm.clone(), stats.bytes)],
                always_recycle: false,
            });
            (item, plan)
        })
        .collect();
    rows.sort_by(|a, b| a.0.kept.is_some().cmp(&b.0.kept.is_some()).then(b.0.bytes.cmp(&a.0.bytes)));

    let deletable = rows.iter().filter(|r| r.1.is_some()).count();
    let kept = rows.len() - deletable;
    let detail = if roots.is_empty() {
        "Add a projects folder in Settings to look for node_modules".to_string()
    } else {
        let mut d = format!(
            "{deletable} folder{} untouched for {active_days}+ days",
            if deletable == 1 { "" } else { "s" }
        );
        if kept > 0 {
            d.push_str(&format!(" · {kept} active kept"));
        }
        d
    };

    let mut group = Group::new("node_modules", "node_modules", detail, true, true);
    let mut plans = Vec::new();
    for (i, (mut item, plan)) in rows.into_iter().enumerate() {
        item.id = format!("node_modules:{i}");
        if let Some(p) = plan {
            plans.push((item.id.clone(), p));
        }
        group.items.push(item);
    }
    group.errors = errors;
    group.finish();
    Found { group, plans }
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
        let mut hits = find(&root, 0, &cancel);
        hits.sort();
        assert_eq!(hits, vec![root.join("new/node_modules"), root.join("old/node_modules")]);

        let guard = Guard::new(vec![], vec![]);
        let f = scan(std::slice::from_ref(&root), 30, &guard, &cancel, SystemTime::now());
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
        let f = scan(&[PathBuf::from(r"C:\")], 30, &guard, &AtomicBool::new(false), SystemTime::now());
        assert!(f.plans.is_empty());
        assert_eq!(f.group.errors.len(), 1);
    }
}
