//! What an exe file says about itself: its path, description, publisher and whether it is signed.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;

use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::Security::WinTrust::{
    WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
    WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY,
    WTD_UI_NONE,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

use super::flags::Places;

#[derive(Debug, Clone, Default)]
pub struct Image {
    pub title: Option<String>,
    pub publisher: Option<String>,
    /// Only checked outside the Windows folder, whose files are signed another way.
    pub signed: Option<bool>,
}

/// Reading and checking a file is slow enough to do once per path.
#[derive(Default)]
pub struct Cache(Mutex<HashMap<String, Image>>);

impl Cache {
    pub fn get(&self, path: &str, places: &Places) -> Image {
        let mut map = self.0.lock().unwrap();
        map.entry(path.to_lowercase())
            .or_insert_with(|| {
                let (title, publisher) = version_strings(path);
                Image { title, publisher, signed: (!places.in_windows(path)).then(|| signed(path)) }
            })
            .clone()
    }
}

/// None for processes of other users and protected ones.
pub fn path_of(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        ok.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

fn query<'a>(block: &'a [u8], key: &str) -> Option<&'a [u8]> {
    let key = HSTRING::from(key);
    let mut ptr = std::ptr::null_mut::<c_void>();
    let mut len = 0u32;
    let ok = unsafe { VerQueryValueW(block.as_ptr().cast(), &key, &mut ptr, &mut len) };
    if !ok.as_bool() || ptr.is_null() {
        return None;
    }
    // For strings the length counts characters, for binary values bytes.
    let start = (ptr as usize).checked_sub(block.as_ptr() as usize)?;
    let bytes = if key.to_string_lossy().contains("StringFileInfo") { len as usize * 2 } else { len as usize };
    block.get(start..start + bytes)
}

fn version_strings(path: &str) -> (Option<String>, Option<String>) {
    let file = HSTRING::from(path);
    let size = unsafe { GetFileVersionInfoSizeW(&file, None) };
    if size == 0 {
        return (None, None);
    }
    let mut block = vec![0u8; size as usize];
    if unsafe { GetFileVersionInfoW(&file, None, size, block.as_mut_ptr().cast()) }.is_err() {
        return (None, None);
    }
    // The strings sit under a language and code page pair.
    let Some(lang) = query(&block, r"\VarFileInfo\Translation").filter(|t| t.len() >= 4) else { return (None, None) };
    let lang = format!("{:02x}{:02x}{:02x}{:02x}", lang[1], lang[0], lang[3], lang[2]);
    let text = |name: &str| {
        let raw = query(&block, &format!(r"\StringFileInfo\{lang}\{name}"))?;
        let wide: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&c| c != 0).collect();
        Some(String::from_utf16_lossy(&wide).trim().to_string()).filter(|s| !s.is_empty())
    };
    (text("FileDescription"), text("CompanyName"))
}

/// Whether the file carries a valid signature. Offline: no revocation lookup.
fn signed(path: &str) -> bool {
    let wide = HSTRING::from(path);
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(wide.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let window = HWND(std::ptr::null_mut());
    let data_ptr = &mut data as *mut WINTRUST_DATA as *mut c_void;
    let result = unsafe { WinVerifyTrust(window, &mut action, data_ptr) };
    // The second call frees what the first one kept, Windows reads the changed field.
    unsafe {
        (*(data_ptr as *mut WINTRUST_DATA)).dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(window, &mut action, data_ptr);
    }
    result == 0
}
