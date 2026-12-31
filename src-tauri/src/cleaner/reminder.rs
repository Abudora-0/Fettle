//! Weekly cleanup reminder: Sundays from 9:00, only when more than 1 GB is waiting.
//! The date of the last reminder is kept in %APPDATA%\fettle\reminder.txt so a restart does
//! not remind twice.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager};

use super::commands::{human, on_toast, scan_now};
use crate::battery::history::Date;
use crate::{config, notify, AppState};

const MIN_BYTES: u64 = 1024 * 1024 * 1024;
static RUNNING: AtomicBool = AtomicBool::new(false);

fn file() -> std::path::PathBuf {
    config::dir().join("reminder.txt")
}

/// Called from the monitor thread on every wake. Cheap unless a reminder is due.
pub fn tick(app: &AppHandle) {
    if !app.state::<AppState>().config.lock().unwrap().weekly_cleanup_reminder {
        return;
    }
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    if now.wDayOfWeek != 0 || now.wHour < 9 {
        return;
    }
    let today = Date::today().to_string();
    if std::fs::read_to_string(file()).is_ok_and(|s| s.trim() == today) || RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::fs::create_dir_all(config::dir());
    let _ = std::fs::write(file(), &today);

    let app = app.clone();
    std::thread::spawn(move || {
        if let Ok(report) = scan_now(&app) {
            // Only what is ticked by default: the rest is the user's call.
            let ready: u64 = report.groups.iter().filter(|g| g.checked).map(|g| g.bytes).sum();
            if ready >= MIN_BYTES {
                let title = format!("{} is ready to clean", human(ready));
                let body = "Temporary files, caches and other leftovers. Nothing goes until you say so.";
                let toast = notify::Toast {
                    tag: "reminder",
                    title: &title,
                    body,
                    launch: "open:cleaner",
                    actions: &[("Open cleaner", "open:cleaner"), ("Not now", "dismiss")],
                };
                let handle = app.clone();
                let _ = notify::show(&toast, move |arg| on_toast(&handle, &arg));
            }
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
}
