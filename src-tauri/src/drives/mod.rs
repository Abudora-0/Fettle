//! Drives: volumes, the physical disks behind them, and a health verdict for each disk.

pub mod ata;
pub mod nvme;
pub mod readtest;
pub mod status;
pub mod storage_wmi;
pub mod watch;

use std::collections::BTreeMap;
use std::mem::size_of;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use fettle_proto::{from_hex, Command, Payload, SmartRaw};
use serde::Serialize;
use windows::core::PCWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Ioctl::{IOCTL_STORAGE_GET_DEVICE_NUMBER, STORAGE_DEVICE_NUMBER};
use windows::Win32::System::IO::DeviceIoControl;

pub use storage_wmi::PhysicalDisk;
use status::{Facts, Verdict};

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    pub letter: char,
    pub label: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub removable: bool,
    pub disk_number: Option<u32>,
    /// Almost full, see `is_low`.
    pub low: bool,
}

/// Below this many free bytes a drive counts as almost full: a tenth of it, at most 10 GB.
pub fn low_mark(total: u64) -> u64 {
    (total / 10).min(10 << 30)
}

pub fn is_low(total: u64, free: u64) -> bool {
    free < low_mark(total)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrivesReport {
    pub volumes: Vec<Volume>,
    pub disks: Vec<Disk>,
    pub disks_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    #[serde(flatten)]
    pub info: PhysicalDisk,
    pub health: Health,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    #[serde(flatten)]
    pub verdict: Verdict,
    pub temperature_c: Option<u8>,
    pub power_on_hours: Option<u64>,
    pub reallocated: Option<u64>,
    pub pending: Option<u64>,
    pub wear_pct: Option<u8>,
    pub smart: Option<SmartTable>,
    /// Why the last SMART read gave nothing, in words for the screen.
    pub smart_error: Option<String>,
    pub read_test: Option<readtest::Outcome>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartTable {
    pub rows: Vec<SmartRow>,
    /// Unix seconds.
    pub checked_at: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartRow {
    pub id: String,
    pub name: String,
    pub value: Option<u8>,
    pub worst: Option<u8>,
    pub limit: Option<u8>,
    pub raw: String,
    pub flagged: bool,
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// "18,420"
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

struct Cached {
    /// Disk numbers can move when USB drives come and go, so the name must match too.
    name: String,
    at: u64,
    result: Result<SmartRaw, String>,
}

/// Last SMART read per disk number. Only the helper can fill it.
static SMART: Mutex<BTreeMap<u32, Cached>> = Mutex::new(BTreeMap::new());

pub fn report() -> DrivesReport {
    let (disks, disks_error) = match storage_wmi::physical_disks() {
        Ok(d) => (d, None),
        Err(e) => (Vec::new(), Some(e.to_string())),
    };
    let disks = disks.into_iter().map(|info| Disk { health: health(&info), info }).collect();
    DrivesReport { volumes: volumes(), disks, disks_error }
}

/// Reads SMART for every disk through the helper. With `launch` the helper is started, with a UAC
/// prompt unless it is installed; without it only a running or installed helper is used, so
/// background checks never prompt.
pub fn read_smart(launch: bool) -> Result<(), String> {
    let disks = storage_wmi::physical_disks().map_err(|e| e.to_string())?;
    if launch {
        // Starts the helper. A declined UAC prompt ends here with nothing cached.
        crate::helper::request(Command::Ping).map_err(|e| e.to_string())?;
    }
    for d in disks {
        let command = Command::SmartRead { disk_number: d.disk_number };
        let result = if launch {
            crate::helper::request(command)
        } else {
            match crate::helper::request_quiet(command) {
                Some(r) => r,
                None => return Ok(()),
            }
        };
        let result = match result {
            Ok(Payload::Smart(raw)) => Ok(raw),
            Ok(_) => Err("the helper answered with something else".into()),
            Err(e) => Err(e.to_string()),
        };
        SMART.lock().unwrap().insert(d.disk_number, Cached { name: d.name.clone(), at: now_secs(), result });
    }
    Ok(())
}

fn health(d: &PhysicalDisk) -> Health {
    let cached = SMART.lock().unwrap().get(&d.disk_number).filter(|c| c.name == d.name).map(|c| (c.at, c.result.clone()));
    let rel = d.reliability.clone().unwrap_or_default();
    let read_test = readtest::last(d.disk_number);

    let mut facts = Facts {
        os_health: d.os_health,
        usb: d.bus == "USB",
        has_counters: rel.temperature_c.is_some() || rel.power_on_hours.is_some(),
        unreadable: read_test.as_ref().map(|t| (t.unreadable, t.samples)),
        ..Default::default()
    };
    let mut h = Health {
        verdict: status::judge(&facts),
        temperature_c: rel.temperature_c,
        power_on_hours: rel.power_on_hours.map(u64::from),
        reallocated: None,
        pending: None,
        wear_pct: rel.wear_pct,
        smart: None,
        smart_error: None,
        read_test,
    };

    match cached {
        Some((at, Ok(SmartRaw::Ata { passed, data, thresholds }))) => {
            let data = from_hex(&data).unwrap_or_default();
            let limits = thresholds.as_deref().and_then(from_hex);
            let attrs = ata::parse(&data, limits.as_deref());
            let f = ata::facts(&attrs, passed);
            h.temperature_c = f.temperature_c.or(h.temperature_c);
            h.power_on_hours = f.power_on_hours.or(h.power_on_hours);
            h.reallocated = f.reallocated;
            h.pending = f.pending;
            h.wear_pct = f.wear_pct.or(h.wear_pct);
            facts.smart_failed = f.failed;
            facts.has_smart = !attrs.is_empty();
            h.smart = Some(SmartTable { rows: ata::rows(&attrs), checked_at: at });
        }
        Some((at, Ok(SmartRaw::Nvme { log }))) => {
            if let Some(n) = from_hex(&log).as_deref().and_then(nvme::parse) {
                h.temperature_c = n.temperature_c.or(h.temperature_c);
                h.power_on_hours = Some(n.power_on_hours);
                h.wear_pct = Some(n.percentage_used);
                facts.critical_warning = nvme::warning_text(n.critical_warning);
                facts.has_smart = true;
                h.smart = Some(SmartTable { rows: nvme::rows(&n), checked_at: at });
            }
        }
        Some((_, Err(e))) => h.smart_error = Some(e),
        None => {}
    }

    facts.temperature_c = h.temperature_c;
    facts.wear_pct = h.wear_pct;
    facts.reallocated = h.reallocated;
    facts.pending = h.pending;
    h.verdict = status::judge(&facts);
    h
}

pub fn volumes() -> Vec<Volume> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| volume((b'A' + i) as char))
        .collect()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn volume(letter: char) -> Option<Volume> {
    let root = wide(&format!("{letter}:\\"));
    let kind = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
    if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
        return None;
    }

    let (mut free, mut total) = (0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), Some(&mut free), Some(&mut total), None) }.ok()?;

    let mut label = [0u16; 261];
    let mut fs = [0u16; 261];
    let _ = unsafe {
        GetVolumeInformationW(PCWSTR(root.as_ptr()), Some(&mut label), None, None, None, Some(&mut fs))
    };

    Some(Volume {
        letter,
        label: from_wide(&label),
        file_system: from_wide(&fs),
        total_bytes: total,
        free_bytes: free,
        removable: kind == DRIVE_REMOVABLE,
        disk_number: disk_number(letter),
        // A full USB stick is nobody's emergency.
        low: kind == DRIVE_FIXED && is_low(total, free),
    })
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Physical disk behind a volume. Opening a volume with no access rights needs no admin.
fn disk_number(letter: char) -> Option<u32> {
    let path = wide(&format!(r"\\.\{letter}:"));
    unsafe {
        let h = CreateFileW(
            PCWSTR(path.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
        .ok()?;
        let mut num = STORAGE_DEVICE_NUMBER::default();
        let ok = DeviceIoControl(
            h,
            IOCTL_STORAGE_GET_DEVICE_NUMBER,
            None,
            0,
            Some(&mut num as *mut _ as _),
            size_of::<STORAGE_DEVICE_NUMBER>() as u32,
            None,
            None,
        );
        let _ = CloseHandle(h);
        ok.ok().map(|_| num.DeviceNumber)
    }
}
