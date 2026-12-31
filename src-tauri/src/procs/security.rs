//! Turns what the helper read into findings: exclusions that hide things from Defender, and
//! system tasks that start files anyone could have swapped.

use fettle_proto::SecurityFacts;
use serde::Serialize;

use super::flags::{Level, Places};
use super::images::Cache;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub level: Level,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    /// Worst first.
    pub findings: Vec<Finding>,
    pub exclusions: usize,
    pub tasks: usize,
}

fn expand(command: &str) -> String {
    let mut out = command.to_string();
    for var in ["SystemRoot", "windir", "ProgramFiles(x86)", "ProgramFiles", "ProgramData"] {
        let Ok(value) = std::env::var(var) else { continue };
        let token = format!("%{var}%").to_lowercase();
        if let Some(at) = out.to_lowercase().find(&token) {
            out.replace_range(at..at + token.len(), &value);
        }
    }
    out
}

/// An exclusion this wide, or over a folder any program can write to, is what a miner adds.
fn hides_too_much(path: &str) -> bool {
    let p = path.to_lowercase();
    let p = p.trim_end_matches(['\\', '*']);
    p.len() <= 2
        || p.contains(r"\appdata")
        || p.contains("%appdata%")
        || p.contains("%localappdata%")
        || p.ends_with(r"\temp")
        || p.contains(r"\temp\")
        || p.ends_with(r":\users")
        || p.ends_with(r":\programdata")
        || p.ends_with(r":\windows")
}

pub fn judge(facts: &SecurityFacts, places: &Places, images: &Cache) -> Check {
    let mut findings = Vec::new();
    let mut add = |level, title: &str, detail: String| findings.push(Finding { level, title: title.into(), detail });

    for p in &facts.excluded_processes {
        add(Level::Danger, "Defender ignores a program", format!("{p} is never scanned. Remove it unless you added it."));
    }
    for p in &facts.excluded_paths {
        if hides_too_much(p) {
            add(Level::Danger, "Defender ignores a risky folder", format!("Nothing in {p} is scanned. Remove it unless you added it."));
        } else {
            add(Level::Watch, "Defender exclusion", format!("{p} is not scanned. Fine if you added it."));
        }
    }
    for task in facts.tasks.iter().filter(|t| t.system) {
        let command = expand(&task.command);
        let lower = command.to_lowercase();
        // Bare names such as sc.exe come from Windows' own search path.
        if !lower.contains('\\') || places.in_windows(&command) || lower.contains(r"\program files") {
            continue;
        }
        let writable = places.hidden_in_profile(&command) || lower.contains(r"\users\public\");
        if writable {
            add(
                Level::Danger,
                "A system task starts a file in your folders",
                format!("Task \"{}\" runs {command} with full rights. Any program of yours could replace that file.", task.name),
            );
        } else if images.get(&command, places).signed == Some(false) {
            add(
                Level::Watch,
                "A system task starts an unsigned program",
                format!("Task \"{}\" runs {command} with full rights.", task.name),
            );
        }
    }
    findings.sort_by_key(|f| std::cmp::Reverse(f.level == Level::Danger));
    Check { findings, exclusions: facts.excluded_paths.len() + facts.excluded_processes.len(), tasks: facts.tasks.len() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fettle_proto::Task;

    #[test]
    fn finds_what_the_miner_left() {
        let places = Places::from_env();
        let home = std::env::var("USERPROFILE").unwrap();
        let exe = format!(r"{home}\AppData\Roaming\DLL\dlIhost.exe");
        let facts = SecurityFacts {
            excluded_paths: vec![format!(r"{home}\AppData\Roaming\DLL"), r"D:\Code".into()],
            excluded_processes: vec!["dlIhost.exe".into()],
            tasks: vec![
                Task { name: "UpdateTask".into(), command: exe, system: true },
                Task { name: "Defender".into(), command: r"%ProgramFiles%\Windows Defender\MpCmdRun.exe".into(), system: true },
                Task { name: "sc".into(), command: "sc.exe".into(), system: true },
            ],
            processes: vec![],
        };
        let check = judge(&facts, &places, &Cache::default());
        let danger = check.findings.iter().filter(|f| f.level == Level::Danger).count();
        assert_eq!((danger, check.findings.len()), (3, 4), "{:?}", check.findings);
        assert!(check.findings.iter().any(|f| f.detail.contains("UpdateTask")));
    }

    #[test]
    fn wide_exclusions() {
        for p in [r"C:\", r"C:\Users", r"C:\Users\me\AppData\Local\x", r"%APPDATA%\DLL", r"C:\Windows\Temp\"] {
            assert!(hides_too_much(p), "{p}");
        }
        assert!(!hides_too_much(r"D:\Code\project"));
    }
}
