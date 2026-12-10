//! Windows are created on demand and destroyed on close, so the idle process holds no WebView.

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Rect, WebviewUrl, WebviewWindowBuilder};

pub const MAIN: &str = "main";
pub const FLYOUT: &str = "flyout";

const FLYOUT_W: f64 = 420.0;
const FLYOUT_H: f64 = 700.0;
const TABS: [&str; 7] = ["overview", "battery", "cleaner", "drives", "space", "backup", "settings"];

/// Wry's default arguments plus ElasticOverscroll off, so scrolling past an end does not stretch
/// the page. Every window must pass the same string: they share one WebView2 environment.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,ElasticOverscroll";

pub fn open_main(app: &AppHandle, tab: Option<&str>) -> tauri::Result<()> {
    close_flyout(app);
    let tab = tab.filter(|t| TABS.contains(t)).unwrap_or("overview");

    if let Some(w) = app.get_webview_window(MAIN) {
        w.unminimize()?;
        w.show()?;
        w.set_focus()?;
        w.emit("navigate", tab)?;
        return Ok(());
    }

    WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title("fettle")
        .initialization_script(format!("window.__FETTLE__ = {{ view: 'main', tab: '{tab}' }};"))
        .inner_size(1280.0, 900.0)
        .min_inner_size(980.0, 640.0)
        .additional_browser_args(BROWSER_ARGS)
        .decorations(false)
        .center()
        .build()?;
    Ok(())
}

/// For callers off the main thread, such as toast buttons.
pub fn open_main_later(app: &AppHandle, tab: &str) {
    let (tab, handle) = (tab.to_string(), app.clone());
    let _ = app.run_on_main_thread(move || {
        let _ = open_main(&handle, Some(&tab));
    });
}

pub fn toggle_flyout(app: &AppHandle, tray_rect: Rect) -> tauri::Result<()> {
    if app.get_webview_window(FLYOUT).is_some() {
        close_flyout(app);
        return Ok(());
    }

    let w = WebviewWindowBuilder::new(app, FLYOUT, WebviewUrl::App("index.html".into()))
        .title("fettle")
        .initialization_script("window.__FETTLE__ = { view: 'flyout' };")
        .inner_size(FLYOUT_W, FLYOUT_H)
        .resizable(false)
        .additional_browser_args(BROWSER_ARGS)
        .decorations(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()?;

    if let Some(pos) = flyout_position(&w, tray_rect) {
        w.set_position(pos)?;
    }
    w.show()?;
    w.set_focus()?;
    Ok(())
}

pub fn close_flyout(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(FLYOUT) {
        let _ = w.destroy();
    }
}

/// Above the tray icon, kept inside the work area of the monitor it sits on.
fn flyout_position(w: &tauri::WebviewWindow, tray: Rect) -> Option<PhysicalPosition<i32>> {
    let monitor = w.current_monitor().ok().flatten()?;
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let (fw, fh) = ((FLYOUT_W * scale) as i32, (FLYOUT_H * scale) as i32);
    let margin = (12.0 * scale) as i32;

    let tray_pos = tray.position.to_physical::<i32>(scale);
    let tray_size = tray.size.to_physical::<i32>(scale);
    let center_x = tray_pos.x + tray_size.width / 2;

    let min_x = area.position.x + margin;
    let max_x = area.position.x + area.size.width as i32 - fw - margin;
    let x = (center_x - fw / 2).clamp(min_x, max_x.max(min_x));
    let y = area.position.y + area.size.height as i32 - fh - margin;
    Some(PhysicalPosition::new(x, y))
}
