//! root\Microsoft\Windows\Storage: physical disks and reliability counters.

use serde::{Deserialize, Serialize};
use wmi::WMIConnection;

#[derive(Deserialize, Debug)]
#[serde(rename = "MSFT_PhysicalDisk", rename_all = "PascalCase")]
struct PhysicalDiskRow {
    device_id: String,
    friendly_name: Option<String>,
    serial_number: Option<String>,
    media_type: Option<u16>,
    bus_type: Option<u16>,
    health_status: Option<u16>,
    size: Option<u64>,
}

#[derive(Deserialize, Debug)]
#[serde(rename = "MSFT_StorageReliabilityCounter", rename_all = "PascalCase")]
struct ReliabilityRow {
    device_id: String,
    temperature: Option<u8>,
    temperature_max: Option<u8>,
    wear: Option<u8>,
    power_on_hours: Option<u32>,
    read_errors_total: Option<u64>,
    read_errors_uncorrected: Option<u64>,
    write_errors_total: Option<u64>,
    write_errors_uncorrected: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PhysicalDisk {
    pub disk_number: u32,
    pub name: String,
    #[serde(skip)]
    pub serial: String,
    pub media: &'static str,
    pub bus: &'static str,
    /// Windows' own verdict: Healthy, Warning, Unhealthy or Unknown.
    pub os_health: &'static str,
    pub size_bytes: Option<u64>,
    pub reliability: Option<Reliability>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Reliability {
    pub temperature_c: Option<u8>,
    pub temperature_max_c: Option<u8>,
    /// Percentage used for SSDs, 0 when the drive does not report it.
    pub wear_pct: Option<u8>,
    pub power_on_hours: Option<u32>,
    pub read_errors_uncorrected: Option<u64>,
    pub write_errors_uncorrected: Option<u64>,
}

impl PhysicalDisk {
    /// Stable name for remembering a drive across restarts and replugs.
    pub fn key(&self) -> String {
        if self.serial.is_empty() { self.name.clone() } else { format!("{} {}", self.name, self.serial) }
    }
}

pub fn physical_disks() -> wmi::WMIResult<Vec<PhysicalDisk>> {
    let con = WMIConnection::with_namespace_path(r"root\Microsoft\Windows\Storage")?;
    let disks: Vec<PhysicalDiskRow> = con.query()?;
    // Usually access denied for normal users, which is fine: the helper fills it later.
    let counters: Vec<ReliabilityRow> = con.query().unwrap_or_default();

    Ok(disks
        .into_iter()
        .filter_map(|d| {
            let disk_number = d.device_id.parse().ok()?;
            let reliability = counters.iter().find(|c| c.device_id == d.device_id).map(|c| Reliability {
                temperature_c: c.temperature.filter(|t| *t > 0),
                temperature_max_c: c.temperature_max.filter(|t| *t > 0),
                wear_pct: c.wear,
                power_on_hours: c.power_on_hours.filter(|h| *h > 0),
                read_errors_uncorrected: c.read_errors_uncorrected.or(c.read_errors_total.map(|_| 0)),
                write_errors_uncorrected: c.write_errors_uncorrected.or(c.write_errors_total.map(|_| 0)),
            });
            Some(PhysicalDisk {
                disk_number,
                name: d.friendly_name.unwrap_or_default().trim().to_string(),
                serial: d.serial_number.unwrap_or_default().trim().to_string(),
                media: media_name(d.media_type.unwrap_or(0)),
                bus: bus_name(d.bus_type.unwrap_or(0)),
                os_health: health_name(d.health_status.unwrap_or(3)),
                size_bytes: d.size,
                reliability,
            })
        })
        .collect())
}

fn media_name(v: u16) -> &'static str {
    match v {
        3 => "HDD",
        4 => "SSD",
        5 => "SCM",
        _ => "Unknown",
    }
}

fn bus_name(v: u16) -> &'static str {
    match v {
        3 => "ATA",
        7 => "USB",
        8 => "RAID",
        10 => "SAS",
        11 => "SATA",
        12 => "SD",
        13 => "MMC",
        17 => "NVMe",
        _ => "Other",
    }
}

fn health_name(v: u16) -> &'static str {
    match v {
        0 => "Healthy",
        1 => "Warning",
        2 => "Unhealthy",
        _ => "Unknown",
    }
}
