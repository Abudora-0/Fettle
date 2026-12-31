//! Reads what malware uses to hide and only admins can see: Defender exclusions, scheduled tasks
//! and the files behind every process. Reads only, changes nothing.

use std::path::Path;

use fettle_proto::{SecurityFacts, Task};
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS};
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::Registry::{RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// Keeps the answer well under the line limit of the pipe.
const MAX_ITEMS: usize = 600;

pub fn scan() -> SecurityFacts {
    SecurityFacts {
        excluded_paths: exclusions("Paths"),
        excluded_processes: exclusions("Processes"),
        tasks: tasks(),
        processes: processes(),
    }
}

/// The names of the values are the excluded things.
fn exclusions(kind: &str) -> Vec<String> {
    let mut out = Vec::new();
    for base in [r"SOFTWARE\Microsoft\Windows Defender", r"SOFTWARE\Policies\Microsoft\Windows Defender"] {
        let path = HSTRING::from(format!(r"{base}\Exclusions\{kind}"));
        let mut key = HKEY::default();
        if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, &path, None, KEY_READ, &mut key) } != ERROR_SUCCESS {
            continue;
        }
        for index in 0..MAX_ITEMS as u32 {
            let mut name = [0u16; 1024];
            let mut len = name.len() as u32;
            let status = unsafe {
                RegEnumValueW(key, index, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None)
            };
            if status != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        unsafe {
            let _ = RegCloseKey(key);
        }
    }
    out
}

fn tasks() -> Vec<Task> {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let root = Path::new(&root).join(r"System32\Tasks");
    let mut out = Vec::new();
    walk(&root, &root, 0, &mut out);
    out
}

fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<Task>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if depth < 6 {
                walk(root, &path, depth + 1, out);
            }
        } else if let Ok(bytes) = std::fs::read(&path) {
            let name = path.strip_prefix(root).unwrap_or(&path).display().to_string();
            if let Some(task) = parse_task(name, &decode(&bytes)) {
                if out.len() < MAX_ITEMS {
                    out.push(task);
                }
            }
        }
    }
}

/// Task files are UTF-16 with a byte order mark, a few tools write UTF-8.
fn decode(bytes: &[u8]) -> String {
    match bytes {
        [0xff, 0xfe, rest @ ..] => {
            String::from_utf16_lossy(&rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let end = start + xml[start..].find(&format!("</{name}>"))?;
    Some(xml[start..end].trim())
}

/// Only tasks that start a program. Those are the ones that can start a miner.
fn parse_task(name: String, xml: &str) -> Option<Task> {
    let command = tag(xml, "Command")?.trim_matches('"').replace("&quot;", "").replace("&amp;", "&");
    let system = tag(xml, "UserId").is_some_and(|u| u == "S-1-5-18" || u.eq_ignore_ascii_case("SYSTEM"));
    Some(Task { name, command, system })
}

fn processes() -> Vec<(u32, String)> {
    let mut pids = vec![0u32; 4096];
    let mut used = 0u32;
    if unsafe { EnumProcesses(pids.as_mut_ptr(), (pids.len() * 4) as u32, &mut used) }.is_err() {
        return Vec::new();
    }
    pids.truncate(used as usize / 4);
    pids.into_iter()
        .filter_map(|pid| unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
            let _ = CloseHandle(h);
            ok.ok()?;
            Some((pid, String::from_utf16_lossy(&buf[..len as usize])))
        })
        .take(MAX_ITEMS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_task_that_runs_as_system() {
        let xml = r#"<Task><Principals><Principal><UserId>S-1-5-18</UserId></Principal></Principals>
            <Actions><Exec><Command>"C:\Users\me\AppData\Roaming\DLL\dlIhost.exe"</Command></Exec></Actions></Task>"#;
        let t = parse_task("UpdateTask".into(), xml).unwrap();
        assert!(t.system);
        assert_eq!(t.command, r"C:\Users\me\AppData\Roaming\DLL\dlIhost.exe");
        assert!(parse_task("com".into(), "<Task><Actions><ComHandler/></Actions></Task>").is_none());
    }

    #[test]
    fn utf16_tasks_are_decoded() {
        let bytes: Vec<u8> = [0xff, 0xfe].into_iter().chain("<a>ü</a>".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decode(&bytes), "<a>ü</a>");
    }
}
