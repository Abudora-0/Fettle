//! One plain sentence for folders and files people often wonder about.

pub fn hint(path: &[String]) -> Option<&'static str> {
    let lower: Vec<String> = path.iter().map(|p| p.to_lowercase()).collect();
    let parts: Vec<&str> = lower.iter().map(String::as_str).collect();
    let fixed = match parts.as_slice() {
        ["windows"] => "Windows itself",
        ["windows", "winsxs"] => "Windows parts and update leftovers. Looks bigger than it is, never delete by hand",
        ["windows", "system32"] => "The core of Windows",
        ["windows", "installer"] => "Needed to repair or remove programs",
        ["windows", "softwaredistribution"] => "Downloaded Windows updates",
        ["windows", "temp"] => "Temporary files of Windows and installers",
        ["windows.old"] => "Your previous Windows. Remove it in Windows Settings, Storage",
        ["program files"] => "Installed programs",
        ["program files (x86)"] => "Installed programs, 32 bit",
        ["programdata"] => "Data that programs share between accounts",
        ["users"] => "Every account's files and app data",
        ["users", "public"] => "Files shared between accounts",
        ["$recycle.bin"] => "Deleted files waiting in the Recycle Bin",
        ["$winreagent"] => "Left over from a Windows recovery update",
        ["system volume information"] => "Restore points",
        ["recovery"] => "Windows recovery tools",
        ["pagefile.sys"] => "Extra memory for Windows. It manages the size itself",
        ["swapfile.sys"] => "Extra memory for Store apps",
        ["hiberfil.sys"] => "Memory saved for hibernate and fast startup",
        ["users", _, "appdata"] => "Settings, caches and data of your apps",
        ["users", _, "appdata", "local"] => "App data that stays on this PC, mostly caches",
        ["users", _, "appdata", "locallow"] => "App data of low trust programs and games",
        ["users", _, "appdata", "roaming"] => "App settings and data",
        ["users", _, "appdata", "local", "temp"] => "Temporary files of your apps",
        ["users", _, "appdata", "local", "packages"] => "Data of Store apps",
        ["users", _, "appdata", "local", "programs"] => "Programs installed only for you",
        ["users", _, "downloads"] => "Everything you downloaded",
        _ => "",
    };
    if !fixed.is_empty() {
        return Some(fixed);
    }
    Some(match *parts.last()? {
        "node_modules" => "Packages of a code project. npm install brings them back",
        ".git" => "History of a code project",
        ".cargo" => "Rust packages and tools",
        ".rustup" => "Rust compilers",
        ".gradle" | ".m2" => "Java and Android packages",
        ".nuget" => ".NET packages",
        "npm-cache" | ".npm" => "Downloaded npm packages",
        "ext4.vhdx" => "Disk of a Linux (WSL) system",
        "docker_data.vhdx" => "Docker images and containers",
        "steamapps" => "Steam games",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_places_have_a_sentence_and_the_rest_does_not() {
        let h = |p: &str| hint(&p.split('/').map(String::from).collect::<Vec<_>>());
        assert_eq!(h("Windows"), Some("Windows itself"));
        assert_eq!(h("Users/me/AppData/Local/Temp"), Some("Temporary files of your apps"));
        assert!(h("Code/site/node_modules").is_some());
        assert_eq!(h("Code/Windows"), None, "only the real one at the root");
        assert_eq!(h("Data"), None);
    }
}
