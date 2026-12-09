//! Browser bookmarks and extension lists. Passwords are never read: the browser's own export
//! page is opened instead, so fettle never holds them.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

/// (id, name, folder under %LOCALAPPDATA% or %APPDATA%, roaming, exe, password page)
const CHROMIUM: [(&str, &str, &str, bool, &str, &str); 5] = [
    ("brave", "Brave", r"BraveSoftware\Brave-Browser\User Data", false, "brave.exe", "chrome://password-manager/settings"),
    ("chrome", "Chrome", r"Google\Chrome\User Data", false, "chrome.exe", "chrome://password-manager/settings"),
    ("edge", "Edge", r"Microsoft\Edge\User Data", false, "msedge.exe", "edge://settings/passwords"),
    ("vivaldi", "Vivaldi", r"Vivaldi\User Data", false, "vivaldi.exe", "chrome://password-manager/settings"),
    ("opera", "Opera", r"Opera Software\Opera Stable", true, "opera.exe", "opera://settings/passwords"),
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Browser {
    pub id: &'static str,
    pub name: &'static str,
    pub profiles: Vec<Profile>,
    /// The browser is installed where Windows can start it, so its password page can be opened.
    pub can_open: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// Folder name, "Default" or "Profile 1".
    pub dir: String,
    /// What the browser shows, "Person 1" or the account name.
    pub name: String,
    #[serde(skip)]
    pub path: PathBuf,
    /// None for Firefox, whose bookmark backups are compressed.
    pub bookmarks: Option<usize>,
    pub extensions: Vec<Extension>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Extension {
    pub name: String,
    pub id: String,
    pub version: String,
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

pub fn find() -> Vec<Browser> {
    let mut out = Vec::new();
    for (id, name, rel, roaming, exe, _) in CHROMIUM {
        let Some(base) = env_dir(if roaming { "APPDATA" } else { "LOCALAPPDATA" }) else { continue };
        let data = base.join(rel);
        let profiles = chromium_profiles(&data);
        if !profiles.is_empty() {
            out.push(Browser { id, name, profiles, can_open: exe_path(exe).is_some() });
        }
    }
    if let Some(base) = env_dir("APPDATA") {
        let profiles = firefox_profiles(&base.join(r"Mozilla\Firefox\Profiles"));
        if !profiles.is_empty() {
            out.push(Browser { id: "firefox", name: "Firefox", profiles, can_open: exe_path("firefox.exe").is_some() });
        }
    }
    out
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Profiles that have bookmarks. Opera keeps its single profile in the data folder itself.
fn chromium_profiles(data: &Path) -> Vec<Profile> {
    let names = read_json(&data.join("Local State"));
    let display = |dir: &str| {
        names
            .as_ref()
            .and_then(|v| v["profile"]["info_cache"][dir]["name"].as_str())
            .map(str::to_string)
            .unwrap_or_else(|| dir.to_string())
    };
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(data)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("Bookmarks").is_file())
        .collect();
    if data.join("Bookmarks").is_file() {
        dirs.push(data.to_path_buf());
    }
    dirs.sort();
    dirs.into_iter()
        .map(|path| {
            let dir = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let bookmarks = read_json(&path.join("Bookmarks")).map(|v| count_urls(&v["roots"]));
            Profile { name: display(&dir), dir, extensions: chromium_extensions(&path.join("Extensions")), bookmarks, path }
        })
        .collect()
}

fn count_urls(node: &Value) -> usize {
    match node {
        Value::Object(m) if m.get("type").and_then(Value::as_str) == Some("url") => 1,
        Value::Object(m) => m.values().map(count_urls).sum(),
        Value::Array(a) => a.iter().map(count_urls).sum(),
        _ => 0,
    }
}

/// Extensions/<id>/<version>/manifest.json, with "__MSG_name__" looked up in the default locale.
pub fn chromium_extensions(dir: &Path) -> Vec<Extension> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let id = e.file_name().to_string_lossy().into_owned();
        // The newest version folder holds the manifest.
        let Some(version_dir) = std::fs::read_dir(e.path()).into_iter().flatten().flatten().map(|v| v.path()).filter(|p| p.join("manifest.json").is_file()).max() else {
            continue;
        };
        let Some(m) = read_json(&version_dir.join("manifest.json")) else { continue };
        let raw = m["name"].as_str().unwrap_or(&id).to_string();
        let name = raw
            .strip_prefix("__MSG_")
            .and_then(|k| k.strip_suffix("__"))
            .and_then(|key| {
                let locale = m["default_locale"].as_str()?;
                let messages = read_json(&version_dir.join("_locales").join(locale).join("messages.json"))?;
                // Message keys are case insensitive.
                let obj = messages.as_object()?;
                obj.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).and_then(|(_, v)| v["message"].as_str().map(str::to_string))
            })
            .unwrap_or(raw);
        out.push(Extension { name, id, version: m["version"].as_str().unwrap_or("").to_string() });
    }
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

fn firefox_profiles(dir: &Path) -> Vec<Profile> {
    let mut out: Vec<Profile> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("places.sqlite").is_file())
        .map(|path| {
            let dir = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            // "abcd1234.default-release" reads better as "default-release".
            let name = dir.split_once('.').map(|(_, n)| n.to_string()).unwrap_or_else(|| dir.clone());
            let extensions = firefox_extensions(&path.join("extensions.json"));
            Profile { dir, name, path, bookmarks: None, extensions }
        })
        .collect();
    out.sort_by(|a, b| a.dir.cmp(&b.dir));
    out
}

