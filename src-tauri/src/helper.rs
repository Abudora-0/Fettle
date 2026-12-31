//! Client for fettle-helper. The helper is started when a request needs it and exits on its own
//! after a minute without requests. Installed from Settings, it starts through a scheduled task
//! without a prompt; otherwise each start shows a UAC prompt.

use std::ffi::c_void;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use fettle_proto::{Command, HelperError, Payload, Request, Response, MAX_LINE};
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    LocalFree, ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY, GENERIC_READ, GENERIC_WRITE, HANDLE, HLOCAL,
    WAIT_OBJECT_0,
};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_NONE, OPEN_EXISTING, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Pipes::{GetNamedPipeServerProcessId, WaitNamedPipeW};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcess, INFINITE, OpenProcessToken, QueryFullProcessImageNameW, WaitForSingleObject,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

/// Covers the time the user takes to answer the UAC prompt.
const START_TIMEOUT: Duration = Duration::from_secs(90);
/// The task starts the helper in about a second; give up on it well before that timeout.
const TASK_TIMEOUT: Duration = Duration::from_secs(15);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Room for the security scan, the biggest answer: hundreds of tasks and processes.
const MAX_RESPONSE: u64 = 64 * MAX_LINE as u64;

static LOCK: Mutex<()> = Mutex::new(());
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn failed(e: impl std::fmt::Display) -> HelperError {
    HelperError::Failed { message: e.to_string() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    /// Through the installed task, or with a UAC prompt.
    Any,
    /// Through the installed task only, never a prompt.
    Quiet,
}

/// Sends one command and waits for its answer. Blocking: call it off the UI thread.
pub fn request(command: Command) -> Result<Payload, HelperError> {
    send(command, Start::Any)?.ok_or_else(|| failed("the helper did not start"))
}

/// Like `request`, but never shows a UAC prompt: it starts the helper only when it is installed.
/// None when the helper is not running and cannot start quietly.
pub fn request_quiet(command: Command) -> Option<Result<Payload, HelperError>> {
    send(command, Start::Quiet).transpose()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Install {
    NotInstalled,
    Installed,
    /// Installed from an older fettle. Works for SMART, but should be updated.
    Outdated,
}

fn schtasks(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("schtasks")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success())
}

pub fn install_state() -> Install {
    let Ok(sid) = user_sid() else { return Install::NotInstalled };
    let Some(installed) = fettle_proto::installed_helper().filter(|p| p.is_file()) else { return Install::NotInstalled };
    if !schtasks(&["/Query", "/TN", &fettle_proto::task_name(sid)]) {
        return Install::NotInstalled;
    }
    match (std::fs::read(&installed), helper_path().and_then(std::fs::read)) {
        (Ok(a), Ok(b)) if a != b => Install::Outdated,
        _ => Install::Installed,
    }
}

/// Runs `fettle-helper --install` or `--uninstall` elevated: one UAC prompt, then waits.
pub fn set_installed(install: bool) -> Result<(), String> {
    let _one_at_a_time = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let sid = user_sid().map_err(|e| e.to_string())?;
    let flag = if install { "--install" } else { "--uninstall" };
    let process = run_elevated(&format!("{flag} --client-sid {sid}")).map_err(|e| e.to_string())?;
    let mut code = 1u32;
    unsafe {
        WaitForSingleObject(HANDLE(process.as_raw_handle()), INFINITE);
        GetExitCodeProcess(HANDLE(process.as_raw_handle()), &mut code).map_err(|e| e.to_string())?;
    }
    match code as i32 {
        fettle_proto::exit::OK => Ok(()),
        fettle_proto::exit::COPY => Err("Could not copy the helper into Program Files.".into()),
        fettle_proto::exit::TASK => Err("Windows did not accept the start task.".into()),
        other => Err(format!("The helper stopped with code {other}.")),
    }
}

fn send(command: Command, start: Start) -> Result<Option<Payload>, HelperError> {
    let _one_at_a_time = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let sid = user_sid()?;
    let Some(pipe) = connect(sid, start)? else { return Ok(None) };
    verify_server(&pipe)?;

    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let mut line = serde_json::to_string(&Request::new(id, command)).map_err(failed)?;
    line.push('\n');
    (&pipe).write_all(line.as_bytes()).map_err(failed)?;

    let mut reply = String::new();
    BufReader::new((&pipe).take(MAX_RESPONSE)).read_line(&mut reply).map_err(failed)?;
    let response: Response = serde_json::from_str(&reply).map_err(|e| failed(format!("bad reply from helper: {e}")))?;
    if response.id != id {
        return Err(failed("the helper answered a different request"));
    }
    response.result.map(Some)
}

fn user_sid() -> Result<&'static str, HelperError> {
    static SID: OnceLock<String> = OnceLock::new();
    if let Some(s) = SID.get() {
        return Ok(s);
    }
    let sid = current_user_sid().map_err(|e| failed(format!("cannot read the user SID: {e}")))?;
    Ok(SID.get_or_init(|| sid))
}

