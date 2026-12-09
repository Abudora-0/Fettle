//! `--install` and `--uninstall`, run elevated once from Settings.
//!
//! Install copies this exe under Program Files and registers a scheduled task that starts it with
//! the user's full rights. The app can then start the helper with `schtasks /Run`, which needs no
//! UAC prompt, so drive health works in the background.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use fettle_proto::{exit, installed_helper, task_name};
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Task definition: started on demand only, never by a trigger, one instance at a time.
pub fn task_xml(sid: &str, exe: &Path) -> String {
    let (sid, exe) = (escape(sid), escape(&exe.display().to_string()));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Starts the fettle helper for drive health and the charge limit without asking each time. Installed and removed from fettle's Settings.</Description>
  </RegistrationInfo>
  <Principals>
    <Principal id="Author">
      <UserId>{sid}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <ExecutionTimeLimit>PT2H</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>--serve --client-sid {sid}</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

fn schtasks(args: &[&str]) -> bool {
    Command::new("schtasks")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success())
}

fn copy_self(target: &Path) -> std::io::Result<()> {
    let me = std::env::current_exe()?;
    if std::fs::canonicalize(&me).ok() == std::fs::canonicalize(target).ok() {
        return Ok(());
    }
    std::fs::create_dir_all(target.parent().unwrap_or(Path::new(".")))?;
    // A running installed helper locks its file; the old copy can still be renamed away.
    if target.exists() && std::fs::remove_file(target).is_err() {
        let old = target.with_extension("old");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(target, &old)?;
        delete_on_reboot(&old);
    }
    std::fs::copy(&me, target).map(|_| ())
}

fn delete_on_reboot(path: &Path) {
    unsafe {
        let _ = MoveFileExW(&HSTRING::from(path.as_os_str()), None, MOVEFILE_DELAY_UNTIL_REBOOT);
    }
}

pub fn install(sid: &str) -> i32 {
    let Some(target) = installed_helper() else { return exit::COPY };
    if copy_self(&target).is_err() {
        return exit::COPY;
    }
    // schtasks wants the XML as a file. Program Files keeps it out of other programs' reach.
    let xml_path = target.with_file_name("helper-task.xml");
    let xml: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain(task_xml(sid, &target).encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    if std::fs::write(&xml_path, xml).is_err() {
        return exit::TASK;
    }
    let ok = schtasks(&["/Create", "/TN", &task_name(sid), "/XML", &xml_path.to_string_lossy(), "/F"]);
    let _ = std::fs::remove_file(&xml_path);
    if ok { exit::OK } else { exit::TASK }
}

pub fn uninstall(sid: &str) -> i32 {
    let name = task_name(sid);
    if schtasks(&["/Query", "/TN", &name]) && !schtasks(&["/Delete", "/TN", &name, "/F"]) {
        return exit::TASK;
    }
    if let Some(target) = installed_helper() {
        // Still in use by a running helper: Windows removes it at the next restart.
        if target.exists() && std::fs::remove_file(&target).is_err() {
            delete_on_reboot(&target);
        }
        if let Some(dir) = target.parent() {
            let _ = std::fs::remove_dir(dir);
        }
    }
    exit::OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_runs_the_installed_exe_for_one_user() {
        let xml = task_xml("S-1-5-21-1-2-3-1001", Path::new(r"C:\Program Files\fettle\fettle-helper.exe"));
        assert!(xml.contains("<UserId>S-1-5-21-1-2-3-1001</UserId>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains(r"<Command>C:\Program Files\fettle\fettle-helper.exe</Command>"));
        assert!(xml.contains("<Arguments>--serve --client-sid S-1-5-21-1-2-3-1001</Arguments>"));
        assert!(!xml.contains("<Triggers>"), "started on demand only");
    }

    /// The same task without elevation, under a throwaway name: Windows accepts the XML and
    /// `schtasks /Run` brings the helper's pipe up. Needs a built helper:
    /// FETTLE_HELPER_EXE=target\release\fettle-helper.exe cargo test -p fettle-helper real_task -- --ignored
    #[test]
    #[ignore = "creates, runs and deletes a scheduled task"]
    fn real_task_starts_the_helper() {
        use windows::Win32::System::Pipes::WaitNamedPipeW;
        let exe = std::fs::canonicalize(std::env::var("FETTLE_HELPER_EXE").expect("set FETTLE_HELPER_EXE")).unwrap();
        let out = Command::new("whoami").args(["/user", "/fo", "csv", "/nh"]).output().unwrap();
        let line = String::from_utf8_lossy(&out.stdout);
        let sid = line.trim().rsplit(',').next().unwrap().trim_matches('"').to_string();
        assert!(crate::server::is_valid_sid(&sid), "{sid}");

        let exe = exe.to_string_lossy().trim_start_matches(r"\\?\").to_string();
        let xml = task_xml(&sid, Path::new(&exe)).replace("HighestAvailable", "LeastPrivilege");
        let file = std::env::temp_dir().join(format!("fettle-task-{}.xml", std::process::id()));
        let bytes: Vec<u8> = [0xFF, 0xFE].into_iter().chain(xml.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        std::fs::write(&file, bytes).unwrap();

        let name = r"\fettle-test\helper";
        let created = schtasks(&["/Create", "/TN", name, "/XML", &file.to_string_lossy(), "/F"]);
        let _ = std::fs::remove_file(&file);
        let ran = created && schtasks(&["/Run", "/TN", name]);
        let pipe = HSTRING::from(fettle_proto::pipe_name(&sid));
        let up = ran && (0..50).any(|_| unsafe { WaitNamedPipeW(&pipe, 200) }.as_bool() || { std::thread::sleep(std::time::Duration::from_millis(200)); false });
        schtasks(&["/End", "/TN", name]);
        schtasks(&["/Delete", "/TN", name, "/F"]);
        assert!(created, "Windows refused the task XML");
        assert!(ran, "schtasks /Run failed");
        assert!(up, "the helper pipe did not appear");
    }

    #[test]
    fn paths_are_escaped() {
        let xml = task_xml("S-1-5-21-1", Path::new(r"C:\A & B\fettle-helper.exe"));
        assert!(xml.contains(r"C:\A &amp; B\fettle-helper.exe"));
    }
}