fn firefox_extensions(file: &Path) -> Vec<Extension> {
    let Some(v) = read_json(file) else { return Vec::new() };
    let mut out: Vec<Extension> = v["addons"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["type"] == "extension" && a["location"] == "app-profile")
        .map(|a| Extension {
            name: a["defaultLocale"]["name"].as_str().unwrap_or("").to_string(),
            id: a["id"].as_str().unwrap_or("").to_string(),
            version: a["version"].as_str().unwrap_or("").to_string(),
        })
        .collect();
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Netscape bookmark file, which every browser can import.
pub fn bookmarks_html(bookmarks: &Value) -> String {
    fn node(v: &Value, depth: usize, out: &mut String) {
        let pad = "    ".repeat(depth);
        let name = escape(v["name"].as_str().unwrap_or(""));
        match v["type"].as_str() {
            Some("url") => {
                let url = escape(v["url"].as_str().unwrap_or(""));
                out.push_str(&format!("{pad}<DT><A HREF=\"{url}\">{name}</A>\n"));
            }
            Some("folder") => {
                out.push_str(&format!("{pad}<DT><H3>{name}</H3>\n{pad}<DL><p>\n"));
                for c in v["children"].as_array().into_iter().flatten() {
                    node(c, depth + 1, out);
                }
                out.push_str(&format!("{pad}</DL><p>\n"));
            }
            _ => {}
        }
    }
    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
    );
    for root in ["bookmark_bar", "other", "synced"] {
        let r = &bookmarks["roots"][root];
        if r["children"].as_array().is_some_and(|c| !c.is_empty()) {
            node(r, 1, &mut out);
        }
    }
    out.push_str("</DL><p>\n");
    out
}

pub fn extensions_csv(browser: &str, exts: &[Extension]) -> String {
    let mut out = String::from("Name,Id,Version,Link\r\n");
    for e in exts {
        let link = if browser == "firefox" { String::new() } else { format!("https://chromewebstore.google.com/detail/{}", e.id) };
        let name = if e.name.contains([',', '"']) { format!("\"{}\"", e.name.replace('"', "\"\"")) } else { e.name.clone() };
        out.push_str(&format!("{name},{},{},{link}\r\n", e.id, e.version));
    }
    out
}

