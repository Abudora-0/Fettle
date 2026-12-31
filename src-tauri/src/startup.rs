//! Programs that start when you sign in: the Run registry keys and the Startup folders. Turning one
//! off uses the same switch as Task Manager, so it can be turned back on there or here.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegEnumValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_BINARY, REG_OPTION_NON_VOLATILE,
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    UserRun,
    MachineRun,
    MachineRun32,
    UserFolder,
    CommonFolder,
}

impl Source {
    /// Changing the all users entries needs admin rights, those stay with Windows Settings.
    fn mine(self) -> bool {
        matches!(self, Source::UserRun | Source::UserFolder)
    }

    fn hive(self) -> HKEY {
        if self.mine() {
            HKEY_CURRENT_USER
        } else {
            HKEY_LOCAL_MACHINE
        }
    }

    fn approved_key(self) -> String {
        let leaf = match self {
            Source::UserRun | Source::MachineRun => "Run",
            Source::MachineRun32 => "Run32",
            Source::UserFolder | Source::CommonFolder => "StartupFolder",
        };
        format!(r"{APPROVED}\{leaf}")
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub command: String,
    pub source: Source,
    pub enabled: bool,
    pub can_change: bool,
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn open(hive: HKEY, path: &str) -> Option<Key> {
    let mut key = HKEY::default();
    let ok = unsafe { RegOpenKeyExW(hive, &HSTRING::from(path), None, KEY_READ, &mut key) };
    (ok == ERROR_SUCCESS).then_some(Key(key))
}

/// Every value of a key as (name, raw bytes).
fn values(hive: HKEY, path: &str) -> Vec<(String, Vec<u8>)> {
    let Some(key) = open(hive, path) else { return Vec::new() };
    let mut out = Vec::new();
    for index in 0.. {
        let mut name = [0u16; 512];
        let mut name_len = name.len() as u32;
        let mut data = vec![0u8; 8192];
        let mut data_len = data.len() as u32;
        let status = unsafe {
            RegEnumValueW(
                key.0,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &mut name_len,
                None,
                None,
                Some(data.as_mut_ptr()),
                Some(&mut data_len),
            )
        };
        if status != ERROR_SUCCESS {
            break;
        }
        data.truncate(data_len as usize);
        out.push((String::from_utf16_lossy(&name[..name_len as usize]), data));
    }
    out
}

fn text(data: &[u8]) -> String {
    let wide: Vec<u16> = data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&wide)
}

/// Task Manager writes 02 or 06 for on and 03 for off. No value means on.
fn is_enabled(data: Option<&Vec<u8>>) -> bool {
    data.and_then(|d| d.first()).is_none_or(|b| b & 1 == 0)
}

fn folder(source: Source) -> Option<PathBuf> {
    let base = std::env::var_os(if source == Source::UserFolder { "APPDATA" } else { "ProgramData" })?;
    Some(PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
}

pub fn list() -> Vec<Entry> {
    let mut out = Vec::new();
    for source in [Source::UserRun, Source::MachineRun, Source::MachineRun32, Source::UserFolder, Source::CommonFolder] {
        let approved: HashMap<String, Vec<u8>> = values(source.hive(), &source.approved_key())
            .into_iter()
            .map(|(n, d)| (n.to_lowercase(), d))
            .collect();
        let found: Vec<(String, String)> = match source {
            Source::UserRun => values(HKEY_CURRENT_USER, RUN).into_iter().map(|(n, d)| (n, text(&d))).collect(),
            Source::MachineRun => values(HKEY_LOCAL_MACHINE, RUN).into_iter().map(|(n, d)| (n, text(&d))).collect(),
            Source::MachineRun32 => values(HKEY_LOCAL_MACHINE, RUN32).into_iter().map(|(n, d)| (n, text(&d))).collect(),
            Source::UserFolder | Source::CommonFolder => folder(source)
                .and_then(|d| std::fs::read_dir(d).ok())
                .into_iter()
                .flat_map(|rd| rd.flatten())
                .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path().display().to_string()))
                .filter(|(n, _)| !n.eq_ignore_ascii_case("desktop.ini"))
                .collect(),
        };
        out.extend(found.into_iter().map(|(name, command)| Entry {
            enabled: is_enabled(approved.get(&name.to_lowercase())),
            can_change: source.mine(),
            name,
            command,
            source,
        }));
    }
    out.sort_by_key(|e| (!e.enabled, e.name.to_lowercase()));
    out
}

pub fn set_enabled(name: &str, source: Source, enabled: bool) -> Result<(), String> {
    if !source.mine() {
        return Err("This one is set for all users. Change it in Windows Settings.".into());
    }
    if !list().iter().any(|e| e.source == source && e.name == name) {
        return Err("That startup entry is gone.".into());
    }
    let mut data = [0u8; 12];
    data[0] = if enabled { 2 } else { 3 };
    let mut key = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(source.approved_key()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("Windows did not open the setting (code {}).", status.0));
    }
    let key = Key(key);
    let status = unsafe { RegSetValueExW(key.0, &HSTRING::from(name), None, REG_BINARY, Some(&data)) };
    if status != ERROR_SUCCESS {
        return Err(format!("Windows did not save the setting (code {}).", status.0));
    }
    Ok(())
}

/// Windows' own list, which can also change the entries for all users.
pub fn open_settings() -> Result<(), String> {
    std::process::Command::new("explorer.exe").arg("ms-settings:startupapps").spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_switch_like_task_manager() {
        assert!(is_enabled(None));
        assert!(is_enabled(Some(&vec![2, 0, 0, 0])));
        assert!(is_enabled(Some(&vec![6, 0, 0, 0])));
        assert!(!is_enabled(Some(&vec![3, 0, 0, 0])));
    }

    #[test]
    fn lists_without_failing_and_refuses_unknown_entries() {
        for e in list() {
            assert!(!e.name.is_empty());
        }
        assert!(set_enabled("fettle-no-such-entry", Source::UserRun, false).is_err());
        assert!(set_enabled("anything", Source::MachineRun, false).is_err());
    }
}
