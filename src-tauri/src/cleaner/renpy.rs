//! Old Ren'Py saves in %APPDATA%\RenPy. The newest save of every game and the persistent
//! file always stay, and these always go to the Recycle Bin.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

use super::safety::{is_reparse, Guard, Shape};
use super::walk;
use super::{age_days, Disposal, Found, Group, Item, Plan};

pub fn default_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("RenPy"))
}

fn is_save(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("save"))
}

pub fn scan(dir: Option<&Path>, old_days: u32, guard: &Guard, cancel: &AtomicBool, now: SystemTime) -> Found {
    let mut group = Group::new("renpy", "Ren'Py saves", String::new(), true, true);
    let mut plans = Vec::new();
    let Some(dir) = dir.filter(|d| d.is_dir()) else {
        group.detail = "No Ren'Py games found on this PC".into();
        group.finish();
        return Found { group, plans };
    };
    if let Err(e) = guard.check_root(dir) {
        group.errors.push(format!("{}: {e}", dir.display()));
        group.finish();
        return Found { group, plans };
    }

    let (_, games) = walk::list(dir);
    let mut saves_total = 0;
    for game in games {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        let (files, _) = walk::list(&game);
        let mut saves: Vec<(PathBuf, u64, Option<SystemTime>)> = files
            .into_iter()
            .filter(|(p, m)| is_save(p) && !is_reparse(m))
            .map(|(p, m)| (p, m.len(), m.modified().ok()))
            .collect();
        // Newest first; it always stays.
        saves.sort_by_key(|s| std::cmp::Reverse(s.2));
        let old: Vec<_> = saves
            .into_iter()
            .skip(1)
            .filter(|s| age_days(s.2, now).is_some_and(|a| a >= old_days))
            .collect();
        if old.is_empty() {
            continue;
        }
        saves_total += old.len();
        let id = format!("renpy:{}", group.items.len());
        group.items.push(Item {
            id: id.clone(),
            path: game.display().to_string(),
            bytes: old.iter().map(|s| s.1).sum(),
            count: old.len() as u64,
            age_days: old.iter().filter_map(|s| age_days(s.2, now)).min(),
            kept: None,
            label: None,
        });
        plans.push((
            id,
            Plan {
                root: dir.to_path_buf(),
                shape: Shape::RenpySave,
                targets: old.into_iter().map(|(p, b, _)| (p, b)).collect(),
                disposal: Disposal::Recycle,
            },
        ));
    }
    group.items.sort_by_key(|i| std::cmp::Reverse(i.bytes));
    let games = group.items.len();
    group.detail = format!(
        "%APPDATA%\\RenPy · {saves_total} save{} older than {old_days} days in {games} game{} · newest save of each game stays",
        if saves_total == 1 { "" } else { "s" },
        if games == 1 { "" } else { "s" }
    );
    group.finish();
    Found { group, plans }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    #[test]
    fn keeps_newest_save_and_persistent() {
        let dir = std::env::temp_dir().join(format!("fettle-renpy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let game = dir.join("SomeGame-123");
        fs::create_dir_all(&game).unwrap();
        let now = SystemTime::now();
        for (name, days) in [("1-1-LT1.save", 100), ("1-2-LT1.save", 80), ("auto-1-LT1.save", 60), ("persistent", 200)] {
            let p = game.join(name);
            fs::write(&p, [0u8; 10]).unwrap();
            fs::File::options().write(true).open(&p).unwrap().set_modified(now - Duration::from_secs(days * 86_400)).unwrap();
        }

        let f = scan(Some(&dir), 30, &Guard::new(vec![], vec![]), &AtomicBool::new(false), now);
        let targets: Vec<_> = f.plans[0].1.targets.iter().map(|t| t.0.file_name().unwrap().to_owned()).collect();
        assert_eq!(targets.len(), 2);
        assert!(!targets.iter().any(|t| t == "auto-1-LT1.save" || t == "persistent"));
        assert_eq!(f.plans[0].1.disposal, Disposal::Recycle);
        assert_eq!(f.group.bytes, 20);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_folder_is_fine() {
        let f = scan(None, 30, &Guard::new(vec![], vec![]), &AtomicBool::new(false), SystemTime::now());
        assert!(f.plans.is_empty() && f.group.errors.is_empty());
    }
}
