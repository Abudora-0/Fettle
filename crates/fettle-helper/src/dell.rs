//! Dell BIOS charge settings through root\dcim\sysman. Needs admin.
//!
//! Verified on a Latitude 3400: PrimaryBattChargeCfg is an enumeration
//! (Adaptive, Standard, Express, PrimAcUse, Custom), and the custom thresholds are two
//! separate integers, CustomChargeStart and CustomChargeStop, each 50..=100.

use fettle_proto::{ChargeLimit, ChargeLimitInfo, HelperError};
use serde::{Deserialize, Serialize};
use wmi::WMIConnection;

const NS_ATTRS: &str = r"root\dcim\sysman\biosattributes";
const NS_SECURITY: &str = r"root\dcim\sysman\wmisecurity";
const CFG: &str = "PrimaryBattChargeCfg";
const START: &str = "CustomChargeStart";
const STOP: &str = "CustomChargeStop";
/// Dell requires stop to be at least 5 above start.
pub const MIN_GAP: u8 = 5;

#[derive(Deserialize)]
#[serde(rename = "EnumerationAttribute", rename_all = "PascalCase")]
struct EnumAttr {
    current_value: String,
    possible_value: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename = "IntegerAttribute", rename_all = "PascalCase")]
struct IntAttr {
    attribute_name: String,
    current_value: i64,
    lower_bound: Option<i64>,
    upper_bound: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename = "PasswordObject", rename_all = "PascalCase")]
struct PasswordObject {
    name_id: String,
    is_password_set: u32,
}

#[derive(Deserialize)]
#[serde(rename = "BIOSAttributeInterface")]
struct Bai {
    #[serde(rename = "__Path")]
    path: String,
}

#[allow(non_snake_case)]
#[derive(Serialize)]
struct SetAttributeIn {
    SecType: u32,
    SecHndCount: u32,
    SecHandle: Option<Vec<u8>>,
    AttributeName: String,
    AttributeValue: String,
}

#[allow(non_snake_case)]
#[derive(Deserialize)]
struct SetAttributeOut {
    Status: u32,
}

fn failed(e: impl std::fmt::Display) -> HelperError {
    HelperError::Failed { message: e.to_string() }
}

/// WBEM_E_ACCESS_DENIED: the helper was started without admin rights.
const ACCESS_DENIED: i32 = 0x8004_1003_u32 as i32;

fn wmi_failed(e: wmi::WMIError) -> HelperError {
    match e {
        wmi::WMIError::HResultError { hres } if hres == ACCESS_DENIED => {
            failed("reading the BIOS settings needs administrator rights")
        }
        e => failed(e),
    }
}

fn connect(ns: &str) -> Result<WMIConnection, HelperError> {
    WMIConnection::with_namespace_path(ns).map_err(|e| HelperError::NotSupported {
        reason: format!("Dell BIOS WMI is not available ({e})"),
    })
}

pub fn read() -> Result<ChargeLimitInfo, HelperError> {
    read_raw().map(|(info, _)| info)
}

/// Also returns the stored custom start, which the BIOS keeps even in other modes.
fn read_raw() -> Result<(ChargeLimitInfo, u8), HelperError> {
    let con = connect(NS_ATTRS)?;
    let cfg: Vec<EnumAttr> = con
        .raw_query(format!(
            "SELECT CurrentValue, PossibleValue FROM EnumerationAttribute WHERE AttributeName = '{CFG}'"
        ))
        .map_err(wmi_failed)?;
    let cfg = cfg.into_iter().next().ok_or_else(|| HelperError::NotSupported {
        reason: "this BIOS has no Primary Battery Charge Configuration".into(),
    })?;

    let ints: Vec<IntAttr> = con
        .raw_query(format!(
            "SELECT AttributeName, CurrentValue, LowerBound, UpperBound FROM IntegerAttribute \
             WHERE AttributeName = '{START}' OR AttributeName = '{STOP}'"
        ))
        .map_err(wmi_failed)?;
    let find = |name: &str| ints.iter().find(|i| i.attribute_name == name);
    let start = find(START);
    let stop = find(STOP);

    let clamp = |v: i64| v.clamp(0, 100) as u8;
    let bounds = |a: Option<&IntAttr>, fallback: (u8, u8)| {
        a.map(|a| (clamp(a.lower_bound.unwrap_or(fallback.0 as i64)), clamp(a.upper_bound.unwrap_or(fallback.1 as i64))))
            .unwrap_or(fallback)
    };

    let stored_start = start.map(|s| clamp(s.current_value)).unwrap_or(50);
    let limit = from_bios(
        &cfg.current_value,
        stored_start,
        stop.map(|s| clamp(s.current_value)).unwrap_or(100),
    )
    .ok_or_else(|| failed(format!("unknown charge mode {}", cfg.current_value)))?;

    let info = ChargeLimitInfo {
        limit,
        modes: cfg.possible_value.unwrap_or_default().iter().filter_map(|m| mode_name(m)).map(String::from).collect(),
        start_bounds: bounds(start, (50, 95)),
        stop_bounds: bounds(stop, (55, 100)),
        min_gap: MIN_GAP,
    };
    Ok((info, stored_start))
}

