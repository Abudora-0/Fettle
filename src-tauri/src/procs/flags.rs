//! Whether a process belongs to Windows, and the signs a hidden miner or other malware shows: a
//! name made to look like a Windows one, a false Microsoft label, unsigned files in app data.

use serde::Serialize;

use super::images::Image;
use super::Kind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Watch,
    Danger,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Flag {
    pub level: Level,
    pub text: String,
}

/// Processes of Windows itself, lowercase. The ones malware likes to pose as.
const WINDOWS_NAMES: &[&str] = &[
    "audiodg.exe", "conhost.exe", "csrss.exe", "ctfmon.exe", "dllhost.exe", "dwm.exe", "explorer.exe",
    "fontdrvhost.exe", "lsaiso.exe", "lsass.exe", "msmpeng.exe", "nissrv.exe", "rundll32.exe", "runtimebroker.exe",
    "searchhost.exe", "searchindexer.exe", "securityhealthservice.exe", "services.exe", "shellexperiencehost.exe",
    "sihost.exe", "smss.exe", "spoolsv.exe", "startmenuexperiencehost.exe", "svchost.exe", "taskhostw.exe",
    "taskmgr.exe", "wininit.exe", "winlogon.exe", "wmiprvse.exe",
];

/// Kernel parts that have no file at all.
const NO_FILE: &[&str] = &["system", "registry", "memory compression", "secure system", "vmmem", "vmmemwsl"];

/// Lowercase folders used to judge where a file runs from.
#[derive(Debug, Clone)]
pub struct Places {
    windows: String,
    defender: String,
    user: String,
}

impl Places {
    pub fn from_env() -> Self {
        let var = |n: &str, or: &str| std::env::var(n).unwrap_or_else(|_| or.into()).to_lowercase();
        Self {
            windows: var("SystemRoot", r"C:\Windows") + "\\",
            defender: var("ProgramData", r"C:\ProgramData") + r"\microsoft\windows defender\",
            user: var("USERPROFILE", r"C:\Users") + "\\",
        }
    }

