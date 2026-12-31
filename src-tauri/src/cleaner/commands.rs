//! Tauri commands and toasts for the cleaner.

use tauri::{AppHandle, Emitter, Manager, State};

use super::{bin, CleanResult, Cleaner, ScanReport, UndoResult};
use crate::{notify, window, AppState};

/// "3.2 GB", "612 MB", the same way the UI writes sizes.
pub fn human(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= 10.0 * GB {
        format!("{:.0} GB", b / GB)
    } else if b >= GB {
        format!("{:.1} GB", b / GB)
    } else {
        format!("{:.0} MB", b / (1024.0 * 1024.0))
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

pub fn scan_now(app: &AppHandle) -> Result<ScanReport, String> {
    let cfg = app.state::<AppState>().config.lock().unwrap().cleaner.clone();
    let report = app.state::<Cleaner>().scan(&cfg, |phase| {
        let _ = app.emit("cleaner-progress", phase);
    });
    let _ = app.emit("cleaner-changed", ());
    report
}

#[tauri::command]
pub async fn cleaner_scan(app: AppHandle) -> Result<ScanReport, String> {
    blocking(move || scan_now(&app)).await?
}

#[tauri::command]
pub fn cleaner_cancel(state: State<Cleaner>) {
    state.cancel();
}

#[tauri::command]
pub fn cleaner_last(state: State<Cleaner>) -> Option<ScanReport> {
    state.last_report()
}

#[tauri::command]
pub async fn cleaner_clean(app: AppHandle, ids: Vec<String>) -> Result<CleanResult, String> {
    let recycle = app.state::<AppState>().config.lock().unwrap().cleaner.recycle_bin;
    blocking(move || {
        let result = app.state::<Cleaner>().clean(&ids, recycle)?;
        let _ = app.emit("cleaner-changed", ());
        toast_cleaned(&app, &result);
        Ok(result)
    })
    .await?
}

#[tauri::command]
pub async fn cleaner_undo(app: AppHandle) -> Result<UndoResult, String> {
    blocking(move || undo(&app)).await?
}

fn undo(app: &AppHandle) -> Result<UndoResult, String> {
    let r = app.state::<Cleaner>().undo();
    let _ = app.emit("cleaner-changed", ());
    r
}

#[tauri::command]
pub async fn recycle_bins() -> Result<Vec<bin::Bin>, String> {
    blocking(bin::all).await
}

#[tauri::command]
pub async fn recycle_bin_empty(letter: char) -> Result<Vec<bin::Bin>, String> {
    blocking(move || bin::empty(letter).map(|_| bin::all())).await?
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Result<Option<String>, String> {
    let owner = app.get_webview_window(window::MAIN).and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize);
    blocking(move || crate::picker::pick_folder(owner)).await?.map(|p| p.map(|p| p.display().to_string()))
}

fn toast_cleaned(app: &AppHandle, r: &CleanResult) {
    if r.cleaned_count == 0 {
        return;
    }
    let title = format!("Cleaned {}", human(r.cleaned_bytes));
    let mut body = match r.removed_bytes {
        0 => "Moved to the Recycle Bin.".to_string(),
        n if n == r.cleaned_bytes => "Deleted for good.".to_string(),
        n => format!("{} of caches deleted, the rest is in the Recycle Bin.", human(n)),
    };
    if let (Some(drive), Some(free)) = (&r.drive, r.free_bytes) {
        body.push_str(&format!(" Space free on {drive} is now {}.", human(free)));
    }
    if !r.failures.is_empty() {
        body.push_str(&format!(" {} item(s) were skipped.", r.failures.len()));
    }
    let actions: &[(&str, &str)] =
        if r.can_undo { &[("Open Recycle Bin", "recyclebin"), ("Undo", "undo")] } else { &[("Got it", "dismiss")] };
    let toast = notify::Toast { tag: "cleanup", title: &title, body: &body, launch: "open:cleaner", actions };
    let app = app.clone();
    let _ = notify::show(&toast, move |arg| on_toast(&app, &arg));
}

pub fn on_toast(app: &AppHandle, arg: &str) {
    match arg {
        "recyclebin" => {
            let _ = std::process::Command::new("explorer.exe").arg("shell:RecycleBinFolder").spawn();
        }
        "undo" => {
            let app = app.clone();
            std::thread::spawn(move || {
                let (title, body) = match undo(&app) {
                    Ok(u) => ("Cleanup undone".to_string(), format!("{} item(s) are back where they were.", u.restored)),
                    Err(e) => ("Could not undo".to_string(), e),
                };
                let toast = notify::Toast { tag: "cleanup", title: &title, body: &body, launch: "open:cleaner", actions: &[] };
                let _ = notify::show(&toast, |_| {});
            });
        }
        other => {
            if let Some(tab) = other.strip_prefix("open:") {
                window::open_main_later(app, tab);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::human;

    #[test]
    fn sizes_read_like_the_ui() {
        assert_eq!(human(3_435_973_837), "3.2 GB");
        assert_eq!(human(612 * 1024 * 1024), "612 MB");
        assert_eq!(human(67 * 1024 * 1024 * 1024), "67 GB");
    }
}