pub fn current_user_sid() -> windows::core::Result<String> {
    unsafe {
        let mut raw = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw)?;
        let token = OwnedHandle::from_raw_handle(raw.0);

        let mut len = 0u32;
        let _ = GetTokenInformation(raw, TokenUser, None, 0, &mut len);
        // u64 storage keeps TOKEN_USER aligned.
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        GetTokenInformation(raw, TokenUser, Some(buf.as_mut_ptr() as *mut c_void), len, &mut len)?;
        drop(token);

        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text)?;
        let sid = text.to_string().unwrap_or_default();
        let _ = LocalFree(Some(HLOCAL(text.0 as _)));
        Ok(sid)
    }
}

pub fn helper_path() -> std::io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("fettle-helper.exe"))
}

enum Open {
    Missing,
    Busy,
    Failed(windows::core::Error),
}

fn open_pipe(name: &HSTRING) -> Result<File, Open> {
    let handle = unsafe {
        CreateFileW(
            name,
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            // The server may identify us but never impersonate us.
            SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
            None,
        )
    };
    match handle {
        Ok(h) => Ok(unsafe { File::from_raw_handle(h.0) }),
        Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Err(Open::Missing),
        Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() => Err(Open::Busy),
        Err(e) => Err(Open::Failed(e)),
    }
}

enum Started {
    Not,
    Task(Instant),
    Prompt(OwnedHandle),
}

fn connect(sid: &str, start: Start) -> Result<Option<File>, HelperError> {
    let name = HSTRING::from(fettle_proto::pipe_name(sid));
    let deadline = Instant::now() + START_TIMEOUT;
    let mut started = Started::Not;
    loop {
        match open_pipe(&name) {
            Ok(file) => return Ok(Some(file)),
            Err(Open::Failed(e)) => return Err(failed(format!("cannot open the helper pipe: {e}"))),
            Err(Open::Busy) => unsafe {
                let _ = WaitNamedPipeW(&name, 2000);
            },
            Err(Open::Missing) => match &started {
                Started::Not => {
                    if install_state() != Install::NotInstalled && schtasks(&["/Run", "/TN", &fettle_proto::task_name(sid)]) {
                        started = Started::Task(Instant::now());
                    } else if start == Start::Quiet {
                        return Ok(None);
                    } else {
                        started = Started::Prompt(launch(sid)?);
                    }
                }
                // The task did not bring the helper up (a standard account, say): ask instead.
                Started::Task(at) if at.elapsed() > TASK_TIMEOUT => {
                    if start == Start::Quiet {
                        return Ok(None);
                    }
                    started = Started::Prompt(launch(sid)?);
                }
                Started::Prompt(process) if has_exited(process) => {
                    return Err(failed("the helper stopped before it was ready"));
                }
                _ => std::thread::sleep(Duration::from_millis(100)),
            },
        }
        if Instant::now() > deadline {
            return Err(failed("timed out waiting for the helper"));
        }
    }
}

fn has_exited(process: &OwnedHandle) -> bool {
    unsafe { WaitForSingleObject(HANDLE(process.as_raw_handle()), 0) == WAIT_OBJECT_0 }
}

/// Starts the helper elevated. Blocks until the UAC prompt is answered.
fn launch(sid: &str) -> Result<OwnedHandle, HelperError> {
    run_elevated(&format!("--serve --client-sid {sid}"))
}

fn run_elevated(args: &str) -> Result<OwnedHandle, HelperError> {
    let exe = helper_path().map_err(failed)?;
    if !exe.is_file() {
        return Err(HelperError::NotSupported { reason: "fettle-helper.exe is missing next to fettle.exe".into() });
    }
    let file = HSTRING::from(exe.as_os_str());
    let params = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    match unsafe { ShellExecuteExW(&mut info) } {
        Ok(()) if !info.hProcess.is_invalid() => Ok(unsafe { OwnedHandle::from_raw_handle(info.hProcess.0) }),
        Ok(()) => Err(failed("the helper did not start")),
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => {
            Err(failed("Administrator permission was declined, nothing was changed"))
        }
        Err(e) => Err(failed(format!("cannot start the helper: {e}"))),
    }
}

/// Another program could create the pipe name first. Only talk to our own helper binary.
fn verify_server(pipe: &File) -> Result<(), HelperError> {
    let mut pid = 0u32;
    unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut pid) }.map_err(failed)?;
    let image = process_image(pid).map_err(failed)?;
    let bundled = helper_path().map_err(failed)?;
    let installed = fettle_proto::installed_helper();
    if same_file(&image, &bundled) || installed.is_some_and(|p| same_file(&image, &p)) {
        Ok(())
    } else {
        Err(failed(format!("an unexpected program owns the helper pipe: {}", image.display())))
    }
}

fn process_image(pid: u32) -> windows::core::Result<PathBuf> {
    unsafe {
        let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?;
        let _process = OwnedHandle::from_raw_handle(raw.0);
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        QueryFullProcessImageNameW(raw, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)?;
        Ok(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a.as_os_str().eq_ignore_ascii_case(b.as_os_str()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_user_sid() {
        let sid = current_user_sid().unwrap();
        assert!(sid.starts_with("S-1-"), "{sid}");
        assert!(sid[2..].chars().all(|c| c.is_ascii_digit() || c == '-'));
    }

    #[test]
    fn helper_sits_next_to_the_app() {
        assert_eq!(helper_path().unwrap().file_name().unwrap(), "fettle-helper.exe");
    }
}
