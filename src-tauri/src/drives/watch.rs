//! Background drive check every 30 minutes, and a toast when a drive's status gets worse.
//! The last status of each drive is kept in %APPDATA%\fettle\drives.json so a restart does not
//! repeat a warning that was already shown.

use std::collections::BTreeMap;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use super::status::Status;
use super::{read_smart, report, DrivesReport};
use crate::{config, notify, window, AppState};

const FIRST: Duration = Duration::from_secs(120);
const EVERY: Duration = Duration::from_secs(30 * 60);

pub fn start(app: &AppHandle) {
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
    if app.state::<AppState>().config.lock().unwrap().drive_warnings {
        for (who, title, body) in worse {
            toast(app, &who, &title, &body);
        }
    }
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

fn toast(app: &AppHandle, who: &str, title: &str, body: &str) {
    let tag = format!("drive-{}", who.trim_end_matches(':'));
    let toast = notify::Toast {
        tag: &tag,
        title,
        body,
        launch: "open:drives",
        actions: &[("See details", "open:drives"), ("Dismiss", "dismiss")],
    };
    let app = app.clone();
    let _ = notify::show(&toast, move |arg| {
        if let Some(tab) = arg.strip_prefix("open:") {
            window::open_main_later(&app, tab);
        }
    });
}
