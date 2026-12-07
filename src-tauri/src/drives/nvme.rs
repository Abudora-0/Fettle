//! NVMe SMART / Health Information log page (log identifier 02h), 512 bytes.

use super::{thousands, SmartRow};

#[derive(Debug, Default, PartialEq)]
pub struct Health {
    pub critical_warning: u8,
    pub temperature_c: Option<u8>,
    pub available_spare: u8,
    pub spare_threshold: u8,
    pub percentage_used: u8,
    pub data_units_read: u64,
    pub data_units_written: u64,
    pub power_cycles: u64,
    pub power_on_hours: u64,
    pub unsafe_shutdowns: u64,
    pub media_errors: u64,
    pub error_log_entries: u64,
}

/// The log stores 128 bit counters. Anything past u64 is not a real drive.
fn counter(log: &[u8], at: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&log[at..at + 8]);
    u64::from_le_bytes(b)
}

pub fn parse(log: &[u8]) -> Option<Health> {
    if log.len() < 512 {
        return None;
    }
    let kelvin = u16::from_le_bytes([log[1], log[2]]);
    Some(Health {
        critical_warning: log[0],
        temperature_c: kelvin.checked_sub(273).and_then(|c| u8::try_from(c).ok()).filter(|c| (1..=120).contains(c)),
        available_spare: log[3],
        spare_threshold: log[4],
        percentage_used: log[5],
        data_units_read: counter(log, 32),
        data_units_written: counter(log, 48),
        power_cycles: counter(log, 112),
        power_on_hours: counter(log, 128),
        unsafe_shutdowns: counter(log, 144),
        media_errors: counter(log, 160),
        error_log_entries: counter(log, 176),
    })
}

/// What a critical warning bit means, in plain words.
pub fn warning_text(bits: u8) -> Option<&'static str> {
    [
        (0x01, "spare space is running out"),
        (0x02, "it is too hot or too cold"),
        (0x04, "its reliability is degraded"),
        (0x08, "it has switched to read only"),
        (0x10, "its power loss backup failed"),
    ]
    .into_iter()
    .find(|(bit, _)| bits & bit != 0)
    .map(|(_, text)| text)
}

/// One data unit is 1000 blocks of 512 bytes.
fn data_units(units: u64) -> String {
    let tb = units as f64 * 512_000.0 / 1e12;
    if tb >= 1.0 {
        format!("{tb:.1} TB")
    } else {
        format!("{:.0} GB", tb * 1000.0)
    }
}

pub fn rows(h: &Health) -> Vec<SmartRow> {
    let row = |id: u8, name: &str, raw: String, flagged: bool| SmartRow {
        id: format!("{id:02X}"),
        name: name.to_string(),
        value: None,
        worst: None,
        limit: None,
        raw,
        flagged,
    };
    vec![
        row(0x01, "Critical warning", format!("0x{:02X}", h.critical_warning), h.critical_warning != 0),
        row(
            0x02,
            "Temperature",
            h.temperature_c.map_or("n/a".into(), |t| format!("{t} °C")),
            h.temperature_c.is_some_and(|t| t > 60),
        ),
        SmartRow {
            value: Some(h.available_spare),
            limit: Some(h.spare_threshold),
            ..row(0x03, "Available spare", format!("{}%", h.available_spare), h.available_spare < h.spare_threshold)
        },
        row(0x05, "Percentage used", format!("{}%", h.percentage_used), h.percentage_used > 90),
        row(0x06, "Data read", data_units(h.data_units_read), false),
        row(0x07, "Data written", data_units(h.data_units_written), false),
        row(0x0b, "Power cycles", thousands(h.power_cycles), false),
        row(0x0c, "Power-on hours", thousands(h.power_on_hours), false),
        row(0x0d, "Unsafe shutdowns", thousands(h.unsafe_shutdowns), false),
        row(0x0e, "Media errors", thousands(h.media_errors), h.media_errors > 0),
        row(0x0f, "Error log entries", thousands(h.error_log_entries), false),
    ]
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn log(warning: u8, kelvin: u16, used: u8, hours: u64) -> Vec<u8> {
        let mut log = vec![0u8; 512];
        log[0] = warning;
        log[1..3].copy_from_slice(&kelvin.to_le_bytes());
        log[3] = 100;
        log[4] = 10;
        log[5] = used;
        log[48..56].copy_from_slice(&40_000_000u64.to_le_bytes());
        log[128..136].copy_from_slice(&hours.to_le_bytes());
        log
    }

    #[test]
    fn parses_a_health_log() {
        let h = parse(&log(0, 314, 4, 6210)).unwrap();
        assert_eq!(h.temperature_c, Some(41));
        assert_eq!(h.percentage_used, 4);
        assert_eq!(h.power_on_hours, 6210);
        assert_eq!((h.available_spare, h.spare_threshold), (100, 10));

        let r = rows(&h);
        assert_eq!(r[1].raw, "41 °C");
        assert_eq!(r[5].raw, "20.5 TB");
        assert_eq!(r[7].raw, "6,210");
        assert!(r.iter().all(|r| !r.flagged));
    }

    #[test]
    fn warnings_are_flagged_and_named() {
        let h = parse(&log(0x04, 340, 95, 1)).unwrap();
        let r = rows(&h);
        assert!(r[0].flagged && r[1].flagged && r[3].flagged);
        assert_eq!(warning_text(h.critical_warning), Some("its reliability is degraded"));
        assert_eq!(warning_text(0), None);
    }

    #[test]
    fn short_logs_and_zero_kelvin_are_unknown() {
        assert_eq!(parse(&[0u8; 100]), None);
        assert_eq!(parse(&log(0, 0, 0, 0)).unwrap().temperature_c, None);
    }
}
