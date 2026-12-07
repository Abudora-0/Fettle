//! Dell "Primary Battery Charge Configuration".
//! Path 1: root\dcim\sysman\biosattributes (needs admin, read and write via the helper).
//! Path 2: Dell Command | Configure, cctk.exe --PrimaryBattChargeCfg=Custom:<start>-<stop>.

use std::path::PathBuf;

use fettle_proto::ChargeLimit;
use wmi::WMIConnection;

use super::{ChargeLimitProvider, Support};

pub struct DellProvider;

/// Dell documents custom start 50..=95 and stop 55..=100, with stop at least 5 above start.
pub const START_RANGE: (u8, u8) = (50, 95);
pub const STOP_RANGE: (u8, u8) = (55, 100);

impl ChargeLimitProvider for DellProvider {
    fn detect(&self) -> Support {
        if sysman_present() {
            return Support::NeedsHelper { vendor: "Dell".into(), method: "BIOS WMI".into() };
        }
        if cctk_path().is_some() {
            return Support::NeedsHelper { vendor: "Dell".into(), method: "Dell Command Configure".into() };
        }
        Support::NotSupported { reason: "Dell BIOS WMI and Dell Command Configure were not found".into() }
    }

    fn get(&self) -> Result<ChargeLimit, String> {
        Err("reading the Dell setting needs the helper".into())
    }

    fn set(&self, limit: ChargeLimit) -> Result<(), String> {
        validate(&limit)?;
        Err("writing the Dell setting needs the helper".into())
    }
}

/// The namespace itself is visible to normal users even though its classes are not.
fn sysman_present() -> bool {
    WMIConnection::with_namespace_path(r"root\dcim\sysman\biosattributes").is_ok()
}

pub fn cctk_path() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files (x86)\Dell\Command Configure\X86_64\cctk.exe",
        r"C:\Program Files\Dell\Command Configure\X86_64\cctk.exe",
    ];
    candidates.iter().map(PathBuf::from).find(|p| p.is_file())
}

pub fn validate(limit: &ChargeLimit) -> Result<(), String> {
    if let ChargeLimit::Custom { start, stop } = *limit {
        if !(START_RANGE.0..=START_RANGE.1).contains(&start) {
            return Err(format!("start must be {} to {}", START_RANGE.0, START_RANGE.1));
        }
        if !(STOP_RANGE.0..=STOP_RANGE.1).contains(&stop) {
            return Err(format!("stop must be {} to {}", STOP_RANGE.0, STOP_RANGE.1));
        }
        if stop < start + 5 {
            return Err("stop must be at least 5 above start".into());
        }
    }
    Ok(())
}

/// Value string for the PrimaryBattChargeCfg attribute and for cctk.
pub fn to_bios_value(limit: &ChargeLimit) -> String {
    match *limit {
        ChargeLimit::Off | ChargeLimit::Standard => "Standard".into(),
        ChargeLimit::Express => "Express".into(),
        ChargeLimit::PrimarilyAc => "PrimAcUse".into(),
        ChargeLimit::Adaptive => "Adaptive".into(),
        ChargeLimit::Custom { start, stop } => format!("Custom:{start}-{stop}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_ranges_are_checked() {
        assert!(validate(&ChargeLimit::Custom { start: 50, stop: 80 }).is_ok());
        assert!(validate(&ChargeLimit::Custom { start: 40, stop: 80 }).is_err());
        assert!(validate(&ChargeLimit::Custom { start: 78, stop: 80 }).is_err());
        assert!(validate(&ChargeLimit::Custom { start: 50, stop: 101 }).is_err());
    }

    #[test]
    fn bios_values() {
        assert_eq!(to_bios_value(&ChargeLimit::Custom { start: 50, stop: 80 }), "Custom:50-80");
        assert_eq!(to_bios_value(&ChargeLimit::Adaptive), "Adaptive");
    }
}
