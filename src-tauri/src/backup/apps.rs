//! Installed programs from the uninstall keys, and a winget export that can reinstall most of them.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ,
    KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_SAM_FLAGS, RRF_RT_REG_DWORD, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
};

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const WINGET_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct App {
    pub name: String,
    pub version: String,
    pub publisher: String,
    /// YYYYMMDD as the installer wrote it, often empty.
    pub installed: String,
    /// "All users" or "This user".
    pub scope: &'static str,
    /// What the installer says it takes, often missing.
    pub bytes: Option<u64>,
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

impl Key {
    fn open(root: HKEY, path: &str, view: REG_SAM_FLAGS) -> Option<Key> {
        let mut h = HKEY::default();
        let err = unsafe { RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ | view, &mut h) };
        err.is_ok().then_some(Key(h))
    }

    fn subkeys(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut buf = [0u16; 256];
        for i in 0.. {
            let mut len = buf.len() as u32;
            let err = unsafe { RegEnumKeyExW(self.0, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) };
            if err.is_err() {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        out
    }

    fn string(&self, sub: &str, name: &str) -> Option<String> {
        let (sub, name) = (HSTRING::from(sub), HSTRING::from(name));
        let mut buf = vec![0u16; 1024];
        let mut bytes = (buf.len() * 2) as u32;
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
        let err = unsafe { RegGetValueW(self.0, &sub, &name, flags, None, Some(buf.as_mut_ptr().cast()), Some(&mut bytes)) };
        if err.is_err() {
            return None;
        }
        let len = (bytes as usize / 2).saturating_sub(1).min(buf.len());
        let s = String::from_utf16_lossy(&buf[..len]).trim().to_string();
        (!s.is_empty()).then_some(s)
    }

    fn dword(&self, sub: &str, name: &str) -> Option<u32> {
        let (sub, name) = (HSTRING::from(sub), HSTRING::from(name));
        let mut v = 0u32;
        let mut bytes = 4u32;
        let err =
            unsafe { RegGetValueW(self.0, &sub, &name, RRF_RT_REG_DWORD, None, Some((&mut v as *mut u32).cast()), Some(&mut bytes)) };
        err.is_ok().then_some(v)
    }
}

/// The default value of a key, machine wide first, then for this user.
pub fn registry_default(path: &str) -> Option<String> {
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].into_iter().find_map(|root| Key::open(root, path, REG_SAM_FLAGS(0))?.string("", ""))
}

/// What "Apps" in Windows Settings lists, minus system components and updates.
pub fn installed() -> Vec<App> {
    let sources = [
        (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY, "All users"),
        (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, "All users"),
        (HKEY_CURRENT_USER, REG_SAM_FLAGS(0), "This user"),
    ];
    let mut apps = Vec::new();
    for (root, view, scope) in sources {
        let Some(key) = Key::open(root, UNINSTALL, view) else { continue };
        for sub in key.subkeys() {
            let Some(name) = key.string(&sub, "DisplayName") else { continue };
            let hidden = key.dword(&sub, "SystemComponent") == Some(1)
                || key.string(&sub, "ParentKeyName").is_some()
                || key.string(&sub, "ReleaseType").is_some_and(|t| t.contains("Update") || t == "Hotfix");
            if hidden {
                continue;
            }
            apps.push(App {
                name,
                version: key.string(&sub, "DisplayVersion").unwrap_or_default(),
                publisher: key.string(&sub, "Publisher").unwrap_or_default(),
                installed: key.string(&sub, "InstallDate").unwrap_or_default(),
                scope,
                bytes: key.dword(&sub, "EstimatedSize").map(|kb| u64::from(kb) * 1024),
            });
        }
    }
    // 32 and 64 bit views can list the same program.
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.cmp(b)));
    apps.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    apps
}

/// The programs taking the most room, by their installers' own count.
pub fn biggest(count: usize) -> Vec<App> {
    let mut apps: Vec<App> = installed().into_iter().filter(|a| a.bytes.is_some_and(|b| b > 0)).collect();
    apps.sort_by_key(|a| std::cmp::Reverse(a.bytes));
    apps.truncate(count);
    apps
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn to_csv(apps: &[App]) -> String {
    let mut out = String::from("Name,Version,Publisher,Installed,Scope\r\n");
    for a in apps {
        let row = [&a.name, &a.version, &a.publisher, &a.installed, a.scope].map(csv_field);
        out.push_str(&row.join(","));
        out.push_str("\r\n");
    }
    out
}

pub fn winget_available() -> bool {
    std::env::var_os("LOCALAPPDATA").is_some_and(|l| Path::new(&l).join(r"Microsoft\WindowsApps\winget.exe").is_file())
}

/// `winget export`, which `winget import` can reinstall from. Never shows a window.
pub fn winget_export(file: &Path) -> Result<(), String> {
    let mut child = Command::new("winget")
        .args(["export", "--accept-source-agreements", "--disable-interactivity", "-o"])
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("winget did not start: {e}"))?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            // winget exits non zero when some apps have no package, the file is still written.
            return if file.is_file() { Ok(()) } else { Err(format!("winget export failed ({status})")) };
        }
        if start.elapsed() > WINGET_TIMEOUT {
            let _ = child.kill();
            return Err("winget took too long and was stopped".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_quotes_only_when_needed() {
        let apps = [App {
            name: "Tool, \"Pro\"".into(),
            version: "1.0".into(),
            publisher: "Acme".into(),
            installed: String::new(),
            scope: "This user",
            bytes: None,
        }];
        assert_eq!(to_csv(&apps), "Name,Version,Publisher,Installed,Scope\r\n\"Tool, \"\"Pro\"\"\",1.0,Acme,,This user\r\n");
    }

    #[test]
    fn reads_installed_apps_from_this_pc() {
        let apps = installed();
        assert!(!apps.is_empty(), "every Windows PC lists some programs");
        assert!(apps.iter().all(|a| !a.name.is_empty()));
        assert!(apps.windows(2).all(|w| w[0].name.to_lowercase() <= w[1].name.to_lowercase()));
    }
}
