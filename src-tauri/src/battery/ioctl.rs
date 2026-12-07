//! Battery data through the battery class driver (IOCTL_BATTERY_*).
//! Works without admin, unlike root\wmi BatteryStaticData on some machines.

use std::mem::size_of;

use windows::core::{PCWSTR, Result};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, GUID_DEVCLASS_BATTERY,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Power::{
    BatteryDeviceName, BatteryInformation, BatteryManufactureName, BATTERY_INFORMATION,
    BATTERY_QUERY_INFORMATION, BATTERY_QUERY_INFORMATION_LEVEL, BATTERY_STATUS,
    BATTERY_UNKNOWN_CAPACITY, BATTERY_UNKNOWN_RATE, BATTERY_UNKNOWN_VOLTAGE, BATTERY_WAIT_STATUS,
    IOCTL_BATTERY_QUERY_INFORMATION, IOCTL_BATTERY_QUERY_STATUS, IOCTL_BATTERY_QUERY_TAG,
};
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Debug, Default, Clone)]
pub struct IoctlBattery {
    pub designed_mwh: Option<u32>,
    pub full_charge_mwh: Option<u32>,
    pub cycle_count: Option<u32>,
    pub remaining_mwh: Option<u32>,
    pub rate_mw: Option<i32>,
    pub voltage_mv: Option<u32>,
    pub manufacturer: Option<String>,
    pub device_name: Option<String>,
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Reads the first battery. Returns Ok(None) when the machine has no battery.
pub fn read_first() -> Result<Option<IoctlBattery>> {
    let Some(path) = first_battery_path()? else {
        return Ok(None);
    };
    let handle = unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )?
    };
    let h = Handle(handle);

    let wait: u32 = 0;
    let mut tag: u32 = 0;
    unsafe {
        DeviceIoControl(
            h.0,
            IOCTL_BATTERY_QUERY_TAG,
            Some(&wait as *const u32 as _),
            size_of::<u32>() as u32,
            Some(&mut tag as *mut u32 as _),
            size_of::<u32>() as u32,
            None,
            None,
        )?;
    }
    if tag == 0 {
        return Ok(None);
    }

    let mut out = IoctlBattery::default();

    let mut info = BATTERY_INFORMATION::default();
    if query(&h, tag, BatteryInformation, &mut info).is_ok() {
        out.designed_mwh = known_capacity(info.DesignedCapacity);
        out.full_charge_mwh = known_capacity(info.FullChargedCapacity);
        // Many firmwares report 0 when they do not track cycles.
        out.cycle_count = (info.CycleCount > 0).then_some(info.CycleCount);
    }

    out.manufacturer = query_string(&h, tag, BatteryManufactureName);
    out.device_name = query_string(&h, tag, BatteryDeviceName);

    let ws = BATTERY_WAIT_STATUS { BatteryTag: tag, ..Default::default() };
    let mut st = BATTERY_STATUS::default();
    let status_ok = unsafe {
        DeviceIoControl(
            h.0,
            IOCTL_BATTERY_QUERY_STATUS,
            Some(&ws as *const _ as _),
            size_of::<BATTERY_WAIT_STATUS>() as u32,
            Some(&mut st as *mut _ as _),
            size_of::<BATTERY_STATUS>() as u32,
            None,
            None,
        )
    };
    if status_ok.is_ok() {
        out.remaining_mwh = known_capacity(st.Capacity);
        out.voltage_mv = (st.Voltage != BATTERY_UNKNOWN_VOLTAGE).then_some(st.Voltage);
        out.rate_mw = (st.Rate as u32 != BATTERY_UNKNOWN_RATE).then_some(st.Rate);
    }

    Ok(Some(out))
}

fn known_capacity(v: u32) -> Option<u32> {
    (v != 0 && v != BATTERY_UNKNOWN_CAPACITY).then_some(v)
}

fn query<T>(h: &Handle, tag: u32, level: BATTERY_QUERY_INFORMATION_LEVEL, out: &mut T) -> Result<u32> {
    let q = BATTERY_QUERY_INFORMATION { BatteryTag: tag, InformationLevel: level, AtRate: 0 };
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            h.0,
            IOCTL_BATTERY_QUERY_INFORMATION,
            Some(&q as *const _ as _),
            size_of::<BATTERY_QUERY_INFORMATION>() as u32,
            Some(out as *mut T as _),
            size_of::<T>() as u32,
            Some(&mut returned),
            None,
        )?;
    }
    Ok(returned)
}

fn query_string(h: &Handle, tag: u32, level: BATTERY_QUERY_INFORMATION_LEVEL) -> Option<String> {
    let mut buf = [0u16; 128];
    let bytes = query(h, tag, level, &mut buf).ok()? as usize;
    let len = (bytes / 2).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..len]);
    let s = s.trim_end_matches('\0').trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// Device path of the first present battery, NUL terminated.
fn first_battery_path() -> Result<Option<Vec<u16>>> {
    unsafe {
        let set = SetupDiGetClassDevsW(
            Some(&GUID_DEVCLASS_BATTERY),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )?;

        let result = (|| {
            let mut did = SP_DEVICE_INTERFACE_DATA {
                cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(set, None, &GUID_DEVCLASS_BATTERY, 0, &mut did).is_err() {
                return Ok(None);
            }

            let mut required = 0u32;
            // First call only reports the size, so its error is expected.
            let _ = SetupDiGetDeviceInterfaceDetailW(set, &did, None, 0, Some(&mut required), None);
            if required == 0 {
                return Ok(None);
            }

            // u32 backing keeps the detail struct aligned.
            let mut buf = vec![0u32; (required as usize).div_ceil(4)];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            SetupDiGetDeviceInterfaceDetailW(set, &did, Some(detail), required, None, None)?;

            let start = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let mut len = 0;
            while *start.add(len) != 0 {
                len += 1;
            }
            let mut path = std::slice::from_raw_parts(start, len).to_vec();
            path.push(0);
            Ok(Some(path))
        })();

        let _ = SetupDiDestroyDeviceInfoList(set);
        result
    }
}
