pub mod backup;
pub mod battery;
pub mod cleaner;
pub mod config;
pub mod crash;
pub mod drives;
pub mod helper;
pub mod memory;
pub mod notify;
pub mod picker;
pub mod procs;
pub mod space;
pub mod startup;
pub mod tools;
pub mod tray;
pub mod update;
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

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SpaceProgress {
    letter: char,
    files: u64,
    bytes: u64,
}

/// Walks a whole drive. Returns None when the scan was stopped.
#[tauri::command]
async fn space_scan(app: AppHandle, letter: char) -> Result<Option<space::Summary>, String> {
    blocking(move || {
        let summary = app.state::<space::Space>().scan(letter, |files, bytes| {
            let _ = app.emit("space-progress", SpaceProgress { letter, files, bytes });
        })?;
        if summary.is_some() {
            let _ = app.emit("space-changed", ());
        }
        Ok(summary)
    })
    .await?
}

#[tauri::command]
fn space_cancel(state: State<space::Space>) {
    state.cancel();
}

#[tauri::command]
async fn space_view(app: AppHandle, letter: char, path: Vec<String>) -> Result<Option<space::View>, String> {
    blocking(move || app.state::<space::Space>().view(letter, &path)).await
}

#[tauri::command]
async fn space_large_files(app: AppHandle, letter: char, min_bytes: u64) -> Result<Option<Vec<space::LargeFile>>, String> {
    blocking(move || app.state::<space::Space>().large_files(letter, min_bytes)).await
}

#[tauri::command]
fn space_summary(letter: char) -> Option<space::Summary> {
    space::summary(letter)
}

