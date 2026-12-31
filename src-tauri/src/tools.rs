//! Windows' own cleanup and repair tools, started with administrator rights in a window of their
//! own so their progress and questions are visible. Only these fixed commands, nothing typed in.

use std::path::PathBuf;

use serde::Deserialize;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(tag = "name", rename_all = "camelCase")]
pub enum Tool {
    /// Disk Cleanup, which also handles old updates and earlier Windows installations.
    DiskCleanup,
    /// Drops replaced system files from the component store (WinSxS).
    ShrinkWindows,
    HibernateOff,
    HibernateOn,
    /// Online check of an NTFS drive, changes nothing.
    CheckDrive { letter: char },
    FixDrive { letter: char },
    /// Fix, and also look for unreadable sectors.
    SurfaceScan { letter: char },
    SystemFiles,
    RepairImage,
}

fn system32() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32")
}

/// The program to start and its arguments. Full paths, so nothing else on the path can answer.
fn command(tool: Tool) -> Result<(PathBuf, String), String> {
    let sys = system32();
    let exe = |name: &str| sys.join(name).display().to_string();
    let drive = |letter: char| {
        if letter.is_ascii_uppercase() {
            Ok(format!("{letter}:"))
        } else {
            Err("Not a drive letter".to_string())
        }
    };
    let line = match tool {
        Tool::DiskCleanup => return Ok((sys.join("cleanmgr.exe"), "/d C".into())),
        Tool::ShrinkWindows => format!("{} /Online /Cleanup-Image /StartComponentCleanup", exe("Dism.exe")),
        Tool::HibernateOff => format!("{} /hibernate off && echo Hibernation is off.", exe("powercfg.exe")),
        Tool::HibernateOn => format!("{} /hibernate on && echo Hibernation is on.", exe("powercfg.exe")),
        Tool::CheckDrive { letter } => format!("{} {} /scan", exe("chkdsk.exe"), drive(letter)?),
        Tool::FixDrive { letter } => format!("{} {} /f", exe("chkdsk.exe"), drive(letter)?),
        Tool::SurfaceScan { letter } => format!("{} {} /r", exe("chkdsk.exe"), drive(letter)?),
        Tool::SystemFiles => format!("{} /scannow", exe("sfc.exe")),
        Tool::RepairImage => format!("{} /Online /Cleanup-Image /RestoreHealth", exe("Dism.exe")),
    };
    // /k keeps the window open so the result can be read.
    Ok((sys.join("cmd.exe"), format!("/k title fettle && {line}")))
}

/// Shows the Windows permission prompt, then returns. The tool runs on its own from there.
pub fn run(tool: Tool) -> Result<(), String> {
    let (exe, args) = command(tool)?;
    let file = HSTRING::from(exe.as_os_str());
    let args = HSTRING::from(args);
    let dir = HSTRING::from(system32().as_os_str());
    let code = unsafe {
        ShellExecuteW(None, w!("runas"), PCWSTR(file.as_ptr()), PCWSTR(args.as_ptr()), PCWSTR(dir.as_ptr()), SW_SHOWNORMAL)
    };
    // Anything up to 32 is an error code; 5 is the declined prompt.
    match code.0 as usize {
        n if n > 32 => Ok(()),
        5 => Err("Administrator permission was declined, nothing was changed".into()),
        n => Err(format!("Windows could not start the tool (code {n}).")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_fixed_and_drive_letters_checked() {
        let (exe, args) = command(Tool::CheckDrive { letter: 'D' }).unwrap();
        assert!(exe.ends_with("cmd.exe"));
        assert!(args.ends_with(r"chkdsk.exe D: /scan"), "{args}");
        for letter in ['d', '&', '1', ' '] {
            assert!(command(Tool::FixDrive { letter }).is_err());
        }
        let parsed: Tool = serde_json::from_str(r#"{"name":"surfaceScan","letter":"E"}"#).unwrap();
        assert_eq!(parsed, Tool::SurfaceScan { letter: 'E' });
    }
}
