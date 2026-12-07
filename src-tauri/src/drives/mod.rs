pub mod storage_wmi;

use std::mem::size_of;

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
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrivesReport {
    pub volumes: Vec<Volume>,
    pub disks: Vec<PhysicalDisk>,
    pub disks_error: Option<String>,
}

pub fn report() -> DrivesReport {
    let (disks, disks_error) = match storage_wmi::physical_disks() {
        Ok(d) => (d, None),
        Err(e) => (Vec::new(), Some(e.to_string())),
    };
    DrivesReport { volumes: volumes(), disks, disks_error }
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
