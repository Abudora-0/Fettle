//! Read test for drives that hide SMART: reads 4 MiB at 128 spots spread over the whole disk,
//! through the helper, and counts the spots that cannot be read. Read only, cancellable.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use fettle_proto::{Command, Payload, SAMPLE_ALIGN};
use serde::Serialize;

pub const SPOTS: u32 = 128;
const SPOT_LEN: u32 = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub samples: u32,
    pub unreadable: u32,
    pub mb_per_sec: Option<f64>,
    pub slowest_ms: u64,
    pub cancelled: bool,
    pub finished_at: u64,
}

static RESULTS: Mutex<BTreeMap<u32, Outcome>> = Mutex::new(BTreeMap::new());
static CANCEL: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);

pub fn last(disk_number: u32) -> Option<Outcome> {
    RESULTS.lock().unwrap().get(&disk_number).cloned()
}

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Start of each spot: evenly spread, aligned, the last one ending before the disk does.
pub fn offsets(disk_bytes: u64) -> Vec<u64> {
    // WMI and the disk driver can disagree on the size by a little, keep clear of the end.
    let span = disk_bytes.saturating_sub(u64::from(SPOT_LEN) + 1024 * 1024);
    (0..u64::from(SPOTS)).map(|i| span / u64::from(SPOTS - 1) * i / SAMPLE_ALIGN * SAMPLE_ALIGN).collect()
}

struct Busy;

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

pub fn run(disk_number: u32, disk_bytes: u64, progress: impl Fn(u32)) -> Result<Outcome, String> {
    if disk_bytes < 64 * u64::from(SPOT_LEN) {
        return Err("This drive is too small for the read test.".into());
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("A read test is already running.".into());
    }
    let _busy = Busy;
    CANCEL.store(false, Ordering::SeqCst);

    let (mut done, mut bad, mut micros, mut slowest) = (0u32, 0u32, 0u64, 0u64);
    let mut cancelled = false;
    for offset in offsets(disk_bytes) {
        if CANCEL.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }
        // The first request starts the helper, which shows the UAC prompt.
        let command = Command::ReadSample { disk_number, offset, len: SPOT_LEN };
        match crate::helper::request(command).map_err(|e| e.to_string())? {
            Payload::Sample(s) => {
                done += 1;
                slowest = slowest.max(s.micros / 1000);
                match s.error {
                    Some(_) => bad += 1,
                    None => micros += s.micros,
                }
            }
            _ => return Err("the helper answered with something else".into()),
        }
        progress(done);
    }

    let good = u64::from(done - bad);
    let outcome = Outcome {
        samples: done,
        unreadable: bad,
        // Bytes per microsecond is MB per second.
        mb_per_sec: (micros > 0).then(|| (good * u64::from(SPOT_LEN)) as f64 / micros as f64),
        slowest_ms: slowest,
        cancelled,
        finished_at: super::now_secs(),
    };
    // A test stopped before it read anything says nothing about the drive.
    if done > 0 {
        RESULTS.lock().unwrap().insert(disk_number, outcome.clone());
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_cover_the_disk_and_stay_inside_it() {
        let size = 2_000_398_934_016u64; // a "2 TB" USB drive
        let o = offsets(size);
        assert_eq!(o.len(), SPOTS as usize);
        assert_eq!(o[0], 0);
        assert!(o.iter().all(|x| x % SAMPLE_ALIGN == 0));
        assert!(o.windows(2).all(|w| w[0] < w[1]));
        let last = *o.last().unwrap();
        assert!(last + u64::from(SPOT_LEN) <= size);
        assert!(last > size / 100 * 99, "the last spot should sit near the end");
    }

    #[test]
    fn tiny_drives_are_refused() {
        assert!(run(9, 100 * 1024 * 1024, |_| {}).is_err());
    }
}