pub fn write(limit: ChargeLimit) -> Result<ChargeLimitInfo, HelperError> {
    let (before, stored_start) = read_raw()?;
    validate(&limit, &before)?;
    if admin_password_set() {
        return Err(HelperError::BiosPasswordRequired);
    }

    let con = connect(NS_ATTRS)?;
    let bai: Vec<Bai> = con.raw_query("SELECT __Path FROM BIOSAttributeInterface").map_err(wmi_failed)?;
    let path = bai.into_iter().next().ok_or_else(|| failed("BIOSAttributeInterface not found"))?.path;

    for (name, value) in plan_writes(&before.limit, stored_start, &limit) {
        set_attribute(&con, &path, name, &value)?;
    }

    let after = read()?;
    if after.limit != limit {
        return Err(failed("the BIOS accepted the change but still reports the old value"));
    }
    Ok(after)
}

/// Attribute writes in an order where every intermediate state keeps stop - start >= MIN_GAP.
pub fn plan_writes(current: &ChargeLimit, stored_start: u8, next: &ChargeLimit) -> Vec<(&'static str, String)> {
    let ChargeLimit::Custom { start, stop } = *next else {
        return vec![(CFG, to_bios(next).to_string())];
    };
    let cur_start = match *current {
        ChargeLimit::Custom { start, .. } => start,
        _ => stored_start,
    };
    let mut writes = if stop >= cur_start.saturating_add(MIN_GAP) {
        vec![(STOP, stop.to_string()), (START, start.to_string())]
    } else {
        vec![(START, start.to_string()), (STOP, stop.to_string())]
    };
    if !matches!(current, ChargeLimit::Custom { .. }) {
        writes.push((CFG, "Custom".into()));
    }
    writes
}

pub fn validate(limit: &ChargeLimit, info: &ChargeLimitInfo) -> Result<(), HelperError> {
    let mode = match limit {
        ChargeLimit::Standard => "standard",
        ChargeLimit::Express => "express",
        ChargeLimit::PrimarilyAc => "primarilyAc",
        ChargeLimit::Adaptive => "adaptive",
        ChargeLimit::Custom { .. } => "custom",
    };
    if !info.modes.is_empty() && !info.modes.iter().any(|m| m == mode) {
        return Err(HelperError::OutOfRange { message: format!("this BIOS does not offer {mode}") });
    }
    if let ChargeLimit::Custom { start, stop } = *limit {
        let (s0, s1) = info.start_bounds;
        let (t0, t1) = info.stop_bounds;
        if !(s0..=s1).contains(&start) {
            return Err(HelperError::OutOfRange { message: format!("start must be {s0} to {s1}") });
        }
        if !(t0..=t1).contains(&stop) {
            return Err(HelperError::OutOfRange { message: format!("stop must be {t0} to {t1}") });
        }
        if stop < start.saturating_add(info.min_gap) {
            return Err(HelperError::OutOfRange { message: format!("stop must be at least {} above start", info.min_gap) });
        }
    }
    Ok(())
}

fn set_attribute(con: &WMIConnection, path: &str, name: &str, value: &str) -> Result<(), HelperError> {
    let input = SetAttributeIn {
        SecType: 0,
        SecHndCount: 0,
        SecHandle: None,
        AttributeName: name.into(),
        AttributeValue: value.into(),
    };
    let out: SetAttributeOut = con.exec_instance_method::<Bai, _>(path, "SetAttribute", input).map_err(wmi_failed)?;
    match out.Status {
        0 => Ok(()),
        3 => Err(HelperError::BiosPasswordRequired),
        code => Err(failed(format!("BIOS refused {name}={value} ({})", status_text(code)))),
    }
}

fn status_text(code: u32) -> &'static str {
    match code {
        1 => "failed",
        2 => "invalid parameter",
        4 => "not supported",
        5 => "memory error",
        6 => "protocol error",
        _ => "unknown error",
    }
}

