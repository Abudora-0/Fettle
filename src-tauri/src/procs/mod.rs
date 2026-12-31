//! What is using memory, grouped by program, with warning signs. Reading needs no admin rights.

pub mod commands;
pub mod flags;
pub mod images;
pub mod security;
pub mod system;

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use serde::Serialize;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
};

pub use flags::{Flag, Level};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Windows,
    App,
    /// Runs with rights fettle does not have, so it cannot see the file.
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Program {
    /// Exe name, also the key for actions.
    pub name: String,
    pub title: String,
    pub publisher: Option<String>,
    pub path: Option<String>,
    pub kind: Kind,
    /// Private working set of all its processes, what Task Manager shows.
    pub memory: u64,
    /// Percent of the whole CPU since the last look. None on the first one.
    pub cpu: Option<f32>,
    pub pids: Vec<u32>,
    pub flags: Vec<Flag>,
    pub can_end: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub total: u64,
    pub available: u64,
    /// Biggest first.
    pub programs: Vec<Program>,
}

/// CPU times of the last look, to work out percentages.
#[derive(Default)]
struct Previous {
    at: Option<Instant>,
    times: HashMap<(u32, i64), i64>,
}

#[derive(Default)]
pub struct Procs {
    previous: Mutex<Previous>,
    images: images::Cache,
    /// Files of processes only the admin check could see, by process id and start time.
    known: Mutex<HashMap<(u32, i64), String>>,
}

fn memory_status() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    match unsafe { GlobalMemoryStatusEx(&mut m) } {
        Ok(()) => (m.ullTotalPhys, m.ullAvailPhys),
        Err(_) => (0, 0),
    }
}

impl Procs {
    /// Takes in an admin check: what it found, and the files behind processes.
    pub fn learn(&self, facts: &fettle_proto::SecurityFacts, paths: HashMap<u32, String>) -> security::Check {
        *self.known.lock().unwrap() = system::snapshot()
            .into_iter()
            .filter_map(|p| paths.get(&p.pid).map(|path| ((p.pid, p.created), path.clone())))
            .collect();
        security::judge(facts, &flags::Places::from_env(), &self.images)
    }

    pub fn path_of(&self, pid: u32) -> Option<String> {
        images::path_of(pid).or_else(|| self.known.lock().unwrap().iter().find(|(k, _)| k.0 == pid).map(|(_, p)| p.clone()))
    }

    pub fn report(&self) -> Report {
        let snapshot = system::snapshot();
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
        let mut previous = self.previous.lock().unwrap();
        let elapsed = previous.at.map(|t| t.elapsed().as_secs_f64()).filter(|s| *s > 0.5);
        let places = flags::Places::from_env();
        let own = std::env::current_exe().map(|p| p.display().to_string().to_lowercase()).unwrap_or_default();

        let known = self.known.lock().unwrap();
        let mut programs: HashMap<(String, Option<String>), Program> = HashMap::new();
        for p in &snapshot {
            // The idle process is free time, not a program.
            if p.pid == 0 {
                continue;
            }
            let path = images::path_of(p.pid).or_else(|| known.get(&(p.pid, p.created)).cloned());
            let cpu = elapsed.map(|secs| {
                let before = previous.times.get(&(p.pid, p.created)).copied().unwrap_or(p.cpu_time);
                // CPU time counts 100 ns steps.
                ((p.cpu_time - before).max(0) as f64 / 1e7 / secs / cores * 100.0) as f32
            });
            let key = (p.name.to_lowercase(), path.as_ref().map(|s| s.to_lowercase()));
            let entry = programs.entry(key).or_insert_with(|| {
                let image = path.as_deref().map(|p| self.images.get(p, &places)).unwrap_or_default();
                let kind = flags::kind(&p.name, path.as_deref(), &places);
                let title = flags::windows_title(&p.name).filter(|_| kind == Kind::Windows).map(String::from);
                let myself = path.as_ref().is_some_and(|x| x.to_lowercase() == own);
                Program {
                    name: p.name.clone(),
                    title: title.or_else(|| image.title.clone()).unwrap_or_else(|| p.name.trim_end_matches(".exe").to_string()),
                    publisher: image.publisher.clone(),
                    path: path.clone(),
                    kind,
                    memory: 0,
                    cpu: cpu.map(|_| 0.0),
                    pids: Vec::new(),
                    flags: if myself { Vec::new() } else { flags::of(&p.name, path.as_deref(), &image, &places) },
                    can_end: kind != Kind::Windows && p.pid != std::process::id(),
                }
            });
            entry.memory += p.private_bytes;
            entry.pids.push(p.pid);
            if let (Some(sum), Some(c)) = (entry.cpu.as_mut(), cpu) {
                *sum += c;
            }
        }
        previous.at = Some(Instant::now());
        previous.times = snapshot.iter().map(|p| ((p.pid, p.created), p.cpu_time)).collect();

        let mut programs: Vec<Program> = programs.into_values().collect();
        for p in &mut programs {
            // Heavy and unreadable is worth a second look; small ones are ordinary services.
            if p.kind == Kind::Unknown && p.flags.is_empty() && (p.memory > 700 << 20 || p.cpu.is_some_and(|c| c > 25.0)) {
                p.flags.push(Flag {
                    level: Level::Watch,
                    text: "Uses a lot and runs with admin rights, so fettle cannot see its file. Run the admin check.".into(),
                });
            }
        }
        programs.sort_by_key(|p| std::cmp::Reverse(p.memory));
        let (total, available) = memory_status();
        Report { total, available, programs }
    }
}

