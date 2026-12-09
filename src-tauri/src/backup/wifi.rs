//! Saved Wi-Fi network names. Passwords stay out: Windows only shows them to admins in plain
//! text, and a backup drive is the wrong place for them.

use windows::core::GUID;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory, WlanGetProfileList, WlanOpenHandle, WLAN_INTERFACE_INFO_LIST,
    WLAN_PROFILE_INFO_LIST,
};

/// Profile names across all Wi-Fi adapters, sorted. Empty on a PC without Wi-Fi.
pub fn networks() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let (mut version, mut handle) = (0u32, HANDLE::default());
        if WlanOpenHandle(2, None, &mut version, &mut handle) != 0 {
            return out;
        }
        let mut ifaces: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(handle, None, &mut ifaces) == 0 && !ifaces.is_null() {
            let n = (*ifaces).dwNumberOfItems as usize;
            let first = (*ifaces).InterfaceInfo.as_ptr();
            for i in 0..n {
                let guid: GUID = (*first.add(i)).InterfaceGuid;
                let mut list: *mut WLAN_PROFILE_INFO_LIST = std::ptr::null_mut();
                if WlanGetProfileList(handle, &guid, None, &mut list) == 0 && !list.is_null() {
                    let count = (*list).dwNumberOfItems as usize;
                    let p = (*list).ProfileInfo.as_ptr();
                    for j in 0..count {
                        let name = &(*p.add(j)).strProfileName;
                        let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                        out.push(String::from_utf16_lossy(&name[..len]));
                    }
                    WlanFreeMemory(list as _);
                }
            }
            WlanFreeMemory(ifaces as _);
        }
        WlanCloseHandle(handle, None);
    }
    out.sort_by_key(|n| n.to_lowercase());
    out.dedup();
    out
}
