//! Charge alerts. One alert per threshold crossing; the battery has to move 2 points back
//! before the same alert can fire again. Pure logic, the clock is passed in.

use std::time::{Duration, Instant};

use crate::config::Alerts;

const HYSTERESIS: u8 = 2;
pub const SNOOZE: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Upper,
    Lower,
    Full,
}

impl Kind {
    const ALL: [Kind; 3] = [Kind::Full, Kind::Upper, Kind::Lower];

    fn index(self) -> usize {
        self as usize
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Upper => "upper",
            Kind::Lower => "lower",
            Kind::Full => "full",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub percent: u8,
    pub on_ac: bool,
}

#[derive(Debug, Default, Clone, Copy)]
struct Slot {
    fired: bool,
    retry_at: Option<Instant>,
}

#[derive(Debug, Default)]
pub struct Engine {
    slots: [Slot; 3],
}

impl Engine {
    /// Feeds one reading. Returns the alert to show, if any. When `quiet`, crossings are
    /// consumed without an alert, so pausing does not queue up toasts for later.
    pub fn check(&mut self, r: Reading, cfg: &Alerts, now: Instant, quiet: bool) -> Option<Kind> {
        let mut show = None;
        for kind in Kind::ALL {
            let slot = &mut self.slots[kind.index()];
            if rearmed(kind, r, cfg) {
                *slot = Slot::default();
                continue;
            }
            if !cfg.enabled || !wanted(kind, cfg) || !reached(kind, r, cfg) {
                continue;
            }
            let due = if !slot.fired {
                slot.fired = true;
                true
            } else if slot.retry_at.is_some_and(|t| now >= t) {
                slot.retry_at = None;
                true
            } else {
                false
            };
            // ALL is ordered by priority, so a full battery wins over the upper limit.
            if due && !quiet && show.is_none() {
                show = Some(kind);
            }
        }
        show
    }

    /// Shows the alert again after 10 minutes if the battery is still past the threshold.
    pub fn snooze(&mut self, kind: Kind, now: Instant) {
        self.slots[kind.index()].retry_at = Some(now + SNOOZE);
    }
}

fn wanted(kind: Kind, cfg: &Alerts) -> bool {
    match kind {
        Kind::Upper => cfg.notify_upper,
        Kind::Lower => cfg.notify_lower,
        Kind::Full => cfg.notify_full,
    }
}

fn reached(kind: Kind, r: Reading, cfg: &Alerts) -> bool {
    match kind {
        Kind::Upper => r.on_ac && r.percent >= cfg.upper,
        Kind::Lower => !r.on_ac && r.percent <= cfg.lower,
        Kind::Full => r.on_ac && r.percent >= 100,
    }
}

fn rearmed(kind: Kind, r: Reading, cfg: &Alerts) -> bool {
    match kind {
        Kind::Upper => r.percent + HYSTERESIS <= cfg.upper,
        Kind::Lower => r.percent >= cfg.lower.saturating_add(HYSTERESIS),
        Kind::Full => r.percent + HYSTERESIS <= 100,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Alerts {
        Alerts { notify_full: true, ..Alerts::default() }
    }

    fn ac(percent: u8) -> Reading {
        Reading { percent, on_ac: true }
    }

    fn bat(percent: u8) -> Reading {
        Reading { percent, on_ac: false }
    }

    fn run(e: &mut Engine, readings: &[Reading]) -> Vec<Option<Kind>> {
        let now = Instant::now();
        readings.iter().map(|&r| e.check(r, &cfg(), now, false)).collect()
    }

    #[test]
    fn upper_fires_once_per_crossing() {
        let mut e = Engine::default();
        let out = run(&mut e, &[ac(79), ac(80), ac(81), ac(79), ac(80), ac(78), ac(80)]);
        assert_eq!(out, [None, Some(Kind::Upper), None, None, None, None, Some(Kind::Upper)]);
    }

    #[test]
    fn upper_needs_the_charger() {
        let mut e = Engine::default();
        assert_eq!(run(&mut e, &[bat(85), ac(85)]), [None, Some(Kind::Upper)]);
    }

    #[test]
    fn replugging_above_the_limit_does_not_repeat() {
        let mut e = Engine::default();
        assert_eq!(run(&mut e, &[ac(81), bat(81), ac(81)]), [Some(Kind::Upper), None, None]);
    }

    #[test]
    fn lower_fires_on_battery_and_rearms_two_points_up() {
        let mut e = Engine::default();
        let out = run(&mut e, &[bat(21), bat(20), bat(19), bat(21), bat(20), bat(22), bat(20)]);
        assert_eq!(out, [None, Some(Kind::Lower), None, None, None, None, Some(Kind::Lower)]);
    }

    #[test]
    fn full_wins_over_upper_at_the_same_time() {
        let mut e = Engine::default();
        assert_eq!(run(&mut e, &[ac(100), ac(100)]), [Some(Kind::Full), None]);
    }

    #[test]
    fn disabled_kinds_stay_silent() {
        let mut e = Engine::default();
        let off = Alerts { enabled: false, ..cfg() };
        assert_eq!(e.check(ac(90), &off, Instant::now(), false), None);
        let no_upper = Alerts { notify_upper: false, ..cfg() };
        assert_eq!(e.check(ac(90), &no_upper, Instant::now(), false), None);
    }

    #[test]
    fn snooze_repeats_after_ten_minutes() {
        let mut e = Engine::default();
        let t0 = Instant::now();
        assert_eq!(e.check(ac(82), &cfg(), t0, false), Some(Kind::Upper));
        e.snooze(Kind::Upper, t0);
        assert_eq!(e.check(ac(83), &cfg(), t0 + Duration::from_secs(300), false), None);
        assert_eq!(e.check(ac(84), &cfg(), t0 + SNOOZE, false), Some(Kind::Upper));
        assert_eq!(e.check(ac(84), &cfg(), t0 + SNOOZE * 2, false), None);
    }

    #[test]
    fn snooze_is_dropped_once_unplugged_below_the_limit() {
        let mut e = Engine::default();
        let t0 = Instant::now();
        e.check(ac(82), &cfg(), t0, false);
        e.snooze(Kind::Upper, t0);
        e.check(bat(77), &cfg(), t0, false);
        assert_eq!(e.check(ac(79), &cfg(), t0 + SNOOZE, false), None);
    }

    #[test]
    fn quiet_consumes_the_crossing() {
        let mut e = Engine::default();
        let t0 = Instant::now();
        assert_eq!(e.check(ac(81), &cfg(), t0, true), None);
        assert_eq!(e.check(ac(82), &cfg(), t0, false), None);
    }

    #[test]
    fn kind_names_round_trip() {
        for k in Kind::ALL {
            assert_eq!(Kind::parse(k.as_str()), Some(k));
        }
    }
}
