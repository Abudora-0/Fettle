use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::{window, AppState};

pub const TRAY_ID: &str = "fettle";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open fettle", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause alerts for 1 hour", true, None::<&str>)?;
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
                app.state::<AppState>().pause_alerts_for(std::time::Duration::from_secs(3600));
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
    Ok(())
}
