//! Writes panics and native crashes to %LOCALAPPDATA%\fettle\logs\crash.log. The release build
//! has no console, so without this a crash in the tray agent leaves no trace.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
use windows::Win32::System::SystemInformation::GetLocalTime;

const MAX_BYTES: u64 = 1024 * 1024;
const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

static FILE: OnceLock<PathBuf> = OnceLock::new();

pub fn install() {
    install_at(crate::cleaner::log::dir().join("crash.log"));
}

fn install_at(file: PathBuf) {
    if FILE.set(file).is_err() {
        return;
    }
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unnamed");
        let trace = std::backtrace::Backtrace::force_capture();
        record(&format!("panic in thread '{name}': {info}\n{trace}"));
        default(info);
    }));
    unsafe {
        SetUnhandledExceptionFilter(Some(on_exception));
    }
}

/// Access violations and other faults that Rust cannot catch, often from a DLL.
unsafe extern "system" fn on_exception(info: *const EXCEPTION_POINTERS) -> i32 {
    // Best effort: the process is already broken, so allocating here may fail too.
    if let Some(rec) = unsafe { info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) } {
        record(&format!(
            "native exception 0x{:08X} at {:p}",
            rec.ExceptionCode.0 as u32, rec.ExceptionAddress
        ));
    }
    // Let Windows Error Reporting handle it as usual.
    EXCEPTION_CONTINUE_SEARCH
}

fn record(text: &str) {
    if let Some(file) = FILE.get() {
        let _ = append(file, text);
    }
}

fn append(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Keep only the latest crashes once the file gets big.
    let big = std::fs::metadata(file).is_ok_and(|m| m.len() > MAX_BYTES);
    let mut f = std::fs::OpenOptions::new().create(true).write(true).append(!big).truncate(big).open(file)?;
    let t = unsafe { GetLocalTime() };
    writeln!(
        f,
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} fettle {} {text}\n",
        t.wYear,
        t.wMonth,
        t.wDay,
        t.wHour,
        t.wMinute,
        t.wSecond,
        env!("CARGO_PKG_VERSION")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::NTSTATUS;
    use windows::Win32::System::Diagnostics::Debug::EXCEPTION_RECORD;

    #[test]
    fn panics_and_faults_land_in_the_log() {
        let file = std::env::temp_dir().join(format!("fettle-crash-test-{}", std::process::id())).join("crash.log");
        install_at(file.clone());

        let _ = std::thread::Builder::new().name("doomed".into()).spawn(|| panic!("drive check blew up")).unwrap().join();

        let mut rec = EXCEPTION_RECORD { ExceptionCode: NTSTATUS(0xC0000005_u32 as i32), ..Default::default() };
        let info = EXCEPTION_POINTERS { ExceptionRecord: &mut rec, ContextRecord: std::ptr::null_mut() };
        assert_eq!(unsafe { on_exception(&info) }, EXCEPTION_CONTINUE_SEARCH);

        let log = std::fs::read_to_string(&file).unwrap();
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert!(log.contains("panic in thread 'doomed'"), "{log}");
        assert!(log.contains("drive check blew up"), "{log}");
        assert!(log.contains("native exception 0xC0000005"), "{log}");
    }

    #[test]
    fn a_big_log_starts_over() {
        let dir = std::env::temp_dir().join(format!("fettle-crash-big-{}", std::process::id()));
        let file = dir.join("crash.log");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        append(&file, "fresh").unwrap();
        let log = std::fs::read_to_string(&file).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(log.len() < 200 && log.contains("fresh"), "{} bytes", log.len());
    }
}
