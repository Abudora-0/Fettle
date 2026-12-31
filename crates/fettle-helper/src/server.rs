//! Named pipe server. One client at a time, JSON lines, whitelist of commands only.
//! The pipe's DACL allows only the user SID fettle passed in, and it rejects remote clients.

use std::io::{BufRead, BufReader, Read, Write};
use std::mem::ManuallyDrop;
use std::os::windows::io::FromRawHandle;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fettle_proto::{Command, HelperError, Payload, Request, Response, IDLE_EXIT_SECS, MAX_LINE, PROTOCOL_VERSION};
use windows::core::{Error, HSTRING, PCWSTR};
use windows::Win32::Foundation::{LocalFree, ERROR_PIPE_CONNECTED, HLOCAL, INVALID_HANDLE_VALUE};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{FlushFileBuffers, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT,
};

use crate::{dell, disk, security};

/// A SID string is "S-" followed by digits and dashes. Checked before it goes into SDDL.
pub fn is_valid_sid(sid: &str) -> bool {
    sid.len() < 200
        && sid.starts_with("S-1-")
        && sid[2..].chars().all(|c| c.is_ascii_digit() || c == '-')
        && !sid.contains("--")
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn serve(client_sid: &str) -> Result<(), String> {
    if !is_valid_sid(client_sid) {
        return Err("invalid --client-sid".into());
    }

    let last_activity = Arc::new(AtomicU64::new(now_secs()));
    let busy = Arc::new(AtomicBool::new(false));
    spawn_idle_watchdog(last_activity.clone(), busy.clone());

    // Only this user may read and write. Medium integrity label so the non elevated app can connect.
    let sddl = HSTRING::from(format!("D:P(A;;GRGW;;;{client_sid})S:(ML;;NW;;;ME)"));
    let mut psd = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(PCWSTR(sddl.as_ptr()), SDDL_REVISION_1, &mut psd, None)
            .map_err(|e| format!("security descriptor: {e}"))?;
    }
    let sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: psd.0,
        bInheritHandle: false.into(),
    };

    let name = HSTRING::from(fettle_proto::pipe_name(client_sid));
    let pipe = unsafe {
        CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            64 * 1024,
            64 * 1024,
            0,
            Some(&sa),
        )
    };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(psd.0)));
    }
    if pipe == INVALID_HANDLE_VALUE {
        // FIRST_PIPE_INSTANCE fails if someone else already owns this name.
        return Err(format!("create pipe: {}", Error::from_thread()));
    }

    loop {
        let connected = unsafe { ConnectNamedPipe(pipe, None) };
        if let Err(e) = connected {
            if e.code() != ERROR_PIPE_CONNECTED.to_hresult() {
                return Err(format!("connect: {e}"));
            }
        }
        busy.store(true, Ordering::SeqCst);
        last_activity.store(now_secs(), Ordering::SeqCst);

        // Borrow the handle as a File without taking ownership of it.
        let file = ManuallyDrop::new(unsafe { std::fs::File::from_raw_handle(pipe.0 as _) });
        let _ = handle_client(&file, &last_activity);

        unsafe {
            let _ = FlushFileBuffers(pipe);
            let _ = DisconnectNamedPipe(pipe);
        }
        busy.store(false, Ordering::SeqCst);
        last_activity.store(now_secs(), Ordering::SeqCst);
    }
}

fn spawn_idle_watchdog(last: Arc<AtomicU64>, busy: Arc<AtomicBool>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        let idle = now_secs().saturating_sub(last.load(Ordering::SeqCst));
        if !busy.load(Ordering::SeqCst) && idle >= IDLE_EXIT_SECS {
            std::process::exit(0);
        }
    });
}

fn handle_client(file: &std::fs::File, last: &AtomicU64) -> std::io::Result<()> {
    let mut reader = BufReader::new(file);
    let mut writer = file;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.by_ref().take(MAX_LINE as u64 + 1).read_line(&mut line)?;
        if n == 0 {
            return Ok(());
        }
        last.store(now_secs(), Ordering::SeqCst);
        let response = if n > MAX_LINE {
            Response { version: PROTOCOL_VERSION, id: 0, result: Err(HelperError::BadRequest { message: "line too long".into() }) }
        } else {
            respond(line.trim_end())
        };
        let mut out = serde_json::to_string(&response).unwrap_or_default();
        out.push('\n');
        writer.write_all(out.as_bytes())?;
        writer.flush()?;
        if n > MAX_LINE {
            return Ok(());
        }
    }
}

/// Parses one request line and runs it. Pure apart from the command itself, so it is testable.
pub fn respond(line: &str) -> Response {
    let req: Request = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(e) => {
            return Response {
                version: PROTOCOL_VERSION,
                id: 0,
                result: Err(HelperError::BadRequest { message: e.to_string() }),
            }
        }
    };
    if req.version != PROTOCOL_VERSION {
        return Response {
            version: PROTOCOL_VERSION,
            id: req.id,
            result: Err(HelperError::VersionMismatch { expected: PROTOCOL_VERSION }),
        };
    }
    let result = match req.command {
        Command::Ping => Ok(Payload::Pong),
        Command::ChargeLimitGet => dell::read().map(Payload::ChargeLimit),
        Command::ChargeLimitSet { limit } => dell::write(limit).map(Payload::ChargeLimit),
        Command::SmartRead { disk_number } => disk::smart(disk_number).map(Payload::Smart),
        Command::ReadSample { disk_number, offset, len } => disk::sample(disk_number, offset, len).map(Payload::Sample),
        Command::SecurityScan => Ok(Payload::Security(security::scan())),
        Command::MftScan { .. } => Err(HelperError::NotSupported { reason: "MFT scan arrives in M5".into() }),
    };
    Response { version: PROTOCOL_VERSION, id: req.id, result }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sid_check_blocks_sddl_injection() {
        assert!(is_valid_sid("S-1-5-21-3623811015-3361044348-30300820-1013"));
        assert!(!is_valid_sid("S-1-5-21)(A;;GA;;;WD"));
        assert!(!is_valid_sid("WD"));
        assert!(!is_valid_sid("S-1-5--1"));
        assert!(!is_valid_sid(""));
    }

    #[test]
    fn ping_answers() {
        let r = respond(r#"{"version":1,"id":9,"command":{"type":"Ping"}}"#);
        assert_eq!(r.id, 9);
        assert_eq!(r.result, Ok(Payload::Pong));
    }

    #[test]
    fn garbage_is_a_bad_request() {
        assert!(matches!(respond("rm -rf /").result, Err(HelperError::BadRequest { .. })));
    }

    #[test]
    fn wrong_version_is_rejected() {
        let r = respond(r#"{"version":99,"id":1,"command":{"type":"Ping"}}"#);
        assert_eq!(r.result, Err(HelperError::VersionMismatch { expected: PROTOCOL_VERSION }));
    }
}