fn admin_password_set() -> bool {
    WMIConnection::with_namespace_path(NS_SECURITY)
        .and_then(|c| c.raw_query::<PasswordObject>("SELECT NameId, IsPasswordSet FROM PasswordObject"))
        .map(|rows| rows.iter().any(|p| p.name_id == "Admin" && p.is_password_set == 1))
        .unwrap_or(false)
}

fn from_bios(value: &str, start: u8, stop: u8) -> Option<ChargeLimit> {
    Some(match value {
        "Standard" => ChargeLimit::Standard,
        "Express" => ChargeLimit::Express,
        "PrimAcUse" => ChargeLimit::PrimarilyAc,
        "Adaptive" => ChargeLimit::Adaptive,
        "Custom" => ChargeLimit::Custom { start, stop },
        _ => return None,
    })
}

fn to_bios(limit: &ChargeLimit) -> &'static str {
    match limit {
        ChargeLimit::Standard => "Standard",
        ChargeLimit::Express => "Express",
        ChargeLimit::PrimarilyAc => "PrimAcUse",
        ChargeLimit::Adaptive => "Adaptive",
        ChargeLimit::Custom { .. } => "Custom",
    }
}

fn mode_name(bios: &str) -> Option<&'static str> {
    Some(match bios {
        "Standard" => "standard",
        "Express" => "express",
        "PrimAcUse" => "primarilyAc",
        "Adaptive" => "adaptive",
        "Custom" => "custom",
        _ => return None,
    })
}

/// Read only report used during the M0 spike.
pub fn probe() {
    match read() {
        Ok(info) => println!("{}", serde_json::to_string_pretty(&info).unwrap_or_default()),
        Err(e) => println!("read failed: {e}"),
    }
    println!("admin password set: {}", admin_password_set());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> ChargeLimitInfo {
        ChargeLimitInfo {
            limit: ChargeLimit::Custom { start: 50, stop: 85 },
            modes: ["adaptive", "standard", "express", "primarilyAc", "custom"].map(String::from).to_vec(),
            start_bounds: (50, 100),
            stop_bounds: (50, 100),
            min_gap: MIN_GAP,
        }
    }

    #[test]
    fn validation_uses_live_bounds() {
        let i = info();
        assert!(validate(&ChargeLimit::Custom { start: 50, stop: 80 }, &i).is_ok());
        assert!(validate(&ChargeLimit::Custom { start: 40, stop: 80 }, &i).is_err());
        assert!(validate(&ChargeLimit::Custom { start: 78, stop: 80 }, &i).is_err());
        assert!(validate(&ChargeLimit::Custom { start: 60, stop: 101 }, &i).is_err());
        assert!(validate(&ChargeLimit::Adaptive, &i).is_ok());
    }

    #[test]
    fn mode_must_be_offered() {
        let mut i = info();
        i.modes.retain(|m| m != "express");
        assert!(validate(&ChargeLimit::Express, &i).is_err());
    }

    #[test]
    fn raising_writes_stop_first() {
        let w = plan_writes(&ChargeLimit::Custom { start: 50, stop: 60 }, 50, &ChargeLimit::Custom { start: 70, stop: 90 });
        assert_eq!(w, vec![(STOP, "90".to_string()), (START, "70".to_string())]);
    }

    #[test]
    fn lowering_writes_start_first() {
        let w = plan_writes(&ChargeLimit::Custom { start: 80, stop: 95 }, 80, &ChargeLimit::Custom { start: 50, stop: 60 });
        assert_eq!(w, vec![(START, "50".to_string()), (STOP, "60".to_string())]);
    }

    #[test]
    fn switching_to_custom_sets_mode_last() {
        let w = plan_writes(&ChargeLimit::Standard, 50, &ChargeLimit::Custom { start: 50, stop: 80 });
        assert_eq!(w.last().unwrap(), &(CFG, "Custom".to_string()));
    }

    #[test]
    fn stored_start_counts_outside_custom_mode() {
        let w = plan_writes(&ChargeLimit::Standard, 90, &ChargeLimit::Custom { start: 50, stop: 60 });
        assert_eq!(&w[..2], &[(START, "50".to_string()), (STOP, "60".to_string())]);
    }

    #[test]
    fn plain_modes_write_one_value() {
        assert_eq!(plan_writes(&ChargeLimit::Standard, 50, &ChargeLimit::PrimarilyAc), vec![(CFG, "PrimAcUse".to_string())]);
    }

    #[test]
    fn bios_names_round_trip() {
        assert_eq!(from_bios("PrimAcUse", 50, 80), Some(ChargeLimit::PrimarilyAc));
        assert_eq!(from_bios("Custom", 50, 85), Some(ChargeLimit::Custom { start: 50, stop: 85 }));
        assert_eq!(from_bios("Bogus", 50, 85), None);
    }
}