    /// Store apps are signed as a package, not file by file. Only Windows can write there.
    fn store_app(&self, path: &str) -> bool {
        path.to_lowercase().contains(r"\program files\windowsapps\")
    }

    pub fn in_windows(&self, path: &str) -> bool {
        let p = path.to_lowercase();
        p.starts_with(&self.windows) || p.starts_with(&self.defender)
    }

    /// App data and temp folders: anything can write there without asking.
    pub fn hidden_in_profile(&self, path: &str) -> bool {
        let p = path.to_lowercase();
        p.starts_with(&self.user) && (p.contains(r"\appdata\") || p.contains(r"\temp\"))
    }
}

/// Letters that read alike are folded together, so "dlIhost" and "svch0st" match the real names.
fn skeleton(name: &str) -> String {
    name.to_lowercase()
        .replace("rn", "m")
        .replace("vv", "w")
        .chars()
        .map(|c| match c {
            'i' | '1' | '|' => 'l',
            '0' => 'o',
            c => c,
        })
        .collect()
}

fn imitated(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    if WINDOWS_NAMES.contains(&lower.as_str()) {
        return None;
    }
    let folded = skeleton(name);
    WINDOWS_NAMES.iter().copied().find(|w| skeleton(w) == folded)
}

pub fn kind(name: &str, path: Option<&str>, places: &Places) -> Kind {
    let lower = name.to_lowercase();
    match path {
        Some(p) if places.in_windows(p) => Kind::Windows,
        Some(_) => Kind::App,
        None if WINDOWS_NAMES.contains(&lower.as_str()) || NO_FILE.contains(&lower.as_str()) => Kind::Windows,
        None => Kind::Unknown,
    }
}

/// Plain names for the Windows processes people wonder about.
pub fn windows_title(name: &str) -> Option<&'static str> {
    Some(match name.to_lowercase().as_str() {
        "msmpeng.exe" => "Microsoft Defender antivirus",
        "nissrv.exe" => "Defender network protection",
        "svchost.exe" => "Windows services",
        "memory compression" => "Compressed memory",
        "system" => "Windows kernel and drivers",
        "registry" => "Windows registry",
        "dwm.exe" => "Desktop window manager",
        "explorer.exe" => "File Explorer and taskbar",
        "csrss.exe" => "Windows session",
        "lsass.exe" => "Sign-in security",
        "searchindexer.exe" => "Windows Search indexing",
        "spoolsv.exe" => "Printing",
        "wmiprvse.exe" => "Windows management",
        "vmmem" | "vmmemwsl" => "Virtual machine or WSL",
        _ => return None,
    })
}

pub fn of(name: &str, path: Option<&str>, image: &Image, places: &Places) -> Vec<Flag> {
    let mut out = Vec::new();
    let mut flag = |level, text: String| out.push(Flag { level, text });
    if let Some(real) = imitated(name) {
        flag(Level::Danger, format!("Its name is made to look like {real}, a part of Windows."));
    }
    let Some(path) = path else { return out };
    if places.in_windows(path) || places.store_app(path) {
        return out;
    }
    if WINDOWS_NAMES.contains(&name.to_lowercase().as_str()) {
        flag(Level::Danger, "It has the name of a Windows program but does not run from Windows.".into());
    }
    if image.signed == Some(false) {
        let microsoft = image.publisher.as_deref().is_some_and(|p| p.to_lowercase().contains("microsoft"));
        if microsoft {
            flag(Level::Danger, "It says it is from Microsoft but is not signed.".into());
        } else if places.hidden_in_profile(path) {
            flag(Level::Watch, "Not signed, and runs from your app data or temp folder.".into());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places {
            windows: r"c:\windows\".into(),
            defender: r"c:\programdata\microsoft\windows defender\".into(),
            user: r"c:\users\me\".into(),
        }
    }

    fn unsigned(publisher: &str) -> Image {
        Image { title: None, publisher: Some(publisher.into()), signed: Some(false) }
    }

    #[test]
    fn the_miner_would_be_caught() {
        let path = r"C:\Users\me\AppData\Roaming\DLL\dlIhost.exe";
        let flags = of("dlIhost.exe", Some(path), &unsigned("Microsoft Corporation"), &places());
        assert_eq!(flags.iter().filter(|f| f.level == Level::Danger).count(), 2);
        assert!(flags[0].text.contains("dllhost.exe"));
        // Without admin rights there is no path, the name still gives it away.
        assert_eq!(of("dlIhost.exe", None, &Image::default(), &places()).len(), 1);
    }

    #[test]
    fn ordinary_programs_stay_quiet() {
        let signed = Image { title: None, publisher: Some("Google LLC".into()), signed: Some(true) };
        assert!(of("chrome.exe", Some(r"C:\Users\me\AppData\Local\Google\chrome.exe"), &signed, &places()).is_empty());
        assert!(of("svchost.exe", Some(r"C:\Windows\System32\svchost.exe"), &Image::default(), &places()).is_empty());
        assert!(of("MsMpEng.exe", Some(r"C:\ProgramData\Microsoft\Windows Defender\Platform\1\MsMpEng.exe"), &Image::default(), &places()).is_empty());
        assert!(of("tool.exe", Some(r"D:\Tools\tool.exe"), &unsigned("Me"), &places()).is_empty());
        let store = r"C:\Program Files\WindowsApps\Microsoft.Widgets_1\WidgetService.exe";
        assert!(of("WidgetService.exe", Some(store), &unsigned("Microsoft Corporation"), &places()).is_empty());
        for name in ["explorer.exe", "node.exe", "Code.exe", "fettle.exe", "msedge.exe"] {
            assert_eq!(imitated(name), None, "{name}");
        }
    }

    #[test]
    fn lookalikes_and_impostors() {
        for name in ["svch0st.exe", "1sass.exe", "expIorer.exe", "scvhost.exe"] {
            // Swapped letters are not a lookalike shape, the rest are.
            assert_eq!(imitated(name).is_some(), name != "scvhost.exe", "{name}");
        }
        let f = of("svchost.exe", Some(r"D:\x\svchost.exe"), &Image { signed: Some(true), ..Default::default() }, &places());
        assert_eq!(f.len(), 1);
    }

    #[test]
    fn kinds() {
        let p = places();
        assert_eq!(kind("System", None, &p), Kind::Windows);
        assert_eq!(kind("lsass.exe", None, &p), Kind::Windows);
        assert_eq!(kind("vendor.exe", None, &p), Kind::Unknown);
        assert_eq!(kind("chrome.exe", Some(r"C:\Program Files\x\chrome.exe"), &p), Kind::App);
    }
}
