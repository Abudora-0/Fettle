use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::{window, AppState};

pub const TRAY_ID: &str = "fettle";
const PAUSE: &str = "Pause alerts for 1 hour";
const RESUME: &str = "Resume alerts";

struct PauseItem(MenuItem<Wry>);

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open fettle", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", PAUSE, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &pause, &PredefinedMenuItem::separator(app)?, &quit])?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip("fettle")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => {
                let _ = window::open_main(app, None);
            }
            "pause" => {
                let state = app.state::<AppState>();
                if state.alerts_paused() {
                    state.resume_alerts();
                } else {
                    state.pause_alerts_for(std::time::Duration::from_secs(3600));
                }
                sync_pause_label(app);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. } => {
                let app = tray.app_handle();
                if crate::tray_click_allowed(app) {
                    let _ = window::toggle_flyout(app, rect);
                }
            }
            TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => {
                let _ = window::open_main(tray.app_handle(), None);
            }
            _ => {}
        })
        .build(app)?;
    app.manage(PauseItem(pause));
    Ok(())
}

/// Shows the charge when the pointer rests on the tray icon.
pub fn set_battery(app: &AppHandle, percent: u8, on_ac: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let state = if on_ac { "plugged in" } else { "on battery" };
        let _ = tray.set_tooltip(Some(format!("fettle: {percent}%, {state}")));
    }
}

/// The pause ends on its own after an hour, so the label is refreshed from the monitor too.
pub fn sync_pause_label(app: &AppHandle) {
    if let Some(item) = app.try_state::<PauseItem>() {
        let text = if app.state::<AppState>().alerts_paused() { RESUME } else { PAUSE };
        if item.0.text().ok().as_deref() != Some(text) {
            let _ = item.0.set_text(text);
        }
    }
}