/// Opens Explorer with the item selected. Only paths the last scan saw are accepted.
#[tauri::command]
async fn space_reveal(app: AppHandle, letter: char, path: Vec<String>) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    blocking(move || {
        let full = app.state::<space::Space>().resolve(letter, &path).ok_or("That item is not in the last scan.")?;
        // Windows names cannot contain quotes, so quoting the path is enough.
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", full.display()))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .await?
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

/// Never prompts: see `battery::limit::known`.
#[tauri::command]
async fn charge_limit_known() -> Result<Option<battery::limit::Known>, String> {
    blocking(battery::limit::known).await
}

#[tauri::command]
async fn charge_limit_set(limit: fettle_proto::ChargeLimit) -> Result<fettle_proto::ChargeLimitInfo, String> {
    blocking(move || battery::limit::set(limit)).await?.map_err(|e| e.to_string())
}

#[tauri::command]
async fn backup_status(app: AppHandle) -> Result<backup::Status, String> {
    let cfg = app.state::<AppState>().config.lock().unwrap().backup.clone();
    let busy = app.state::<backup::Backup>().busy();
    blocking(move || backup::status(&cfg, busy)).await
}

#[tauri::command]
async fn backup_run(app: AppHandle) -> Result<backup::Report, String> {
    let cfg = app.state::<AppState>().config.lock().unwrap().backup.clone();
    let handle = app.clone();
    let report = blocking(move || {
        handle.state::<backup::Backup>().run(&cfg, |p| {
            let _ = handle.emit("backup-progress", p);
        })
    })
    .await??;
    backup::save_last(&report);
    Ok(report)
}

#[tauri::command]
fn backup_cancel(state: State<backup::Backup>) {
    state.cancel();
}

#[tauri::command]
async fn backup_open_passwords(browser: String) -> Result<(), String> {
    blocking(move || backup::browsers::open_passwords(&browser)).await?
}

/// Opens the backup folder of this PC, or the destination if nothing is there yet.
#[tauri::command]
fn backup_reveal(state: State<AppState>) -> Result<(), String> {
    let dest = state.config.lock().unwrap().backup.destination.clone().ok_or("No backup place chosen")?;
    let root = backup::root(&dest);
    let open = if root.is_dir() { root } else { dest };
    std::process::Command::new("explorer.exe").arg(open).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
async fn helper_status() -> Result<helper::Install, String> {
    blocking(helper::install_state).await
}

#[tauri::command]
async fn helper_install(install: bool) -> Result<helper::Install, String> {
    blocking(move || helper::set_installed(install).map(|_| helper::install_state())).await?
}

/// Starts one of Windows' own tools. The permission prompt is answered off the UI thread.
#[tauri::command]
async fn tool_run(tool: tools::Tool) -> Result<(), String> {
    blocking(move || tools::run(tool)).await?
}

#[tauri::command]
async fn big_programs() -> Result<Vec<backup::apps::App>, String> {
    blocking(|| backup::apps::biggest(8)).await
}

/// Windows' own list of installed apps, where they can be removed.
#[tauri::command]
fn open_uninstall() -> Result<(), String> {
    std::process::Command::new("explorer.exe").arg("ms-settings:appsfeatures").spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn update_info(app: AppHandle) -> update::Info {
    update::info(&app)
}

#[tauri::command]
async fn update_check(app: AppHandle) -> Result<update::Info, String> {
    update::check(app.clone()).await;
    Ok(update::info(&app))
}

#[tauri::command]
fn update_install(app: AppHandle) -> Result<(), String> {
    if update::info(&app).portable { update::open_releases() } else { update::install(&app) }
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

/// `fettle --tab space` opens the window on that tab. Unknown names fall back to Overview.
fn tab_arg(args: &[String]) -> Option<String> {
    args.iter().position(|a| a == "--tab").and_then(|i| args.get(i + 1)).cloned()
}

pub fn run() {
    crash::install();
    let cfg = config::load();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            let _ = window::open_main(app, tab_arg(&args).as_deref());
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--tray"])))
        .manage(AppState::new(cfg))
        .manage(cleaner::Cleaner::default())
        .manage(procs::Procs::default())
        .manage(space::Space::default())
        .manage(backup::Backup::default())
        .manage(update::Updates::default())
        .invoke_handler(tauri::generate_handler![
            battery_snapshot,
            battery_history,
            drives_report,
            drives_read_smart,
            drives_read_test,
            drives_read_test_cancel,
            space_scan,
            space_cancel,
            space_view,
            space_large_files,
            space_summary,
            space_reveal,
            system_info,
            charge_limit_get,
            charge_limit_known,
            charge_limit_set,
            get_config,
            set_config,
            alerts_paused,
            set_alerts_paused,
            open_main,
            update_info,
            update_check,
            update_install,
            helper_status,
            helper_install,
            tool_run,
            big_programs,
            open_uninstall,
            procs::commands::memory_report,
            procs::commands::process_end,
            procs::commands::memory_trim,
            procs::commands::process_reveal,
            procs::commands::security_check,
            procs::commands::startup_list,
            procs::commands::startup_set,
            procs::commands::startup_settings,
            backup_status,
            backup_run,
            backup_cancel,
            backup_open_passwords,
            backup_reveal,
            cleaner::commands::cleaner_scan,
            cleaner::commands::cleaner_cancel,
            cleaner::commands::cleaner_last,
            cleaner::commands::cleaner_clean,
            cleaner::commands::cleaner_undo,
            cleaner::commands::pick_folder,
            cleaner::commands::recycle_bins,
            cleaner::commands::recycle_bin_empty,
            quit,
        ])
        .setup(|app| {
            tray::create(app.handle())?;
            let _ = notify::register();
            battery::monitor::start(app.handle());
            drives::watch::start(app.handle());
            // Started by hand: show the window. Started by autostart: stay in the tray.
            if !std::env::args().any(|a| a == "--tray") {
                let args: Vec<String> = std::env::args().collect();
                window::open_main(app.handle(), tab_arg(&args).as_deref())?;
            }
            Ok(())
        })
        .on_window_event(|w, event| match event {
            WindowEvent::Focused(false) if w.label() == window::FLYOUT => {
                *w.state::<AppState>().flyout_closed_at.lock().unwrap() = Some(Instant::now());
                window::close_flyout(w.app_handle());
            }
            WindowEvent::Destroyed if w.label() == window::MAIN => {
                w.state::<space::Space>().forget();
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
