//! Aggregate host counters only. Each server keeps one CPU baseline in memory.
use serde::Serialize;

#[derive(Default, Serialize)]
pub struct Snapshot {
    cpu_percent: Option<u8>,
    memory_available_bytes: Option<u64>,
    disk_available_bytes: Option<u64>,
}

#[cfg(not(target_os = "linux"))]
#[derive(Default)]
pub struct Monitor {}

#[cfg(not(target_os = "linux"))]
impl Monitor {
    pub fn sample(&mut self) -> Snapshot {
        Snapshot::default()
    }
}

#[cfg(target_os = "linux")]
pub use linux::Monitor;

#[cfg(target_os = "linux")]
mod linux {
    use super::Snapshot;
    use std::{
        fs::File,
        io::Read,
        time::{Duration, Instant},
    };

    #[derive(Default)]
    pub struct Monitor {
        previous: Option<(Instant, [u64; 8])>,
    }

    fn counters(input: &str) -> Option<[u64; 8]> {
        let mut fields = input.lines().next()?.split_whitespace();
        if fields.next()? != "cpu" {
            return None;
        }
        // Guest times are already included in user and nice.
        let mut values = [0; 8];
        for field in &mut values {
            *field = fields.next()?.parse().ok()?;
        }
        Some(values)
    }

    fn available(input: &str) -> Option<u64> {
        let mut fields = input
            .lines()
            .find_map(|line| line.strip_prefix("MemAvailable:"))?
            .split_whitespace();
        let kib = fields.next()?.parse::<u64>().ok()?;
        if fields.next()? != "kB" || fields.next().is_some() {
            return None;
        }
        kib.checked_mul(1024)
    }

    fn read(path: &str, limit: u64) -> Option<String> {
        let mut text = String::new();
        File::open(path)
            .ok()?
            .take(limit)
            .read_to_string(&mut text)
            .ok()?;
        Some(text)
    }

    impl Monitor {
        fn utilization(&mut self, now: Instant, sample: Option<[u64; 8]>) -> Option<u8> {
            let next = sample.map(|values| (now, values));
            let Some((then, prior)) = self.previous else {
                self.previous = next;
                return None;
            };
            let elapsed = now.duration_since(then);
            if sample.is_some() && elapsed < Duration::from_millis(200) {
                return None;
            }
            self.previous = next;
            if elapsed > Duration::from_secs(30) {
                return None;
            }
            let mut total = 0u128;
            let mut busy = 0u128;
            for (index, (end, start)) in sample?.into_iter().zip(prior).enumerate() {
                let delta = u128::from(end.checked_sub(start)?);
                total += delta;
                if index != 3 && index != 4 {
                    busy += delta;
                }
            }
            (total > 0).then(|| ((busy * 100 + total / 2) / total) as u8)
        }

        pub fn sample(&mut self) -> Snapshot {
            let cpu = read("/proc/stat", 512).as_deref().and_then(counters);
            Snapshot {
                cpu_percent: self.utilization(Instant::now(), cpu),
                memory_available_bytes: read("/proc/meminfo", 4096).as_deref().and_then(available),
                disk_available_bytes: rustix::fs::statvfs(".")
                    .ok()
                    .and_then(|s| s.f_bavail.checked_mul(s.f_frsize)),
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn cpu_excludes_wait_and_duplicate_guest_ticks() {
            let mut monitor = Monitor::default();
            let now = Instant::now();
            assert_eq!(
                monitor.utilization(now, counters("cpu 1 2 3 4 5 6 7 8 9 10")),
                None
            );
            assert_eq!(
                monitor.utilization(
                    now + Duration::from_secs(5),
                    counters("cpu 11 2 13 64 25 6 7 8 99 100")
                ),
                Some(20)
            );
            assert_eq!(counters("cpu0 1 2 3 4 5 6 7 8"), None);
            assert_eq!(counters("cpu 1 2 3\ncpu0 1 2 3 4 5 6 7 8"), None);
        }

        #[test]
        fn cpu_resets_after_missing_regressing_or_old_samples() {
            let mut monitor = Monitor::default();
            let now = Instant::now();
            for (seconds, sample) in [
                (0, Some([3; 8])),
                (1, Some([2; 8])),
                (2, None),
                (3, Some([4; 8])),
                (4, Some([4; 8])),
                (40, Some([6; 8])),
            ] {
                assert_eq!(
                    monitor.utilization(now + Duration::from_secs(seconds), sample),
                    None
                );
            }
            assert_eq!(
                monitor.utilization(now + Duration::from_secs(41), Some([7; 8])),
                Some(75)
            );
        }

        #[test]
        fn memory_uses_available_and_rejects_invalid_units_and_overflow() {
            assert_eq!(
                available("MemFree: 10 kB\nMemAvailable: 42 kB"),
                Some(43008)
            );
            assert_eq!(available("MemAvailable: 0 kB"), Some(0));
            assert_eq!(available("MemAvailable: 42 MB"), None);
            assert_eq!(available("MemAvailable: 18446744073709551615 kB"), None);
        }
    }
}
