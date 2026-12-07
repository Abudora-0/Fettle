pub mod alerts;
pub mod history;
pub mod ioctl;
pub mod limit;
pub mod monitor;
pub mod wmi;

use serde::Serialize;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

/// Everything the UI needs about the battery right now. None means "not reported".
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BatterySnapshot {
    pub present: bool,
    pub percent: Option<u8>,
    pub on_ac: Option<bool>,
    pub charging: Option<bool>,
    pub designed_mwh: Option<u32>,
    pub full_charge_mwh: Option<u32>,
    pub remaining_mwh: Option<u32>,
    pub health_pct: Option<f32>,
    pub wear_pct: Option<f32>,
    pub cycle_count: Option<u32>,
    /// Positive while charging, negative while discharging.
    pub rate_mw: Option<i32>,
    pub voltage_mv: Option<u32>,
    pub manufacturer: Option<String>,
    pub device_name: Option<String>,
}

const NO_BATTERY: u8 = 128;
const CHARGING: u8 = 8;
const UNKNOWN: u8 = 255;

pub fn snapshot() -> BatterySnapshot {
    let mut snap = BatterySnapshot::default();

    let mut sps = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() {
        snap.present = sps.BatteryFlag != UNKNOWN && sps.BatteryFlag & NO_BATTERY == 0;
        snap.on_ac = match sps.ACLineStatus {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        };
        if sps.BatteryLifePercent != UNKNOWN {
            snap.percent = Some(sps.BatteryLifePercent.min(100));
        }
        if sps.BatteryFlag != UNKNOWN {
            snap.charging = Some(sps.BatteryFlag & CHARGING != 0);
        }
    }

    if let Ok(Some(b)) = ioctl::read_first() {
        snap.present = true;
        snap.designed_mwh = b.designed_mwh;
        snap.full_charge_mwh = b.full_charge_mwh;
        snap.remaining_mwh = b.remaining_mwh;
        snap.cycle_count = b.cycle_count;
        snap.rate_mw = b.rate_mw;
        snap.voltage_mv = b.voltage_mv;
        snap.manufacturer = b.manufacturer;
        snap.device_name = b.device_name;
    }

    if snap.present && (snap.designed_mwh.is_none() || snap.full_charge_mwh.is_none() || snap.cycle_count.is_none()) {
        let w = wmi::read();
        snap.designed_mwh = snap.designed_mwh.or(w.designed_mwh);
        snap.full_charge_mwh = snap.full_charge_mwh.or(w.full_charge_mwh);
        snap.cycle_count = snap.cycle_count.or(w.cycle_count);
    }

    if let Some(h) = health_pct(snap.designed_mwh, snap.full_charge_mwh) {
        snap.health_pct = Some(h);
        snap.wear_pct = Some((100.0 - h).max(0.0));
    }
    snap
}

/// Full charge over designed capacity, capped at 100. A new pack can read slightly above design.
pub fn health_pct(designed: Option<u32>, full: Option<u32>) -> Option<f32> {
    match (designed, full) {
        (Some(d), Some(f)) if d > 0 => Some((f as f32 / d as f32 * 100.0).min(100.0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_needs_both_values() {
        assert_eq!(health_pct(None, Some(10)), None);
        assert_eq!(health_pct(Some(0), Some(10)), None);
        assert_eq!(health_pct(Some(56000), Some(48720)), Some(87.0));
    }

    #[test]
    fn health_is_capped() {
        assert_eq!(health_pct(Some(40000), Some(42000)), Some(100.0));
    }
}
