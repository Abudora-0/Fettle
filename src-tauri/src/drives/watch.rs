//! Background drive check every 30 minutes, and a toast when a drive's status gets worse.
//! The last status of each drive is kept in %APPDATA%\fettle\drives.json so a restart does not
//! repeat a warning that was already shown. Also warns once when a drive is almost full.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Storage::FileSystem::GetLogicalDrives;

use super::status::Status;
use super::{read_smart, report, DrivesReport, Volume};
use crate::{config, notify, window, AppState};

const FIRST: Duration = Duration::from_secs(120);
const EVERY: Duration = Duration::from_secs(30 * 60);

/// Tells the window when a drive is plugged in or pulled out. Asking for the letters costs nothing.
fn watch_plugs(app: AppHandle) {
    let _ = std::thread::Builder::new().name("drive-plugs".into()).spawn(move || {
        let mut letters = unsafe { GetLogicalDrives() };
        loop {
            std::thread::sleep(Duration::from_secs(4));
            let now = unsafe { GetLogicalDrives() };
            if now != letters {
                letters = now;
                let _ = app.emit("drives-changed", ());
            }
        }
    });
}

pub fn start(app: &AppHandle) {
    watch_plugs(app.clone());
    let app = app.clone();
    let _ = std::thread::Builder::new().name("drive-watch".into()).spawn(move || {
        std::thread::sleep(FIRST);
        loop {
            check(&app);
            std::thread::sleep(EVERY);
        }
    });
}

fn check(app: &AppHandle) {
    // Uses the helper only when it is already running: a background check never prompts.
    let _ = read_smart(false);
    let report = report();
    let worse = remember(&report);
    let _ = app.emit("drives-changed", ());
    let (warn_health, warn_space) = {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap();
        (cfg.drive_warnings, cfg.low_space_alerts)
    };
    if warn_health {
        for (who, title, body) in worse {
            let tag = format!("drive-{}", who.trim_end_matches(':'));
            toast(app, &tag, &title, &body, "open:drives", &[("See details", "open:drives"), ("Dismiss", "dismiss")]);
        }
    }
    if warn_space {
        for (letter, free) in remember_low(&report.volumes) {
            toast(
                app,
                &format!("space-{letter}"),
                &format!("{letter}: is almost full"),
                &format!("{:.1} GB left. Windows and updates need some room to work.", free as f64 / (1u64 << 30) as f64),
                "open:space",
                &[("See what fills it", "open:space"), ("Open cleaner", "open:cleaner")],
            );
        }
    }
}

/// Drives that just became almost full, with their free bytes. The ones already warned about are
/// kept in low-space.json.
fn remember_low(volumes: &[Volume]) -> Vec<(char, u64)> {
    let file = config::dir().join("low-space.json");
    let mut warned: BTreeSet<char> =
        std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let before = warned.clone();
    let new = newly_low(volumes, &mut warned);
    if warned != before {
        let _ = std::fs::create_dir_all(config::dir());
        if let Ok(json) = serde_json::to_string(&warned) {
            let _ = std::fs::write(file, json);
        }
    }
    new
}

fn newly_low(volumes: &[Volume], warned: &mut BTreeSet<char>) -> Vec<(char, u64)> {
    let mut new = Vec::new();
    for v in volumes {
        if v.low {
            if warned.insert(v.letter) {
                new.push((v.letter, v.free_bytes));
            }
        } else if v.free_bytes > super::low_mark(v.total_bytes) * 3 / 2 {
            // Well clear of the mark again, so the next time is news.
            warned.remove(&v.letter);
        }
    }
    new
}

fn file() -> std::path::PathBuf {
    config::dir().join("drives.json")
}

/// Stores every drive's status and returns the drives that just got worse, as toast texts.
pub fn remember(report: &DrivesReport) -> Vec<(String, String, String)> {
    let mut known: BTreeMap<String, Status> =
        std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut worse = Vec::new();
    for d in &report.disks {
        let v = &d.health.verdict;
        let key = d.info.key();
        let before = known.insert(key, v.status);
        if v.status >= Status::Warning && before.is_none_or(|b| v.status > b) {
            let who = report
                .volumes
                .iter()
                .find(|vol| vol.disk_number == Some(d.info.disk_number))
                .map_or_else(|| d.info.name.clone(), |vol| format!("{}:", vol.letter));
            let title = if v.status == Status::Failing { format!("{who} is failing") } else { format!("{who} needs a look") };
            worse.push((who, title, v.short.clone().unwrap_or_default()));
        }
    }
    let _ = std::fs::create_dir_all(config::dir());
    if let Ok(json) = serde_json::to_string_pretty(&known) {
        let _ = std::fs::write(file(), json);
    }
    worse
}

fn toast(app: &AppHandle, tag: &str, title: &str, body: &str, launch: &str, actions: &[(&str, &str)]) {
    let toast = notify::Toast { tag, title, body, launch, actions };
    let app = app.clone();
    let _ = notify::show(&toast, move |arg| {
        if let Some(tab) = arg.strip_prefix("open:") {
            window::open_main_later(&app, tab);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    fn vol(letter: char, total: u64, free: u64) -> Volume {
        Volume {
            letter,
            label: String::new(),
            file_system: "NTFS".into(),
            total_bytes: total * GB,
            free_bytes: free * GB,
            removable: false,
            disk_number: None,
            low: crate::drives::is_low(total * GB, free * GB),
        }
    }

    #[test]
    fn a_full_drive_is_announced_once_until_it_has_room_again() {
        let mut warned = BTreeSet::new();
        assert_eq!(newly_low(&[vol('C', 119, 4), vol('D', 238, 38)], &mut warned), [('C', 4 * GB)]);
        assert!(newly_low(&[vol('C', 119, 3)], &mut warned).is_empty(), "already told");
        assert!(newly_low(&[vol('C', 119, 12)], &mut warned).is_empty());
        assert!(newly_low(&[vol('C', 119, 4)], &mut warned).is_empty(), "12 GB was barely above the mark");
        newly_low(&[vol('C', 119, 30)], &mut warned);
        assert_eq!(newly_low(&[vol('C', 119, 4)], &mut warned).len(), 1);
    }
}
