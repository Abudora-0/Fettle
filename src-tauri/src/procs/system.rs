//! One call that lists every process with its memory and CPU time, admin ones included.

use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS};

const SYSTEM_PROCESS_INFORMATION: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(5);
const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;

/// The head of SYSTEM_PROCESS_INFORMATION, unchanged since Windows Vista.
#[repr(C)]
struct Entry {
    next: u32,
    threads: u32,
    private_working_set: i64,
    hard_faults: u32,
    threads_high: u32,
    cycle_time: u64,
    create_time: i64,
    user_time: i64,
    kernel_time: i64,
    name_len: u16,
    name_max: u16,
    name: *const u16,
    base_priority: i32,
    pid: usize,
    parent: usize,
}

#[derive(Debug, Clone)]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub private_bytes: u64,
    /// 100 ns steps of user and kernel time.
    pub cpu_time: i64,
    pub created: i64,
}

pub fn snapshot() -> Vec<Process> {
    // u64 storage keeps the entries aligned.
    let mut buf = vec![0u64; 64 * 1024];
    loop {
        let mut needed = 0u32;
        let size = (buf.len() * 8) as u32;
        let status = unsafe {
            NtQuerySystemInformation(SYSTEM_PROCESS_INFORMATION, buf.as_mut_ptr().cast(), size, &mut needed)
        };
        if status.0 == STATUS_INFO_LENGTH_MISMATCH {
            buf.resize((needed as usize / 8).max(buf.len()) + 8 * 1024, 0);
            continue;
        }
        if status.is_err() {
            return Vec::new();
        }
        break;
    }

    let base = buf.as_ptr() as *const u8;
    let mut out = Vec::new();
    let mut offset = 0usize;
    loop {
        // The kernel wrote a chain of entries into the buffer, each pointing at the next.
        let e = unsafe { &*(base.add(offset) as *const Entry) };
        let name = if e.name.is_null() {
            "System Idle Process".to_string()
        } else {
            String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(e.name, e.name_len as usize / 2) })
        };
        out.push(Process {
            pid: e.pid as u32,
            name,
            private_bytes: e.private_working_set.max(0) as u64,
            cpu_time: e.user_time + e.kernel_time,
            created: e.create_time,
        });
        if e.next == 0 {
            return out;
        }
        offset += e.next as usize;
    }
}
