//! Background battery watch for the tray agent. Wakes on Windows power events and every 30 s,
//! reads only GetSystemPowerStatus (no WMI), and records one history sample a day.

use std::ffi::c_void;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Power::{
    GetSystemPowerStatus, PowerSettingRegisterNotification, DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::SystemServices::{GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING};
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK;

use super::alerts::{Engine, Kind, Reading};
use super::history::{self, Date};
use super::ioctl;
use crate::{notify, window, AppState};

const INTERVAL: Duration = Duration::from_secs(30);

pub enum Msg {
    Tick,
    Snooze(Kind),
}

/// Lets toasts and commands reach the monitor thread.
pub struct MonitorHandle(pub Sender<Msg>);

pub fn start(app: &AppHandle) {
    let (tx, rx) = mpsc::channel();
    register_power_events(tx.clone());
    app.manage(MonitorHandle(tx));
    let app = app.clone();
    let _ = std::thread::Builder::new().name("battery-monitor".into()).spawn(move || {
        let mut engine = Engine::default();
        let mut last: Option<Reading> = None;
        let mut recorded: Option<Date> = None;
        loop {
            match rx.recv_timeout(INTERVAL) {
                Ok(Msg::Snooze(kind)) => {
                    engine.snooze(kind, Instant::now());
                    continue;
                }
                Ok(Msg::Tick) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }

            let today = Date::today();
            if recorded != Some(today) {
                record_history();
                recorded = Some(today);
            }

            let state = app.state::<AppState>();
            crate::tray::sync_pause_label(&app);
            crate::cleaner::reminder::tick(&app);
            crate::backup::tick(&app);
            crate::update::tick(&app);
            let Some((reading, secs_left)) = read() else { continue };
            let cfg = state.config.lock().unwrap().alerts.clone();
            if let Some(kind) = engine.check(reading, &cfg, Instant::now(), state.alerts_paused()) {
                alert(&app, kind, reading.percent, secs_left);
            }
            if last != Some(reading) {
                last = Some(reading);
                crate::tray::set_battery(&app, reading.percent, reading.on_ac);
                let _ = app.emit("battery-changed", ());
            }
        }
    });
}

fn read() -> Option<(Reading, Option<u32>)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    // 255 means unknown, 128 in BatteryFlag means no battery.
    if s.BatteryLifePercent > 100 || s.BatteryFlag & 128 != 0 {
        return None;
    }
    let secs_left = (s.BatteryLifeTime != u32::MAX).then_some(s.BatteryLifeTime);
    Some((Reading { percent: s.BatteryLifePercent, on_ac: s.ACLineStatus == 1 }, secs_left))
}

fn record_history() {
    if let Ok(Some(b)) = ioctl::read_first() {
        let _ = history::record_today(b.full_charge_mwh, b.designed_mwh, b.cycle_count);
    }
}

fn alert(app: &AppHandle, kind: Kind, percent: u8, secs_left: Option<u32>) {
    const CELLS: &str = "Unplug now and the cells will thank you.";
    let title = match kind {
        Kind::Full => "Battery is full".to_string(),
        _ => format!("Battery is at {percent}%"),
    };
    let body = match kind {
        Kind::Lower => match secs_left.and_then(time_left) {
            Some(t) => format!("About {t} left. Time to plug in."),
            None => "Time to plug in.".to_string(),
        },
        _ => CELLS.to_string(),
    };
    let snooze = format!("snooze:{}", kind.as_str());
    let actions: Vec<(&str, &str)> = match kind {
        Kind::Lower => vec![("Got it", "dismiss")],
        _ => vec![("Got it", "dismiss"), ("Snooze 10 min", &snooze)],
    };
    let toast = notify::Toast { tag: "battery", title: &title, body: &body, launch: "open:battery", actions: &actions };
    let app = app.clone();
    let _ = notify::show(&toast, move |arg| on_toast(&app, &arg));
}

fn on_toast(app: &AppHandle, arg: &str) {
    if let Some(kind) = arg.strip_prefix("snooze:").and_then(Kind::parse) {
        let _ = app.state::<MonitorHandle>().0.send(Msg::Snooze(kind));
    } else if let Some(tab) = arg.strip_prefix("open:") {
        window::open_main_later(app, tab);
    }
}

/// "1 hour 20 minutes", "35 minutes". None when Windows has no estimate worth showing.
fn time_left(secs: u32) -> Option<String> {
    let mins = secs / 60;
    let (h, m) = (mins / 60, mins % 60);
    let plural = |n: u32, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    match (h, m) {
        (0, 0) => None,
        (0, m) => Some(plural(m, "minute")),
        (h, 0) => Some(plural(h, "hour")),
        (h, m) => Some(format!("{} {}", plural(h, "hour"), plural(m, "minute"))),
    }
}

fn register_power_events(tx: Sender<Msg>) {
    unsafe extern "system" fn on_power(ctx: *const c_void, _kind: u32, _setting: *const c_void) -> u32 {
        let tx = unsafe { &*(ctx as *const Sender<Msg>) };
        let _ = tx.send(Msg::Tick);
        0
    }
    // Both live for the whole process, so they are leaked on purpose.
    let ctx = Box::into_raw(Box::new(tx)) as *mut c_void;
    let params = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(on_power), Context: ctx }));
    for guid in [GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING] {
        let mut handle = std::ptr::null_mut();
        unsafe {
            let _ = PowerSettingRegisterNotification(
                &guid,
                DEVICE_NOTIFY_CALLBACK,
                HANDLE(params as *mut _ as *mut c_void),
                &mut handle,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_left_reads_naturally() {
        assert_eq!(time_left(80 * 60).as_deref(), Some("1 hour 20 minutes"));
        assert_eq!(time_left(35 * 60).as_deref(), Some("35 minutes"));
        assert_eq!(time_left(2 * 3600).as_deref(), Some("2 hours"));
        assert_eq!(time_left(61).as_deref(), Some("1 minute"));
        assert_eq!(time_left(30), None);
    }
}
