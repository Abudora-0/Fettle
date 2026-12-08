pub mod battery;
pub mod cleaner;
pub mod config;
pub mod crash;
pub mod drives;
pub mod helper;
pub mod memory;
pub mod notify;
pub mod picker;
pub mod tray;
pub mod window;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

use battery::limit::{Machine, Support};
use config::Config;

pub struct AppState {
    pub config: Mutex<Config>,
    alerts_paused_until: Mutex<Option<Instant>>,
    flyout_closed_at: Mutex<Option<Instant>>,
}

impl AppState {
    fn new(config: Config) -> Self {
        Self { config: Mutex::new(config), alerts_paused_until: Mutex::new(None), flyout_closed_at: Mutex::new(None) }
    }

    pub fn pause_alerts_for(&self, d: Duration) {
        *self.alerts_paused_until.lock().unwrap() = Some(Instant::now() + d);
    }

    pub fn resume_alerts(&self) {
        *self.alerts_paused_until.lock().unwrap() = None;
    }

    pub fn alerts_paused(&self) -> bool {
        self.alerts_paused_until.lock().unwrap().is_some_and(|t| Instant::now() < t)
    }

    /// A tray click first blurs the open flyout, which closes it. Without this the same click reopens it.
    fn flyout_just_closed(&self) -> bool {
        self.flyout_closed_at.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_millis(300))
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    // WMI needs an MTA thread, never the UI thread.
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn battery_snapshot() -> Result<battery::BatterySnapshot, String> {
    blocking(battery::snapshot).await
}

#[tauri::command]
async fn battery_history() -> Result<battery::history::Summary, String> {
    blocking(|| battery::history::load().summary()).await
}

#[tauri::command]
async fn drives_report() -> Result<drives::DrivesReport, String> {
    blocking(drives::report).await
}

/// Reads SMART through the helper, which asks for administrator rights once.
#[tauri::command]
async fn drives_read_smart(app: AppHandle) -> Result<drives::DrivesReport, String> {
    blocking(move || {
        drives::read_smart(true)?;
        let report = drives::report();
        // The owner is looking at the screen, so this only records the status, no toast.
        drives::watch::remember(&report);
        let _ = app.emit("drives-changed", ());
        Ok(report)
    })
    .await?
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadTestProgress {
    disk_number: u32,
    done: u32,
    total: u32,
}

#[tauri::command]
async fn drives_read_test(app: AppHandle, disk_number: u32) -> Result<drives::readtest::Outcome, String> {
    blocking(move || {
        let size = drives::storage_wmi::physical_disks()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|d| d.disk_number == disk_number)
            .and_then(|d| d.size_bytes)
            .ok_or("This drive is gone.")?;
        let total = drives::readtest::SPOTS;
        let outcome = drives::readtest::run(disk_number, size, |done| {
            let _ = app.emit("drives-read-test", ReadTestProgress { disk_number, done, total });
        })?;
        drives::watch::remember(&drives::report());
        let _ = app.emit("drives-changed", ());
        Ok(outcome)
    })
    .await?
}

#[tauri::command]
fn drives_read_test_cancel() {
    drives::readtest::cancel();
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemInfo {
    machine: Machine,
    charge_limit: Support,
    memory_bytes: u64,
}

#[tauri::command]
async fn system_info() -> Result<SystemInfo, String> {
    blocking(|| SystemInfo {
        machine: battery::limit::machine(),
        charge_limit: battery::limit::detect(),
        memory_bytes: memory::app_private_bytes(),
    })
    .await
}

/// Reading the firmware setting starts the elevated helper, so the UI calls this only on request.
#[tauri::command]
async fn charge_limit_get() -> Result<fettle_proto::ChargeLimitInfo, String> {
    blocking(battery::limit::get).await?.map_err(|e| e.to_string())
}

#[tauri::command]
async fn charge_limit_set(limit: fettle_proto::ChargeLimit) -> Result<fettle_proto::ChargeLimitInfo, String> {
    blocking(move || battery::limit::set(limit)).await?.map_err(|e| e.to_string())
}

#[tauri::command]
fn get_config(state: State<AppState>) -> Config {
    state.config.lock().unwrap().clone()
}

#[tauri::command]
fn set_config(state: State<AppState>, config: Config) -> Result<(), String> {
    config::save(&config).map_err(|e| e.to_string())?;
    *state.config.lock().unwrap() = config;
    Ok(())
}

#[tauri::command]
fn alerts_paused(state: State<AppState>) -> bool {
    state.alerts_paused()
}

#[tauri::command]
fn set_alerts_paused(app: AppHandle, state: State<AppState>, paused: bool) {
    if paused {
        state.pause_alerts_for(Duration::from_secs(3600));
    } else {
        state.resume_alerts();
    }
    tray::sync_pause_label(&app);
}

#[tauri::command]
fn open_main(app: AppHandle, tab: Option<String>) -> Result<(), String> {
    window::open_main(&app, tab.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// One JSON dump of what this machine reports. Used for the M0 spike notes.
pub fn spike_report() -> serde_json::Value {
    serde_json::json!({
        "machine": battery::limit::machine(),
        "battery": battery::snapshot(),
        "chargeLimit": battery::limit::detect(),
        "drives": drives::report(),
        "memoryBytes": memory::app_private_bytes(),
    })
}

pub fn run() {
    crash::install();
    let cfg = config::load();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = window::open_main(app, None);
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--tray"])))
        .manage(AppState::new(cfg))
        .manage(cleaner::Cleaner::default())
        .invoke_handler(tauri::generate_handler![
            battery_snapshot,
            battery_history,
            drives_report,
            drives_read_smart,
            drives_read_test,
            drives_read_test_cancel,
            system_info,
            charge_limit_get,
            charge_limit_set,
            get_config,
            set_config,
            alerts_paused,
            set_alerts_paused,
            open_main,
            cleaner::commands::cleaner_scan,
            cleaner::commands::cleaner_cancel,
            cleaner::commands::cleaner_last,
            cleaner::commands::cleaner_clean,
            cleaner::commands::cleaner_undo,
            cleaner::commands::pick_folder,
            quit,
        ])
        .setup(|app| {
            tray::create(app.handle())?;
            let _ = notify::register();
            battery::monitor::start(app.handle());
            drives::watch::start(app.handle());
            // Started by hand: show the window. Started by autostart: stay in the tray.
            if !std::env::args().any(|a| a == "--tray") {
                window::open_main(app.handle(), None)?;
            }
            Ok(())
        })
        .on_window_event(|w, event| match event {
            WindowEvent::Focused(false) if w.label() == window::FLYOUT => {
                *w.state::<AppState>().flyout_closed_at.lock().unwrap() = Some(Instant::now());
                window::close_flyout(w.app_handle());
            }
            WindowEvent::Destroyed if w.label() == window::MAIN => {
                let keep = w.state::<AppState>().config.lock().unwrap().keep_in_tray;
                if !keep {
                    w.app_handle().exit(0);
                }
            }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("failed to build fettle");

    app.run(|_app, event| {
        // Closing the last window must not end the tray agent. An explicit exit has a code.
        if let RunEvent::ExitRequested { api, code: None, .. } = event {
            api.prevent_exit();
        }
    });
}

pub fn tray_click_allowed(app: &AppHandle) -> bool {
    !app.state::<AppState>().flyout_just_closed()
}
