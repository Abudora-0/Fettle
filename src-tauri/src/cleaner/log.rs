//! Plain text action log: %LOCALAPPDATA%\fettle\logs\cleanup-YYYY-MM-DD.log, one line per action.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::battery::history::Date;

pub fn dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("fettle").join("logs")
}

pub struct Log {
    file: Option<std::fs::File>,
}

impl Log {
    pub fn open() -> Self {
        let dir = dir();
        let file = std::fs::create_dir_all(&dir).ok().and_then(|_| {
            std::fs::OpenOptions::new().create(true).append(true).open(dir.join(format!("cleanup-{}.log", Date::today()))).ok()
        });
        Self { file }
    }

    pub fn line(&mut self, action: &str, bytes: u64, path: &Path, note: Option<&str>) {
        let Some(f) = self.file.as_mut() else { return };
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let mut line = format!("{:02}:{:02}:{:02} {action:<9} {:>12} {}", t.wHour, t.wMinute, t.wSecond, bytes, path.display());
        if let Some(n) = note {
            line.push_str(" | ");
            line.push_str(n);
        }
        line.push('\n');
        let _ = f.write_all(line.as_bytes());
    }
}
