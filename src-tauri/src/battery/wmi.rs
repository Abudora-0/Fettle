//! root\wmi battery classes. Used to fill gaps the IOCTL path leaves.

use serde::Deserialize;
use wmi::WMIConnection;

#[derive(Deserialize)]
#[serde(rename = "BatteryStaticData", rename_all = "PascalCase")]
struct StaticData {
    designed_capacity: u32,
}

#[derive(Deserialize)]
#[serde(rename = "BatteryFullChargedCapacity", rename_all = "PascalCase")]
struct FullCharged {
    full_charged_capacity: u32,
}

#[derive(Deserialize)]
#[serde(rename = "BatteryCycleCount", rename_all = "PascalCase")]
struct CycleCount {
    cycle_count: u32,
}

#[derive(Debug, Default)]
pub struct WmiBattery {
    pub designed_mwh: Option<u32>,
    pub full_charge_mwh: Option<u32>,
    pub cycle_count: Option<u32>,
}

pub fn read() -> WmiBattery {
    let Ok(con) = WMIConnection::with_namespace_path(r"root\wmi") else {
        return WmiBattery::default();
    };
    let first_nonzero = |v: Option<u32>| v.filter(|n| *n > 0);
    WmiBattery {
        designed_mwh: first_nonzero(con.query::<StaticData>().ok().and_then(|v| v.first().map(|d| d.designed_capacity))),
        full_charge_mwh: first_nonzero(
            con.query::<FullCharged>().ok().and_then(|v| v.first().map(|d| d.full_charged_capacity)),
        ),
        cycle_count: first_nonzero(con.query::<CycleCount>().ok().and_then(|v| v.first().map(|d| d.cycle_count))),
    }
}
