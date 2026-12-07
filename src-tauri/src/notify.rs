//! Windows toasts through WinRT. A portable exe has no Start menu shortcut, so fettle registers its
//! AppUserModelID under HKCU; that is enough for toasts to show with fettle's name and icon.
//! Button clicks come back through the Activated event while the toast object is alive.

use std::sync::Mutex;

use windows::core::{Interface, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastActivatedEventArgs, ToastNotification, ToastNotificationManager};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

pub const AUMID: &str = "app.fettle.desktop";
const ICON: &[u8] = include_bytes!("../icons/128x128.png");

/// Toasts that may still be clicked. Dropping one drops its Activated handler.
static LIVE: Mutex<Vec<ToastNotification>> = Mutex::new(Vec::new());
const KEEP_LIVE: usize = 8;

pub struct Toast<'a> {
    /// A new toast with the same tag replaces the old one.
    pub tag: &'a str,
    pub title: &'a str,
    pub body: &'a str,
    /// Argument passed back when the toast body is clicked.
    pub launch: &'a str,
    /// (label, argument). The argument "dismiss" just closes the toast.
    pub actions: &'a [(&'a str, &'a str)],
}

/// Registers the AppUserModelID and its icon. Cheap, runs at every start so a moved exe still works.
pub fn register() -> std::io::Result<()> {
    let dir = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).ok_or(std::io::ErrorKind::NotFound)?;
    let dir = dir.join("fettle");
    std::fs::create_dir_all(&dir)?;
    let icon = dir.join("toast-icon.png");
    if std::fs::metadata(&icon).map(|m| m.len()).ok() != Some(ICON.len() as u64) {
        std::fs::write(&icon, ICON)?;
    }

    let key_path = HSTRING::from(format!(r"Software\Classes\AppUserModelId\{AUMID}"));
    let mut key = HKEY::default();
    unsafe {
        RegCreateKeyExW(HKEY_CURRENT_USER, &key_path, None, None, REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut key, None)
            .ok()?;
        let set = |name: &str, value: &str| {
            let wide: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            RegSetValueExW(key, &HSTRING::from(name), None, REG_SZ, Some(bytes)).ok()
        };
        let result = set("DisplayName", "fettle").and_then(|_| set("IconUri", &icon.to_string_lossy()));
        let _ = RegCloseKey(key);
        result?;
    }
    Ok(())
}

pub fn show(toast: &Toast, on_activated: impl Fn(String) + Send + Sync + 'static) -> windows::core::Result<()> {
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(toast_xml(toast)))?;
    let note = ToastNotification::CreateToastNotification(&doc)?;
    note.SetTag(&HSTRING::from(toast.tag))?;
    note.SetGroup(&HSTRING::from("fettle"))?;
    note.Activated(&TypedEventHandler::new(move |_, args: windows::core::Ref<windows::core::IInspectable>| {
        if let Some(args) = args.as_ref().and_then(|a| a.cast::<ToastActivatedEventArgs>().ok()) {
            on_activated(args.Arguments()?.to_string());
        }
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?.Show(&note)?;

    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.push(note);
    if live.len() > KEEP_LIVE {
        live.remove(0);
    }
    Ok(())
}

fn toast_xml(t: &Toast) -> String {
    let actions: String = t
        .actions
        .iter()
        .map(|(label, arg)| {
            let kind = if *arg == "dismiss" { "system" } else { "foreground" };
            format!(r#"<action content="{}" arguments="{}" activationType="{kind}"/>"#, esc(label), esc(arg))
        })
        .collect();
    format!(
        r#"<toast launch="{}" activationType="foreground"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual><actions>{actions}</actions></toast>"#,
        esc(t.launch),
        esc(t.title),
        esc(t.body)
    )
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escapes_text_and_marks_dismiss_as_system() {
        let xml = toast_xml(&Toast {
            tag: "t",
            title: "Cleaned <3> & more",
            body: "b",
            launch: "open:battery",
            actions: &[("Got it", "dismiss"), ("Snooze 10 min", "snooze:upper")],
        });
        assert!(xml.contains("Cleaned &lt;3&gt; &amp; more"));
        assert!(xml.contains(r#"arguments="dismiss" activationType="system""#));
        assert!(xml.contains(r#"arguments="snooze:upper" activationType="foreground""#));
        assert!(XmlDocument::new().unwrap().LoadXml(&HSTRING::from(xml)).is_ok());
    }

    /// Shows a real toast. Run by hand: cargo test -p fettle real_toast -- --ignored
    #[test]
    #[ignore]
    fn real_toast() {
        register().unwrap();
        let toast = Toast {
            tag: "test",
            title: "Battery is at 80%",
            body: "Unplug now and the cells will thank you.",
            launch: "open:battery",
            actions: &[("Got it", "dismiss"), ("Snooze 10 min", "snooze:upper")],
        };
        show(&toast, |_| {}).unwrap();
    }
}
