//! One battery sample a day in %APPDATA%\fettle\history.json, kept for 24 months.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::BatterySnapshot;
use crate::config;

const KEEP_DAYS: i64 = 731;
/// The wear trend means little over less than a month.
const MIN_TREND_DAYS: i64 = 30;
const DAYS_PER_MONTH: f64 = 30.44;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

impl Date {
    pub fn today() -> Self {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        Self { y: t.wYear as i32, m: t.wMonth as u32, d: t.wDay as u32 }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let mut it = s.splitn(3, '-');
        let y = it.next()?.parse().ok()?;
        let m = it.next()?.parse().ok()?;
        let d = it.next()?.parse().ok()?;
        ((1..=12).contains(&m) && (1..=31).contains(&d)).then_some(Self { y, m, d })
    }

    /// Days since 1970-01-01 (Howard Hinnant's days_from_civil).
    pub fn days(self) -> i64 {
        let y = if self.m <= 2 { self.y - 1 } else { self.y } as i64;
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = self.m as i64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + self.d as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    fn month_index(self) -> i32 {
        self.y * 12 + self.m as i32 - 1
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub date: String,
    pub full_mwh: u32,
    pub design_mwh: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycles: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct History {
    /// Design capacity when fettle first saw this battery. Firmware sometimes rewrites it later.
    pub first_design_mwh: Option<u32>,
    pub samples: Vec<Sample>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DesignChange {
    pub from_mwh: u32,
    pub to_mwh: u32,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// "YYYY-MM" for each point, oldest first, with no gaps.
    pub months: Vec<String>,
    /// Average full charge capacity in each month, as % of the first design capacity.
    pub pct: Vec<f64>,
    /// Capacity lost per month in percentage points. None until there are 30 days of samples.
    pub wear_per_month: Option<f64>,
    pub design_change: Option<DesignChange>,
    pub days_recorded: usize,
}

impl History {
    /// Adds today's sample unless there is one already. Returns true when something changed.
    pub fn record(&mut self, today: Date, full_mwh: u32, design_mwh: u32, cycles: Option<u32>) -> bool {
        if full_mwh == 0 || design_mwh == 0 {
            return false;
        }
        let date = today.to_string();
        if self.samples.last().is_some_and(|s| s.date == date) {
            return false;
        }
        self.first_design_mwh.get_or_insert(design_mwh);
        self.samples.push(Sample { date, full_mwh, design_mwh, cycles });
        let oldest = today.days() - KEEP_DAYS;
        self.samples.retain(|s| Date::parse(&s.date).is_some_and(|d| d.days() >= oldest));
        true
    }

    pub fn summary(&self) -> Summary {
        let Some(base) = self.first_design_mwh.filter(|&b| b > 0) else {
            return Summary::default();
        };
        let points: Vec<(Date, f64)> = self
            .samples
            .iter()
            .filter_map(|s| Some((Date::parse(&s.date)?, s.full_mwh as f64 * 100.0 / base as f64)))
            .collect();
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return Summary::default();
        };

        let mut months = Vec::new();
        let mut pct = Vec::new();
        let mut carry = first.1;
        for idx in first.0.month_index()..=last.0.month_index() {
            let vals: Vec<f64> = points.iter().filter(|(d, _)| d.month_index() == idx).map(|p| p.1).collect();
            // Months the app did not run repeat the last known value.
            if !vals.is_empty() {
                carry = vals.iter().sum::<f64>() / vals.len() as f64;
            }
            months.push(format!("{:04}-{:02}", idx.div_euclid(12), idx.rem_euclid(12) + 1));
            pct.push(round1(carry));
        }

        let latest_design = self.samples.last().map(|s| s.design_mwh).unwrap_or(base);
        Summary {
            months,
            pct,
            wear_per_month: wear_per_month(&points),
            design_change: (latest_design != base).then_some(DesignChange { from_mwh: base, to_mwh: latest_design }),
            days_recorded: points.len(),
        }
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Least squares slope of capacity over time, as points lost per month.
fn wear_per_month(points: &[(Date, f64)]) -> Option<f64> {
    let (first, last) = (points.first()?, points.last()?);
    if last.0.days() - first.0.days() < MIN_TREND_DAYS {
        return None;
    }
    let n = points.len() as f64;
    let xs: Vec<f64> = points.iter().map(|(d, _)| d.days() as f64).collect();
    let mx = xs.iter().sum::<f64>() / n;
    let my = points.iter().map(|p| p.1).sum::<f64>() / n;
    let (mut num, mut den) = (0.0, 0.0);
    for (x, (_, y)) in xs.iter().zip(points) {
        num += (x - mx) * (y - my);
        den += (x - mx) * (x - mx);
    }
    if den == 0.0 {
        return None;
    }
    Some(round1((-num / den * DAYS_PER_MONTH).max(0.0)))
}

fn path() -> PathBuf {
    config::dir().join("history.json")
}

pub fn load() -> History {
    std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(h: &History) -> std::io::Result<()> {
    std::fs::create_dir_all(config::dir())?;
    let tmp = path().with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string(h)?)?;
    std::fs::rename(tmp, path())
}

/// Records today's sample from a snapshot if there is none yet. Cheap to call often.
pub fn record_today(snap: &BatterySnapshot) -> std::io::Result<()> {
    let (Some(full), Some(design)) = (snap.full_charge_mwh, snap.designed_mwh) else {
        return Ok(());
    };
    let mut h = load();
    if h.record(Date::today(), full, design, snap.cycle_count) {
        save(&h)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> Date {
        Date::parse(s).unwrap()
    }

    #[test]
    fn days_match_known_dates() {
        assert_eq!(date("1970-01-01").days(), 0);
        assert_eq!(date("2000-03-01").days(), 11_017);
        assert_eq!(date("2026-12-07").days() - date("2025-12-07").days(), 365);
    }

    #[test]
    fn one_sample_per_day() {
        let mut h = History::default();
        assert!(h.record(date("2026-01-01"), 30_000, 34_000, None));
        assert!(!h.record(date("2026-01-01"), 29_000, 34_000, None));
        assert!(h.record(date("2026-01-02"), 29_990, 34_000, None));
        assert_eq!(h.samples.len(), 2);
    }

    #[test]
    fn zero_readings_are_ignored() {
        let mut h = History::default();
        assert!(!h.record(date("2026-01-01"), 0, 34_000, None));
        assert!(h.samples.is_empty() && h.first_design_mwh.is_none());
    }

    #[test]
    fn old_samples_are_dropped_after_24_months() {
        let mut h = History::default();
        h.record(date("2024-01-01"), 30_000, 34_000, None);
        h.record(date("2026-03-01"), 29_000, 34_000, None);
        assert_eq!(h.samples.len(), 1);
        assert_eq!(h.first_design_mwh, Some(34_000));
    }

    #[test]
    fn months_without_samples_repeat_the_last_value() {
        let mut h = History::default();
        h.record(date("2026-01-10"), 30_000, 30_000, None);
        h.record(date("2026-03-10"), 27_000, 30_000, None);
        let s = h.summary();
        assert_eq!(s.months, ["2026-01", "2026-02", "2026-03"]);
        assert_eq!(s.pct, [100.0, 100.0, 90.0]);
    }

    #[test]
    fn wear_trend_needs_a_month() {
        let mut h = History::default();
        h.record(date("2026-01-01"), 30_000, 30_000, None);
        h.record(date("2026-01-20"), 29_000, 30_000, None);
        assert_eq!(h.summary().wear_per_month, None);
    }

    #[test]
    fn wear_trend_is_points_per_month() {
        let mut h = History::default();
        let start = date("2026-01-01").days();
        // Lose 0.02 points a day, about 0.6 a month.
        for i in 0..90 {
            let days = start + i;
            let d = (1..=12)
                .flat_map(|m| (1..=31).map(move |d| Date { y: 2026, m, d }))
                .find(|x| x.days() == days)
                .unwrap();
            let full = (30_000.0 * (1.0 - 0.0002 * i as f64)) as u32;
            h.record(d, full, 30_000, None);
        }
        assert_eq!(h.summary().wear_per_month, Some(0.6));
    }

    #[test]
    fn firmware_design_rewrite_is_reported() {
        let mut h = History::default();
        h.record(date("2025-09-01"), 30_000, 34_200, None);
        h.record(date("2025-12-01"), 25_080, 25_080, None);
        let s = h.summary();
        assert_eq!(s.design_change, Some(DesignChange { from_mwh: 34_200, to_mwh: 25_080 }));
        assert_eq!(*s.pct.last().unwrap(), 73.3);
    }
}