/// Ends the processes of one program. `name` must still match, ids get reused.
pub fn end(name: &str, pids: &[u32]) -> Result<u32, String> {
    let places = flags::Places::from_env();
    let mut ended = 0;
    let mut refused = None;
    for p in system::snapshot() {
        if !pids.contains(&p.pid) || !p.name.eq_ignore_ascii_case(name) || p.pid == std::process::id() {
            continue;
        }
        if flags::kind(&p.name, images::path_of(p.pid).as_deref(), &places) == Kind::Windows {
            return Err("Windows needs this one, fettle does not end it.".into());
        }
        let result = unsafe {
            OpenProcess(PROCESS_TERMINATE, false, p.pid).and_then(|h| {
                let r = TerminateProcess(h, 1);
                let _ = CloseHandle(h);
                r
            })
        };
        match result {
            Ok(()) => ended += 1,
            Err(e) => refused = Some(e.message()),
        }
    }
    match (ended, refused) {
        (0, Some(e)) => Err(format!("Windows would not end it: {e}. It may run with admin rights.")),
        (0, None) => Err("It is not running any more.".into()),
        _ => Ok(ended),
    }
}

/// Asks every program of this user to give idle memory back. Windows pages it in again when the
/// program needs it, so this helps for a moment, closing programs helps for longer. Returns the
/// bytes that became free.
pub fn trim() -> u64 {
    let before = memory_status().1;
    for p in system::snapshot() {
        if p.pid == std::process::id() {
            continue;
        }
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION, false, p.pid) {
                let _ = EmptyWorkingSet(h);
                let _ = CloseHandle(h);
            }
        }
    }
    memory_status().1.saturating_sub(before)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_itself_and_the_machine() {
        let procs = Procs::default();
        let r = procs.report();
        assert!(r.total > r.available && r.available > 0);
        let me = r.programs.iter().find(|p| p.pids.contains(&std::process::id())).unwrap();
        assert!(me.memory > 0 && !me.can_end);
        assert!(me.path.is_some());
        assert!(r.programs.iter().any(|p| p.kind == Kind::Windows));
        std::thread::sleep(std::time::Duration::from_millis(600));
        assert!(procs.report().programs.iter().all(|p| p.cpu.is_some()));
    }

    #[test]
    fn never_ends_itself_or_a_missing_process() {
        assert!(end("fettle-nothing.exe", &[std::process::id()]).is_err());
    }

    /// Run by hand: cargo test -p fettle real_memory -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_memory() {
        let start = Instant::now();
        let r = Procs::default().report();
        println!("{} programs in {:?}", r.programs.len(), start.elapsed());
        for p in r.programs.iter().filter(|p| p.memory > 100 << 20 || !p.flags.is_empty()) {
            println!("{:>6} MB {:?} {} | {} {:?}", p.memory >> 20, p.kind, p.name, p.title, p.flags);
        }
    }
}
