//! Automatic updates from GitHub releases, off until turned on in Settings. A new version is
//! downloaded in the background and installed only when asked. The updater refuses anything not
//! signed with fettle's release key.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{notify, AppState};

pub const RELEASES: &str = "https://github.com/Abudora-0/Fettle/releases/latest";
/// First check a little after start, then once a day.
const FIRST: Duration = Duration::from_secs(120);
const EVERY: Duration = Duration::from_secs(24 * 3600);

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Downloading {
        version: String,
    },
    /// Downloaded and waiting for Install.
    Ready {
        version: String,
    },
    /// The portable copy cannot replace itself, so it only says there is a new one.
    Available {
        version: String,
    },
    Failed {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub current: String,
    pub portable: bool,
    pub status: Status,
}

#[derive(Default)]
pub struct Updates {
    status: Mutex<Status>,
    ready: Mutex<Option<(Update, Vec<u8>)>>,
    next_check: Mutex<Option<Instant>>,
    busy: AtomicBool,
}

/// Only the installer leaves an uninstaller next to the exe.
fn portable() -> bool {
    std::env::current_exe().map(|e| !e.with_file_name("uninstall.exe").is_file()).unwrap_or(true)
}

pub fn info(app: &AppHandle) -> Info {
    Info {
        current: app.package_info().version.to_string(),
        portable: portable(),
        status: app.state::<Updates>().status.lock().unwrap().clone(),
    }
}

fn set(app: &AppHandle, status: Status) {
    *app.state::<Updates>().status.lock().unwrap() = status;
    let _ = app.emit("update-changed", ());
}

/// Looks for a newer release and, for an installed copy, downloads it.
pub async fn check(app: AppHandle) {
    let updates = app.state::<Updates>();
    if updates.busy.swap(true, Ordering::SeqCst) {
        return;
    }
    let before = updates.status.lock().unwrap().clone();
    set(&app, Status::Checking);
    let status = match find(&app, &before).await {
        Ok(s) => s,
        Err(e) => Status::Failed { message: format!("Could not check for updates: {e}") },
    };
    let news = status != before && matches!(status, Status::Ready { .. } | Status::Available { .. });
    set(&app, status.clone());
    app.state::<Updates>().busy.store(false, Ordering::SeqCst);
    if news {
        announce(&app, &status);
    }
}

async fn find(app: &AppHandle, before: &Status) -> tauri_plugin_updater::Result<Status> {
    let Some(update) = app.updater_builder().build()?.check().await? else { return Ok(Status::UpToDate) };
    let version = update.version.clone();
    if portable() {
        return Ok(Status::Available { version });
    }
    if matches!(before, Status::Ready { version: v } if *v == version) {
        return Ok(Status::Ready { version });
    }
    set(app, Status::Downloading { version: version.clone() });
    let bytes = update.download(|_, _| {}, || {}).await?;
    *app.state::<Updates>().ready.lock().unwrap() = Some((update, bytes));
    Ok(Status::Ready { version })
}

/// Runs the downloaded installer. fettle closes and the installer starts it again.
pub fn install(app: &AppHandle) -> Result<(), String> {
    let ready = app.state::<Updates>().ready.lock().unwrap().clone();
    let Some((update, bytes)) = ready else { return Err("No update is downloaded yet.".into()) };
    update.install(bytes).map_err(|e| {
        let message = format!("Could not install the update: {e}");
        set(app, Status::Failed { message: message.clone() });
        message
    })
}

pub fn open_releases() -> Result<(), String> {
    std::process::Command::new("explorer.exe").arg(RELEASES).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn announce(app: &AppHandle, status: &Status) {
    let (title, body, action) = match status {
        Status::Ready { version } => (
            format!("fettle {version} is ready"),
            "Downloaded. Installing takes a few seconds and fettle comes back on its own.",
            ("Install now", "update:install"),
        ),
        Status::Available { version } => (
            format!("fettle {version} is out"),
            "The portable copy does not replace itself. Download the new zip when you like.",
            ("Get it", "update:releases"),
        ),
        _ => return,
    };
    let toast = notify::Toast {
        tag: "update",
        title: &title,
        body,
        launch: "open:settings",
        actions: &[action, ("Later", "dismiss")],
    };
    let handle = app.clone();
    let _ = notify::show(&toast, move |arg| match arg.as_str() {
        "update:install" => {
            let _ = install(&handle);
        }
        "update:releases" => {
            let _ = open_releases();
        }
        other => crate::cleaner::commands::on_toast(&handle, other),
    });
}

/// Called from the monitor thread on every wake.
pub fn tick(app: &AppHandle) {
    if !app.state::<AppState>().config.lock().unwrap().update_checks {
        return;
    }
    let now = Instant::now();
    {
        let updates = app.state::<Updates>();
        let mut next = updates.next_check.lock().unwrap();
        match *next {
            None => {
                *next = Some(now + FIRST);
                return;
            }
            Some(at) if now < at => return,
            Some(_) => *next = Some(now + EVERY),
        }
    }
    tauri::async_runtime::spawn(check(app.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_reaches_the_screen_as_tagged_json() {
        let v = serde_json::to_value(Status::Ready { version: "0.3.0".into() }).unwrap();
        assert_eq!(v, serde_json::json!({ "state": "ready", "version": "0.3.0" }));
        assert_eq!(serde_json::to_value(Status::UpToDate).unwrap(), serde_json::json!({ "state": "upToDate" }));
    }

    #[test]
    fn a_test_binary_counts_as_portable() {
        assert!(portable());
    }
}
