//! ATA SMART: the 512 byte READ DATA and READ THRESHOLDS sectors the helper returns.

use super::{thousands, SmartRow};

#[derive(Debug, Clone, PartialEq)]
pub struct Attr {
    pub id: u8,
    /// Bit 0 of the flags: crossing the threshold predicts failure.
    pub prefail: bool,
    pub value: u8,
    pub worst: u8,
    pub threshold: Option<u8>,
    /// The 6 raw bytes, little endian.
    pub raw: u64,
}

impl Attr {
    /// Vendors pack extra data in the upper raw bytes of counters, the low 4 bytes are the count.
    fn count(&self) -> u64 {
        self.raw & 0xffff_ffff
    }

    fn crossed(&self) -> bool {
        self.threshold.is_some_and(|t| t > 0 && self.value <= t)
    }
}

/// 30 entries of 12 bytes start at offset 2 in both sectors.
fn entries(buf: &[u8]) -> &[[u8; 12]] {
    buf.get(2..362).map_or(&[], |b| b.as_chunks::<12>().0)
}

pub fn parse(data: &[u8], thresholds: Option<&[u8]>) -> Vec<Attr> {
    let limits = thresholds.map(entries).unwrap_or_default();
    entries(data)
        .iter()
        .filter(|e| e[0] != 0)
        .map(|e| {
            let mut raw = [0u8; 8];
            raw[..6].copy_from_slice(&e[5..11]);
            Attr {
                id: e[0],
                prefail: e[1] & 1 != 0,
                value: e[3],
                worst: e[4],
                threshold: limits.iter().find(|t| t[0] == e[0]).map(|t| t[1]),
                raw: u64::from_le_bytes(raw),
            }
        })
        .collect()
}

#[derive(Debug, Default, PartialEq)]
pub struct Facts {
    pub temperature_c: Option<u8>,
    pub power_on_hours: Option<u64>,
    pub reallocated: Option<u64>,
    pub pending: Option<u64>,
    /// Share of rated life used, from the SSD life attributes.
    pub wear_pct: Option<u8>,
    pub failed: bool,
}

fn find(attrs: &[Attr], id: u8) -> Option<&Attr> {
    attrs.iter().find(|a| a.id == id)
}

/// Temperature attributes keep the current value in the lowest raw byte.
fn temperature(a: &Attr) -> Option<u8> {
    let t = (a.raw & 0xff) as u8;
    (1..=120).contains(&t).then_some(t)
}

pub fn facts(attrs: &[Attr], passed: Option<bool>) -> Facts {
    let temperature_c = find(attrs, 0xc2).and_then(temperature).or_else(|| find(attrs, 0xbe).and_then(temperature));
    // Wear leveling count (Samsung), media wearout indicator (Intel), SSD life left: normalized life remaining.
    let wear_pct = [0xb1, 0xe9, 0xe7]
        .into_iter()
        .find_map(|id| find(attrs, id))
        .filter(|a| a.value <= 100)
        .map(|a| 100 - a.value);
    // RETURN STATUS is the drive's own verdict. Without it, fall back to the same rule it uses.
    let failed = match passed {
        Some(p) => !p,
        None => attrs.iter().any(|a| a.prefail && a.crossed()),
    };
    Facts {
        temperature_c,
        power_on_hours: find(attrs, 0x09).map(Attr::count),
        reallocated: find(attrs, 0x05).map(Attr::count),
        pending: find(attrs, 0xc5).map(Attr::count),
        wear_pct,
        failed,
    }
}

pub fn rows(attrs: &[Attr]) -> Vec<SmartRow> {
    attrs
        .iter()
        .map(|a| {
            let is_temp = matches!(a.id, 0xbe | 0xc2);
            let raw = if is_temp { temperature(a).map(u64::from).unwrap_or(a.raw) } else { a.raw };
            // Sector and uncorrectable error counters should stay at 0 for a whole drive's life.
            let flagged = a.crossed()
                || (matches!(a.id, 0x05 | 0xbb | 0xc5 | 0xc6) && a.count() > 0)
                || (is_temp && temperature(a).is_some_and(|t| t > 60));
            SmartRow {
                id: format!("{:02X}", a.id),
                name: name(a.id).to_string(),
                value: Some(a.value),
                worst: Some(a.worst),
                limit: a.threshold,
                raw: thousands(raw),
                flagged,
            }
        })
        .collect()
}

