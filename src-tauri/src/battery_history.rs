use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::time::{SystemTime, UNIX_EPOCH};

/// 12 hours in seconds.
pub const HISTORY_WINDOW_SECS: u64 = 12 * 3600;
/// Minimum interval between identical-percentage samples (5 minutes).
const MIN_PERIODIC_SAMPLE_SECS: u64 = 5 * 60;
/// Maximum stored samples per device (12h at ~2.5 min resolution).
const MAX_SAMPLES_PER_DEVICE: usize = 288;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatteryDeviceKind {
    Mouse,
    Headset,
    Keyboard,
    Gamepad,
    Phone,
    Laptop,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatterySample {
    pub timestamp_secs: u64,
    pub percent: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskbarBatteryItem {
    pub key: String,
    pub name: String,
    pub kind: BatteryDeviceKind,
    pub percent: u8,
    pub charging: bool,
    pub connection: String,
    pub samples: Vec<BatterySample>,
    pub estimated_minutes: Option<u32>,
}

#[derive(Debug, Default)]
pub struct BatteryHistoryStore {
    series: HashMap<String, VecDeque<BatterySample>>,
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl BatteryHistoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a reading for `key` at `now_secs`, pruning entries older than 12 hours.
    pub fn record_at(&mut self, key: &str, percent: u8, charging: bool, now_secs: u64) {
        let clamped = percent.min(100);
        let cutoff = now_secs.saturating_sub(HISTORY_WINDOW_SECS);
        let deque = self.series.entry(key.to_string()).or_default();

        while deque
            .front()
            .map(|s| s.timestamp_secs < cutoff)
            .unwrap_or(false)
        {
            deque.pop_front();
        }

        let should_push = match deque.back() {
            None => true,
            Some(last) => {
                last.percent != clamped
                    || last.charging != charging
                    || now_secs.saturating_sub(last.timestamp_secs) >= MIN_PERIODIC_SAMPLE_SECS
            }
        };

        if should_push {
            deque.push_back(BatterySample {
                timestamp_secs: now_secs,
                percent: clamped,
                charging,
            });
            while deque.len() > MAX_SAMPLES_PER_DEVICE {
                deque.pop_front();
            }
        }
    }

    pub fn record(&mut self, key: &str, percent: u8, charging: bool) {
        self.record_at(key, percent, charging, now_unix_secs());
    }

    pub fn samples_for(&self, key: &str) -> Vec<BatterySample> {
        self.series
            .get(key)
            .map(|d| d.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn estimate_minutes(&self, key: &str, charging: bool) -> Option<u32> {
        let deque = self.series.get(key)?;
        estimate_remaining_minutes(deque, charging)
    }
}

/// Estimates remaining minutes to 0% (discharging) or 100% (charging) from recent contiguous
/// samples matching the current `charging` state. Returns `None` when insufficient trend data exists.
pub fn estimate_remaining_minutes(
    samples: &VecDeque<BatterySample>,
    charging: bool,
) -> Option<u32> {
    if samples.len() < 2 {
        return None;
    }
    let last = *samples.back()?;
    if !charging && last.percent == 0 {
        return Some(0);
    }
    if charging && last.percent >= 100 {
        return Some(0);
    }

    // Walk backward while charging state stays the same (up to 6 hours)
    let min_ts = last.timestamp_secs.saturating_sub(6 * 3600);
    let mut first = last;
    for s in samples.iter().rev().skip(1) {
        if s.charging != charging || s.timestamp_secs < min_ts {
            break;
        }
        first = *s;
    }

    let dt_secs = last.timestamp_secs.saturating_sub(first.timestamp_secs);
    if dt_secs < 600 {
        // Need at least 10 minutes of observation to avoid wild estimates
        return None;
    }

    let dp: i32 = if charging {
        (last.percent as i32) - (first.percent as i32)
    } else {
        (first.percent as i32) - (last.percent as i32)
    };
    if dp < 2 {
        return None;
    }

    let remaining_pct = if charging {
        100u64.saturating_sub(last.percent as u64)
    } else {
        last.percent as u64
    };

    let mins = (remaining_pct * dt_secs) / ((dp as u64) * 60);
    // Cap at 30 days to avoid nonsensical numbers on flat plateaus
    Some((mins.min(30 * 24 * 60)) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_prunes_old_samples_and_deduplicates_flat_readings() {
        let mut store = BatteryHistoryStore::new();
        let t0 = 1_700_000_000u64;
        store.record_at("mouse", 80, false, t0);
        // Same value 60s later is deduplicated
        store.record_at("mouse", 80, false, t0 + 60);
        assert_eq!(store.samples_for("mouse").len(), 1);
        // Changed value 90s later is recorded
        store.record_at("mouse", 78, false, t0 + 90);
        assert_eq!(store.samples_for("mouse").len(), 2);
        // 13 hours later prunes old samples
        store.record_at("mouse", 50, false, t0 + 13 * 3600);
        let list = store.samples_for("mouse");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].percent, 50);
    }

    #[test]
    fn estimates_discharging_and_charging_time_accurately() {
        let mut store = BatteryHistoryStore::new();
        let t0 = 1_700_000_000u64;
        // 10% drop in 60 minutes -> 10%/h -> at 70% remaining = 7h = 420 min
        store.record_at("headset", 80, false, t0);
        store.record_at("headset", 70, false, t0 + 3600);
        assert_eq!(store.estimate_minutes("headset", false), Some(420));

        // Charging: +20% in 30 minutes -> at 90% remaining 10% = 15 min
        store.record_at("headset", 70, true, t0 + 4000);
        store.record_at("headset", 90, true, t0 + 4000 + 1800);
        assert_eq!(store.estimate_minutes("headset", true), Some(15));
    }
}
