//! Status rules from the brief. Never guesses: no data in, NoData out.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    NoData,
    Healthy,
    Warning,
    Failing,
}

/// Everything known about one disk, from Windows, SMART and the read test.
#[derive(Debug, Default)]
pub struct Facts<'a> {
    pub os_health: &'a str,
    pub usb: bool,
    pub has_counters: bool,
    pub has_smart: bool,
    pub smart_failed: bool,
    pub critical_warning: Option<&'static str>,
    pub pending: Option<u64>,
    pub reallocated: Option<u64>,
    pub wear_pct: Option<u8>,
    pub temperature_c: Option<u8>,
    /// Spots the read test could not read, out of how many it tried.
    pub unreadable: Option<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub status: Status,
    /// One or two sentences for the drive screen.
    pub reason: Option<String>,
    /// One sentence for the toast.
    pub short: Option<String>,
    /// A few words after the drive letter, for the tray flyout.
    pub tag: Option<String>,
}

fn verdict(status: Status, reason: String, short: String, tag: &str) -> Verdict {
    Verdict { status, reason: Some(reason), short: Some(short), tag: Some(tag.to_string()) }
}

fn sectors(n: u64) -> String {
    if n == 1 { "1 sector".into() } else { format!("{n} sectors") }
}

pub fn judge(f: &Facts) -> Verdict {
    use Status::*;
    if f.smart_failed {
        return verdict(
            Failing,
            "The drive's own SMART check says it is failing. Copy your files off it now.".into(),
            "SMART says this drive is failing. Copy your files off it now.".into(),
            "is failing",
        );
    }
    if f.os_health == "Unhealthy" {
        return verdict(
            Failing,
            "Windows reports this drive as failing. Copy your files off it now.".into(),
            "Windows reports this drive as failing. Copy your files off it now.".into(),
            "is failing",
        );
    }
    if let Some(n) = f.pending.filter(|n| *n > 0) {
        let are = if n == 1 { "is" } else { "are" };
        return verdict(
            Warning,
            format!(
                "{} {are} waiting to be moved to spare space. That often comes before a failure. Copy anything important to another drive this week.",
                sectors(n)
            ),
            format!("{} {are} waiting to be moved. Copy important files off this drive soon.", sectors(n)),
            "has sectors waiting",
        );
    }
    if let Some(n) = f.reallocated.filter(|n| *n > 0) {
        let were = if n == 1 { "was" } else { "were" };
        return verdict(
            Warning,
            format!("{} {were} already moved to spare space. Keep a backup of this drive.", sectors(n)),
            format!("{} {were} moved to spare space. Keep a backup of this drive.", sectors(n)),
            "has moved sectors",
        );
    }
    if let Some(what) = f.critical_warning {
        return verdict(
            Warning,
            format!("The drive raised a health warning: {what}. Keep a backup of it."),
            format!("The drive raised a health warning: {what}."),
            "raised a warning",
        );
    }
    if let Some(w) = f.wear_pct.filter(|w| *w > 90) {
        return verdict(
            Warning,
            format!("This SSD has used {w}% of its rated writes. Plan to replace it and keep a backup."),
            format!("This SSD has used {w}% of its rated writes."),
            "is wearing out",
        );
    }
    if let Some(t) = f.temperature_c.filter(|t| *t > 60) {
        return verdict(
            Warning,
            format!("It is running hot at {t} °C. Check the airflow around it."),
            format!("It is running hot at {t} °C."),
            "is running hot",
        );
    }
    if let Some((bad, total)) = f.unreadable.filter(|(bad, _)| *bad > 0) {
        return verdict(
            Warning,
            format!("The read test could not read {bad} of {total} spots. Copy anything important off this drive."),
            format!("The read test could not read {bad} of {total} spots."),
            "has unreadable spots",
        );
    }
    if f.os_health == "Warning" {
        return verdict(
            Warning,
            "Windows flags this drive with a warning.".into(),
            "Windows flags this drive with a warning.".into(),
            "has a warning",
        );
    }
    // A USB box often reports "Healthy" without seeing the drive behind it.
    let known = f.has_smart || f.has_counters || (f.os_health == "Healthy" && !f.usb);
    let status = if known { Healthy } else { NoData };
    Verdict { status, reason: None, short: None, tag: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn healthy() -> Facts<'static> {
        Facts { os_health: "Healthy", has_smart: true, ..Default::default() }
    }

    #[test]
    fn plain_drive_is_healthy() {
        assert_eq!(judge(&healthy()).status, Status::Healthy);
        let f = Facts { os_health: "Healthy", ..Default::default() };
        assert_eq!(judge(&f).status, Status::Healthy);
    }

    #[test]
    fn smart_failure_is_failing() {
        let v = judge(&Facts { smart_failed: true, ..healthy() });
        assert_eq!(v.status, Status::Failing);
        assert_eq!(v.tag.as_deref(), Some("is failing"));
        assert_eq!(judge(&Facts { os_health: "Unhealthy", ..Default::default() }).status, Status::Failing);
    }

    #[test]
    fn each_warning_rule_fires_above_its_limit() {
        let warn = |f: Facts| judge(&f).status == Status::Warning;
        assert!(warn(Facts { pending: Some(8), ..healthy() }));
        assert!(warn(Facts { reallocated: Some(1), ..healthy() }));
        assert!(warn(Facts { wear_pct: Some(91), ..healthy() }));
        assert!(warn(Facts { temperature_c: Some(61), ..healthy() }));
        assert!(warn(Facts { critical_warning: Some("spare space is running out"), ..healthy() }));
        assert!(warn(Facts { unreadable: Some((2, 128)), ..healthy() }));
        assert!(warn(Facts { os_health: "Warning", ..Default::default() }));

        assert!(!warn(Facts { pending: Some(0), reallocated: Some(0), ..healthy() }));
        assert!(!warn(Facts { wear_pct: Some(90), temperature_c: Some(60), ..healthy() }));
        assert!(!warn(Facts { unreadable: Some((0, 128)), ..healthy() }));
    }

    #[test]
    fn pending_wins_and_reads_like_the_design() {
        let v = judge(&Facts { pending: Some(8), reallocated: Some(24), ..healthy() });
        assert_eq!(v.short.as_deref(), Some("8 sectors are waiting to be moved. Copy important files off this drive soon."));
        assert_eq!(v.tag.as_deref(), Some("has sectors waiting"));
        assert!(judge(&Facts { pending: Some(1), ..healthy() }).short.unwrap().starts_with("1 sector is"));
    }

    #[test]
    fn usb_without_smart_is_no_data_not_a_guess() {
        let f = Facts { os_health: "Healthy", usb: true, ..Default::default() };
        assert_eq!(judge(&f).status, Status::NoData);
        assert_eq!(judge(&Facts { os_health: "Unknown", ..Default::default() }).status, Status::NoData);
        // A USB box that does pass SMART through is judged on it.
        assert_eq!(judge(&Facts { usb: true, ..healthy() }).status, Status::Healthy);
    }
}
