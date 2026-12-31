//! Tauri commands for the memory tab.

use std::collections::HashMap;

use fettle_proto::{Command, Payload};
use tauri::{AppHandle, Manager};

use super::{security, Procs, Report};
use crate::startup;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn memory_report(app: AppHandle) -> Result<Report, String> {
    blocking(move || app.state::<Procs>().report()).await
}

#[tauri::command]
pub async fn process_end(app: AppHandle, name: String, pids: Vec<u32>) -> Result<Report, String> {
    blocking(move || {
        super::end(&name, &pids)?;
        // Give Windows a moment to drop them from the list.
        std::thread::sleep(std::time::Duration::from_millis(400));
        Ok(app.state::<Procs>().report())
    })
    .await?
}

#[tauri::command]
pub async fn memory_trim() -> Result<u64, String> {
    blocking(super::trim).await
}

/// Shows the program's file in Explorer.
#[tauri::command]
pub async fn process_reveal(app: AppHandle, pid: u32) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    blocking(move || {
        let path = app.state::<Procs>().path_of(pid).ok_or("fettle cannot see where that file is.")?;
        // Windows names cannot contain quotes, so quoting the path is enough.
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{path}\""))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .await?
}

/// Reads exclusions, tasks and process files through the helper, which asks for admin rights.
#[tauri::command]
pub async fn security_check(app: AppHandle) -> Result<security::Check, String> {
    blocking(move || {
        let facts = match crate::helper::request(Command::SecurityScan).map_err(|e| e.to_string())? {
            Payload::Security(f) => f,
            _ => return Err("The helper answered with something else.".into()),
        };
        let paths: HashMap<u32, String> = facts.processes.iter().cloned().collect();
        Ok(app.state::<Procs>().learn(&facts, paths))
    })
    .await?
}

#[tauri::command]
pub async fn startup_list() -> Result<Vec<startup::Entry>, String> {
    blocking(startup::list).await
}

#[tauri::command]
pub async fn startup_set(name: String, source: startup::Source, enabled: bool) -> Result<Vec<startup::Entry>, String> {
    blocking(move || startup::set_enabled(&name, source, enabled).map(|_| startup::list())).await?
}

#[tauri::command]
pub fn startup_settings() -> Result<(), String> {
    startup::open_settings()
}