/// Copies one profile's bookmarks and writes the importable HTML and the extension list into `dst`.
pub fn backup_profile(browser: &Browser, p: &Profile, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    if browser.id == "firefox" {
        // Firefox keeps dated, compressed bookmark backups; the newest one restores everything.
        let newest = std::fs::read_dir(p.path.join("bookmarkbackups"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|f| f.extension().is_some_and(|x| x == "jsonlz4"))
            .max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok());
        if let Some(f) = newest {
            std::fs::copy(&f, dst.join(f.file_name().unwrap_or_default()))?;
        }
    } else {
        let raw = std::fs::read(p.path.join("Bookmarks"))?;
        std::fs::write(dst.join("Bookmarks.json"), &raw)?;
        if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
            std::fs::write(dst.join("bookmarks.html"), bookmarks_html(&v))?;
        }
    }
    if !p.extensions.is_empty() {
        std::fs::write(dst.join("extensions.csv"), extensions_csv(browser.id, &p.extensions))?;
    }
    Ok(())
}

/// The browser's exe from App Paths, where installers register it.
fn exe_path(exe: &str) -> Option<PathBuf> {
    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}");
    super::apps::registry_default(&key).map(PathBuf::from).filter(|p| p.is_file())
}

/// Opens the browser on its password page, where the owner can export them. Only known browsers
/// and fixed pages: nothing from the webview reaches the command line.
pub fn open_passwords(id: &str) -> Result<(), String> {
    let (exe, page) = match id {
        "firefox" => ("firefox.exe", "about:logins"),
        _ => CHROMIUM.iter().find(|b| b.0 == id).map(|b| (b.4, b.5)).ok_or("unknown browser")?,
    };
    let path = exe_path(exe).ok_or("This browser is not installed where Windows can start it.")?;
    std::process::Command::new(path).arg(page).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        serde_json::json!({
            "roots": {
                "bookmark_bar": { "type": "folder", "name": "Bookmarks bar", "children": [
                    { "type": "url", "name": "Docs & <notes>", "url": "https://example.com/?a=1&b=2" },
                    { "type": "folder", "name": "Work", "children": [
                        { "type": "url", "name": "Mail", "url": "https://mail.example.com" }
                    ]}
                ]},
                "other": { "type": "folder", "name": "Other bookmarks", "children": [] },
                "synced": { "type": "folder", "name": "Mobile bookmarks", "children": [] }
            }
        })
    }

    #[test]
    fn counts_urls_in_all_roots() {
        assert_eq!(count_urls(&sample()["roots"]), 2);
    }

    #[test]
    fn html_export_nests_folders_and_escapes() {
        let html = bookmarks_html(&sample());
        assert!(html.starts_with("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
        assert!(html.contains("<A HREF=\"https://example.com/?a=1&amp;b=2\">Docs &amp; &lt;notes&gt;</A>"));
        assert!(html.contains("<H3>Work</H3>"));
        assert!(!html.contains("Other bookmarks"), "empty roots are left out");
        assert_eq!(html.matches("<DL><p>").count(), html.matches("</DL><p>").count());
    }

    #[test]
    fn extension_names_come_from_the_default_locale() {
        let dir = std::env::temp_dir().join(format!("fettle-ext-{}", std::process::id()));
        let v = dir.join("abcdefghijklmnop").join("1.2.0_0");
        std::fs::create_dir_all(v.join("_locales").join("en")).unwrap();
        std::fs::write(v.join("manifest.json"), r#"{"name":"__MSG_appName__","default_locale":"en","version":"1.2.0"}"#).unwrap();
        std::fs::write(v.join("_locales/en/messages.json"), r#"{"appname":{"message":"uBlock Origin"}}"#).unwrap();
        let exts = chromium_extensions(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(exts, [Extension { name: "uBlock Origin".into(), id: "abcdefghijklmnop".into(), version: "1.2.0".into() }]);
        let csv = extensions_csv("brave", &exts);
        assert!(csv.contains("uBlock Origin,abcdefghijklmnop,1.2.0,https://chromewebstore.google.com/detail/abcdefghijklmnop"));
    }

    #[test]
    fn unknown_browsers_are_refused() {
        assert!(open_passwords("calc").is_err());
    }
}