pub fn name(id: u8) -> &'static str {
    match id {
        0x01 => "Read error rate",
        0x02 => "Throughput performance",
        0x03 => "Spin-up time",
        0x04 => "Start/stop count",
        0x05 => "Reallocated sectors",
        0x07 => "Seek error rate",
        0x08 => "Seek time performance",
        0x09 => "Power-on hours",
        0x0a => "Spin retry count",
        0x0b => "Calibration retries",
        0x0c => "Power cycles",
        0xaa => "Available reserved space",
        0xab => "Program fail count",
        0xac => "Erase fail count",
        0xad => "Wear leveling count",
        0xae => "Unexpected power loss",
        0xb1 => "Wear leveling count",
        0xb3 => "Used reserved blocks",
        0xb4 => "Unused reserved blocks",
        0xb5 => "Program fail count",
        0xb6 => "Erase fail count",
        0xb7 => "Runtime bad blocks",
        0xb8 => "End-to-end errors",
        0xbb => "Reported uncorrectable",
        0xbc => "Command timeouts",
        0xbe => "Airflow temperature",
        0xbf => "Shock events",
        0xc0 => "Power-off retracts",
        0xc1 => "Load cycles",
        0xc2 => "Temperature",
        0xc3 => "Hardware ECC recovered",
        0xc4 => "Reallocation events",
        0xc5 => "Current pending sectors",
        0xc6 => "Offline uncorrectable",
        0xc7 => "Interface CRC errors",
        0xe7 => "SSD life left",
        0xe8 => "Available reserved space",
        0xe9 => "Media wearout indicator",
        0xeb => "Power loss protection",
        0xf1 => "Total LBAs written",
        0xf2 => "Total LBAs read",
        _ => "Vendor specific",
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Builds a READ DATA sector from (id, flags, value, worst, raw).
    pub fn data(attrs: &[(u8, u16, u8, u8, u64)]) -> Vec<u8> {
        let mut buf = vec![0u8; 512];
        for (i, &(id, flags, value, worst, raw)) in attrs.iter().enumerate() {
            let e = &mut buf[2 + i * 12..14 + i * 12];
            e[0] = id;
            e[1..3].copy_from_slice(&flags.to_le_bytes());
            e[3] = value;
            e[4] = worst;
            e[5..11].copy_from_slice(&raw.to_le_bytes()[..6]);
        }
        buf
    }

    pub fn thresholds(limits: &[(u8, u8)]) -> Vec<u8> {
        let mut buf = vec![0u8; 512];
        for (i, &(id, t)) in limits.iter().enumerate() {
            buf[2 + i * 12] = id;
            buf[3 + i * 12] = t;
        }
        buf
    }

    #[test]
    fn parses_the_design_example() {
        let d = data(&[
            (0x05, 0x33, 96, 96, 24),
            (0x09, 0x32, 79, 79, 18420),
            (0xbe, 0x22, 53, 48, 0x2d_1f_2f), // 47 now, min and max packed above
            (0xc5, 0x12, 99, 99, 8),
        ]);
        let t = thresholds(&[(0x05, 36), (0x09, 0), (0xbe, 45), (0xc5, 0)]);
        let attrs = parse(&d, Some(&t));
        assert_eq!(attrs.len(), 4);
        assert_eq!(attrs[0], Attr { id: 5, prefail: true, value: 96, worst: 96, threshold: Some(36), raw: 24 });

        let f = facts(&attrs, Some(true));
        assert_eq!(f.temperature_c, Some(47));
        assert_eq!(f.power_on_hours, Some(18420));
        assert_eq!((f.reallocated, f.pending), (Some(24), Some(8)));
        assert!(!f.failed);

        let r = rows(&attrs);
        assert_eq!((r[0].id.as_str(), r[0].name.as_str(), r[0].flagged), ("05", "Reallocated sectors", true));
        assert_eq!((r[2].raw.as_str(), r[2].flagged), ("47", false));
        assert!(r[3].flagged);
        assert!(!r[1].flagged);
    }

    #[test]
    fn packed_counters_use_the_low_bytes() {
        let attrs = parse(&data(&[(0x09, 0x32, 99, 99, 0x0001_0000_1234)]), None);
        assert_eq!(facts(&attrs, None).power_on_hours, Some(0x1234));
    }

    #[test]
    fn a_crossed_prefail_threshold_fails_without_return_status() {
        let attrs = parse(&data(&[(0x05, 0x33, 30, 30, 900)]), Some(&thresholds(&[(0x05, 36)])));
        assert!(facts(&attrs, None).failed);
        assert!(facts(&attrs, Some(false)).failed);
        // The drive's own verdict wins when it has one.
        assert!(!facts(&attrs, Some(true)).failed);
    }

    #[test]
    fn ssd_life_attributes_become_wear() {
        let attrs = parse(&data(&[(0xb1, 0x13, 92, 92, 120)]), None);
        assert_eq!(facts(&attrs, Some(true)).wear_pct, Some(8));
    }

    fn fixture(name: &str) -> Vec<u8> {
        let path = format!("{}/src/drives/testdata/{name}.hex", env!("CARGO_MANIFEST_DIR"));
        fettle_proto::from_hex(std::fs::read_to_string(path).unwrap().trim()).unwrap()
    }

    /// Real sectors from the owner's laptop (Dell OEM Samsung SSD, D:).
    #[test]
    fn real_samsung_ssd() {
        let attrs = parse(&fixture("samsung-pm-data"), Some(&fixture("samsung-pm-thresholds")));
        assert_eq!(attrs.len(), 23);
        let f = facts(&attrs, Some(true));
        assert_eq!(
            f,
            Facts { temperature_c: Some(24), power_on_hours: Some(26352), wear_pct: Some(24), ..Default::default() }
        );
        assert!(rows(&attrs).iter().all(|r| !r.flagged));
    }

    /// Real sectors from the owner's laptop (SK hynix SSD, C:): worn, with one uncorrectable error.
    #[test]
    fn real_hynix_ssd() {
        let attrs = parse(&fixture("hynix-data"), Some(&fixture("hynix-thresholds")));
        let f = facts(&attrs, Some(true));
        assert_eq!(
            f,
            Facts {
                temperature_c: Some(35),
                power_on_hours: Some(7240),
                reallocated: Some(0),
                wear_pct: Some(82),
                ..Default::default()
            }
        );
        let r = rows(&attrs);
        let flagged: Vec<_> = r.iter().filter(|r| r.flagged).map(|r| r.id.as_str()).collect();
        assert_eq!(flagged, ["BB"]);
        assert_eq!(r.iter().find(|r| r.id == "C2").unwrap().raw, "35");
    }

    #[test]
    fn short_or_empty_sectors_parse_to_nothing() {
        assert!(parse(&[0u8; 10], None).is_empty());
        assert!(parse(&[0u8; 512], None).is_empty());
    }
}
